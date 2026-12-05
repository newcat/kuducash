//! Reading the history (DOM-HISTORY rule 14).

use crate::AppError;
use crate::history::{EntityRef, HistoryEntry, HistoryQuery};
use crate::ports::BookStore;
use crate::queries::register::check_limit;
use crate::session::BookSession;

impl<S: BookStore> BookSession<S> {
    /// A page of the book-wide history, newest first (at most 500 entries).
    pub fn history(&self, query: &HistoryQuery) -> Result<Vec<HistoryEntry>, AppError> {
        check_limit(query.limit)?;
        self.store().read(|r| r.history_page(query))
    }

    /// Every entry that touched one entity, oldest first, with before and after states.
    pub fn history_for(&self, entity: &EntityRef) -> Result<Vec<HistoryEntry>, AppError> {
        self.store().read(|r| r.history_for(entity))
    }
}
