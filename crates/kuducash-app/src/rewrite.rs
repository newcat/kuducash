//! Rewriting a book file: protect, change the passphrase, remove protection
//! (FEAT-BOOK-ENCRYPTION 7).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::AppError;
use crate::secret::{BookKey, Passphrase, RawKey};

/// Asks a running rewrite to stop. Clones share the flag.
#[derive(Debug, Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// What a rewrite does to the book's encryption (FEAT-BOOK-ENCRYPTION 3–6).
pub enum RewriteKind {
    /// Encrypt a plain book; optionally delete its unprotected backups afterwards.
    Protect {
        passphrase: Passphrase,
        delete_backups: bool,
    },
    /// Re-encrypt with a new passphrase; `current` is the passphrase or recovery key.
    ChangePassphrase {
        current: BookKey,
        passphrase: Passphrase,
    },
    /// Decrypt an encrypted book.
    RemoveProtection { current: BookKey },
}

impl std::fmt::Debug for RewriteKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            RewriteKind::Protect { .. } => "Protect",
            RewriteKind::ChangePassphrase { .. } => "ChangePassphrase",
            RewriteKind::RemoveProtection { .. } => "RemoveProtection",
        })
    }
}

/// Where a rewrite is (FEAT-BOOK-ENCRYPTION 7.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewritePhase {
    CheckingSpace,
    Writing,
    Verifying,
    Replacing,
    Done,
}

/// The result of a rewrite: the new recovery key after Protect and ChangePassphrase.
#[derive(Debug)]
pub struct RewriteDone {
    pub recovery_key: Option<RawKey>,
}

/// A running rewrite: its phase and its cancel flag. Cancelling and entering
/// `Replacing` are decided under one lock, so a cancel never lands after the swap began.
#[derive(Debug)]
pub struct RewriteJob {
    phase: Mutex<RewritePhase>,
    cancel: CancelFlag,
}

impl Default for RewriteJob {
    fn default() -> RewriteJob {
        RewriteJob {
            phase: Mutex::new(RewritePhase::CheckingSpace),
            cancel: CancelFlag::default(),
        }
    }
}

impl RewriteJob {
    #[must_use]
    pub fn phase(&self) -> RewritePhase {
        *self.phase.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Moves to `phase`; refuses with `storage.rewrite_cancelled` once cancelled.
    pub fn set_phase(&self, phase: RewritePhase) -> Result<(), AppError> {
        let mut current = self.phase.lock().unwrap_or_else(PoisonError::into_inner);
        if self.cancel.is_cancelled() {
            return Err(AppError::Store {
                code: "storage.rewrite_cancelled",
            });
        }
        *current = phase;
        Ok(())
    }

    /// Asks the rewrite to stop; refused once it is replacing the file.
    pub fn cancel(&self) -> Result<(), AppError> {
        let current = self.phase.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*current, RewritePhase::Replacing | RewritePhase::Done) {
            return Err(AppError::RewriteNotCancellable);
        }
        self.cancel.cancel();
        Ok(())
    }

    #[must_use]
    pub fn flag(&self) -> &CancelFlag {
        &self.cancel
    }
}
