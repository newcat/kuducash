//! Errors of the application layer. They carry stable codes and never user data
//! (NFR-SECURITY 9).

use kuducash_domain::account::AccountError;
use kuducash_domain::book::BookError;
use kuducash_domain::ids::AccountId;
use kuducash_domain::money::MoneyError;
use kuducash_domain::price::PriceError;
use kuducash_domain::price_provider::ProviderError;
use kuducash_domain::transaction::TransactionError;

use crate::history::EntityType;

/// An error of a command or query.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The storage layer failed; `code` is its stable error code.
    #[error("storage error ({code})")]
    Store { code: &'static str },
    #[error("the system's random source failed")]
    RandomSource,
    /// A transaction breaks invariants; every violation is listed (DOM-TRANSACTION-AC16).
    #[error("the transaction is invalid")]
    Transaction(Vec<TransactionError>),
    #[error("the price is invalid")]
    Price(Vec<PriceError>),
    #[error("the {entity:?} doesn't exist")]
    NotFound { entity: EntityType },
    /// The backup before shortening the history couldn't be written; nothing was removed
    /// (FEAT-HISTORY 7.6).
    #[error("the backup couldn't be written")]
    BackupFailed,
    /// A history entry that was never recorded or was removed by shortening.
    #[error("the history entry doesn't exist")]
    EntryNotFound,
    /// An edited split names an id that isn't one of the transaction's splits.
    #[error("the split doesn't belong to this transaction")]
    UnknownSplit,
    /// Item `index` of a batch failed; nothing of the batch was stored.
    #[error("item {index} of the batch failed")]
    Batch { index: usize, error: Box<AppError> },
    #[error("there is nothing to undo")]
    NothingToUndo,
    #[error("there is nothing to redo")]
    NothingToRedo,
    /// The book doesn't match what the history says it should be, so undo or redo would
    /// overwrite something it doesn't know about (DOM-HISTORY rule 8).
    #[error("the book doesn't match its history")]
    HistoryMismatch,
    #[error(transparent)]
    Account(#[from] AccountError),
    #[error(transparent)]
    Book(#[from] BookError),
    #[error(transparent)]
    Money(#[from] MoneyError),
    /// Something still refers to the commodity (DOM-MONEY rule 5).
    #[error("the commodity is in use")]
    CommodityInUse,
    /// A security with neither an ISIN nor a symbol (FEAT-COMMODITIES 2.2).
    #[error("a security needs an ISIN or a symbol")]
    SecurityNeedsCode,
    /// `CURRENCY` as a security's exchange (FEAT-COMMODITIES 2.3).
    #[error("the exchange name is reserved for currencies")]
    ReservedExchange,
    /// An account's last or pending statement balance wouldn't fit fewer decimal places
    /// (DOM-MONEY rule 4); `account` names it by id, because names are user data.
    #[error("an account's statement balance needs more decimal places")]
    StatementNeedsPlaces { account: AccountId },
    /// A security to delete has another number of prices than the user agreed to delete
    /// (FEAT-COMMODITIES 6.5); `count` is the number now.
    #[error("the number of prices changed")]
    PriceCountChanged { count: u64 },
    /// Currencies are built in and can't be edited (FEAT-COMMODITIES 4).
    #[error("only a security can be changed")]
    NotASecurity,
    /// Transaction prices change only with their transaction (DOM-PRICE rule 5).
    #[error("a transaction price can't be changed directly")]
    DerivedPrice,
    /// A price dated after the day the caller named (FEAT-PRICES 5.1).
    #[error("a price can't be dated in the future")]
    FuturePrice,
    /// Only `User` and `Import` prices can be edited (FEAT-PRICES 4.3).
    #[error("this price can't be edited")]
    PriceNotEditable,
    /// Reconciled splits change only during reconciliation (FEAT-REGISTER 10.9).
    #[error("a reconciled split can't be marked cleared or not cleared")]
    ReconciledNotToggled,
    /// A page size of 0 or above the limit (NFR-PERFORMANCE 3.1).
    #[error("the page size must be between 1 and 500")]
    PageSize,
    /// Compacting up to a date after today would remove the compaction's own entry.
    #[error("the history can't be compacted up to a future date")]
    CompactionInFuture,
    /// The book behind a handle was closed or locked.
    #[error("the book is closed")]
    BookClosed,
    /// A setup-flow category slug that isn't in the chosen template (FEAT-BOOK-CREATE 3).
    #[error("the category isn't part of the template")]
    UnknownCategory,
    /// A setup-flow category whose parent wasn't chosen.
    #[error("the category's parent wasn't chosen")]
    ParentMissing,
    /// A setup-flow account row that isn't an Asset or Liability account.
    #[error("only Asset and Liability accounts are set up with balances")]
    NotAnAccountType,
    /// The passphrase or recovery key doesn't open this book.
    #[error("the key doesn't match the book")]
    WrongKey,
    /// The book is being rewritten; it can be read but not changed (FEAT-BOOK-ENCRYPTION 7.1).
    #[error("the book is busy")]
    BookBusy,
    /// The rewrite is already replacing the file and can't stop any more.
    #[error("the rewrite can't be cancelled any more")]
    RewriteNotCancellable,
    /// The book's folder lacks `missing` bytes for the rewritten copy.
    #[error("not enough free disk space")]
    NotEnoughSpace { missing: u64 },
    #[error("the book is already protected")]
    AlreadyProtected,
    #[error("the book isn't protected")]
    NotProtected,
    /// A file name that isn't a single `.kuducash` file inside the books folder.
    #[error("the file name isn't a book in the books folder")]
    BadFileName,
    /// A starting balance for an account that doesn't hold a currency (M6b plan, decision 2).
    #[error("a starting balance needs an account in a currency")]
    StartingBalanceNeedsCurrency,
    /// A starting balance for an account that isn't an Asset or Liability (FEAT-ACCOUNTS 2.1).
    #[error("only Asset and Liability accounts have starting balances")]
    StartingBalanceNotAllowed,
    /// A new starting balance of zero: there is nothing to create (FEAT-ACCOUNTS 4.3).
    #[error("a starting balance of zero creates nothing")]
    StartingBalanceZero,
    /// Opening-balance accounts are created only by KuduCash (FEAT-ACCOUNTS 1.2).
    #[error("this kind of account is reserved")]
    KindReserved,
    /// The transaction isn't this account's starting balance.
    #[error("not a starting-balance transaction of this account")]
    NotAStartingBalance,
    /// Deleting an account with transactions or sub-accounts needs a place for them
    /// (FEAT-ACCOUNTS 7.2).
    #[error("the account's transactions or sub-accounts need a target")]
    DeleteNeedsTarget,
    /// A target that `account_targets` doesn't offer.
    #[error("the target can't take the account's transactions or sub-accounts")]
    InvalidTarget,
    /// An opening-balance account with transactions (FEAT-ACCOUNTS 7.5).
    #[error("the starting balances account still has transactions")]
    OpeningBalanceInUse,
    /// A sub-account moved by a delete collides with a name at its new place; `child`
    /// names it by id, because names are user data.
    #[error("a moved sub-account's name is taken at the target")]
    ChildNameTaken { child: AccountId },
    /// The entry's lines don't add up to its total (FEAT-REGISTER 7.4). The remainder is
    /// financial data and stays out of the error; the UI shows its own preview of it.
    #[error("the lines don't add up to the total")]
    Unassigned,
    /// The entry form's account has no split in the transaction.
    #[error("the account has no split in the transaction")]
    NotInTransaction,
    /// The account can't be reconciled (FEAT-RECONCILE 1.1).
    #[error("this account can't be reconciled")]
    NotReconcilable,
    /// The account has no reconciliation in progress (FEAT-RECONCILE 6).
    #[error("the account has no pending statement")]
    NoPendingStatement,
    /// An adjustment with no difference to book (FEAT-RECONCILE 5.3).
    #[error("the reconciliation is already balanced")]
    ReconcileBalanced,
    /// Finish with a difference that isn't zero (FEAT-RECONCILE 6.1).
    #[error("the difference must be zero to finish")]
    ReconcileNotBalanced,
    /// An adjustment for a difference other than the one now (FEAT-RECONCILE 5.3): a tick
    /// changed it after the dialog showed it.
    #[error("the difference changed since it was shown")]
    ReconcileDifferenceChanged,
    /// A foreign book couldn't be imported (FEAT-IMPORT-GNUCASH 3.2, 2.6).
    #[error(transparent)]
    Import(#[from] crate::import::ImportError),
    /// The written book didn't match the file, so it was removed (FEAT-IMPORT-GNUCASH 12.3).
    #[error("the imported book doesn't match the file")]
    ImportMismatch(Box<crate::import::ImportMismatch>),
    /// Statements can't be imported into this account (FEAT-IMPORT-BANK 1.3).
    #[error("statements can't be imported into this account")]
    NotEligibleForStatement,
    /// "Use the bank's" for a reconciled match (FEAT-IMPORT-BANK 6.8).
    #[error("a reconciled transaction can't take the bank's details")]
    UseBankRefused,
    /// The book changed since the statement was matched in a way that affects these lines
    /// (FEAT-IMPORT-BANK 7.4).
    #[error("the book changed while the statement was reviewed")]
    StatementChanged {
        lines: Vec<crate::statement::LineId>,
    },
    #[error(transparent)]
    Provider(#[from] ProviderError),
    /// No price provider has this id (DOM-PRICE-PROVIDER).
    #[error("the price provider doesn't exist")]
    ProviderNotFound,
    /// A lookup names a price provider that doesn't exist (DOM-PRICE-PROVIDER 3).
    #[error("the price provider doesn't exist")]
    LookupProviderMissing,
    /// This process has no price environment, so providers can't be approved or run.
    #[error("prices from providers aren't available")]
    PricesUnavailable,
    /// `fetch_price` for a commodity without a provider: the UI only asks for rows that
    /// have one (DOM-PRICE-PROVIDER 2).
    #[error("the commodity has no price lookup")]
    NoPriceLookup,
    /// A price run was cancelled, or its book closed, before it had a result
    /// (DOM-PRICE-PROVIDER 4.4).
    #[error("the price run was cancelled")]
    RunCancelled,
    /// A run id that is already running for the same caller.
    #[error("a price run with this id is already running")]
    DuplicateRun,
    /// A request that names neither or both of two alternatives.
    #[error("the request is invalid")]
    InvalidRequest { code: &'static str },
}

impl AppError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Store { code } => code,
            AppError::RandomSource => "app.random_source",
            AppError::Transaction(_) => "transaction.invalid",
            AppError::Price(_) => "price.invalid",
            AppError::NotFound { .. } | AppError::EntryNotFound => "app.not_found",
            AppError::BackupFailed => "app.backup_failed",
            AppError::UnknownSplit => "app.unknown_split",
            AppError::Batch { .. } => "app.batch",
            AppError::NothingToUndo => "app.nothing_to_undo",
            AppError::NothingToRedo => "app.nothing_to_redo",
            AppError::HistoryMismatch => "app.history_mismatch",
            AppError::Account(e) => e.code(),
            AppError::Book(e) => e.code(),
            AppError::Money(e) => e.code(),
            AppError::CommodityInUse => "app.commodity_in_use",
            AppError::SecurityNeedsCode => "security.isin_or_symbol_required",
            AppError::ReservedExchange => "security.reserved_exchange",
            AppError::StatementNeedsPlaces { .. } => "security.statement_needs_places",
            AppError::PriceCountChanged { .. } => "security.price_count_changed",
            AppError::NotASecurity => "security.not_a_security",
            AppError::DerivedPrice => "app.derived_price",
            AppError::FuturePrice => "price.future_date",
            AppError::PriceNotEditable => "price.not_editable",
            AppError::PageSize => "app.page_size",
            AppError::ReconciledNotToggled => "transaction.reconciled_not_toggled",
            AppError::CompactionInFuture => "app.compaction_in_future",
            AppError::BookClosed => "app.book_closed",
            AppError::BadFileName => "web.bad_file_name",
            AppError::UnknownCategory => "setup.unknown_category",
            AppError::ParentMissing => "setup.parent_missing",
            AppError::NotAnAccountType => "setup.not_an_account_type",
            AppError::WrongKey => "app.wrong_key",
            AppError::BookBusy => "app.book_busy",
            AppError::RewriteNotCancellable => "app.rewrite_not_cancellable",
            AppError::NotEnoughSpace { .. } => "app.not_enough_space",
            AppError::AlreadyProtected => "app.already_protected",
            AppError::NotProtected => "app.not_protected",
            AppError::StartingBalanceNeedsCurrency => "account.starting_balance_needs_currency",
            AppError::StartingBalanceNotAllowed => "account.starting_balance_not_allowed",
            AppError::StartingBalanceZero => "account.starting_balance_zero",
            AppError::KindReserved => "account.kind_reserved",
            AppError::NotAStartingBalance => "account.not_a_starting_balance",
            AppError::DeleteNeedsTarget => "account.delete_needs_target",
            AppError::InvalidTarget => "account.invalid_target",
            AppError::OpeningBalanceInUse => "account.opening_balance_in_use",
            AppError::ChildNameTaken { .. } => "account.duplicate_name",
            AppError::Unassigned => "entry.unassigned",
            AppError::NotInTransaction => "entry.account_not_in_transaction",
            AppError::NotReconcilable => "reconcile.not_available",
            AppError::NoPendingStatement => "reconcile.no_pending",
            AppError::ReconcileBalanced => "reconcile.balanced",
            AppError::ReconcileNotBalanced => "reconcile.not_balanced",
            AppError::ReconcileDifferenceChanged => "reconcile.difference_changed",
            AppError::Import(e) => e.code(),
            AppError::ImportMismatch(_) => "import.mismatch",
            AppError::NotEligibleForStatement => "import.account_not_eligible",
            AppError::UseBankRefused => "import.use_bank_refused",
            AppError::StatementChanged { .. } => "import.statement_changed",
            AppError::Provider(e) => e.code(),
            AppError::ProviderNotFound => "provider.not_found",
            AppError::LookupProviderMissing => "provider.lookup_provider_missing",
            AppError::PricesUnavailable => "provider.unavailable",
            AppError::NoPriceLookup => "price_run.no_lookup",
            AppError::RunCancelled => "price_run.cancelled",
            AppError::DuplicateRun => "price_run.duplicate_id",
            AppError::InvalidRequest { code } => code,
        }
    }
}
