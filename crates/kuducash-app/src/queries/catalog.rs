//! The book's catalog for the app shell: its identity and settings, and its accounts and
//! commodities in stable pages (UX-APP-SHELL 3; NFR-PERFORMANCE 3.1).

use kuducash_domain::account::Account;
use kuducash_domain::book::{BookName, BookSettings};
use kuducash_domain::ids::BookId;
use kuducash_domain::money::Commodity;

use crate::AppError;
use crate::ports::BookStore;
use crate::queries::register::check_limit;
use crate::session::BookSession;

/// Rows `offset .. offset + rows.len()` of `total`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<T>,
}

/// What the shell shows about the open book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookOverview {
    pub book_id: BookId,
    pub name: BookName,
    pub format_version: u32,
    pub encrypted: bool,
    pub settings: BookSettings,
}

fn page<T>(mut rows: Vec<T>, offset: u64, limit: u32) -> Page<T> {
    let total = rows.len() as u64;
    let start = usize::try_from(offset)
        .unwrap_or(usize::MAX)
        .min(rows.len());
    let end = start.saturating_add(limit as usize).min(rows.len());
    rows.truncate(end);
    let rows = rows.split_off(start);
    Page {
        total,
        offset,
        rows,
    }
}

impl<S: BookStore> BookSession<S> {
    /// The accounts, ordered by id so that pages are stable.
    pub fn accounts_page(&self, offset: u64, limit: u32) -> Result<Page<Account>, AppError> {
        check_limit(limit)?;
        let mut accounts = self.store().read(|r| r.accounts())?;
        accounts.sort_by_key(|a| a.id);
        Ok(page(accounts, offset, limit))
    }

    /// The commodities, ordered by id so that pages are stable.
    pub fn commodities_page(&self, offset: u64, limit: u32) -> Result<Page<Commodity>, AppError> {
        check_limit(limit)?;
        let mut commodities = self.store().read(|r| r.commodities())?;
        commodities.sort_by_key(Commodity::id);
        Ok(page(commodities, offset, limit))
    }

    /// The book's identity, format, encryption and settings.
    pub fn overview(&self) -> Result<BookOverview, AppError> {
        let (meta, settings) = self.store().read(|r| Ok((r.book_meta()?, r.settings()?)))?;
        Ok(BookOverview {
            book_id: meta.book_id,
            name: meta.name,
            format_version: self.store().format_version()?,
            encrypted: self.store().encrypted(),
            settings,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::page;

    #[test]
    fn page_slices_and_clamps() {
        let p = page(vec![1, 2, 3, 4, 5], 3, 10);
        assert_eq!((p.total, p.offset, p.rows), (5, 3, vec![4, 5]));
        let p = page(vec![1, 2], 9, 10);
        assert_eq!((p.total, p.rows.len()), (2, 0));
    }
}
