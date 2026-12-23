//! The ports the application uses to reach a book (ADR 0003). `kuducash-storage-sqlite`
//! implements them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::Date;
use kuducash_domain::account::Account;
use kuducash_domain::book::{BookName, BookSettings};
use kuducash_domain::ids::{
    AccountId, BookId, CommodityId, PriceId, PriceProviderId, TransactionId,
};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::{Price, PriceSource};
use kuducash_domain::price_provider::PriceProvider;
use kuducash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal::Decimal;

use crate::history::{
    BookMetaState, Change, ChangeCount, EntityRef, EntityState, EntryDetails, HistoryEntry,
    HistoryFilter, HistoryQuery, HistoryRow, NewEntry, Seq,
};
use crate::import::{ImportJob, ImportWrite, PendingImports};
use crate::integrity::IntegrityReport;
use crate::library::MigrateOutcome;
use crate::open::OpenOutcome;
use crate::rewrite::CancelFlag;
use crate::secret::{BookKey, NewEncryption, RawKey};
use crate::{AppError, BackupReason, Clock, Origin};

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

/// One row of a register scan for filtering (FEAT-REGISTER 9): what a filter can match,
/// with the row's canonical position in the unfiltered register. For a voided
/// transaction, `amounts` and `values` are the originals.
#[derive(Clone, PartialEq, Eq)]
pub struct SearchRow {
    pub position: u64,
    pub transaction: TransactionId,
    pub post_date: Date,
    pub number: Option<String>,
    pub description: String,
    /// The transaction's notes.
    pub notes: Option<String>,
    /// Every split's memo.
    pub memos: Vec<String>,
    /// The accounts of the splits outside the scope.
    pub other_accounts: Vec<AccountId>,
    /// The amounts of the splits inside the scope, with their accounts.
    pub amounts: Vec<(AccountId, Decimal)>,
    /// Every split's value.
    pub values: Vec<Decimal>,
    /// The reconcile states of the splits inside the scope.
    pub states: Vec<ReconcileState>,
    pub voided: bool,
}

impl std::fmt::Debug for SearchRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchRow")
            .field("position", &self.position)
            .field("transaction", &self.transaction)
            .finish_non_exhaustive()
    }
}

/// One distinct description of the book, for QuickFill (FEAT-REGISTER 6.1).
#[derive(Clone, PartialEq, Eq)]
pub struct DescriptionStat {
    pub description: String,
    /// How many non-voided transactions use it.
    pub uses: u64,
    /// The canonical key of its latest use, as text that sorts in canonical order.
    pub last: String,
    /// Whether any of them has a split in the asked account.
    pub in_account: bool,
}

// Descriptions are financial data (NFR-SECURITY 9).
impl std::fmt::Debug for DescriptionStat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DescriptionStat")
            .field("uses", &self.uses)
            .field("in_account", &self.in_account)
            .finish_non_exhaustive()
    }
}

/// The sums of an account's split amounts by reconcile state; voided splits count as
/// zero.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct StateBalances {
    pub cleared: Decimal,
    pub reconciled: Decimal,
}

impl std::fmt::Debug for StateBalances {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StateBalances([redacted])")
    }
}

/// One split of an account that isn't reconciled yet, in a transaction that isn't voided
/// (FEAT-RECONCILE 4.4), in register order. The core groups and sums them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ReconcileSplitRow {
    pub transaction: TransactionId,
    pub post_date: Date,
    pub amount: Decimal,
    pub cleared: bool,
}

impl std::fmt::Debug for ReconcileSplitRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReconcileSplitRow")
            .field("transaction", &self.transaction)
            .field("cleared", &self.cleared)
            .finish_non_exhaustive()
    }
}

/// A past transaction as category suggestions read it (FEAT-IMPORT-RULES 6.2).
#[derive(Clone, PartialEq, Eq)]
pub struct PastTransaction {
    pub id: TransactionId,
    pub post_date: Date,
    pub entered_at: Timestamp,
    pub description: String,
    pub notes: Option<String>,
    pub voided: bool,
    /// The account of every split, in split order.
    pub accounts: Vec<AccountId>,
}

// Descriptions and notes are financial data (NFR-SECURITY 9).
impl std::fmt::Debug for PastTransaction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PastTransaction")
            .field("id", &self.id)
            .field("voided", &self.voided)
            .finish_non_exhaustive()
    }
}

/// What a search scan reads (FEAT-SEARCH 8): the period (inclusive, either end open), an
/// optional account scope (a split in one of them), an optional candidate list from the
/// text index, and whether to read split memos.
#[derive(Clone, PartialEq, Eq)]
pub struct SearchScan {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub accounts: Option<Vec<AccountId>>,
    pub transactions: Option<Vec<TransactionId>>,
    pub with_texts: bool,
}

impl std::fmt::Debug for SearchScan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchScan")
            .field("from", &self.from)
            .field("to", &self.to)
            .field("with_texts", &self.with_texts)
            .finish_non_exhaustive()
    }
}

/// One split of a scanned transaction. A voided transaction reports the original value
/// and amount.
#[derive(Clone, PartialEq, Eq)]
pub struct ScanSplit {
    pub account: AccountId,
    pub value: Decimal,
    pub amount: Decimal,
    pub state: ReconcileState,
}

impl std::fmt::Debug for ScanSplit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScanSplit")
            .field("account", &self.account)
            .field("value", &"[redacted]")
            .field("amount", &"[redacted]")
            .field("state", &self.state)
            .finish()
    }
}

/// One transaction of a search scan, in canonical order (post date, `entered_at`, id).
#[derive(Clone, PartialEq, Eq)]
pub struct ScanRow {
    pub id: TransactionId,
    pub post_date: Date,
    pub entered_at: Timestamp,
    pub currency: CommodityId,
    pub description: String,
    pub number: Option<String>,
    pub notes: Option<String>,
    /// The non-empty split memos in split order; empty unless the scan asked for texts.
    pub memos: Vec<String>,
    pub void: bool,
    /// In split position order.
    pub splits: Vec<ScanSplit>,
}

impl std::fmt::Debug for ScanRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScanRow")
            .field("id", &self.id)
            .field("void", &self.void)
            .finish_non_exhaustive()
    }
}

/// Category splits summed per (account, post date, transaction currency) (decision 8).
/// `amount` is in the account's commodity, `value` in the transaction currency.
#[derive(Clone, PartialEq, Eq)]
pub struct FlowSum {
    pub account: AccountId,
    pub date: Date,
    pub currency: CommodityId,
    pub amount: Decimal,
    pub value: Decimal,
}

impl std::fmt::Debug for FlowSum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FlowSum")
            .field("account", &self.account)
            .field("date", &self.date)
            .finish_non_exhaustive()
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
    /// The distinct transactions with a split in any of `accounts`, in canonical order.
    fn transactions_with_splits_in(
        &self,
        accounts: &[AccountId],
    ) -> Result<Vec<TransactionId>, AppError>;
    /// The number of distinct transactions with a split in `account`.
    fn transaction_count(&self, account: AccountId) -> Result<u64, AppError>;
    fn transaction(&self, id: TransactionId) -> Result<Option<Transaction>, AppError>;
    fn price(&self, id: PriceId) -> Result<Option<Price>, AppError>;
    fn prices(&self) -> Result<Vec<Price>, AppError>;
    /// Every price provider (DOM-PRICE-PROVIDER 1).
    fn price_providers(&self) -> Result<Vec<PriceProvider>, AppError>;
    fn price_provider(&self, id: PriceProviderId) -> Result<Option<PriceProvider>, AppError>;
    /// How many (securities, currencies) name each provider, dangling ids included.
    fn provider_use_counts(&self) -> Result<HashMap<PriceProviderId, (u32, u32)>, AppError>;
    fn prices_for_transaction(&self, id: TransactionId) -> Result<Vec<Price>, AppError>;
    fn price_by_key(
        &self,
        commodity: CommodityId,
        currency: CommodityId,
        date: Date,
        source: PriceSource,
    ) -> Result<Option<Price>, AppError>;
    /// The number of prices on a commodity's list: its own, and those of a currency
    /// against it (FEAT-PRICES 4.3). `user_only` keeps the `User` ones.
    fn commodity_prices_len(
        &self,
        commodity: CommodityId,
        user_only: bool,
    ) -> Result<u64, AppError>;
    /// Rows `offset .. offset + limit` of that list: date descending; on one date direct
    /// before inverse, then source (`User`, `Transaction`, `Import`, `Online`), newest
    /// entry first, then id.
    fn commodity_prices(
        &self,
        commodity: CommodityId,
        user_only: bool,
        offset: u64,
        limit: u32,
    ) -> Result<Vec<Price>, AppError>;
    /// The prices of that list dated on any of `dates`, all sources.
    fn commodity_prices_on(
        &self,
        commodity: CommodityId,
        dates: &[Date],
    ) -> Result<Vec<Price>, AppError>;
    /// Whether an account, transaction, price or the settings refer to the commodity.
    /// Prices *in* it always count; prices *of* it only with `own_prices`.
    fn commodity_in_use(&self, id: CommodityId, own_prices: bool) -> Result<bool, AppError>;
    /// Every amount and value stored in the commodity, with its transaction (for scale
    /// changes, DOM-MONEY rule 4).
    fn commodity_amounts(&self, id: CommodityId)
    -> Result<Vec<(TransactionId, Decimal)>, AppError>;
    /// The number of rows in the register of a set of accounts (FEAT-REGISTER 8): the
    /// distinct transactions with a split in any of them.
    fn register_len(&self, accounts: &[AccountId]) -> Result<u64, AppError>;
    /// Rows `offset .. offset + limit` of the set's register, oldest first. A row's
    /// amount and balance sum over the set; they are meaningful only when the accounts
    /// share a commodity.
    fn register_rows(
        &self,
        accounts: &[AccountId],
        offset: u64,
        limit: u32,
    ) -> Result<Vec<RegisterRow>, AppError>;
    /// Every row of the set's register dated within `from ..= to` (either end open), in
    /// canonical order, for filtering.
    fn register_search_rows(
        &self,
        accounts: &[AccountId],
        from: Option<Date>,
        to: Option<Date>,
    ) -> Result<Vec<SearchRow>, AppError>;
    /// The transactions posting a word that contains the folded alphanumeric `part`
    /// (FEAT-SEARCH 8.3): from 3 chars, through the words having all its trigrams; shorter,
    /// over the whole vocabulary. Only narrows; the caller re-checks.
    fn text_part_candidates(&self, part: &str) -> Result<Vec<TransactionId>, AppError>;
    /// The index words whose length in chars lies within `min ..= max`.
    fn index_words_by_length(&self, min: usize, max: usize) -> Result<Vec<String>, AppError>;
    /// The transactions posting any of these exact index words.
    fn transactions_with_words(&self, words: &[String]) -> Result<Vec<TransactionId>, AppError>;
    /// For each trigram, in order, how many vocabulary words have it (0 when none).
    fn trigram_word_counts(&self, trigrams: &[String]) -> Result<Vec<(String, u64)>, AppError>;
    /// The transactions posting any word that has any of these trigrams.
    fn transactions_with_trigrams(
        &self,
        trigrams: &[String],
    ) -> Result<Vec<TransactionId>, AppError>;
    /// These transactions as category suggestions read them, in canonical order.
    fn past_transactions(&self, ids: &[TransactionId]) -> Result<Vec<PastTransaction>, AppError>;
    /// The transactions a search must check, in canonical order.
    fn search_scan(&self, scan: &SearchScan) -> Result<Vec<ScanRow>, AppError>;
    /// The rows at these canonical positions (ascending), with their running balances
    /// over the complete history.
    fn register_rows_at(
        &self,
        accounts: &[AccountId],
        positions: &[u64],
    ) -> Result<Vec<RegisterRow>, AppError>;
    /// The position (oldest first) of the last row dated on or before `date`.
    fn register_position_of_date(
        &self,
        accounts: &[AccountId],
        date: Date,
    ) -> Result<Option<u64>, AppError>;
    /// The position (oldest first) of a transaction's row, if it has one.
    fn register_position_of_txn(
        &self,
        accounts: &[AccountId],
        txn: TransactionId,
    ) -> Result<Option<u64>, AppError>;
    /// Every account's own balance as of `date`; accounts with no splits by then are
    /// left out.
    fn own_balances_as_of(&self, date: Date) -> Result<HashMap<AccountId, Decimal>, AppError>;
    /// The splits of income and expense accounts of non-voided transactions posted from
    /// `from` to `to` inclusive, summed per (account, post date, transaction currency)
    /// and ordered by (date, account, currency).
    fn category_flows(&self, from: Date, to: Date) -> Result<Vec<FlowSum>, AppError>;
    /// The post date of the oldest transaction, voided ones included.
    fn oldest_post_date(&self) -> Result<Option<Date>, AppError>;
    /// The ids of the `limit` transactions entered last (newest `entered_at` first, ties
    /// by id descending), voided ones included.
    fn recent_transaction_ids(&self, limit: u32) -> Result<Vec<TransactionId>, AppError>;
    /// The transactions posted from `from` (or the start) to `to` inclusive, voided ones
    /// included.
    fn transaction_count_between(&self, from: Option<Date>, to: Date) -> Result<u64, AppError>;
    /// One account's own balance as of `date` (DOM-ACCOUNT rule 15).
    fn own_balance_as_of(&self, account: AccountId, date: Date) -> Result<Decimal, AppError>;
    /// The account's amounts summed by reconcile state.
    fn state_balances(&self, account: AccountId) -> Result<StateBalances, AppError>;
    /// Whether any row of the set's register is dated after `date`.
    /// The account's splits that aren't reconciled, of transactions that aren't voided,
    /// oldest first in register order (FEAT-RECONCILE 4.4).
    fn reconcile_rows(&self, account: AccountId) -> Result<Vec<ReconcileSplitRow>, AppError>;
    fn has_rows_after(&self, accounts: &[AccountId], date: Date) -> Result<bool, AppError>;
    /// Whether any transaction of the set's register has a number.
    fn has_numbers(&self, accounts: &[AccountId]) -> Result<bool, AppError>;
    /// Every distinct non-empty description of non-voided transactions.
    fn description_stats(&self, account: AccountId) -> Result<Vec<DescriptionStat>, AppError>;
    /// Every split of `account` posted from `from` to `to` (inclusive), in canonical order,
    /// voided and referenced ones included; statement matching filters them
    /// (FEAT-IMPORT-BANK 6).
    fn match_splits(
        &self,
        account: AccountId,
        from: Date,
        to: Date,
    ) -> Result<Vec<crate::statement::ExistingSplit>, AppError>;
    /// Those of `refs` that some split of `account` carries as its bank reference.
    fn bank_refs_in(
        &self,
        account: AccountId,
        refs: &[String],
    ) -> Result<std::collections::HashSet<String>, AppError>;
    /// The latest non-voided transaction in canonical order with exactly this
    /// description; with `account`, only one with a split in it.
    fn latest_with_description(
        &self,
        description: &str,
        account: Option<AccountId>,
    ) -> Result<Option<TransactionId>, AppError>;
    /// The transactions with these ids that exist, in no particular order.
    fn transactions(&self, ids: &[TransactionId]) -> Result<Vec<Transaction>, AppError>;
    /// The current state of one entity, or `None` if it doesn't exist.
    fn entity_state(&self, entity: &EntityRef) -> Result<Option<EntityState>, AppError>;
    /// One history entry with its changes.
    fn history_entry(&self, seq: Seq) -> Result<Option<HistoryEntry>, AppError>;
    /// The details an entry keeps (an import's report); `None` when it keeps none.
    fn entry_details(&self, seq: Seq) -> Result<Option<EntryDetails>, AppError>;
    /// A page of the book-wide history, newest first, without states (FEAT-HISTORY 8.1).
    fn history_rows(&self, query: &HistoryQuery) -> Result<Vec<HistoryRow>, AppError>;
    /// The number of entries newer than `after` that match `filter` (FEAT-HISTORY 3.6).
    fn history_newer_count(&self, after: Seq, filter: &HistoryFilter) -> Result<u64, AppError>;
    /// The number of entries `compact_before(cutoff, ..)` would remove (FEAT-HISTORY 7.2).
    fn history_count_before(&self, cutoff: Timestamp) -> Result<u64, AppError>;
    /// The lowest remaining sequence number, 0 for an empty history.
    fn history_lowest_seq(&self) -> Result<Seq, AppError>;
    /// One entry as a row, without its changes.
    fn history_row(&self, seq: Seq) -> Result<Option<HistoryRow>, AppError>;
    /// A page of one entry's changes in recorded order, and the number of all of them.
    fn history_changes_page(
        &self,
        seq: Seq,
        offset: u64,
        limit: u32,
    ) -> Result<(u64, Vec<Change>), AppError>;
    /// One entry's changes counted by entity type and kind.
    fn history_change_counts(&self, seq: Seq) -> Result<Vec<ChangeCount>, AppError>;
    /// Whether the entry `seq` changed `entity`.
    fn history_entry_touches(&self, seq: Seq, entity: &EntityRef) -> Result<bool, AppError>;
    /// The newest `limit` entries that touched `entity`, older than `before_seq`, newest
    /// first, each with only that entity's changes.
    fn history_for_page(
        &self,
        entity: &EntityRef,
        before_seq: Option<Seq>,
        limit: u32,
    ) -> Result<Vec<(HistoryRow, Vec<Change>)>, AppError>;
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
    /// Inserts a provider or replaces the one with its id. Providers record no history.
    fn put_price_provider(&self, p: &PriceProvider) -> Result<(), AppError>;
    /// Deletes a provider. Commodities that name it keep the id (a dangling reference).
    fn delete_price_provider(&self, id: PriceProviderId) -> Result<(), AppError>;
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
    /// Whether the book is encrypted at rest (ADR 0010); "Lock book" needs it.
    fn encrypted(&self) -> bool;
    /// The file's format version (DOM-BOOK rule 17).
    fn format_version(&self) -> Result<u32, AppError>;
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

    fn encrypted(&self) -> bool {
        (**self).encrypted()
    }

    fn format_version(&self) -> Result<u32, AppError> {
        (**self).format_version()
    }
}

/// What a file in the books folder is, judged from its header without opening it
/// (DOM-BOOK rule 22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// Not a plain SQLite file, so an encrypted book (or something unreadable).
    Encrypted,
    /// An unencrypted KuduCash book.
    Plain,
    /// A plain SQLite file of another application.
    NotAKuduCashBook,
}

/// Opening, checking and closing book files. `kuducash-storage-sqlite` implements it.
pub trait BookFiles: Send + Sync + 'static {
    type Store: BookStore + 'static;
    /// Opens the book at `path` (DOM-BOOK rule 11).
    fn open(&self, path: &Path, key: Option<BookKey>)
    -> Result<OpenOutcome<Self::Store>, AppError>;
    /// Whether `key` opens this open book. A passphrase is derived with the file's salt.
    fn key_matches(&self, store: &Self::Store, key: BookKey) -> Result<bool, AppError>;
    /// The raw key of an open encrypted book; `None` for an unencrypted one.
    fn raw_key<'a>(&self, store: &'a Self::Store) -> Option<&'a RawKey>;
    fn book_id(&self, store: &Self::Store) -> Result<BookId, AppError>;
    /// Closes the book cleanly (DOM-BOOK rule 21); its key is dropped with it.
    fn close(&self, store: Self::Store) -> Result<(), AppError>;
    /// What the file at `path` is; `None` when no file is there.
    fn probe(&self, path: &Path) -> Result<Option<FileKind>, AppError>;
    /// Creates a new book at `path` (DOM-BOOK rules 8–10); never overwrites a file. A
    /// missing or unwritable folder is `storage.folder_not_writable`, an existing file
    /// `storage.already_exists`.
    fn create(
        &self,
        path: &Path,
        name: BookName,
        default_currency: &str,
        encryption: NewEncryption,
        origin: Origin,
    ) -> Result<Self::Store, AppError>;
    /// Creates a book at `path` holding an imported book (FEAT-IMPORT-GNUCASH 12.2), never
    /// overwriting a file. Everything is written to a temporary file (listed in `pending`
    /// while it exists) in one SQL transaction: the `create_book` entry, then `book`'s
    /// commodities, the settings with `settings_currency`, accounts, transactions, prices
    /// and `book.audit`. The temporary file is then opened like a book and given to
    /// `verify`; only when that returns `Ok` is it renamed to `path`. On any error, or when
    /// `job` is cancelled, nothing is left behind.
    #[allow(clippy::too_many_arguments)]
    fn create_imported(
        &self,
        path: &Path,
        name: BookName,
        settings_currency: CommodityId,
        encryption: NewEncryption,
        origin: Origin,
        book: &ImportWrite<'_>,
        job: &ImportJob,
        pending: &PendingImports,
        verify: &dyn Fn(&dyn StoreRead) -> Result<(), AppError>,
    ) -> Result<Self::Store, AppError>;
    /// Writes a copy of the open book with `target`'s encryption to a new temporary file
    /// in the book's folder (mode 0600) and verifies it: opened with the target key,
    /// `integrity_check`, and the same number of rows in every table (FEAT-BOOK-ENCRYPTION
    /// 7.1). Returns the temporary file. On any failure the temporary file is removed:
    /// `storage.rewrite_cancelled` when `cancel` was set, `storage.rewrite_verify_failed`
    /// when the copy doesn't match.
    fn export_to(
        &self,
        store: &Self::Store,
        target: &NewEncryption,
        cancel: &CancelFlag,
    ) -> Result<PathBuf, AppError>;
    /// Closes the book, renames `temp` over it and opens the result with `key`. If the
    /// rename fails, the original is opened again and returned with the error.
    fn replace(
        &self,
        store: Self::Store,
        temp: &Path,
        key: Option<BookKey>,
    ) -> Result<Self::Store, (Option<Self::Store>, AppError)>;
    /// Bytes available to the user in the file system holding `folder`.
    fn free_space(&self, folder: &Path) -> Result<u64, AppError>;
    /// The size of the open book's files on disk.
    fn file_size(&self, store: &Self::Store) -> Result<u64, AppError>;
    /// The backups KuduCash wrote for this book (DOM-BOOK rule 18), of every reason.
    fn own_backups(&self, store: &Self::Store) -> Result<Vec<PathBuf>, AppError>;
    /// Deletes files; only ever given paths from `own_backups` or temporary files.
    fn delete_files(&self, paths: &[PathBuf]) -> Result<(), AppError>;
    /// Upgrades an older book after the user agreed (DOM-BOOK rule 17) and opens it. The
    /// backup is stamped `planned_at`, the time the user was shown, so its name matches
    /// what they were told. A failed step leaves the book unchanged: `Failed`.
    fn migrate(
        &self,
        path: &Path,
        key: Option<BookKey>,
        origin: Origin,
        planned_at: Timestamp,
    ) -> Result<MigrateOutcome<Self::Store>, AppError>;
}
