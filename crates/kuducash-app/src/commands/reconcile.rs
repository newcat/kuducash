//! The reconcile commands (FEAT-RECONCILE 3.3, 5.3, 6): each is one history entry.

use kuducash_domain::account::{Account, Statement};
use kuducash_domain::ids::AccountId;
use kuducash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal::Decimal;

use super::transaction::{not_found, transaction_summary};
use crate::history::{Change, EntityState, Summary};
use crate::ports::BookStore;
use crate::queries::accounts::{TargetPurpose, targets};
use crate::queries::reconcile::{pending, reconcilable_account, summary_of};
use crate::reconcile::{StatementInput, field_to_stored};
use crate::session::{BookSession, Committed, Outcome, SplitDraft, TransactionDraft};
use crate::{AppError, Origin, summary};

fn account_change(before: Account, after: &Account) -> Change {
    Change::update(
        EntityState::Account(before),
        EntityState::Account(after.clone()),
    )
}

impl<S: BookStore> BookSession<S> {
    /// Saves the statement of a reconciliation in progress (FEAT-RECONCILE 3.3): Continue
    /// in the statement dialog and Edit statement….
    pub fn start_reconciliation(
        &self,
        origin: Origin,
        account: AccountId,
        input: StatementInput,
    ) -> Result<Committed<Account>, AppError> {
        self.command(origin, "start_reconciliation", |w| {
            let before = reconcilable_account(w, account)?;
            let mut after = before.clone();
            after.pending_statement = Some(Statement {
                date: input.date,
                ending_balance: field_to_stored(before.class, input.sign, input.balance),
            });
            Ok(Outcome {
                summary: Summary::new(summary::START_RECONCILIATION)
                    .with("name", after.name.as_str())
                    .with("date", input.date.to_string()),
                changes: vec![account_change(before, &after)],
                value: after,
            })
        })
    }

    /// Forgets the pending statement; ticks stay Cleared (FEAT-RECONCILE 6.3).
    pub fn stop_reconciliation(
        &self,
        origin: Origin,
        account: AccountId,
    ) -> Result<Committed<Account>, AppError> {
        self.command(origin, "stop_reconciliation", |w| {
            let (before, _) = pending(w, account)?;
            let mut after = before.clone();
            after.pending_statement = None;
            Ok(Outcome {
                summary: Summary::new(summary::STOP_RECONCILIATION)
                    .with("name", after.name.as_str()),
                changes: vec![account_change(before, &after)],
                value: after,
            })
        })
    }
}

impl<S: BookStore> BookSession<S> {
    /// Books the remaining difference as a ticked transaction on the statement date
    /// (FEAT-RECONCILE 5.3; M7d plan decision 9). The core computes the difference.
    pub fn add_reconcile_adjustment(
        &self,
        origin: Origin,
        account: AccountId,
        category: AccountId,
        description: String,
        include_later: bool,
        expected: Decimal,
    ) -> Result<Committed<Transaction>, AppError> {
        self.command(origin, "add_reconcile_adjustment", |w| {
            let (summary, _) = summary_of(w, account, include_later)?;
            if summary.balanced {
                return Err(AppError::ReconcileBalanced);
            }
            if !targets(&w.accounts()?, account, TargetPurpose::ReconcileAdjustment)?
                .contains(&category)
            {
                return Err(AppError::InvalidTarget);
            }
            // The user confirmed this amount; book nothing else (a tick may have landed since).
            if summary.difference != expected {
                return Err(AppError::ReconcileDifferenceChanged);
            }
            let d = summary.difference;
            let split = |account, amount, reconcile| SplitDraft {
                id: None,
                account,
                value: amount,
                amount,
                memo: String::new(),
                action: None,
                reconcile,
            };
            let draft = TransactionDraft {
                currency: summary.commodity,
                post_date: summary.statement.date,
                number: None,
                description,
                notes: None,
                splits: vec![
                    split(account, d, ReconcileState::Cleared),
                    split(category, -d, ReconcileState::NotReconciled),
                ],
            };
            let (txn, changes, ctx) = self.new_transaction(w, draft)?;
            Ok(Outcome {
                summary: transaction_summary(summary::CREATE_TRANSACTION, &txn, &ctx)?,
                value: txn,
                changes,
            })
        })
    }

    /// Finishes a balanced reconciliation as one command (FEAT-RECONCILE 6.1): the
    /// counted Cleared splits become Reconciled on the statement date, the statement
    /// becomes the last one, and the pending one is cleared.
    pub fn finish_reconciliation(
        &self,
        origin: Origin,
        account: AccountId,
        include_later: bool,
    ) -> Result<Committed<Account>, AppError> {
        self.command(origin, "finish_reconciliation", |w| {
            let (summary, counted) = summary_of(w, account, include_later)?;
            if !summary.balanced {
                return Err(AppError::ReconcileNotBalanced);
            }
            let on = summary.statement.date;
            let mut changes = Vec::new();
            for id in counted.ticked {
                let old = w.transaction(id)?.ok_or_else(not_found)?;
                let mut new = old.clone();
                for s in new
                    .splits
                    .iter_mut()
                    .filter(|s| s.account == account && s.reconcile == ReconcileState::Cleared)
                {
                    s.reconcile = ReconcileState::Reconciled { on };
                }
                changes.extend(self.replace(w, old, &new)?.0);
            }
            let (before, statement) = pending(w, account)?;
            let mut after = before.clone();
            after.last_statement = Some(statement);
            after.pending_statement = None;
            changes.push(account_change(before, &after));
            Ok(Outcome {
                summary: Summary::new(summary::FINISH_RECONCILIATION)
                    .with("name", after.name.as_str())
                    .with("date", on.to_string()),
                changes,
                value: after,
            })
        })
    }
}
