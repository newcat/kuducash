//! Compacting the history: permanent removal of old entries (DOM-HISTORY rule 15).

use std::path::PathBuf;

use jiff::civil::Date;

use crate::history::{HistoryKind, Summary};
use crate::ports::BookStore;
use crate::session::{BookSession, Committed};
use crate::{AppError, BackupReason, Origin, summary};

/// What compaction did. The backup still holds the removed history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compaction {
    pub backup: PathBuf,
    pub removed: u64,
}

impl<S: BookStore> BookSession<S> {
    /// Removes every history entry recorded before `before` (UTC), after writing a
    /// backup; nothing before that point can be undone afterwards, and the file is
    /// rewritten so that removed data is gone from it. Recorded as an `Audit` entry.
    pub fn compact_history(
        &self,
        origin: Origin,
        before: Date,
    ) -> Result<Committed<Compaction>, AppError> {
        let _serial = self.serial()?;
        // Midnight UTC at the start of `before`; after now exactly when `before` is after
        // today (UTC).
        let cutoff: jiff::Timestamp = format!("{before}T00:00:00Z")
            .parse()
            .map_err(|_| AppError::CompactionInFuture)?;
        if cutoff > self.clock().now() {
            return Err(AppError::CompactionInFuture);
        }
        let backup = self
            .store()
            .backup(BackupReason::Compaction, self.clock())?;
        let committed = self.store().write(|w| {
            let entry = self.entry(
                HistoryKind::Audit,
                "compact_history",
                origin,
                Summary::new(summary::COMPACT_HISTORY).with("before", before.to_string()),
                None,
            )?;
            // The entry goes in first, so the floor counts it when nothing else is left.
            let seq = w.record(&entry, &[])?;
            let (_, removed) = w.compact_before(cutoff, seq)?;
            Ok(Committed {
                value: Compaction { backup, removed },
                seq,
            })
        })?;
        self.store().vacuum()?;
        Ok(committed)
    }
}
