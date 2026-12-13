//! FEAT-OVERVIEW: the Overview view's queries.

use jiff::civil::Date;

use super::search::{SearchResultRow, rows_for};
use crate::AppError;
use crate::ports::BookStore;
use crate::session::BookSession;

/// The most transactions `recent_transactions` returns.
pub const RECENT_LIMIT_MAX: u32 = 50;

impl<S: BookStore> BookSession<S> {
    /// The `limit` transactions entered last (newest first, voided ones included) as
    /// Search result rows (FEAT-OVERVIEW AC9). `today` is the device's local date.
    pub fn recent_transactions(
        &self,
        today: Date,
        limit: u32,
    ) -> Result<Vec<SearchResultRow>, AppError> {
        if limit == 0 || limit > RECENT_LIMIT_MAX {
            return Err(AppError::InvalidRequest {
                code: "overview.limit",
            });
        }
        self.store().read(|r| {
            let ids = r.recent_transaction_ids(limit)?;
            rows_for(r, &ids, today)
        })
    }
}
