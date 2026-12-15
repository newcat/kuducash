//! "Check book" (DOM-BOOK rule 20).

use crate::history::Summary;
use crate::integrity::IntegrityReport;
use crate::ports::BookStore;
use crate::session::{BookSession, Committed, Outcome};
use crate::{AppError, Origin, summary};

impl<S: BookStore> BookSession<S> {
    /// Runs the full integrity check, repairs derived data, and records an `Audit`
    /// entry (DOM-HISTORY rule 13).
    pub fn check_book(&self, origin: Origin) -> Result<Committed<IntegrityReport>, AppError> {
        self.audit(origin, "check_book", |w| {
            let report = w.check_integrity()?;
            Ok(Outcome {
                summary: Summary::new(summary::CHECK_BOOK)
                    .with("problems", report.problems.len().to_string())
                    .with("repairs", report.repairs.len().to_string()),
                value: report,
                changes: Vec::new(),
            })
        })
    }
}
