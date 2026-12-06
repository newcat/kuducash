//! The ports the application uses to reach a book (ADR 0003). `ocash-storage-sqlite`
//! implements them.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::Date;
use ocash_domain::account::Account;
use ocash_domain::book::BookSettings;
use ocash_domain::ids::{AccountId, CommodityId, PriceId, TransactionId};
use ocash_domain::money::Commodity;
use ocash_domain::price::{Price, PriceSource};
use ocash_domain::transaction::Transaction;
use rust_decimal::Decimal;

use crate::history::{
    BookMetaState, Change, EntityRef, EntityState, HistoryEntry, HistoryQuery, NewEntry, Seq,
};
use crate::integrity::IntegrityReport;
use crate::{AppError, BackupReason, Clock};

/// One register row: a transaction with splits in the account, the sum of their amounts
/// and the running balance after it, in canonical order (FEAT-REGISTER 2.1).
#[derive(Clone, PartialEq, Eq)]
pub struct RegisterRow {
    pub transaction: TransactionId,
    pub amount: Decimal,
    pub balance: Decimal,
}

impl std::fmt::Debug for RegisterRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegisterRow")
            .field("transaction", &self.transaction)
            .field("amount", &"[redacted]")
            .field("balance", &"[redacted]")
            .finish()
    }
}

/// Read access to one book.
pub trait StoreRead {
    fn settings(&self) -> Result<BookSettings, AppError>;
    fn book_meta(&self) -> Result<BookMetaState, AppError>;
    fn commodities(&self) -> Result<Vec<Commodity>, AppError>;
    fn accounts(&self) -> Result<Vec<Account>, AppError>;
    /// The accounts with these ids that exist, in no particular order.
    fn accounts_by_id(&self, ids: &[AccountId]) -> Result<Vec<Account>, AppError>;
    /// The accounts that have at least one split.
    fn accounts_with_splits(&self) -> Result<Vec<AccountId>, AppError>;
    fn transaction(&self, id: TransactionId) -> Result<Option<Transaction>, AppError>;
    fn price(&self, id: PriceId) -> Result<Option<Price>, AppError>;
    fn prices(&self) -> Result<Vec<Price>, AppError>;
    fn prices_for_transaction(&self, id: TransactionId) -> Result<Vec<Price>, AppError>;
    fn price_by_key(
        &self,
        commodity: CommodityId,
        currency: CommodityId,
        date: Date,
        source: PriceSource,
    ) -> Result<Option<Price>, AppError>;
    /// Whether an account, transaction, price or the settings refer to the commodity.
    fn commodity_in_use(&self, id: CommodityId) -> Result<bool, AppError>;
    /// Every amount and value stored in the commodity, with its transaction (for scale
    /// changes, DOM-MONEY rule 4).
    fn commodity_amounts(&self, id: CommodityId)
    -> Result<Vec<(TransactionId, Decimal)>, AppError>;
    /// The number of rows in the account's register.
    fn register_len(&self, account: AccountId) -> Result<u64, AppError>;
    /// Rows `offset .. offset + limit` of the register, oldest first.
    fn register_rows(
        &self,
        account: AccountId,
        offset: u64,
        limit: u32,
    ) -> Result<Vec<RegisterRow>, AppError>;
    /// The position (oldest first) of the last row dated on or before `date`.
    fn register_position_of_date(
        &self,
        account: AccountId,
        date: Date,
    ) -> Result<Option<u64>, AppError>;
    /// The position (oldest first) of a transaction's row, if it has one.
    fn register_position_of_txn(
        &self,
        account: AccountId,
        txn: TransactionId,
    ) -> Result<Option<u64>, AppError>;
    /// Every account's own balance as of `date`; accounts with no splits by then are
    /// left out.
    fn own_balances_as_of(&self, date: Date) -> Result<HashMap<AccountId, Decimal>, AppError>;
    /// The transactions with these ids that exist, in no particular order.
    fn transactions(&self, ids: &[TransactionId]) -> Result<Vec<Transaction>, AppError>;
    /// The current state of one entity, or `None` if it doesn't exist.
    fn entity_state(&self, entity: &EntityRef) -> Result<Option<EntityState>, AppError>;
    /// One history entry with its changes.
    fn history_entry(&self, seq: Seq) -> Result<Option<HistoryEntry>, AppError>;
    /// A page of the history, newest first, without changes.
    fn history_page(&self, query: &HistoryQuery) -> Result<Vec<HistoryEntry>, AppError>;
    /// Every entry that touched the entity, oldest first, with all their changes.
    fn history_for(&self, entity: &EntityRef) -> Result<Vec<HistoryEntry>, AppError>;
    /// The command entry that undo would target (DOM-HISTORY rule 6): the newest command
    /// entry that isn't undone. A command is undone when more undo entries than redo
    /// entries target it.
    fn undo_target(&self) -> Result<Option<Seq>, AppError>;
    /// The command entry that redo would target: among undone commands whose latest undo
    /// entry is newer than the latest command entry, the one undone most recently.
    fn redo_target(&self) -> Result<Option<Seq>, AppError>;
}

/// Write access inside one SQL transaction.
pub trait StoreWrite: StoreRead {
    /// Applies `changes` in order, then appends one entry holding them (DOM-HISTORY
    /// rule 1). Returns the entry's `seq`.
    fn record(&self, entry: &NewEntry, changes: &[Change]) -> Result<Seq, AppError>;
    /// The full integrity check (DOM-BOOK rule 20): SQLite's checks, the domain
    /// invariants, and derived data, which is repaired when wrong (DOM-DATA-MODEL 3.4).
    fn check_integrity(&self) -> Result<IntegrityReport, AppError>;
    /// Removes the history up to the newest entry recorded before `cutoff`, as a prefix by
    /// `seq` and never `keep_from` or later (DOM-HISTORY rule 15), and sets the history
    /// floor to the lowest `seq` left. Returns (floor, entries removed).
    fn compact_before(&self, cutoff: Timestamp, keep_from: Seq) -> Result<(Seq, u64), AppError>;
}

/// One open book.
pub trait BookStore: Send + Sync {
    fn read<T>(&self, f: impl FnOnce(&dyn StoreRead) -> Result<T, AppError>)
    -> Result<T, AppError>;
    /// Runs `f` in one SQL transaction: committed durably when it returns `Ok`, rolled
    /// back when it returns `Err`.
    fn write<T>(
        &self,
        f: impl FnOnce(&dyn StoreWrite) -> Result<T, AppError>,
    ) -> Result<T, AppError>;
    /// Writes a backup of the whole book (DOM-BOOK rule 18) and returns its path.
    fn backup(&self, reason: BackupReason, clock: &dyn Clock) -> Result<PathBuf, AppError>;
    /// Rewrites the file so that deleted data doesn't stay in free pages, and folds the
    /// write-ahead log into it (DOM-HISTORY rule 15).
    fn vacuum(&self) -> Result<(), AppError>;
}

impl<B: BookStore> BookStore for Arc<B> {
    fn read<T>(
        &self,
        f: impl FnOnce(&dyn StoreRead) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        (**self).read(f)
    }

    fn write<T>(
        &self,
        f: impl FnOnce(&dyn StoreWrite) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        (**self).write(f)
    }

    fn backup(&self, reason: BackupReason, clock: &dyn Clock) -> Result<PathBuf, AppError> {
        (**self).backup(reason, clock)
    }

    fn vacuum(&self) -> Result<(), AppError> {
        (**self).vacuum()
    }
}
