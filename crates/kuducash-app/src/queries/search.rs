//! Search over the whole book (FEAT-SEARCH 3, 4 and 8): a page of result rows. The text
//! index only narrows the candidates; `TextQuery::matches` decides on the scanned row.
//! The total of section 5 lives in `search_total.rs`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use icu_collator::options::{CollatorOptions, Strength};
use icu_collator::{Collator, CollatorBorrowed};
use icu_locale_core::locale;
use jiff::civil::Date;
use kuducash_domain::account::AccountClass;
use kuducash_domain::ids::{AccountId, CommodityId, TransactionId};
use kuducash_domain::money::Money;
use kuducash_domain::search::{
    SearchFields, SearchTerm, TextQuery, TextSegment, close_limit, field_words, osa_distance,
};
use kuducash_domain::text::fold;
use rust_decimal::Decimal;

use super::register::{
    RegisterScope, RowStatus, ScopeInfo, check_limit, overflow, scope_accounts, status_of,
};
pub use super::search_total::SearchTotal;
use super::sidebar::SignMode;
use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, ScanRow, SearchScan, StoreRead};
use crate::session::BookSession;

/// What the results are sorted by (FEAT-SEARCH 4.6).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SearchSortKey {
    Date,
    Description,
    Amount,
}

/// A sort order. Ties keep canonical order (DOM-TRANSACTION rule 19), in the same
/// direction as the key.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct SearchSort {
    pub key: SearchSortKey,
    pub descending: bool,
}

/// What a search asks for (FEAT-SEARCH 3). Criteria combine with AND.
#[derive(Clone, PartialEq, Eq)]
pub struct SearchCriteria {
    pub terms: Vec<SearchTerm>,
    pub close_matches: bool,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub account: Option<RegisterScope>,
    pub amount_from: Option<Decimal>,
    pub amount_to: Option<Decimal>,
    pub status: Option<RowStatus>,
    pub sort: SearchSort,
    /// The UI language, for the collation of descriptions: "de", else English.
    pub language: String,
    pub sign: SignMode,
}

impl SearchCriteria {
    /// No terms or filters beyond the date window, sorted by date. `language` and `sign` are
    /// inert for such a search (nothing is collated or sign-flipped), so they take defaults.
    pub(super) fn plain(from: Option<Date>, to: Option<Date>, descending: bool) -> Self {
        Self {
            terms: Vec::new(),
            close_matches: false,
            from,
            to,
            account: None,
            amount_from: None,
            amount_to: None,
            status: None,
            sort: SearchSort {
                key: SearchSortKey::Date,
                descending,
            },
            language: "en".into(),
            sign: SignMode::Plain,
        }
    }
}

impl fmt::Debug for SearchCriteria {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Terms and amounts are financial data (NFR-SECURITY 9).
        f.debug_struct("SearchCriteria")
            .field("terms", &self.terms.len())
            .field("close_matches", &self.close_matches)
            .field("from", &self.from)
            .field("to", &self.to)
            .field("account", &self.account)
            .field("amount_from", &self.amount_from.map(|_| "[redacted]"))
            .field("amount_to", &self.amount_to.map(|_| "[redacted]"))
            .field("status", &self.status)
            .field("sort", &self.sort)
            .finish_non_exhaustive()
    }
}

/// One result row (FEAT-SEARCH 4).
#[derive(Clone, PartialEq, Eq)]
pub struct SearchResultRow {
    pub transaction: TransactionId,
    pub post_date: Date,
    pub number: Option<String>,
    pub description: Vec<TextSegment>,
    /// The transaction's notes with the matches marked, shown beneath the description as in
    /// the register (4.2); `None` when they are absent or blank.
    pub notes: Option<Vec<TextSegment>>,
    /// The first memo or later line of the notes holding a match that the description,
    /// number, first notes line and account names don't already explain (4.2).
    pub matched_line: Option<Vec<TextSegment>>,
    /// Accounts of splits with a negative value, in split order (original values when
    /// voided).
    pub from: Vec<AccountId>,
    /// Accounts of splits with a positive value.
    pub to: Vec<AccountId>,
    /// The sum of the positive split values in the transaction currency (4.3).
    pub amount: Money,
    /// With an account filter: the scope's split amounts per commodity in display signs.
    pub account_amounts: Vec<Money>,
    /// With an account filter: the lowest state among the scope's splits.
    pub status: Option<RowStatus>,
    pub voided: bool,
    pub upcoming: bool,
    /// The account whose register opens the result (4.7).
    pub open_account: AccountId,
}

impl fmt::Debug for SearchResultRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SearchResultRow")
            .field("transaction", &self.transaction)
            .field("voided", &self.voided)
            .field("upcoming", &self.upcoming)
            .finish_non_exhaustive()
    }
}

/// One page of results; `total` counts every result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchPage {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<SearchResultRow>,
}

/// What the pipeline needs to know about an account.
pub(super) struct Fact {
    pub commodity: CommodityId,
    pub class: AccountClass,
    /// The folded name (FEAT-SEARCH 3.1).
    pub key: String,
}

/// The rows a search keeps, in canonical order, with what building results needs.
pub(super) struct Matched {
    pub rows: Vec<ScanRow>,
    pub scope: Option<ScopeInfo>,
    pub facts: HashMap<AccountId, Fact>,
    pub query: TextQuery,
}

impl Matched {
    /// What is known of an account; one missing from the book is an error.
    pub(super) fn fact(&self, account: AccountId) -> Result<&Fact, AppError> {
        self.facts.get(&account).ok_or(AppError::NotFound {
            entity: EntityType::Account,
        })
    }

    pub(super) fn in_scope(&self, account: AccountId) -> bool {
        self.scope
            .as_ref()
            .is_some_and(|s| s.accounts.binary_search(&account).is_ok())
    }
}

fn is_category(class: AccountClass) -> bool {
    matches!(class, AccountClass::Income | AccountClass::Expense)
}

pub(super) fn is_category_scope(m: &ScopeInfo) -> bool {
    is_category(m.class)
}

/// The transaction's amount: the sum of its positive split values (4.3).
fn txn_amount(row: &ScanRow) -> Result<Decimal, AppError> {
    row.splits
        .iter()
        .filter(|s| s.value > Decimal::ZERO)
        .try_fold(Decimal::ZERO, |sum, s| {
            sum.checked_add(s.value).ok_or_else(overflow)
        })
}

/// Every amount a word may equal: the absolute value of each split value and amount, and
/// of each account's summed amounts (3.1).
fn amounts_of(row: &ScanRow) -> Vec<Decimal> {
    let mut sums: BTreeMap<AccountId, Decimal> = BTreeMap::new();
    let mut all = Vec::with_capacity(row.splits.len() * 3);
    for s in &row.splits {
        all.push(s.value.abs());
        all.push(s.amount.abs());
        let sum = sums.entry(s.account).or_insert(Decimal::ZERO);
        *sum = sum.checked_add(s.amount).unwrap_or(*sum);
    }
    all.extend(sums.values().map(|s| s.abs()));
    all
}

/// The transactions that may match one term, or `None` when the index can't narrow it
/// (decision 7): the union of its text candidates, those touching an account whose name
/// matches, and, for close matches, the postings of vocabulary words within the limit.
fn term_candidates(
    r: &dyn StoreRead,
    term: &SearchTerm,
    close: Option<usize>,
    facts: &HashMap<AccountId, Fact>,
) -> Result<Option<HashSet<TransactionId>>, AppError> {
    let text = match term {
        SearchTerm::Word {
            amount: Some(_), ..
        } => return Ok(None),
        SearchTerm::Word { text, .. } | SearchTerm::Phrase { text } => text,
    };
    let folded = fold(text);
    let parts: Vec<&str> = field_words(&folded).collect();
    if parts.is_empty() {
        return Ok(None);
    }
    let mut found: Option<HashSet<TransactionId>> = None;
    for part in &parts {
        let ids: HashSet<TransactionId> = r.text_part_candidates(part)?.into_iter().collect();
        found = Some(match found {
            None => ids,
            Some(so_far) => so_far.intersection(&ids).copied().collect(),
        });
    }
    let mut candidates = found.unwrap_or_default();
    let mut accounts: Vec<AccountId> = facts
        .iter()
        .filter(|(_, f)| {
            f.key.contains(&folded)
                || close.is_some_and(|limit| {
                    field_words(&f.key).any(|w| osa_distance(&folded, w, limit).is_some())
                })
        })
        .map(|(id, _)| *id)
        .collect();
    if let Some(limit) = close {
        let n = folded.chars().count();
        let near: Vec<String> = r
            .index_words_by_length(n.saturating_sub(limit), n + limit)?
            .into_iter()
            .filter(|w| osa_distance(&folded, w, limit).is_some())
            .collect();
        if !near.is_empty() {
            candidates.extend(r.transactions_with_words(&near)?);
        }
    }
    accounts.sort();
    if !accounts.is_empty() {
        candidates.extend(r.transactions_with_splits_in(&accounts)?);
    }
    Ok(Some(candidates))
}

/// The intersection over the terms that restrict; `None` when none does.
fn candidates(
    r: &dyn StoreRead,
    query: &TextQuery,
    close_matches: bool,
    facts: &HashMap<AccountId, Fact>,
) -> Result<Option<Vec<TransactionId>>, AppError> {
    let mut found: Option<HashSet<TransactionId>> = None;
    for term in query.terms() {
        let limit = if close_matches {
            close_limit(term)
        } else {
            None
        };
        let Some(ids) = term_candidates(r, term, limit, facts)? else {
            continue;
        };
        found = Some(match found {
            None => ids,
            Some(so_far) => so_far.intersection(&ids).copied().collect(),
        });
        if found.as_ref().is_some_and(HashSet::is_empty) {
            break;
        }
    }
    Ok(found.map(|set| set.into_iter().collect()))
}

/// Validates the criteria and returns the rows that match them (decisions 19 and 20).
pub(super) fn matching(r: &dyn StoreRead, c: &SearchCriteria) -> Result<Matched, AppError> {
    let (low, high) = (c.amount_from.map(|a| a.abs()), c.amount_to.map(|a| a.abs()));
    if low.zip(high).is_some_and(|(a, b)| a > b) {
        return Err(AppError::InvalidRequest {
            code: "search.amount_range",
        });
    }
    let scope = c
        .account
        .as_ref()
        .map(|s| scope_accounts(r, s))
        .transpose()?;
    if c.status.is_some() && scope.as_ref().is_some_and(is_category_scope) {
        return Err(AppError::InvalidRequest {
            code: "search.status_category",
        });
    }
    let facts: HashMap<AccountId, Fact> = r
        .accounts()?
        .into_iter()
        .map(|a| {
            (
                a.id,
                Fact {
                    commodity: a.commodity,
                    class: a.class,
                    key: fold(a.name.as_str()),
                },
            )
        })
        .collect();
    let query = TextQuery::new(c.terms.clone(), c.close_matches);
    let transactions = if query.is_empty() {
        None
    } else {
        candidates(r, &query, c.close_matches, &facts)?
    };
    let empty = |scope, facts, query| Matched {
        rows: Vec::new(),
        scope,
        facts,
        query,
    };
    if transactions.as_ref().is_some_and(Vec::is_empty) {
        return Ok(empty(scope, facts, query));
    }
    let scanned = r.search_scan(&SearchScan {
        from: c.from,
        to: c.to,
        accounts: scope.as_ref().map(|s| s.accounts.clone()),
        transactions,
        with_texts: !query.is_empty(),
    })?;
    let needs_amounts = query.terms().iter().any(|t| {
        matches!(
            t,
            SearchTerm::Word {
                amount: Some(_),
                ..
            }
        )
    });
    let mut rows = Vec::new();
    for row in scanned {
        if !query.is_empty() {
            let keys: Vec<&str> = {
                let mut seen = HashSet::new();
                row.splits
                    .iter()
                    .filter(|s| seen.insert(s.account))
                    .filter_map(|s| facts.get(&s.account).map(|f| f.key.as_str()))
                    .collect()
            };
            let fields = SearchFields {
                description: &row.description,
                number: row.number.as_deref(),
                notes: row.notes.as_deref(),
                memos: row.memos.iter().map(String::as_str).collect(),
                account_keys: keys,
                amounts: if needs_amounts {
                    amounts_of(&row)
                } else {
                    Vec::new()
                },
            };
            if !query.matches(&fields) {
                continue;
            }
        }
        if low.is_some() || high.is_some() {
            let amount = txn_amount(&row)?;
            if low.is_some_and(|l| amount < l) || high.is_some_and(|h| amount > h) {
                continue;
            }
        }
        if let (Some(status), Some(info)) = (c.status, &scope) {
            let states: Vec<_> = row
                .splits
                .iter()
                .filter(|s| info.accounts.binary_search(&s.account).is_ok())
                .map(|s| s.state)
                .collect();
            if status_of(&states) != status {
                continue;
            }
        }
        rows.push(row);
    }
    Ok(Matched {
        rows,
        scope,
        facts,
        query,
    })
}

/// Compares descriptions and names in the UI language's collation, tertiary strength (4.6).
pub(super) enum Compare {
    Collator(CollatorBorrowed<'static>),
    Plain,
}

impl Compare {
    pub(super) fn new(language: &str) -> Compare {
        let mut options = CollatorOptions::default();
        options.strength = Some(Strength::Tertiary);
        let locale = if language == "de" {
            locale!("de")
        } else {
            locale!("en")
        };
        Collator::try_new(locale.into(), options).map_or(Compare::Plain, Compare::Collator)
    }

    pub(super) fn compare(&self, a: &str, b: &str) -> Ordering {
        match self {
            Compare::Collator(c) => c.compare(a, b),
            Compare::Plain => a.cmp(b),
        }
    }
}

/// The scope's split amounts per commodity (ordered by commodity id), in display signs.
fn account_amounts(m: &Matched, row: &ScanRow, negate: bool) -> Result<Vec<Money>, AppError> {
    let mut sums: BTreeMap<CommodityId, Decimal> = BTreeMap::new();
    for s in row.splits.iter().filter(|s| m.in_scope(s.account)) {
        let c = m.fact(s.account)?.commodity;
        let sum = sums.entry(c).or_insert(Decimal::ZERO);
        *sum = sum.checked_add(s.amount).ok_or_else(overflow)?;
    }
    Ok(sums
        .into_iter()
        .map(|(c, a)| Money::new(if negate { -a } else { a }, c))
        .collect())
}

fn has_mark(segments: &[TextSegment]) -> bool {
    segments.iter().any(|s| s.marked)
}

/// The index and text of the notes line the UI shows: the first that isn't blank
/// (FEAT-REGISTER 3.1).
fn first_notes_line(notes: Option<&str>) -> Option<(usize, &str)> {
    notes?
        .split('\n')
        .enumerate()
        .find(|(_, l)| !l.trim().is_empty())
}

/// The transaction's notes beneath the description, matches marked (4.2).
fn shown_notes(m: &Matched, row: &ScanRow) -> Option<Vec<TextSegment>> {
    let notes = row.notes.as_deref()?;
    first_notes_line(Some(notes))?;
    Some(m.query.highlight(notes))
}

/// The matching memo or notes line beneath the notes (4.2, decision 14).
fn matched_line(m: &Matched, singles: &[TextQuery], row: &ScanRow) -> Option<Vec<TextSegment>> {
    if m.query.is_empty() {
        return None;
    }
    let first = first_notes_line(row.notes.as_deref());
    let keys: Vec<&str> = row
        .splits
        .iter()
        .filter_map(|s| m.facts.get(&s.account).map(|f| f.key.as_str()))
        .collect();
    let explained = SearchFields {
        description: &row.description,
        number: row.number.as_deref(),
        notes: first.map(|(_, l)| l),
        memos: Vec::new(),
        account_keys: keys,
        amounts: amounts_of(row),
    };
    if singles.iter().all(|q| q.matches(&explained)) {
        return None;
    }
    let later = row
        .notes
        .iter()
        .flat_map(|n| n.split('\n').enumerate())
        .filter(|(i, _)| first.is_none_or(|(f, _)| *i != f))
        .map(|(_, l)| l);
    later
        .chain(row.memos.iter().map(String::as_str))
        .map(|text| m.query.highlight(text))
        .find(|segments| has_mark(segments))
}

fn open_account(m: &Matched, c: &SearchCriteria, row: &ScanRow) -> Result<AccountId, AppError> {
    let first = row
        .splits
        .first()
        .map(|s| s.account)
        .ok_or(AppError::NotFound {
            entity: EntityType::Transaction,
        })?;
    Ok(match &c.account {
        Some(scope) => {
            if row.splits.iter().any(|s| s.account == scope.account) {
                scope.account
            } else {
                row.splits
                    .iter()
                    .find(|s| m.in_scope(s.account))
                    .map_or(first, |s| s.account)
            }
        }
        None => row
            .splits
            .iter()
            .find(|s| {
                m.facts.get(&s.account).is_some_and(|f| {
                    matches!(f.class, AccountClass::Asset | AccountClass::Liability)
                })
            })
            .map_or(first, |s| s.account),
    })
}

fn result_row(
    m: &Matched,
    c: &SearchCriteria,
    singles: &[TextQuery],
    negate: bool,
    today: Date,
    row: &ScanRow,
) -> Result<SearchResultRow, AppError> {
    let side = |positive: bool| {
        let mut accounts: Vec<AccountId> = Vec::new();
        for s in row.splits.iter().filter(|s| {
            if positive {
                s.value > Decimal::ZERO
            } else {
                s.value < Decimal::ZERO
            }
        }) {
            if !accounts.contains(&s.account) {
                accounts.push(s.account);
            }
        }
        accounts
    };
    let scoped = m.scope.is_some();
    let states: Vec<_> = row
        .splits
        .iter()
        .filter(|s| m.in_scope(s.account))
        .map(|s| s.state)
        .collect();
    Ok(SearchResultRow {
        transaction: row.id,
        post_date: row.post_date,
        number: row.number.clone(),
        description: m.query.highlight(&row.description),
        notes: shown_notes(m, row),
        matched_line: matched_line(m, singles, row),
        from: side(false),
        to: side(true),
        amount: Money::new(txn_amount(row)?, row.currency),
        account_amounts: if scoped {
            account_amounts(m, row, negate)?
        } else {
            Vec::new()
        },
        status: scoped.then(|| status_of(&states)),
        voided: row.void,
        upcoming: row.post_date > today,
        open_account: open_account(m, c, row)?,
    })
}

/// The row indices in the requested order: ascending by key then canonical position,
/// reversed when descending, so that ties follow the key's direction.
fn sorted(m: &Matched, c: &SearchCriteria, negate: bool) -> Result<Vec<usize>, AppError> {
    let mut order: Vec<usize> = (0..m.rows.len()).collect();
    match c.sort.key {
        SearchSortKey::Date => {}
        SearchSortKey::Description => {
            let compare = Compare::new(&c.language);
            order.sort_by(|&a, &b| {
                compare
                    .compare(&m.rows[a].description, &m.rows[b].description)
                    .then(a.cmp(&b))
            });
        }
        SearchSortKey::Amount => {
            let keys: Vec<Decimal> = m
                .rows
                .iter()
                .map(|row| {
                    if m.scope.is_some() {
                        Ok(account_amounts(m, row, negate)?
                            .first()
                            .map_or(Decimal::ZERO, Money::amount))
                    } else {
                        txn_amount(row)
                    }
                })
                .collect::<Result<_, AppError>>()?;
            order.sort_by(|&a, &b| keys[a].cmp(&keys[b]).then(a.cmp(&b)));
        }
    }
    if c.sort.descending {
        order.reverse();
    }
    Ok(order)
}

/// The body of `search_page`: rows `offset .. offset + limit` of a search in an open read.
pub(super) fn page_in(
    r: &dyn StoreRead,
    c: &SearchCriteria,
    today: Date,
    offset: u64,
    limit: u32,
) -> Result<SearchPage, AppError> {
    let m = matching(r, c)?;
    let negate = m.scope.as_ref().is_some_and(|s| s.negate(c.sign));
    let order = sorted(&m, c, negate)?;
    let start = usize::try_from(offset)
        .unwrap_or(usize::MAX)
        .min(order.len());
    let end = start.saturating_add(limit as usize).min(order.len());
    let singles: Vec<TextQuery> = m
        .query
        .terms()
        .iter()
        .map(|t| TextQuery::new(vec![t.clone()], c.close_matches))
        .collect();
    let rows = order[start..end]
        .iter()
        .map(|&i| result_row(&m, c, &singles, negate, today, &m.rows[i]))
        .collect::<Result<_, _>>()?;
    Ok(SearchPage {
        total: m.rows.len() as u64,
        offset,
        rows,
    })
}

/// Search rows (no criteria, plain signs, English collation) for `ids`, in the order of
/// `ids`; ids no longer in the book are skipped.
pub(super) fn rows_for(
    r: &dyn StoreRead,
    ids: &[TransactionId],
    today: Date,
) -> Result<Vec<SearchResultRow>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let c = SearchCriteria::plain(None, None, true);
    let facts: HashMap<AccountId, Fact> = r
        .accounts()?
        .into_iter()
        .map(|a| {
            (
                a.id,
                Fact {
                    commodity: a.commodity,
                    class: a.class,
                    key: fold(a.name.as_str()),
                },
            )
        })
        .collect();
    let scanned = r.search_scan(&SearchScan {
        from: None,
        to: None,
        accounts: None,
        transactions: Some(ids.to_vec()),
        with_texts: false,
    })?;
    let m = Matched {
        rows: scanned,
        scope: None,
        facts,
        query: TextQuery::new(Vec::new(), false),
    };
    let mut by_id: HashMap<TransactionId, SearchResultRow> = HashMap::new();
    for row in &m.rows {
        by_id.insert(row.id, result_row(&m, &c, &[], false, today, row)?);
    }
    Ok(ids.iter().filter_map(|id| by_id.remove(id)).collect())
}

impl<S: BookStore> BookSession<S> {
    /// Rows `offset .. offset + limit` of a search, in the requested order over all
    /// results (FEAT-SEARCH 8.1). `today` is the device's local date.
    pub fn search_page(
        &self,
        c: &SearchCriteria,
        today: Date,
        offset: u64,
        limit: u32,
    ) -> Result<SearchPage, AppError> {
        check_limit(limit)?;
        self.store().read(|r| page_in(r, c, today, offset, limit))
    }
}
