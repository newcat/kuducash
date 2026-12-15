//! What the storage layer writes for an import, and what the import returns
//! (FEAT-IMPORT-GNUCASH 12).

use std::collections::HashMap;
use std::fmt;

use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::transaction::TransactionContext;

use kuducash_domain::account::Account;
use kuducash_domain::money::Commodity;
use kuducash_domain::price::Price;
use kuducash_domain::transaction::Transaction;

use super::ImportReport;
use crate::history::NewEntry;
use crate::library::CreatedBook;

/// The entities of an imported book, in the order they are inserted, and its audit entry.
pub struct ImportWrite<'a> {
    pub commodities: &'a [Commodity],
    /// Parents before children.
    pub accounts: &'a [Account],
    pub transactions: &'a [Transaction],
    /// The imported prices and the transaction prices derived from the transactions.
    pub prices: &'a [Price],
    /// Recorded right after the book's `create_book` entry.
    pub audit: NewEntry,
}

impl ImportWrite<'_> {
    /// The rows written, for progress.
    #[must_use]
    pub fn rows(&self) -> u64 {
        let splits: usize = self.transactions.iter().map(|t| t.splits.len()).sum();
        (self.commodities.len()
            + self.accounts.len()
            + self.transactions.len()
            + splits
            + self.prices.len()) as u64
    }
}

/// A book imported, written, proved and opened.
#[derive(Debug)]
pub struct ImportDone {
    pub created: CreatedBook,
    /// With `imported_at` and `balances_checked` set.
    pub report: ImportReport,
}

/// The written book doesn't match the file (FEAT-IMPORT-GNUCASH 12.3): the accounts whose
/// balance differs, by path, and the transaction count expected and found. The paths are
/// the user's own data, shown to them; `Debug` leaves them out so logs never hold them.
#[derive(Clone, PartialEq, Eq)]
pub struct ImportMismatch {
    pub accounts: Vec<Vec<String>>,
    pub transactions: (u64, u64),
}

impl fmt::Debug for ImportMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportMismatch")
            .field("accounts", &self.accounts.len())
            .field("transactions", &self.transactions)
            .finish()
    }
}

/// The commodities and accounts of a book not yet written, for the domain's checks.
pub(crate) struct ListContext<'a> {
    commodities: HashMap<CommodityId, &'a Commodity>,
    accounts: HashMap<AccountId, &'a Account>,
}

impl<'a> ListContext<'a> {
    pub(crate) fn new(commodities: &'a [Commodity], accounts: &'a [Account]) -> ListContext<'a> {
        ListContext {
            commodities: commodities.iter().map(|c| (c.id(), c)).collect(),
            accounts: accounts.iter().map(|a| (a.id, a)).collect(),
        }
    }
}

impl TransactionContext for ListContext<'_> {
    fn commodity(&self, id: CommodityId) -> Option<&Commodity> {
        self.commodities.get(&id).copied()
    }

    fn account(&self, id: AccountId) -> Option<&Account> {
        self.accounts.get(&id).copied()
    }
}
