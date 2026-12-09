//! The reconcile queries (FEAT-RECONCILE 3 and 4): the dialog's defaults, the list and
//! the summary. Every amount is computed here, never in the UI.

use jiff::civil::Date;
use ocash_domain::account::{Account, Statement};
use ocash_domain::ids::AccountId;

use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, StoreRead};
use crate::queries::sidebar::SignMode;
use crate::reconcile::{ChangedStart, ReconcileStart, field_to_stored, reconcilable};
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
