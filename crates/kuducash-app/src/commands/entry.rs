//! Saving the register's entry form (FEAT-REGISTER 5.5, 7.4 and 10.2; M7b plan decision 2).

use kuducash_domain::transaction::ReconcileState;

use crate::history::Summary;
use crate::ports::BookStore;
use crate::queries::entry::{EntryForm, form_to_draft};
use crate::session::{BookSession, Committed, Outcome, TransactionEdit};
use crate::{AppError, Origin, summary};

use super::transaction::{not_found, transaction_summary};

impl<S: BookStore> BookSession<S> {
    /// Saves a new transaction or an edit from the register's form. Lines that don't add
    /// up to the total are refused with `entry.unassigned`, never balanced silently.
    /// `cleared` marks a new transaction's splits in the form's account as Cleared, as when
    /// it is added while reconciling (FEAT-RECONCILE 5.1); an edit keeps every state.
    pub fn save_entry(
        &self,
        origin: Origin,
        form: EntryForm,
        cleared: bool,
    ) -> Result<Committed<TransactionEdit>, AppError> {
        self.command(origin, "save_entry", |w| match form.transaction {
            None => {
                let mut draft = form_to_draft(w, &form, None)?;
                if cleared {
                    for s in draft
                        .splits
                        .iter_mut()
                        .filter(|s| s.account == form.account)
                    {
                        s.reconcile = ReconcileState::Cleared;
                    }
                }
                let (txn, changes, ctx) = self.new_transaction(w, draft)?;
                let summary: Summary =
                    transaction_summary(summary::CREATE_TRANSACTION, &txn, &ctx)?;
                Ok(Outcome {
                    summary,
                    value: TransactionEdit {
                        transaction: txn,
                        reconciled_split_changed: false,
                    },
                    changes,
                })
            }
            Some(id) => {
                let old = w.transaction(id)?.ok_or_else(not_found)?;
                let draft = form_to_draft(w, &form, Some(&old))?;
                self.edit_transaction(w, old, draft)
            }
        })
    }
}
