//! Reading the history (DOM-HISTORY rule 14).

use crate::AppError;
use crate::history::{EntityRef, HistoryEntry, HistoryQuery, Seq};
use crate::ports::BookStore;
use crate::queries::register::check_limit;
use crate::session::BookSession;

impl<S: BookStore> BookSession<S> {
    /// A page of the book-wide history, newest first (at most 500 entries).
    pub fn history(&self, query: &HistoryQuery) -> Result<Vec<HistoryEntry>, AppError> {
        check_limit(query.limit)?;
        self.store().read(|r| r.history_page(query))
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
