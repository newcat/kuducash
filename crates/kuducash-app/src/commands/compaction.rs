//! Compacting the history: permanent removal of old entries (DOM-HISTORY rule 15).

use std::path::PathBuf;

use jiff::Timestamp;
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

/// Checks that `cutoff` is the start of `date` in some time zone: the user's local
/// midnight, which the client computes (FEAT-HISTORY 7.2; dates are in the user's time zone,
/// NFR-I18N 5.3). Offsets run from UTC−12 to UTC+14, so local midnight lies between 14 hours
/// before and 12 hours after midnight UTC. Compaction removes what was recorded before
/// `cutoff`, and the shorten dialog counts the same entries.
pub(crate) fn compaction_cutoff(date: Date, cutoff: Timestamp) -> Result<Timestamp, AppError> {
    let refused = AppError::InvalidRequest {
        code: "app.cutoff_not_on_date",
    };
    let utc: Timestamp = format!("{date}T00:00:00Z")
        .parse()
        .map_err(|_| AppError::CompactionInFuture)?;
    let earliest = utc
        .checked_sub(jiff::SignedDuration::from_hours(14))
        .map_err(|_| AppError::CompactionInFuture)?;
    let latest = utc
        .checked_add(jiff::SignedDuration::from_hours(12))
        .map_err(|_| AppError::CompactionInFuture)?;
    if cutoff < earliest || cutoff > latest {
        return Err(refused);
    }
    Ok(cutoff)
}

impl<S: BookStore> BookSession<S> {
    /// Removes every history entry recorded before `cutoff`, the start of `before` in the
    /// user's time zone, after writing a backup; nothing before that point can be undone
    /// afterwards, and the file is rewritten so that removed data is gone from it. Recorded
    /// as an `Audit` entry.
    pub fn compact_history(
        &self,
        origin: Origin,
        before: Date,
        cutoff: Timestamp,
    ) -> Result<Committed<Compaction>, AppError> {
        let _serial = self.serial()?;
        let cutoff = compaction_cutoff(before, cutoff)?;
        if cutoff > self.clock().now() {
            return Err(AppError::CompactionInFuture);
        }
        let backup = self
            .store()
            .backup(BackupReason::Compaction, self.clock())
            .map_err(|_| AppError::BackupFailed)?;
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
