//! Reading the history (DOM-HISTORY rule 14).

use crate::AppError;
use crate::history::{EntityRef, HistoryEntry, HistoryFilter, HistoryQuery, HistoryRow, Seq};
use crate::ports::BookStore;
use crate::queries::register::check_limit;
use crate::session::BookSession;

/// Reconciled-since is defined per account (FEAT-HISTORY 6.2).
fn check_filter(filter: &HistoryFilter) -> Result<(), AppError> {
    if filter.reconciled_since.is_some() && filter.account.is_none() {
        return Err(AppError::InvalidRequest {
            code: "app.reconciled_needs_account",
        });
    }
    Ok(())
}

impl<S: BookStore> BookSession<S> {
    /// A page of the book-wide history, newest first (at most 500 entries), filtered
    /// (FEAT-HISTORY 3.2, 6 and 8.1).
    pub fn history(&self, query: &HistoryQuery) -> Result<Vec<HistoryRow>, AppError> {
        check_limit(query.limit)?;
        check_filter(&query.filter)?;
        self.store().read(|r| r.history_rows(query))
    }

    /// The number of entries newer than `after_seq` that match `filter` (FEAT-HISTORY 3.6).
    pub fn history_newer_count(
        &self,
        after_seq: Seq,
        filter: &HistoryFilter,
    ) -> Result<u64, AppError> {
        check_filter(filter)?;
        self.store()
            .read(|r| r.history_newer_count(after_seq, filter))
    }

    /// The newest `limit` entries that touched one entity, before `before_seq` if given,
    /// oldest first, with before and after states.
    pub fn history_for(
        &self,
        entity: &EntityRef,
        before_seq: Option<Seq>,
        limit: u32,
    ) -> Result<Vec<HistoryEntry>, AppError> {
        check_limit(limit)?;
        let mut entries = self.store().read(|r| r.history_for(entity))?;
        if let Some(before) = before_seq {
            entries.retain(|e| e.seq < before);
        }
        let keep = usize::try_from(limit).unwrap_or(usize::MAX);
        let skip = entries.len().saturating_sub(keep);
        entries.drain(..skip);
        Ok(entries)
    }
}
