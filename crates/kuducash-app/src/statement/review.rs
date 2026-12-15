//! The review of one statement: every line with its status, category, skip flag and match
//! choice (FEAT-IMPORT-BANK 5, 6). The state lives in the core, per window or session.

use std::collections::{HashMap, HashSet, VecDeque};

use jiff::Span;
use jiff::civil::Date;
use kuducash_domain::account::{AccountClass, plain_display};
use kuducash_domain::ids::{AccountId, SplitId, TransactionId};
use kuducash_domain::suggestion::{CategorySuggestion, SuggestionLevel};
use kuducash_domain::text::search_key;
use kuducash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal::Decimal;

use super::CsvReviewed;
use super::candidate::{Candidates, ImportCandidate, LineId, LineProblem};
use super::matching::{Comparison, ExistingSplit, LineMatch, MatchStatus, Score, match_lines};
use super::suggest::suggest_lines;
use super::{MATCH_WINDOW_DAYS, StatementFormat};
use crate::AppError;
use crate::commands::bank_import::{BankFields, BankImportPlan, MatchLine, NewLine};
use crate::import::ImportJob;
use crate::ports::BookStore;
use crate::session::BookSession;

/// What to do with a line that has a proposed match (6.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchChoice {
    KeepMine,
    UseBank,
    NotAMatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStatus {
    New,
    Match,
    AlreadyImported,
    Skipped,
    Problem,
}

/// The review table's filters (5.5). `All` leaves out the already imported lines
/// (plan decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineFilter {
    All,
    NeedsCategory,
    /// New lines whose category is still a suggestion (FEAT-IMPORT-RULES 4.6).
    Suggested,
    Matches,
    AlreadyImported,
    Skipped,
    Problems,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineRow {
    pub id: LineId,
    pub status: LineStatus,
    /// The problem's code, or `duplicate:<date of the first line>`.
    pub reason: Option<String>,
    /// The parameters of the reason's catalog text (CSV problems).
    pub reason_params: Vec<(String, String)>,
    /// `None` only on a line that couldn't be read.
    pub date: Option<Date>,
    pub description: String,
    pub payment_text: String,
    pub number: Option<String>,
    /// The bank's reference of the line (`FITID`, `AcctSvcrRef`), for the line details.
    pub bank_ref: Option<String>,
    /// `None` only on a line that couldn't be read.
    pub amount: Option<Decimal>,
    /// The effective category: the user's, else the suggestion's.
    pub category: Option<AccountId>,
    /// Set exactly when `category` is a suggestion.
    pub suggested: Option<SuggestionLevel>,
    /// The choice, for a line that has a proposed match.
    pub choice: Option<MatchChoice>,
    pub score: Option<Score>,
    pub ready: bool,
    /// The matched split is reconciled, so only Keep mine is offered (6.8).
    pub reconciled_match: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FilterCounts {
    pub all: u64,
    pub needs_category: u64,
    pub suggested: u64,
    pub matches: u64,
    pub already_imported: u64,
    pub skipped: u64,
    pub problems: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinePage {
    /// The rows that pass the filter and the text.
    pub total: u64,
    pub counts: FilterCounts,
    pub rows: Vec<LineRow>,
}

/// The closing balance the file states and what the account will be after the import,
/// both in plain sign (DOM-ACCOUNT rule 17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClosingCheck {
    pub date: Date,
    pub statement: Decimal,
    pub after_import: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewSummary {
    pub lines: u64,
    pub new: u64,
    pub matches: u64,
    pub already_imported: u64,
    pub skipped: u64,
    pub problems: u64,
    pub ready: u64,
    /// New lines whose category is a suggestion, of either level.
    pub suggested: u64,
    /// Of those, the ones to check.
    pub to_check: u64,
    /// The ready lines' money in and money out, both as positive amounts.
    pub money_in: Decimal,
    pub money_out: Decimal,
    pub skipped_zero: u32,
    pub skipped_pending: u32,
    pub closing: Option<ClosingCheck>,
    /// Lines not imported that carry a decision of the user: a category, a match choice
    /// or pick, or a skip that differs from how the line started. Leaving loses them (2.5).
    pub decisions: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryLabel {
    Account(AccountId),
    /// The transaction has more than two splits.
    Split,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchOption {
    pub comparison: Comparison,
    pub date: Date,
    pub description: String,
    pub category: CategoryLabel,
    pub number: Option<String>,
    pub amount: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchDetails {
    pub line: LineId,
    pub chosen: Option<SplitId>,
    pub options: Vec<MatchOption>,
}

/// What `ready_import` found: the plan, its lines and the splits it matches.
pub(crate) struct ReadyImport {
    pub(crate) plan: BankImportPlan,
    pub(crate) lines: Vec<LineId>,
    pub(crate) matched_splits: Vec<SplitId>,
}

/// What identifies a line when a statement is read again with another layout: the values
/// the user saw (6.1 of FEAT-IMPORT-CSV, Back from the review).
pub(crate) type LineKey = (
    Option<Date>,
    Option<Decimal>,
    String,
    String,
    Option<String>,
    Option<String>,
);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LineState {
    category: Option<AccountId>,
    /// Learned from past transactions; never carried over (FEAT-IMPORT-RULES 4.8).
    suggestion: Option<CategorySuggestion>,
    /// The user cleared the category: a choice, so no suggestion comes back (4.5, 4.8).
    cleared: bool,
    skipped: bool,
    choice: Option<MatchChoice>,
    /// The split the user picked among the line's candidates.
    chosen: Option<SplitId>,
    /// Imported by an earlier portion of this review (plan decision 5).
    imported: bool,
}

/// The state of one statement being reviewed.
pub(crate) struct StatementReview {
    pub(crate) format: StatementFormat,
    pub(crate) account: AccountId,
    class: AccountClass,
    /// For the texts of problems that name the account.
    account_name: String,
    /// The bank's name for the account, as the file gives it.
    pub(crate) statement_ref: Option<String>,
    /// How a CSV file was read: the layout the import saves.
    pub(crate) csv: Option<CsvReviewed>,
    /// The first and last date of a CSV file's readable lines (match candidates, 6.4).
    csv_range: Option<(Date, Date)>,
    pub(crate) lines: Vec<ImportCandidate>,
    skipped_zero: u32,
    skipped_pending: u32,
    closing: Option<(Date, Decimal)>,
    /// Indexes into `lines` in table order: date, then file order.
    order: Vec<usize>,
    /// The search keys of description and memo, for the text filter.
    search: Vec<String>,
    /// For a line with the same reference as an earlier one, that line.
    duplicate_of: Vec<Option<LineId>>,
    existing: Vec<ExistingSplit>,
    matches: Vec<LineMatch>,
    state: Vec<LineState>,
    pub(crate) created_splits: HashSet<SplitId>,
    /// The matched transactions as they were when matched (plan decision 8).
    pub(crate) snapshots: HashMap<TransactionId, Transaction>,
}

/// Whether transaction `t` is still what matching saw of its split `e`.
fn agrees(e: &ExistingSplit, t: &Transaction) -> bool {
    t.id == e.txn
        && t.post_date == e.post_date
        && t.entered_at == e.entered_at
        && t.description == e.description
        && t.number == e.number
        && t.void.is_some() == e.voided
        && t.splits.iter().any(|s| {
            s.id == e.split
                && s.amount == e.amount
                && s.bank_ref == e.bank_ref
                && matches!(s.reconcile, ReconcileState::Reconciled { .. }) == e.reconciled
        })
}

fn invalid(code: &'static str) -> AppError {
    AppError::InvalidRequest { code }
}

impl StatementReview {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new<S: BookStore>(
        session: &BookSession<S>,
        format: StatementFormat,
        account: AccountId,
        class: AccountClass,
        statement_ref: Option<String>,
        candidates: Candidates,
        closing: Option<(Date, Decimal)>,
        csv: Option<CsvReviewed>,
    ) -> Result<StatementReview, AppError> {
        let lines = candidates.lines;
        let csv_range = csv.as_ref().and_then(|_| {
            lines
                .iter()
                .filter(|l| l.problem.is_none())
                .filter_map(|l| l.date)
                .fold(None, |range: Option<(Date, Date)>, d| {
                    Some(range.map_or((d, d), |(a, b)| (a.min(d), b.max(d))))
                })
        });
        let account_name = session
            .store()
            .read(|r| r.accounts_by_id(&[account]))?
            .first()
            .map(|a| a.name.as_str().to_owned())
            .unwrap_or_default();
        let mut order: Vec<usize> = (0..lines.len()).collect();
        // Lines that couldn't be read have no date: they follow the dated ones, in file order.
        order.sort_by_key(|&i| (lines[i].date.is_none(), lines[i].date, lines[i].id));
        let search = lines
            .iter()
            .map(|l| search_key(&format!("{} {}", l.description, l.payment_text)))
            .collect();
        let mut review = StatementReview {
            format,
            account,
            class,
            account_name,
            statement_ref,
            csv,
            csv_range,
            skipped_zero: candidates.skipped_zero,
            skipped_pending: candidates.skipped_pending,
            closing,
            order,
            search,
            duplicate_of: vec![None; lines.len()],
            existing: Vec::new(),
            matches: Vec::new(),
            state: vec![LineState::default(); lines.len()],
            created_splits: HashSet::new(),
            snapshots: HashMap::new(),
            lines,
        };
        review.rematch(session)?;
        // A second line with a reference the file already used starts out skipped (6.1).
        for (i, m) in review.matches.iter().enumerate() {
            if let MatchStatus::DuplicateRef { first } = m.status {
                review.duplicate_of[i] = Some(first);
                review.state[i].skipped = true;
            }
        }
        Ok(review)
    }

    fn key(line: &ImportCandidate) -> LineKey {
        (
            line.date,
            line.amount,
            line.description.clone(),
            line.payment_text.clone(),
            line.number.clone(),
            line.bank_ref.clone(),
        )
    }

    /// The decisions of the user so far, by what identifies each line.
    pub(crate) fn decisions(&self) -> Vec<(LineKey, LineState)> {
        self.lines
            .iter()
            .zip(&self.state)
            .filter(|(_, s)| {
                (s.category.is_some()
                    || s.cleared
                    || s.skipped
                    || s.choice.is_some()
                    || s.chosen.is_some())
                    && !s.imported
            })
            .map(|(l, s)| (Self::key(l), s.clone()))
            .collect()
    }

    /// Takes over the decisions of an earlier review of the same file, for every line that
    /// is read the same way, and matches again so that picks stay valid.
    pub(crate) fn carry<S: BookStore>(
        &mut self,
        session: &BookSession<S>,
        decisions: Vec<(LineKey, LineState)>,
    ) -> Result<(), AppError> {
        let mut by_key: HashMap<LineKey, VecDeque<LineState>> = HashMap::new();
        for (key, state) in decisions {
            by_key.entry(key).or_default().push_back(state);
        }
        for (line, state) in self.lines.iter().zip(&mut self.state) {
            if let Some(old) = by_key
                .get_mut(&Self::key(line))
                .and_then(VecDeque::pop_front)
            {
                state.category = old.category;
                state.cleared = old.cleared;
                state.skipped = old.skipped;
                state.choice = old.choice;
                state.chosen = old.chosen;
            }
        }
        self.rematch(session)
    }

    fn index(&self, id: LineId) -> Option<usize> {
        self.lines.binary_search_by_key(&id, |l| l.id).ok()
    }

    /// Matches again against the book as it is now. Every line keeps its category, skip
    /// flag and choice; a choice whose split is gone falls back to the proposal.
    pub(crate) fn rematch<S: BookStore>(
        &mut self,
        session: &BookSession<S>,
    ) -> Result<(), AppError> {
        let active: Vec<usize> = (0..self.lines.len())
            .filter(|&i| !self.state[i].imported)
            .collect();
        let mut window: Option<(Date, Date)> = None;
        for &i in &active {
            let l = &self.lines[i];
            if let (None, Some(date)) = (&l.problem, l.date) {
                window = Some(match window {
                    None => (date, date),
                    Some((a, b)) => (a.min(date), b.max(date)),
                });
            }
        }
        let days = Span::new().days(i64::from(MATCH_WINDOW_DAYS));
        let own_refs: HashSet<&str> = self
            .lines
            .iter()
            .zip(&self.state)
            .filter(|(_, s)| s.imported)
            .filter_map(|(l, _)| l.bank_ref.as_deref())
            .collect();
        let wanted: Vec<String> = active
            .iter()
            .filter_map(|&i| self.lines[i].bank_ref.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let account = self.account;
        let (refs, existing) = session.store().read(|r| {
            let refs = if wanted.is_empty() {
                HashSet::new()
            } else {
                r.bank_refs_in(account, &wanted)?
            };
            let existing = match window {
                Some((a, b)) => {
                    r.match_splits(account, a.saturating_sub(days), b.saturating_add(days))?
                }
                None => Vec::new(),
            };
            Ok((refs, existing))
        })?;
        // The references this review imported itself don't make a repeated line "already
        // imported": the user included it by hand.
        let refs: HashSet<String> = refs
            .into_iter()
            .filter(|r| !own_refs.contains(r.as_str()))
            .collect();
        let cands: Vec<ImportCandidate> = active.iter().map(|&i| self.lines[i].clone()).collect();
        let found = match_lines(
            &cands,
            &refs,
            &existing,
            &self.created_splits,
            self.csv_range,
        );
        let mut matches: Vec<LineMatch> = self
            .lines
            .iter()
            .map(|_| LineMatch {
                status: MatchStatus::AlreadyImported,
                proposed: None,
                ranked: Vec::new(),
            })
            .collect();
        for (&i, m) in active.iter().zip(found) {
            matches[i] = m;
        }
        self.existing = existing;
        self.matches = matches;
        // A pick that is no longer a candidate falls back to the proposal.
        for (st, m) in self.state.iter_mut().zip(&self.matches) {
            if let Some(c) = st.chosen
                && !m.ranked.iter().any(|x| x.split == c)
            {
                st.chosen = None;
            }
        }
        // Only Keep mine is offered for a reconciled split (6.8), also when it became
        // reconciled since the choice was made.
        let effective = self.effective();
        for (i, split) in effective.iter().enumerate() {
            if self.state[i].choice == Some(MatchChoice::UseBank)
                && split
                    .and_then(|s| self.existing_split(s))
                    .is_some_and(|e| e.reconciled)
            {
                self.state[i].choice = Some(MatchChoice::KeepMine);
            }
        }
        // Snapshots date from the match: every one is read again, so the check at import
        // compares against what the review just saw.
        self.snapshots.clear();
        self.load_snapshots(session)?;
        Ok(())
    }

    /// Reads the transactions of the splits now matched that aren't held yet. A held one
    /// is kept as it was when matched, so a change made since is found at import (7.4).
    /// Returns false when a transaction read now no longer agrees with what matching saw:
    /// the book changed and the lines must be matched again.
    fn load_snapshots<S: BookStore>(&mut self, session: &BookSession<S>) -> Result<bool, AppError> {
        let matched: Vec<ExistingSplit> = self
            .effective()
            .into_iter()
            .flatten()
            .filter_map(|s| self.existing_split(s).cloned())
            .collect();
        let wanted: HashSet<TransactionId> = matched.iter().map(|e| e.txn).collect();
        self.snapshots.retain(|id, _| wanted.contains(id));
        let missing: Vec<TransactionId> = wanted
            .iter()
            .filter(|id| !self.snapshots.contains_key(id))
            .copied()
            .collect();
        if missing.is_empty() {
            return Ok(true);
        }
        let txns = session.store().read(|r| r.transactions(&missing))?;
        let agree = missing.iter().all(|id| {
            txns.iter().find(|t| t.id == *id).is_some_and(|t| {
                matched
                    .iter()
                    .filter(|e| e.txn == *id)
                    .all(|e| agrees(e, t))
            })
        });
        self.snapshots.extend(txns.into_iter().map(|t| (t.id, t)));
        Ok(agree)
    }

    /// The split each line is matched with now. A split the user picked goes to that
    /// line first; the others take their proposal unless it is claimed.
    pub(crate) fn effective(&self) -> Vec<Option<SplitId>> {
        let mut out = vec![None; self.lines.len()];
        let mut claimed: HashSet<SplitId> = HashSet::new();
        let open = |i: usize| {
            let st = &self.state[i];
            !st.imported && st.choice != Some(MatchChoice::NotAMatch)
        };
        for i in 0..self.lines.len() {
            if let (true, Some(c)) = (open(i), self.state[i].chosen)
                && claimed.insert(c)
            {
                out[i] = Some(c);
            }
        }
        for i in 0..self.lines.len() {
            if out[i].is_none()
                && open(i)
                && let Some(p) = self.matches[i].proposed
                && claimed.insert(p)
            {
                out[i] = Some(p);
            }
        }
        // A line whose proposal went elsewhere gets its next best split that no line has
        // (6.5). Proposals don't overlap, so this only takes splits nobody holds.
        for i in 0..self.lines.len() {
            if out[i].is_none()
                && open(i)
                && let Some(c) = self.matches[i]
                    .ranked
                    .iter()
                    .find(|c| !claimed.contains(&c.split))
            {
                claimed.insert(c.split);
                out[i] = Some(c.split);
            }
        }
        out
    }

    fn status_of(&self, i: usize, effective: &[Option<SplitId>]) -> LineStatus {
        if self.state[i].imported {
            return LineStatus::AlreadyImported;
        }
        match self.matches[i].status {
            MatchStatus::Problem => return LineStatus::Problem,
            MatchStatus::AlreadyImported => return LineStatus::AlreadyImported,
            _ => {}
        }
        if self.state[i].skipped {
            LineStatus::Skipped
        } else if effective[i].is_some() {
            LineStatus::Match
        } else {
            LineStatus::New
        }
    }

    fn is_ready(&self, i: usize, status: LineStatus) -> bool {
        match status {
            LineStatus::Match => true,
            LineStatus::New => {
                let st = &self.state[i];
                st.category.is_some()
                    || st
                        .suggestion
                        .as_ref()
                        .is_some_and(|s| s.level == SuggestionLevel::Confident)
            }
            _ => false,
        }
    }

    /// Whether line `i` carries a decision not imported yet (2.5).
    fn has_decision(&self, i: usize, status: LineStatus) -> bool {
        let st = &self.state[i];
        if matches!(status, LineStatus::AlreadyImported | LineStatus::Problem) {
            return false;
        }
        st.category.is_some()
            || st.cleared
            || st.chosen.is_some()
            || st.choice.is_some_and(|c| c != MatchChoice::KeepMine)
            || st.skipped != self.duplicate_of[i].is_some()
    }

    fn existing_split(&self, split: SplitId) -> Option<&ExistingSplit> {
        self.existing.iter().find(|e| e.split == split)
    }

    fn reason(&self, i: usize) -> Option<String> {
        if let Some(p) = &self.lines[i].problem {
            return Some(p.code().to_owned());
        }
        let first = self.duplicate_of[i]?;
        let date = self.lines[self.index(first)?].date?;
        Some(format!("duplicate:{date}"))
    }

    fn reason_params(&self, i: usize) -> Vec<(String, String)> {
        let Some(p) = &self.lines[i].problem else {
            return Vec::new();
        };
        let mut params: Vec<(String, String)> = p
            .params()
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect();
        if matches!(p, LineProblem::CsvCurrency { .. }) {
            params.push(("account".to_owned(), self.account_name.clone()));
        }
        params
    }

    fn row(&self, i: usize, status: LineStatus, effective: &[Option<SplitId>]) -> LineRow {
        let line = &self.lines[i];
        let st = &self.state[i];
        let has_match = !st.imported && !self.matches[i].ranked.is_empty();
        let shown = effective[i].or(st.chosen).or(self.matches[i].proposed);
        let comparison = shown.and_then(|s| self.matches[i].ranked.iter().find(|c| c.split == s));
        LineRow {
            id: line.id,
            status,
            reason: self.reason(i),
            reason_params: self.reason_params(i),
            date: line.date,
            description: line.description.clone(),
            payment_text: line.payment_text.clone(),
            number: line.number.clone(),
            bank_ref: line.bank_ref.clone(),
            amount: line.amount,
            category: match status {
                LineStatus::New => st.category.or(st.suggestion.as_ref().map(|s| s.category)),
                LineStatus::Skipped => st.category,
                _ => None,
            },
            suggested: (status == LineStatus::New && st.category.is_none())
                .then(|| st.suggestion.as_ref().map(|s| s.level))
                .flatten(),
            choice: has_match.then(|| st.choice.unwrap_or(MatchChoice::KeepMine)),
            score: has_match.then(|| comparison.map(|c| c.score)).flatten(),
            ready: self.is_ready(i, status),
            reconciled_match: effective[i]
                .and_then(|s| self.existing_split(s))
                .is_some_and(|e| e.reconciled),
        }
    }

    pub(crate) fn lines_page(
        &self,
        filter: LineFilter,
        text: &str,
        offset: u64,
        limit: u32,
    ) -> LinePage {
        let effective = self.effective();
        let needle = search_key(text.trim());
        let mut counts = FilterCounts::default();
        let mut total = 0_u64;
        let mut rows = Vec::new();
        let skip = usize::try_from(offset).unwrap_or(usize::MAX);
        for &i in &self.order {
            let status = self.status_of(i, &effective);
            let is_new = status == LineStatus::New;
            let st = &self.state[i];
            let suggestion = st
                .suggestion
                .as_ref()
                .filter(|_| is_new && st.category.is_none());
            let needs = is_new
                && st.category.is_none()
                && suggestion.is_none_or(|s| s.level == SuggestionLevel::Check);
            match status {
                LineStatus::AlreadyImported => counts.already_imported += 1,
                _ => counts.all += 1,
            }
            counts.needs_category += u64::from(needs);
            counts.suggested += u64::from(suggestion.is_some());
            counts.matches += u64::from(status == LineStatus::Match);
            counts.skipped += u64::from(status == LineStatus::Skipped);
            counts.problems += u64::from(status == LineStatus::Problem);
            let in_filter = match filter {
                LineFilter::All => status != LineStatus::AlreadyImported,
                LineFilter::NeedsCategory => needs,
                LineFilter::Suggested => suggestion.is_some(),
                LineFilter::Matches => status == LineStatus::Match,
                LineFilter::AlreadyImported => status == LineStatus::AlreadyImported,
                LineFilter::Skipped => status == LineStatus::Skipped,
                LineFilter::Problems => status == LineStatus::Problem,
            };
            if !in_filter || (!needle.is_empty() && !self.search[i].contains(&needle)) {
                continue;
            }
            if total >= skip as u64 && rows.len() < limit as usize {
                rows.push(self.row(i, status, &effective));
            }
            total += 1;
        }
        LinePage {
            total,
            counts,
            rows,
        }
    }

    pub(crate) fn summary<S: BookStore>(
        &self,
        session: &BookSession<S>,
    ) -> Result<ReviewSummary, AppError> {
        let effective = self.effective();
        let mut s = ReviewSummary {
            lines: self.lines.len() as u64,
            new: 0,
            matches: 0,
            already_imported: 0,
            skipped: 0,
            problems: 0,
            ready: 0,
            suggested: 0,
            to_check: 0,
            money_in: Decimal::ZERO,
            money_out: Decimal::ZERO,
            skipped_zero: self.skipped_zero,
            skipped_pending: self.skipped_pending,
            closing: None,
            decisions: 0,
        };
        // What the ready lines add to the balance on the statement's date (plan decision 7).
        let mut shift = Decimal::ZERO;
        let closing_date = self.closing.map(|(d, _)| d);
        for i in 0..self.lines.len() {
            let status = self.status_of(i, &effective);
            match status {
                LineStatus::New => s.new += 1,
                LineStatus::Match => s.matches += 1,
                LineStatus::AlreadyImported => s.already_imported += 1,
                LineStatus::Skipped => s.skipped += 1,
                LineStatus::Problem => s.problems += 1,
            }
            s.decisions += u64::from(self.has_decision(i, status));
            if let (LineStatus::New, None, Some(sg)) = (
                status,
                self.state[i].category,
                self.state[i].suggestion.as_ref(),
            ) {
                s.suggested += 1;
                s.to_check += u64::from(sg.level == SuggestionLevel::Check);
            }
            if !self.is_ready(i, status) {
                continue;
            }
            s.ready += 1;
            let line = &self.lines[i];
            // Ready lines were read: only those have no problem.
            let Some((line_date, line_amount)) = line.dated() else {
                continue;
            };
            if line_amount.is_sign_negative() {
                s.money_out += -line_amount;
            } else {
                s.money_in += line_amount;
            }
            let Some(d) = closing_date else { continue };
            match status {
                LineStatus::New if line_date <= d => shift += line_amount,
                LineStatus::Match if self.state[i].choice == Some(MatchChoice::UseBank) => {
                    let was = effective[i]
                        .and_then(|sp| self.existing_split(sp))
                        .map(|e| e.post_date);
                    if let Some(was) = was {
                        if line_date <= d && was > d {
                            shift += line_amount;
                        } else if line_date > d && was <= d {
                            shift -= line_amount;
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some((date, stated)) = self.closing {
            let account = self.account;
            let book = session
                .store()
                .read(|r| r.own_balance_as_of(account, date))?;
            s.closing = Some(ClosingCheck {
                date,
                statement: plain_display(self.class, stated),
                after_import: plain_display(self.class, book + shift),
            });
        }
        Ok(s)
    }

    /// Gives `category` to the New lines among `ids`; `None` clears it. Either way the
    /// line's suggestion is gone: the user's choice wins (FEAT-IMPORT-RULES 4.5).
    pub(crate) fn set_category(&mut self, ids: &[LineId], category: Option<AccountId>) {
        let effective = self.effective();
        for id in ids {
            let Some(i) = self.index(*id) else { continue };
            if self.status_of(i, &effective) == LineStatus::New {
                self.state[i].category = category;
                self.state[i].cleared = category.is_none();
                self.state[i].suggestion = None;
            }
        }
    }

    /// Turns the suggestions of the New lines among `ids` into the user's choice (4.4).
    pub(crate) fn accept_suggestions(&mut self, ids: &[LineId]) {
        let effective = self.effective();
        for id in ids {
            let Some(i) = self.index(*id) else { continue };
            if self.status_of(i, &effective) != LineStatus::New || self.state[i].category.is_some()
            {
                continue;
            }
            if let Some(sg) = self.state[i].suggestion.take() {
                self.state[i].category = Some(sg.category);
                self.state[i].cleared = false;
            }
        }
    }

    /// Computes the suggestions of the New lines without a category of the user from the
    /// book as it is now (FEAT-IMPORT-RULES 4.8). The other lines have none. Nothing
    /// changes when `job` is cancelled.
    pub(crate) fn suggest<S: BookStore>(
        &mut self,
        session: &BookSession<S>,
        job: &ImportJob,
    ) -> Result<(), AppError> {
        let effective = self.effective();
        let wanted: Vec<usize> = (0..self.lines.len())
            .filter(|&i| {
                // A line becomes New when the user says "Not a match" or includes it
                // again, so Match and Skipped lines are computed too; they show it only
                // while New.
                self.state[i].category.is_none()
                    && !self.state[i].cleared
                    && matches!(
                        self.status_of(i, &effective),
                        LineStatus::New | LineStatus::Match | LineStatus::Skipped
                    )
            })
            .collect();
        let texts: Vec<(&str, &str)> = wanted
            .iter()
            .map(|&i| {
                (
                    self.lines[i].description.as_str(),
                    self.lines[i].payment_text.as_str(),
                )
            })
            .collect();
        let target = self.account;
        let found = session
            .store()
            .read(|r| suggest_lines(&r, job, target, &texts))?;
        for st in &mut self.state {
            st.suggestion = None;
        }
        for (i, sg) in wanted.into_iter().zip(found) {
            self.state[i].suggestion = sg;
        }
        Ok(())
    }

    /// Skips or includes lines. Problem and already imported lines ignore it.
    pub(crate) fn set_skipped(&mut self, ids: &[LineId], skipped: bool) {
        for id in ids {
            let Some(i) = self.index(*id) else { continue };
            if self.state[i].imported
                || matches!(
                    self.matches[i].status,
                    MatchStatus::Problem | MatchStatus::AlreadyImported
                )
            {
                continue;
            }
            self.state[i].skipped = skipped;
        }
    }

    /// Records the choice for `line`; `split` picks one of its candidates.
    pub(crate) fn set_choice<S: BookStore>(
        &mut self,
        session: &BookSession<S>,
        line: LineId,
        choice: MatchChoice,
        split: Option<SplitId>,
    ) -> Result<(), AppError> {
        let i = self.index(line).ok_or_else(|| invalid("import.no_match"))?;
        let ranked = &self.matches[i].ranked;
        if self.state[i].imported || ranked.is_empty() {
            return Err(invalid("import.no_match"));
        }
        if let Some(s) = split
            && !ranked.iter().any(|c| c.split == s)
        {
            return Err(invalid("import.no_match"));
        }
        if choice == MatchChoice::UseBank {
            let target = split
                .or(self.state[i].chosen)
                .or_else(|| self.effective()[i])
                .or(self.matches[i].proposed);
            if target
                .and_then(|s| self.existing_split(s))
                .is_some_and(|e| e.reconciled)
            {
                return Err(AppError::UseBankRefused);
            }
        }
        if let Some(s) = split {
            for (j, st) in self.state.iter_mut().enumerate() {
                if j != i && st.chosen == Some(s) {
                    st.chosen = None;
                }
            }
            self.state[i].chosen = Some(s);
        }
        self.state[i].choice = Some(choice);
        if !self.load_snapshots(session)? {
            // A transaction now matched changed since matching (another window).
            self.rematch(session)?;
            if choice == MatchChoice::UseBank && self.state[i].choice != Some(MatchChoice::UseBank)
            {
                return Err(AppError::UseBankRefused);
            }
        }
        Ok(())
    }

    pub(crate) fn match_details<S: BookStore>(
        &self,
        session: &BookSession<S>,
        line: LineId,
    ) -> Result<MatchDetails, AppError> {
        let i = self.index(line).ok_or_else(|| invalid("import.no_match"))?;
        let effective = self.effective();
        let wanted: Vec<TransactionId> = self.matches[i]
            .ranked
            .iter()
            .filter_map(|c| self.existing_split(c.split).map(|e| e.txn))
            .collect();
        let txns: HashMap<TransactionId, Transaction> = session
            .store()
            .read(|r| r.transactions(&wanted))?
            .into_iter()
            .map(|t| (t.id, t))
            .collect();
        let mut options = Vec::new();
        for c in &self.matches[i].ranked {
            let Some(e) = self.existing_split(c.split) else {
                continue;
            };
            let category = match txns.get(&e.txn).map(|t| t.splits.as_slice()) {
                Some([a, b]) => {
                    let other = if a.id == c.split { b } else { a };
                    CategoryLabel::Account(other.account)
                }
                _ => CategoryLabel::Split,
            };
            options.push(MatchOption {
                comparison: c.clone(),
                date: e.post_date,
                description: e.description.clone(),
                category,
                number: e.number.clone(),
                amount: e.amount,
            });
        }
        Ok(MatchDetails {
            line,
            chosen: effective[i],
            options,
        })
    }

    /// The plan that imports every ready line, with the lines it covers and the existing
    /// splits it matches; `None` when nothing is ready.
    pub(crate) fn ready_import(&self) -> Result<Option<ReadyImport>, AppError> {
        let effective = self.effective();
        let mut plan = BankImportPlan {
            account: self.account,
            statement_ref: self.statement_ref.clone(),
            csv_layout: self.csv.as_ref().map(|c| c.layout.clone()),
            new_lines: Vec::new(),
            matches: Vec::new(),
        };
        let mut lines = Vec::new();
        let mut matched_splits = Vec::new();
        for &i in &self.order {
            let status = self.status_of(i, &effective);
            if !self.is_ready(i, status) {
                continue;
            }
            let line = &self.lines[i];
            let (line_date, line_amount) = line
                .dated()
                .ok_or_else(|| invalid("import.nothing_ready"))?;
            lines.push(line.id);
            match status {
                LineStatus::New => {
                    // Ready: the user's category or a confident suggestion.
                    let category = self.state[i]
                        .category
                        .or_else(|| self.state[i].suggestion.as_ref().map(|s| s.category))
                        .ok_or_else(|| invalid("import.nothing_ready"))?;
                    plan.new_lines.push(NewLine {
                        line: line.id,
                        date: line_date,
                        description: line.description.clone(),
                        number: line.number.clone(),
                        notes: line.notes.clone(),
                        amount: line_amount,
                        bank_ref: line.bank_ref.clone(),
                        category,
                        ref_may_repeat: self.duplicate_of[i].is_some(),
                    });
                }
                _ => {
                    let split = effective[i].ok_or_else(|| invalid("import.nothing_ready"))?;
                    let txn = self.existing_split(split).map(|e| e.txn).ok_or_else(|| {
                        AppError::StatementChanged {
                            lines: vec![line.id],
                        }
                    })?;
                    let expected = self.snapshots.get(&txn).cloned().ok_or_else(|| {
                        AppError::StatementChanged {
                            lines: vec![line.id],
                        }
                    })?;
                    let use_bank =
                        (self.state[i].choice == Some(MatchChoice::UseBank)).then(|| BankFields {
                            date: line_date,
                            description: line.description.clone(),
                            number: line.number.clone(),
                            notes: line.notes.clone(),
                        });
                    matched_splits.push(split);
                    plan.matches.push(MatchLine {
                        line: line.id,
                        split,
                        expected,
                        use_bank,
                        bank_ref: line.bank_ref.clone(),
                    });
                }
            }
        }
        Ok((!lines.is_empty()).then_some(ReadyImport {
            plan,
            lines,
            matched_splits,
        }))
    }

    /// Marks lines as imported and remembers the splits the import created, so no later
    /// line is matched with them (plan decision 5).
    pub(crate) fn record_import<S: BookStore>(
        &mut self,
        session: &BookSession<S>,
        imported: &[LineId],
        created: &[SplitId],
    ) -> Result<(), AppError> {
        for id in imported {
            if let Some(i) = self.index(*id) {
                self.state[i].imported = true;
            }
        }
        self.created_splits.extend(created.iter().copied());
        self.rematch(session)
    }
}
