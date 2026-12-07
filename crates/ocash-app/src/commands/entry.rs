//! Saving the register's entry form (FEAT-REGISTER 5.5, 7.4 and 10.2; M7b plan decision 2).

use crate::history::Summary;
use crate::ports::BookStore;
use crate::queries::entry::{EntryForm, form_to_draft};
use crate::session::{BookSession, Committed, Outcome, TransactionEdit};
use crate::{AppError, Origin, summary};

use super::transaction::{not_found, transaction_summary};

impl<S: BookStore> BookSession<S> {
    /// Saves a new transaction or an edit from the register's form. Lines that don't add
    /// up to the total are refused with `entry.unassigned`, never balanced silently.
    pub fn save_entry(
        &self,
        origin: Origin,
        form: EntryForm,
    ) -> Result<Committed<TransactionEdit>, AppError> {
        self.command(origin, "save_entry", |w| match form.transaction {
            None => {
                let draft = form_to_draft(w, &form, None)?;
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
