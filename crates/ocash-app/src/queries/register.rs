//! Register pages with running balances (FEAT-REGISTER 2 and 11.1).

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;
use ocash_domain::account::{AccountClass, AccountTree};
use ocash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use ocash_domain::money::{Money, RoundingRule, round_significant};
use ocash_domain::price::PRICE_DIGITS;
use ocash_domain::text::search_key;
use ocash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal::Decimal;

use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, RegisterRow, SearchRow, StoreRead};
use crate::queries::sidebar::SignMode;
use crate::session::BookSession;

/// The most items a list query returns at once (NFR-PERFORMANCE 3.1).
pub const MAX_PAGE: u32 = 500;

/// The order of a register (FEAT-REGISTER 2.2).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum RegisterOrder {
    NewestFirst,
    OldestFirst,
}

/// Which accounts a register shows (FEAT-REGISTER 8): one account, or the account and
/// all its descendants. A placeholder account always includes them (8.2).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct RegisterScope {
    pub account: AccountId,
    pub include_subaccounts: bool,
}

/// A row's reconcile status: the lowest state among the scope's splits in it.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowStatus {
    NotReconciled,
    Cleared,
    Reconciled,
}

/// What a register filter keeps (FEAT-REGISTER 9). Balances never change with it.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct RegisterFilter {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub text: Option<String>,
    pub amount: Option<Decimal>,
    pub status: Option<RowStatus>,
}

impl std::fmt::Debug for RegisterFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The text and amount can be financial data (NFR-SECURITY 9).
        f.debug_struct("RegisterFilter")
            .field("from", &self.from)
            .field("to", &self.to)
            .field("text", &self.text.as_ref().map(|_| "[redacted]"))
            .field("amount", &self.amount.map(|_| "[redacted]"))
            .field("status", &self.status)
            .finish()
    }
}

/// A register request: which accounts, in which order, with which signs and filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterQuery {
    pub scope: RegisterScope,
    pub order: RegisterOrder,
    pub sign: SignMode,
    pub filter: Option<RegisterFilter>,
}

/// The columns of a register of a security (FEAT-REGISTER 3.3): the value in the
/// transaction currency and the implied price (DOM-TRANSACTION rule 11).
#[derive(Clone, PartialEq, Eq)]
pub struct SecurityColumns {
    pub value: Decimal,
    pub price: Option<Decimal>,
}

impl std::fmt::Debug for SecurityColumns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecurityColumns([redacted])")
    }
}

/// One register row, everything in display signs (decision 2 of the M7a plan).
#[derive(Clone, PartialEq, Eq)]
pub struct RegisterEntry {
    pub transaction: Transaction,
    /// The scope's split amounts summed per commodity, ordered by commodity id.
    pub amounts: Vec<Money>,
    /// The running balance after this row; `None` when the scope mixes commodities.
    pub balance: Option<Decimal>,
    pub status: RowStatus,
    /// For a voided transaction, the scope's original amounts per commodity.
    pub voided_amounts: Vec<Money>,
    pub security: Option<SecurityColumns>,
    /// The lines an expanded row shows (FEAT-REGISTER 2.7); empty for a row that can't
    /// expand.
    pub lines: Vec<RegisterLine>,
}

/// A line of an expanded row (FEAT-REGISTER 2.7): a split and its value in the transaction
/// currency, in display signs. Plain: a split on the other side, in this register's
/// direction, so the lines add up to the row's amount. Expert: the split's own raw value.
/// `None` is the plain line of this register's own split, shown for its memo; the row
/// already shows its amount.
#[derive(Clone, PartialEq, Eq)]
pub struct RegisterLine {
    pub split: SplitId,
    pub value: Option<Decimal>,
}

impl std::fmt::Debug for RegisterLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegisterLine")
            .field("split", &self.split)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for RegisterEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The transaction's own Debug is redacted (ocash-domain).
        f.debug_struct("RegisterEntry")
            .field("transaction", &self.transaction)
            .field("amounts", &"[redacted]")
            .field("balance", &"[redacted]")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

/// A page of a register. `total` counts every row of the register, `matched` the rows
/// that pass the filter (the same as `total` without one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterPage {
    pub total: u64,
    pub matched: u64,
    pub offset: u64,
    pub rows: Vec<RegisterEntry>,
}

/// The summary strip of a register (FEAT-REGISTER 1.3), in display signs, per
/// commodity of the scope.
#[derive(Clone, PartialEq, Eq)]
pub struct RegisterSummary {
    /// As of today.
    pub balance: Vec<Money>,
    /// Splits that are Cleared or Reconciled; empty for categories.
    pub cleared: Vec<Money>,
    /// Including future-dated transactions; `None` when there are none.
    pub including_upcoming: Option<Vec<Money>>,
    pub has_numbers: bool,
    pub mixed: bool,
}

impl std::fmt::Debug for RegisterSummary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegisterSummary")
            .field("has_numbers", &self.has_numbers)
            .field("mixed", &self.mixed)
            .finish_non_exhaustive()
    }
}

/// The accounts of a scope and what the register needs to know about them.
#[derive(Debug, Clone)]
pub(crate) struct ScopeInfo {
    pub accounts: Vec<AccountId>,
    pub class: AccountClass,
    pub commodities: Vec<CommodityId>,
    pub security: bool,
}

impl ScopeInfo {
    pub fn mixed(&self) -> bool {
        self.commodities.len() > 1
    }

    /// Whether display signs negate stored ones (DOM-ACCOUNT rule 17, FEAT-REGISTER 4.2).
    pub fn negate(&self, sign: SignMode) -> bool {
        sign == SignMode::Plain && matches!(self.class, AccountClass::Income | AccountClass::Equity)
    }
}

pub(crate) fn scope_accounts(
    r: &dyn StoreRead,
    scope: &RegisterScope,
) -> Result<ScopeInfo, AppError> {
    let all = r.accounts()?;
    let Some(root) = all.iter().find(|a| a.id == scope.account) else {
        return Err(AppError::NotFound {
            entity: EntityType::Account,
        });
    };
    let class = root.class;
    let include = scope.include_subaccounts || root.placeholder;
    let mut accounts = vec![root.id];
    if include {
        let tree = AccountTree::new(all.clone(), []);
        accounts.extend(tree.descendants(root.id));
    }
    accounts.sort();
    let mut commodities: Vec<CommodityId> = all
        .iter()
        .filter(|a| accounts.binary_search(&a.id).is_ok())
        .map(|a| a.commodity)
        .collect();
    commodities.sort();
    commodities.dedup();
    let security = match commodities.as_slice() {
        [one] => r
            .commodities()?
            .iter()
            .any(|c| c.id() == *one && !c.is_currency()),
        _ => false,
    };
    Ok(ScopeInfo {
        accounts,
        class,
        commodities,
        security,
    })
}

pub(crate) fn overflow() -> AppError {
    AppError::Transaction(vec![ocash_domain::transaction::TransactionError::Overflow])
}

fn signed(value: Decimal, negate: bool) -> Decimal {
    if negate { -value } else { value }
}

/// Builds a display row from a stored transaction and its storage row.
pub(crate) fn entry(
    txn: Transaction,
    row: &RegisterRow,
    info: &ScopeInfo,
    accounts: &HashMap<AccountId, CommodityId>,
    sign: SignMode,
) -> Result<RegisterEntry, AppError> {
    let negate = info.negate(sign);
    let in_scope = |a: &AccountId| info.accounts.binary_search(a).is_ok();
    let commodity_of = |a: &AccountId| accounts.get(a).copied().ok_or_else(overflow);
    let mut sums: BTreeMap<CommodityId, Decimal> = BTreeMap::new();
    let mut voided: BTreeMap<CommodityId, Decimal> = BTreeMap::new();
    let mut value = Decimal::ZERO;
    let mut status = RowStatus::Reconciled;
    for s in txn.splits.iter().filter(|s| in_scope(&s.account)) {
        let c = commodity_of(&s.account)?;
        let sum = sums.entry(c).or_insert(Decimal::ZERO);
        *sum = sum.checked_add(s.amount).ok_or_else(overflow)?;
        value = value.checked_add(s.value).ok_or_else(overflow)?;
        status = status.min(match s.reconcile {
            ReconcileState::NotReconciled => RowStatus::NotReconciled,
            ReconcileState::Cleared => RowStatus::Cleared,
            ReconcileState::Reconciled { .. } => RowStatus::Reconciled,
        });
        if let Some(original) = txn
            .void
            .as_ref()
            .and_then(|v| v.originals.iter().find(|o| o.split == s.id))
        {
            let v = voided.entry(c).or_insert(Decimal::ZERO);
            *v = v.checked_add(original.amount).ok_or_else(overflow)?;
        }
    }
    let money = |m: BTreeMap<CommodityId, Decimal>| -> Vec<Money> {
        m.into_iter()
            .map(|(c, a)| Money::new(signed(a, negate), c))
            .collect()
    };
    let security = if info.security {
        let shares: Decimal = sums.values().copied().next().unwrap_or_default();
        let price = (!value.is_zero() && !shares.is_zero()).then(|| {
            round_significant(
                value.abs() / shares.abs(),
                PRICE_DIGITS,
                RoundingRule::HalfEven,
            )
            .normalize()
        });
        Some(SecurityColumns {
            value: signed(value, negate),
            price,
        })
    } else {
        None
    };
    let lines = lines(&txn, &in_scope, negate, sign);
    Ok(RegisterEntry {
        transaction: txn,
        amounts: money(sums),
        balance: (!info.mixed()).then(|| signed(row.balance, negate)),
        status,
        voided_amounts: money(voided),
        security,
        lines,
    })
}

/// The lines of an expandable row (FEAT-REGISTER 2.7). A row expands when it has more
/// than one split on the other side (plain) or more than two splits (expert), or when any
/// split has a memo. Plain: this register's splits with a memo (no value), then every split
/// on the other side, negated into this register's direction. Expert: every split with its
/// raw value. A voided transaction has none.
fn lines(
    txn: &Transaction,
    in_scope: &dyn Fn(&AccountId) -> bool,
    negate: bool,
    sign: SignMode,
) -> Vec<RegisterLine> {
    if txn.void.is_some() {
        return Vec::new();
    }
    let memos = txn.splits.iter().any(|s| !s.memo.is_empty());
    match sign {
        SignMode::Expert if txn.splits.len() > 2 || memos => txn
            .splits
            .iter()
            .map(|s| RegisterLine {
                split: s.id,
                value: Some(s.value),
            })
            .collect(),
        SignMode::Expert => Vec::new(),
        SignMode::Plain => {
            let (own, others): (Vec<_>, Vec<_>) =
                txn.splits.iter().partition(|s| in_scope(&s.account));
            if others.len() < 2 && !memos {
                return Vec::new();
            }
            own.into_iter()
                .filter(|s| !s.memo.is_empty())
                .map(|s| RegisterLine {
                    split: s.id,
                    value: None,
                })
                .chain(others.into_iter().map(|s| RegisterLine {
                    split: s.id,
                    value: Some(signed(-s.value, negate)),
                }))
                .collect()
        }
    }
}

/// Turns storage rows into display rows, loading their transactions.
pub(crate) fn entries(
    r: &dyn StoreRead,
    rows: Vec<RegisterRow>,
    info: &ScopeInfo,
    sign: SignMode,
) -> Result<Vec<RegisterEntry>, AppError> {
    let ids: Vec<TransactionId> = rows.iter().map(|row| row.transaction).collect();
    let mut by_id: HashMap<TransactionId, Transaction> = r
        .transactions(&ids)?
        .into_iter()
        .map(|t| (t.id, t))
        .collect();
    let commodities: HashMap<AccountId, CommodityId> = r
        .accounts()?
        .into_iter()
        .map(|a| (a.id, a.commodity))
        .collect();
    rows.iter()
        .map(|row| {
            let txn = by_id.remove(&row.transaction).ok_or(AppError::NotFound {
                entity: EntityType::Transaction,
            })?;
            entry(txn, row, info, &commodities, sign)
        })
        .collect()
}

/// A filter, or `None` when it keeps every row (fields empty or unset).
fn active(filter: Option<&RegisterFilter>) -> Option<&RegisterFilter> {
    filter.filter(|f| {
        f.from.is_some()
            || f.to.is_some()
            || f.amount.is_some()
            || f.status.is_some()
            || f.text.as_deref().is_some_and(|t| !t.trim().is_empty())
    })
}

pub(crate) fn status_of(states: &[ReconcileState]) -> RowStatus {
    states
        .iter()
        .map(|s| match s {
            ReconcileState::NotReconciled => RowStatus::NotReconciled,
            ReconcileState::Cleared => RowStatus::Cleared,
            ReconcileState::Reconciled { .. } => RowStatus::Reconciled,
        })
        .min()
        .unwrap_or(RowStatus::NotReconciled)
}

/// What a filter matches (decision 4 of the M7a plan): the text against description,
/// number, notes, memos and the other accounts' names (FEAT-REGISTER 9.1), case- and
/// accent-insensitively; or the
/// amount against the row's amounts and every split value; and the status exactly.
pub(crate) struct Matcher {
    needle: Option<String>,
    amount: Option<Decimal>,
    status: Option<RowStatus>,
    names: HashMap<AccountId, String>,
    commodities: HashMap<AccountId, CommodityId>,
}

impl Matcher {
    pub(crate) fn new(r: &dyn StoreRead, filter: &RegisterFilter) -> Result<Matcher, AppError> {
        let needle = filter
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(search_key);
        let accounts = r.accounts()?;
        Ok(Matcher {
            names: if needle.is_some() {
                accounts
                    .iter()
                    .map(|a| (a.id, search_key(a.name.as_str())))
                    .collect()
            } else {
                HashMap::new()
            },
            commodities: accounts.iter().map(|a| (a.id, a.commodity)).collect(),
            needle,
            amount: filter.amount.map(|a| a.abs()),
            status: filter.status,
        })
    }

    fn text(&self, needle: &str, row: &SearchRow) -> bool {
        search_key(&row.description).contains(needle)
            || row
                .number
                .as_deref()
                .is_some_and(|n| search_key(n).contains(needle))
            || row
                .notes
                .as_deref()
                .is_some_and(|n| search_key(n).contains(needle))
            || row.memos.iter().any(|m| search_key(m).contains(needle))
            || row
                .other_accounts
                .iter()
                .any(|a| self.names.get(a).is_some_and(|n| n.contains(needle)))
    }

    fn amount(&self, amount: Decimal, row: &SearchRow) -> bool {
        let mut sums: BTreeMap<CommodityId, Decimal> = BTreeMap::new();
        for (account, a) in &row.amounts {
            if let Some(c) = self.commodities.get(account) {
                let sum = sums.entry(*c).or_insert(Decimal::ZERO);
                *sum = sum.checked_add(*a).unwrap_or(*sum);
            }
        }
        sums.values().any(|s| s.abs() == amount) || row.values.iter().any(|v| v.abs() == amount)
    }

    pub(crate) fn matches(&self, row: &SearchRow) -> bool {
        if self.status.is_some_and(|s| s != status_of(&row.states)) {
            return false;
        }
        match (&self.needle, self.amount) {
            (None, None) => true,
            (needle, amount) => {
                needle.as_deref().is_some_and(|n| self.text(n, row))
                    || amount.is_some_and(|a| self.amount(a, row))
            }
        }
    }
}

/// The rows a filter keeps, in canonical order.
fn matching(
    r: &dyn StoreRead,
    info: &ScopeInfo,
    filter: &RegisterFilter,
) -> Result<Vec<SearchRow>, AppError> {
    let matcher = Matcher::new(r, filter)?;
    Ok(
        r.register_search_rows(&info.accounts, filter.from, filter.to)?
            .into_iter()
            .filter(|row| matcher.matches(row))
            .collect(),
    )
}

pub(crate) fn check_limit(limit: u32) -> Result<(), AppError> {
    if limit == 0 || limit > MAX_PAGE {
        Err(AppError::PageSize)
    } else {
        Ok(())
    }
}

/// A display position from a canonical (oldest-first) one, and back: the same mapping.
fn flip(order: RegisterOrder, total: u64, position: u64) -> u64 {
    match order {
        RegisterOrder::OldestFirst => position,
        RegisterOrder::NewestFirst => total.saturating_sub(1).saturating_sub(position),
    }
}

impl<S: BookStore> BookSession<S> {
    /// Rows `offset .. offset + limit` in display order, with their running balances.
    pub fn register_page(
        &self,
        q: &RegisterQuery,
        offset: u64,
        limit: u32,
    ) -> Result<RegisterPage, AppError> {
        check_limit(limit)?;
        self.store().read(|r| {
            let info = scope_accounts(r, &q.scope)?;
            let total = r.register_len(&info.accounts)?;
            if let Some(filter) = active(q.filter.as_ref()) {
                let mut found = matching(r, &info, filter)?;
                let matched = found.len() as u64;
                if q.order == RegisterOrder::NewestFirst {
                    found.reverse();
                }
                let start = usize::try_from(offset)
                    .unwrap_or(usize::MAX)
                    .min(found.len());
                let end = start.saturating_add(limit as usize).min(found.len());
                let page = &found[start..end];
                let mut positions: Vec<u64> = page.iter().map(|row| row.position).collect();
                positions.sort_unstable();
                let mut rows = r.register_rows_at(&info.accounts, &positions)?;
                if q.order == RegisterOrder::NewestFirst {
                    rows.reverse();
                }
                return Ok(RegisterPage {
                    total,
                    matched,
                    offset,
                    rows: entries(r, rows, &info, q.sign)?,
                });
            }
            let (start, count) = match q.order {
                RegisterOrder::OldestFirst => (offset, u64::from(limit)),
                RegisterOrder::NewestFirst => {
                    let end = total.saturating_sub(offset);
                    let start = end.saturating_sub(u64::from(limit));
                    (start, end - start)
                }
            };
            let mut rows = if count == 0 || start >= total {
                Vec::new()
            } else {
                let count = u32::try_from(count).map_err(|_| AppError::PageSize)?;
                r.register_rows(&info.accounts, start, count)?
            };
            if q.order == RegisterOrder::NewestFirst {
                rows.reverse();
            }
            Ok(RegisterPage {
                total,
                matched: total,
                offset,
                rows: entries(r, rows, &info, q.sign)?,
            })
        })
    }

    /// The summary strip of a register as of `today`, the device's local date.
    pub fn register_summary(
        &self,
        scope: &RegisterScope,
        sign: SignMode,
        today: Date,
    ) -> Result<RegisterSummary, AppError> {
        self.store().read(|r| {
            let info = scope_accounts(r, scope)?;
            let negate = info.negate(sign);
            let commodities: HashMap<AccountId, CommodityId> = r
                .accounts()?
                .into_iter()
                .map(|a| (a.id, a.commodity))
                .collect();
            let upcoming = r.has_rows_after(&info.accounts, today)?;
            let category = matches!(info.class, AccountClass::Income | AccountClass::Expense);
            let zero = || -> BTreeMap<CommodityId, Decimal> {
                info.commodities
                    .iter()
                    .map(|c| (*c, Decimal::ZERO))
                    .collect()
            };
            let (mut balance, mut cleared, mut all) = (zero(), zero(), zero());
            let add = |m: &mut BTreeMap<CommodityId, Decimal>, c: CommodityId, v: Decimal| {
                let e = m.entry(c).or_insert(Decimal::ZERO);
                *e = e.checked_add(v).ok_or_else(overflow)?;
                Ok::<(), AppError>(())
            };
            for account in &info.accounts {
                let c = commodities.get(account).copied().ok_or_else(overflow)?;
                add(&mut balance, c, r.own_balance_as_of(*account, today)?)?;
                if upcoming {
                    add(&mut all, c, r.own_balance_as_of(*account, Date::MAX)?)?;
                }
                if !category {
                    let states = r.state_balances(*account)?;
                    let sum = states
                        .cleared
                        .checked_add(states.reconciled)
                        .ok_or_else(overflow)?;
                    add(&mut cleared, c, sum)?;
                }
            }
            let money = |m: BTreeMap<CommodityId, Decimal>| -> Vec<Money> {
                m.into_iter()
                    .map(|(c, a)| Money::new(signed(a, negate), c))
                    .collect()
            };
            Ok(RegisterSummary {
                balance: money(balance),
                cleared: if category { Vec::new() } else { money(cleared) },
                including_upcoming: upcoming.then(|| money(all)),
                has_numbers: r.has_numbers(&info.accounts)?,
                mixed: info.mixed(),
            })
        })
    }

    /// "Go to date…": the display position of the last transaction on or before `date`,
    /// whose running balance is the balance as of that date; the oldest transaction if
    /// there is none (FEAT-REGISTER 11.1).
    pub fn register_go_to_date(&self, q: &RegisterQuery, date: Date) -> Result<u64, AppError> {
        self.store().read(|r| {
            let info = scope_accounts(r, &q.scope)?;
            if let Some(filter) = active(q.filter.as_ref()) {
                let found = matching(r, &info, filter)?;
                let position = found
                    .iter()
                    .rposition(|row| row.post_date <= date)
                    .unwrap_or(0) as u64;
                return Ok(flip(q.order, found.len() as u64, position));
            }
            let total = r.register_len(&info.accounts)?;
            let position = r
                .register_position_of_date(&info.accounts, date)?
                .unwrap_or(0);
            Ok(flip(q.order, total, position))
        })
    }

    /// The display position of a transaction's row, if the register has one.
    pub fn register_position_of(
        &self,
        q: &RegisterQuery,
        txn: TransactionId,
    ) -> Result<Option<u64>, AppError> {
        self.store().read(|r| {
            let info = scope_accounts(r, &q.scope)?;
            if let Some(filter) = active(q.filter.as_ref()) {
                let found = matching(r, &info, filter)?;
                return Ok(found
                    .iter()
                    .position(|row| row.transaction == txn)
                    .map(|p| flip(q.order, found.len() as u64, p as u64)));
            }
            let total = r.register_len(&info.accounts)?;
            Ok(r.register_position_of_txn(&info.accounts, txn)?
                .map(|p| flip(q.order, total, p)))
        })
    }
}
