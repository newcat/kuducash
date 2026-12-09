//! The reconcile commands (FEAT-RECONCILE 3.3, 5.3, 6): each is one history entry.

use ocash_domain::account::{Account, Statement};
use ocash_domain::ids::AccountId;

use crate::history::{Change, EntityState, Summary};
use crate::ports::BookStore;
use crate::queries::reconcile::{pending, reconcilable_account};
use crate::reconcile::{StatementInput, field_to_stored};
use crate::session::{BookSession, Committed, Outcome};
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
