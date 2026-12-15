//! A running import: its phase, its progress and its cancel flag
//! (FEAT-IMPORT-GNUCASH 2.6, NFR-PERFORMANCE 2.2).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::ImportError;
use crate::AppError;
use crate::rewrite::CancelFlag;

/// Where an import is. The check uses `Reading` and `Checking`; the import adds the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportPhase {
    Reading,
    Checking,
    Writing,
    CheckingBalances,
    Done,
}

type Hook = Box<dyn Fn(&ImportJob) + Send + Sync>;

/// Progress and cancel of one check or import. `done` and `total` count the current
/// phase's work (bytes while reading, rows while writing); `total` is 0 when unknown.
pub struct ImportJob {
    phase: Mutex<ImportPhase>,
    done: AtomicU64,
    total: AtomicU64,
    cancel: CancelFlag,
    /// Runs on every `advance`; tests use it to act at a chosen point.
    hook: Option<Hook>,
}

impl std::fmt::Debug for ImportJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportJob")
            .field("progress", &self.progress())
            .field("cancelled", &self.cancel.is_cancelled())
            .finish()
    }
}

impl ImportJob {
    #[must_use]
    pub fn new() -> Arc<ImportJob> {
        Arc::new(ImportJob::build(None))
    }

    /// A job that calls `hook` on every `advance`.
    #[must_use]
    pub fn with_hook(hook: impl Fn(&ImportJob) + Send + Sync + 'static) -> Arc<ImportJob> {
        Arc::new(ImportJob::build(Some(Box::new(hook))))
    }

    fn build(hook: Option<Hook>) -> ImportJob {
        ImportJob {
            phase: Mutex::new(ImportPhase::Reading),
            done: AtomicU64::new(0),
            total: AtomicU64::new(0),
            cancel: CancelFlag::default(),
            hook,
        }
    }

    #[must_use]
    pub fn phase(&self) -> ImportPhase {
        *self.phase.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Moves to `phase` and resets the progress; refuses once cancelled.
    pub fn set_phase(&self, phase: ImportPhase) -> Result<(), AppError> {
        let mut current = self.phase.lock().unwrap_or_else(PoisonError::into_inner);
        self.check()?;
        *current = phase;
        self.done.store(0, Ordering::SeqCst);
        self.total.store(0, Ordering::SeqCst);
        Ok(())
    }

    /// Records `n` more units of work done in the current phase.
    pub fn advance(&self, n: u64) {
        self.done.fetch_add(n, Ordering::SeqCst);
        if let Some(hook) = &self.hook {
            hook(self);
        }
    }

    pub fn set_total(&self, n: u64) {
        self.total.store(n, Ordering::SeqCst);
    }

    /// The phase, the work done in it and its total.
    #[must_use]
    pub fn progress(&self) -> (ImportPhase, u64, u64) {
        (
            self.phase(),
            self.done.load(Ordering::SeqCst),
            self.total.load(Ordering::SeqCst),
        )
    }

    /// Asks the job to stop at its next check.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    #[must_use]
    pub fn cancel_flag(&self) -> &CancelFlag {
        &self.cancel
    }

    /// `Err(Cancelled)` once the job was cancelled.
    pub fn check(&self) -> Result<(), AppError> {
        if self.cancel.is_cancelled() {
            Err(AppError::Import(ImportError::Cancelled))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_reset_progress_and_cancel_stops_them() {
        let job = ImportJob::new();
        assert_eq!(job.progress(), (ImportPhase::Reading, 0, 0));
        job.set_total(100);
        job.advance(40);
        assert_eq!(job.progress(), (ImportPhase::Reading, 40, 100));
        job.set_phase(ImportPhase::Checking).unwrap();
        assert_eq!(job.progress(), (ImportPhase::Checking, 0, 0));
        job.cancel();
        assert!(job.check().is_err());
        let err = job.set_phase(ImportPhase::Writing).unwrap_err();
        assert_eq!(err.code(), "import.cancelled");
        assert_eq!(job.phase(), ImportPhase::Checking);
    }

    #[test]
    fn hook_runs_on_advance() {
        let job = ImportJob::with_hook(|j| {
            if j.progress().1 >= 2 {
                j.cancel();
            }
        });
        job.advance(1);
        assert!(job.check().is_ok());
        job.advance(1);
        assert!(job.check().is_err());
    }
}
