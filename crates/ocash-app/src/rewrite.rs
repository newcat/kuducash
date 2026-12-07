//! Rewriting a book file: protect, change the passphrase, remove protection
//! (FEAT-BOOK-ENCRYPTION 7).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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
