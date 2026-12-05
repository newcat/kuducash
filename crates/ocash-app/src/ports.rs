//! The ports the application uses to reach a book (ADR 0003). `ocash-storage-sqlite`
//! implements them.

use std::path::PathBuf;
use std::sync::Arc;

use jiff::civil::Date;
use ocash_domain::account::Account;
use ocash_domain::book::BookSettings;
use ocash_domain::ids::{AccountId, CommodityId, PriceId, TransactionId};
use ocash_domain::money::Commodity;
use ocash_domain::price::{Price, PriceSource};
use ocash_domain::transaction::Transaction;
use rust_decimal::Decimal;

use crate::history::{BookMetaState, Change, EntityRef, EntityState, HistoryEntry, NewEntry, Seq};
use crate::{AppError, BackupReason, Clock};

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
    /// The current state of one entity, or `None` if it doesn't exist.
    fn entity_state(&self, entity: &EntityRef) -> Result<Option<EntityState>, AppError>;
    /// One history entry with its changes.
    fn history_entry(&self, seq: Seq) -> Result<Option<HistoryEntry>, AppError>;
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
}
