//! The reconcile queries (FEAT-RECONCILE 3 and 4): the dialog's defaults, the list and
//! the summary. Every amount is computed here, never in the UI.

use std::collections::{HashMap, HashSet};

use jiff::civil::Date;
use ocash_domain::account::{Account, Statement};
use ocash_domain::ids::{AccountId, CommodityId};
use ocash_domain::money::Money;
use ocash_domain::search::SearchTerm;

use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, ReconcileSplitRow, RegisterRow, StoreRead};
use crate::queries::register::{
    Matcher, RegisterFilter, RegisterScope, check_limit, entry, scope_accounts,
};
use crate::queries::sidebar::SignMode;
use crate::reconcile::{
    ChangedStart, ReconcilePage, ReconcileQuery, ReconcileRow, ReconcileStart, ReconcileSummary,
    field_to_stored, reconcilable,
};
use crate::session::BookSession;

/// The account, if it can be reconciled (FEAT-RECONCILE 1.1).
pub(crate) fn reconcilable_account(
    r: &dyn StoreRead,
    account: AccountId,
) -> Result<Account, AppError> {
    let a = r
        .accounts_by_id(&[account])?
        .pop()
        .ok_or(AppError::NotFound {
            entity: EntityType::Account,
        })?;
    let commodity = r
        .commodities()?
        .into_iter()
        .find(|c| c.id() == a.commodity)
        .ok_or(AppError::NotFound {
            entity: EntityType::Commodity,
        })?;
    if reconcilable(&a, &commodity) {
        Ok(a)
    } else {
        Err(AppError::NotReconcilable)
    }
}

/// The account and its pending statement; `NoPendingStatement` without one.
pub(crate) fn pending(
    r: &dyn StoreRead,
    account: AccountId,
) -> Result<(Account, Statement), AppError> {
    let a = reconcilable_account(r, account)?;
    let statement = a
        .pending_statement
        .clone()
        .ok_or(AppError::NoPendingStatement)?;
    Ok((a, statement))
}

/// The last day of the month before `today`'s.
fn end_of_previous_month(today: Date) -> Date {
    today.first_of_month().yesterday().unwrap_or(today)
}

impl<S: BookStore> BookSession<S> {
    /// What the statement dialog shows (FEAT-RECONCILE 3.1, 3.2). `today` is the
    /// device's local date.
    pub fn reconcile_start(
        &self,
        account: AccountId,
        sign: SignMode,
        today: Date,
    ) -> Result<ReconcileStart, AppError> {
        let (a, reconciled_balance) = self.store().read(|r| {
            let a = reconcilable_account(r, account)?;
            let balance = r.state_balances(account)?.reconciled;
            Ok((a, balance))
        })?;
        let default_date = match (&a.pending_statement, &a.last_statement) {
            (Some(p), _) => p.date,
            (None, last) => {
                let candidate = end_of_previous_month(today);
                if last.as_ref().is_none_or(|l| candidate > l.date) {
                    candidate
                } else {
                    today
                }
            }
        };
        let changed = a
            .last_statement
            .as_ref()
            .filter(|l| l.ending_balance != reconciled_balance)
            .map(|l| ChangedStart {
                was: l.ending_balance,
                now: reconciled_balance,
            });
        let since = if a.last_statement.is_some() {
            self.last_reconciliation(account)?.map(|p| p.since)
        } else {
            None
        };
        let field_balance = a
            .pending_statement
            .as_ref()
            .map(|p| field_to_stored(a.class, sign, p.ending_balance));
        Ok(ReconcileStart {
            default_date,
            field_balance,
            reconciled_balance,
            last: a.last_statement,
            changed,
            since,
        })
    }
}

/// One row of the list before it is loaded: a transaction's open splits in the account.
struct Grouped {
    transaction: ocash_domain::ids::TransactionId,
    post_date: Date,
    amount: rust_decimal::Decimal,
    ticked: bool,
}

/// Groups the open splits by transaction, keeping register order.
fn grouped(rows: &[ReconcileSplitRow]) -> Result<Vec<Grouped>, AppError> {
    let mut out: Vec<Grouped> = Vec::new();
    for row in rows {
        match out.last_mut() {
            Some(g) if g.transaction == row.transaction => {
                g.amount = g.amount.checked_add(row.amount).ok_or_else(overflow)?;
                g.ticked &= row.cleared;
            }
            _ => out.push(Grouped {
                transaction: row.transaction,
                post_date: row.post_date,
                amount: row.amount,
                ticked: row.cleared,
            }),
        }
    }
    Ok(out)
}

fn overflow() -> AppError {
    AppError::Transaction(vec![ocash_domain::transaction::TransactionError::Overflow])
}

/// The ticked rows that count (M7d plan decision 5): those on or before the statement
/// date, and the later ones when they are shown. The summary and Finish both use it.
pub(crate) struct Counted {
    pub ticked: Vec<ocash_domain::ids::TransactionId>,
    pub ticked_in: rust_decimal::Decimal,
    pub ticked_out: rust_decimal::Decimal,
}

pub(crate) fn counted(
    rows: &[ReconcileSplitRow],
    statement: Date,
    include_later: bool,
) -> Result<Counted, AppError> {
    let mut c = Counted {
        ticked: Vec::new(),
        ticked_in: rust_decimal::Decimal::ZERO,
        ticked_out: rust_decimal::Decimal::ZERO,
    };
    for g in grouped(rows)? {
        if !g.ticked || (g.post_date > statement && !include_later) {
            continue;
        }
        if g.amount.is_sign_negative() {
            c.ticked_out = c.ticked_out.checked_add(g.amount).ok_or_else(overflow)?;
        } else {
            c.ticked_in = c.ticked_in.checked_add(g.amount).ok_or_else(overflow)?;
        }
        c.ticked.push(g.transaction);
    }
    Ok(c)
}

/// The summary of `account`'s pending reconciliation.
pub(crate) fn summary_of(
    r: &dyn StoreRead,
    account: AccountId,
    include_later: bool,
) -> Result<(ReconcileSummary, Counted), AppError> {
    let (a, statement) = pending(r, account)?;
    let starting = r.state_balances(account)?.reconciled;
    let c = counted(&r.reconcile_rows(account)?, statement.date, include_later)?;
    let reached = starting
        .checked_add(c.ticked_in)
        .and_then(|v| v.checked_add(c.ticked_out))
        .ok_or_else(overflow)?;
    let difference = statement
        .ending_balance
        .checked_sub(reached)
        .ok_or_else(overflow)?;
    Ok((
        ReconcileSummary {
            commodity: a.commodity,
            starting,
            ticked_in: c.ticked_in,
            ticked_out: c.ticked_out,
            ending: statement.ending_balance,
            difference,
            balanced: difference.is_zero(),
            statement,
        },
        c,
    ))
}

impl<S: BookStore> BookSession<S> {
    /// Rows `offset .. offset + limit` of the reconcile list, oldest first (FEAT-RECONCILE
    /// 4.4).
    pub fn reconcile_page(
        &self,
        q: &ReconcileQuery,
        offset: u64,
        limit: u32,
    ) -> Result<ReconcilePage, AppError> {
        check_limit(limit)?;
        self.store().read(|r| {
            let (a, statement) = pending(r, q.account)?;
            let shown: Vec<Grouped> = grouped(&r.reconcile_rows(q.account)?)?
                .into_iter()
                .filter(|g| q.include_later || g.post_date <= statement.date)
                .collect();
            let total = shown.len() as u64;
            let text = q.text.as_deref().map(str::trim).filter(|t| !t.is_empty());
            let matched: Vec<&Grouped> = if text.is_some() || q.amount.is_some() {
                // The reconcile search keeps its whole-text rule: the text, or its amount.
                let term = match (text, q.amount) {
                    (Some(t), Some(a)) => SearchTerm::amount_word(t, a),
                    (Some(t), None) => SearchTerm::phrase(t),
                    (None, a) => SearchTerm::amount_word(
                        &a.unwrap_or_default().to_string(),
                        a.unwrap_or_default(),
                    ),
                };
                let filter = RegisterFilter {
                    terms: vec![term],
                    ..RegisterFilter::default()
                };
                let matcher = Matcher::new(r, &filter)?;
                let keep: HashSet<_> = r
                    .register_search_rows(&[q.account], None, None)?
                    .into_iter()
                    .filter(|row| matcher.matches(row))
                    .map(|row| row.transaction)
                    .collect();
                shown
                    .iter()
                    .filter(|g| keep.contains(&g.transaction))
                    .collect()
            } else {
                shown.iter().collect()
            };
            let start = usize::try_from(offset)
                .unwrap_or(usize::MAX)
                .min(matched.len());
            let end = start.saturating_add(limit as usize).min(matched.len());
            let page = &matched[start..end];
            let ids: Vec<_> = page.iter().map(|g| g.transaction).collect();
            let mut by_id: HashMap<_, _> = r
                .transactions(&ids)?
                .into_iter()
                .map(|t| (t.id, t))
                .collect();
            let info = scope_accounts(
                r,
                &RegisterScope {
                    account: q.account,
                    include_subaccounts: false,
                },
            )?;
            let commodities: HashMap<AccountId, CommodityId> = r
                .accounts()?
                .into_iter()
                .map(|x| (x.id, x.commodity))
                .collect();
            let rows = page
                .iter()
                .map(|g| {
                    let txn = by_id.remove(&g.transaction).ok_or(AppError::NotFound {
                        entity: EntityType::Transaction,
                    })?;
                    let row = RegisterRow {
                        transaction: g.transaction,
                        amount: g.amount,
                        balance: rust_decimal::Decimal::ZERO,
                    };
                    let mut e = entry(txn, &row, &info, &commodities, q.sign)?;
                    // Only the open splits count; Asset and Liability show the stored sign.
                    e.amounts = vec![Money::new(g.amount, a.commodity)];
                    e.balance = None;
                    Ok(ReconcileRow {
                        entry: e,
                        ticked: g.ticked,
                        later: g.post_date > statement.date,
                    })
                })
                .collect::<Result<Vec<_>, AppError>>()?;
            Ok(ReconcilePage {
                total,
                matched: matched.len() as u64,
                offset,
                rows,
            })
        })
    }

    /// The summary bar of `account`'s pending reconciliation (FEAT-RECONCILE 4.3).
    pub fn reconcile_summary(
        &self,
        account: AccountId,
        include_later: bool,
    ) -> Result<ReconcileSummary, AppError> {
        self.store()
            .read(|r| summary_of(r, account, include_later).map(|(s, _)| s))
    }
}
