//! The import model: what a check found and what an import writes
//! (FEAT-IMPORT-GNUCASH 9, 10, 13). It is importer-neutral; each importer maps its own
//! format onto it. Names and amounts are user data, so `Debug` shows counts only
//! (NFR-SECURITY 9).

use std::fmt;
use std::path::Path;

use jiff::Timestamp;
use jiff::civil::Date;
use kuducash_domain::account::Account;
use kuducash_domain::ids::AccountId;
use kuducash_domain::money::Commodity;
use kuducash_domain::price::Price;
use kuducash_domain::transaction::Transaction;
use rust_decimal::Decimal;

use super::{ForeignFormat, ImportError, ImportJob};
use crate::{Clock, IdSource};

/// A book read from a foreign file and checked: ready to be written. Accounts come
/// parents first.
pub struct ImportedBook {
    pub commodities: Vec<Commodity>,
    pub accounts: Vec<Account>,
    pub transactions: Vec<Transaction>,
    pub prices: Vec<Price>,
    pub expected: ExpectedTotals,
    pub report: ImportReport,
}

impl fmt::Debug for ImportedBook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportedBook")
            .field("commodities", &self.commodities.len())
            .field("accounts", &self.accounts.len())
            .field("transactions", &self.transactions.len())
            .field("prices", &self.prices.len())
            .finish_non_exhaustive()
    }
}

/// What the written book must hold, computed from the foreign file independently of the
/// mapping (FEAT-IMPORT-GNUCASH 12.3): each imported account's own balance, and the
/// number of transactions.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct ExpectedTotals {
    pub balances: Vec<(AccountId, Decimal)>,
    pub transactions: u64,
}

impl fmt::Debug for ExpectedTotals {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExpectedTotals")
            .field("balances", &self.balances.len())
            .field("transactions", &self.transactions)
            .finish()
    }
}

/// The counts step 2 shows (FEAT-IMPORT-GNUCASH 2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportCounts {
    /// Asset, Liability and Equity accounts.
    pub accounts: u64,
    /// Income and Expense accounts.
    pub categories: u64,
    pub transactions: u64,
    pub prices: u64,
    pub securities: u64,
    pub first_date: Option<Date>,
    pub last_date: Option<Date>,
}

/// The import report (glossary: *Import report*, FEAT-IMPORT-GNUCASH 13).
#[derive(Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub file_name: String,
    pub format: ForeignFormat,
    /// Set when the import ran.
    pub imported_at: Option<Timestamp>,
    pub counts: ImportCounts,
    /// The default book name for step 3.
    pub suggested_name: String,
    /// The default main currency for step 3; `None` when the file gives no hint, so the
    /// default of FEAT-BOOK-CREATE applies.
    pub suggested_currency: Option<String>,
    /// Sorted by kind, then item.
    pub adjustments: Vec<Adjustment>,
    /// Kinds with a count above zero, in declaration order.
    pub not_imported: Vec<(NotImportedKind, u64)>,
    pub split_action_as_number: bool,
    pub may_be_open: bool,
    /// The number of accounts whose balance was proved; set when the import ran.
    pub balances_checked: Option<u64>,
}

impl fmt::Debug for ImportReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportReport")
            .field("format", &self.format)
            .field("counts", &self.counts)
            .field("adjustments", &self.adjustments.len())
            .field("not_imported", &self.not_imported)
            .field("balances_checked", &self.balances_checked)
            .finish_non_exhaustive()
    }
}

/// Something stored differently from the foreign file without changing what the book
/// says (FEAT-IMPORT-GNUCASH 9.2).
#[derive(Clone, PartialEq, Eq)]
pub struct Adjustment {
    pub kind: AdjustmentKind,
    pub item: ItemRef,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl fmt::Debug for Adjustment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Adjustment")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// The kinds of adjustment, in the order lists show them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AdjustmentKind {
    NamespaceChanged,
    SymbolChanged,
    SymbolDeduplicated,
    SecurityNameMissing,
    SecurityNameShortened,
    ScaleChanged,
    KindToOther,
    SecondOpeningBalance,
    TradingAccount,
    MovedToTop,
    NameCleaned,
    NameEmpty,
    NameDeduplicated,
    PlaceholderWithSplits,
    TextShortened(TextField),
    EnteredAtMissing,
    ReconcileDateMissing,
    VoidReasonEmpty,
    VoidOriginalsMissing,
    EmptyTransactionSkipped,
    PricesMerged,
    PriceRounded,
    PriceSkipped,
    BankRefShortened,
}

/// A text field with a length limit (FEAT-IMPORT-GNUCASH 5.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TextField {
    AccountName,
    AccountCode,
    AccountDescription,
    TransactionNumber,
    TransactionDescription,
    SplitMemo,
    SplitAction,
}

/// The item an adjustment or problem is about, named the way the user finds it in the
/// foreign program: accounts by their full name there.
#[derive(Clone, PartialEq, Eq)]
pub enum ItemRef {
    Account {
        path: Vec<String>,
    },
    Transaction {
        date: Option<Date>,
        description: String,
    },
    Security {
        namespace: String,
        symbol: String,
    },
    Price {
        commodity: String,
        currency: String,
        date: Date,
    },
    Commodity {
        code: String,
    },
    Book,
}

impl fmt::Debug for ItemRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ItemRef::Account { .. } => "Account",
            ItemRef::Transaction { .. } => "Transaction",
            ItemRef::Security { .. } => "Security",
            ItemRef::Price { .. } => "Price",
            ItemRef::Commodity { .. } => "Commodity",
            ItemRef::Book => "Book",
        })
    }
}

/// Something that blocks the import (FEAT-IMPORT-GNUCASH 9.3). `account` and `amount`
/// locate a transaction problem: the split's account by full name, and an amount with
/// its commodity code.
#[derive(Clone, PartialEq, Eq)]
pub struct Problem {
    pub kind: ProblemKind,
    pub item: ItemRef,
    pub account: Option<Vec<String>>,
    pub amount: Option<(Decimal, String)>,
}

impl fmt::Debug for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Problem")
            .field("kind", &self.kind.code())
            .field("item", &self.item)
            .finish_non_exhaustive()
    }
}

/// The kinds of problem, in the order lists show them.
#[derive(Clone, PartialEq, Eq)]
pub enum ProblemKind {
    UnsupportedCurrencies { codes: Vec<String> },
    Unbalanced { off: Decimal, currency: String },
    Inexact,
    TooManyDigits,
    OppositeSigns,
    AmountDiffersFromValue,
    PostDateOutOfRange,
    CurrencyNotACurrency,
    IncomeExpenseInSecurity,
    MissingReference,
}

impl fmt::Debug for ProblemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl ProblemKind {
    /// The stable name of the kind, used in the API and for grouping.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            ProblemKind::UnsupportedCurrencies { .. } => "unsupported_currencies",
            ProblemKind::Unbalanced { .. } => "unbalanced",
            ProblemKind::Inexact => "inexact",
            ProblemKind::TooManyDigits => "too_many_digits",
            ProblemKind::OppositeSigns => "opposite_signs",
            ProblemKind::AmountDiffersFromValue => "amount_differs_from_value",
            ProblemKind::PostDateOutOfRange => "post_date_out_of_range",
            ProblemKind::CurrencyNotACurrency => "currency_not_a_currency",
            ProblemKind::IncomeExpenseInSecurity => "income_expense_in_security",
            ProblemKind::MissingReference => "missing_reference",
        }
    }

    /// The position of the kind in the declaration order.
    #[must_use]
    pub fn rank(&self) -> u8 {
        match self {
            ProblemKind::UnsupportedCurrencies { .. } => 0,
            ProblemKind::Unbalanced { .. } => 1,
            ProblemKind::Inexact => 2,
            ProblemKind::TooManyDigits => 3,
            ProblemKind::OppositeSigns => 4,
            ProblemKind::AmountDiffersFromValue => 5,
            ProblemKind::PostDateOutOfRange => 6,
            ProblemKind::CurrencyNotACurrency => 7,
            ProblemKind::IncomeExpenseInSecurity => 8,
            ProblemKind::MissingReference => 9,
        }
    }
}

impl AdjustmentKind {
    /// Every kind, in report order.
    pub const ALL: [AdjustmentKind; 30] = [
        AdjustmentKind::NamespaceChanged,
        AdjustmentKind::SymbolChanged,
        AdjustmentKind::SymbolDeduplicated,
        AdjustmentKind::SecurityNameMissing,
        AdjustmentKind::SecurityNameShortened,
        AdjustmentKind::ScaleChanged,
        AdjustmentKind::KindToOther,
        AdjustmentKind::SecondOpeningBalance,
        AdjustmentKind::TradingAccount,
        AdjustmentKind::MovedToTop,
        AdjustmentKind::NameCleaned,
        AdjustmentKind::NameEmpty,
        AdjustmentKind::NameDeduplicated,
        AdjustmentKind::PlaceholderWithSplits,
        AdjustmentKind::TextShortened(TextField::AccountName),
        AdjustmentKind::TextShortened(TextField::AccountCode),
        AdjustmentKind::TextShortened(TextField::AccountDescription),
        AdjustmentKind::TextShortened(TextField::TransactionNumber),
        AdjustmentKind::TextShortened(TextField::TransactionDescription),
        AdjustmentKind::TextShortened(TextField::SplitMemo),
        AdjustmentKind::TextShortened(TextField::SplitAction),
        AdjustmentKind::EnteredAtMissing,
        AdjustmentKind::ReconcileDateMissing,
        AdjustmentKind::VoidReasonEmpty,
        AdjustmentKind::VoidOriginalsMissing,
        AdjustmentKind::EmptyTransactionSkipped,
        AdjustmentKind::PricesMerged,
        AdjustmentKind::PriceRounded,
        AdjustmentKind::PriceSkipped,
        AdjustmentKind::BankRefShortened,
    ];

    /// The kind with this `code`.
    #[must_use]
    pub fn from_code(code: &str) -> Option<AdjustmentKind> {
        AdjustmentKind::ALL.into_iter().find(|k| k.code() == code)
    }

    /// The stable name of the kind, used in the API and for grouping.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            AdjustmentKind::NamespaceChanged => "namespace_changed",
            AdjustmentKind::SymbolChanged => "symbol_changed",
            AdjustmentKind::SymbolDeduplicated => "symbol_deduplicated",
            AdjustmentKind::SecurityNameMissing => "security_name_missing",
            AdjustmentKind::SecurityNameShortened => "security_name_shortened",
            AdjustmentKind::ScaleChanged => "scale_changed",
            AdjustmentKind::KindToOther => "kind_to_other",
            AdjustmentKind::SecondOpeningBalance => "second_opening_balance",
            AdjustmentKind::TradingAccount => "trading_account",
            AdjustmentKind::MovedToTop => "moved_to_top",
            AdjustmentKind::NameCleaned => "name_cleaned",
            AdjustmentKind::NameEmpty => "name_empty",
            AdjustmentKind::NameDeduplicated => "name_deduplicated",
            AdjustmentKind::PlaceholderWithSplits => "placeholder_with_splits",
            AdjustmentKind::TextShortened(TextField::AccountName) => "account_name_shortened",
            AdjustmentKind::TextShortened(TextField::AccountCode) => "account_code_shortened",
            AdjustmentKind::TextShortened(TextField::AccountDescription) => {
                "account_description_shortened"
            }
            AdjustmentKind::TextShortened(TextField::TransactionNumber) => "number_shortened",
            AdjustmentKind::TextShortened(TextField::TransactionDescription) => {
                "description_shortened"
            }
            AdjustmentKind::TextShortened(TextField::SplitMemo) => "memo_shortened",
            AdjustmentKind::TextShortened(TextField::SplitAction) => "action_shortened",
            AdjustmentKind::EnteredAtMissing => "entered_at_missing",
            AdjustmentKind::ReconcileDateMissing => "reconcile_date_missing",
            AdjustmentKind::VoidReasonEmpty => "void_reason_empty",
            AdjustmentKind::VoidOriginalsMissing => "void_originals_missing",
            AdjustmentKind::EmptyTransactionSkipped => "empty_transaction_skipped",
            AdjustmentKind::PricesMerged => "prices_merged",
            AdjustmentKind::PriceRounded => "price_rounded",
            AdjustmentKind::PriceSkipped => "price_skipped",
            AdjustmentKind::BankRefShortened => "bank_ref_shortened",
        }
    }
}

/// GnuCash data KuduCash doesn't model (FEAT-IMPORT-GNUCASH 10), in the order lists show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NotImportedKind {
    Scheduled,
    Budgets,
    Business,
    Lots,
    Links,
    Online,
    AccountOptions,
    QuoteSettings,
    BookOptions,
    ReportSettings,
}

impl NotImportedKind {
    /// Every kind, in report order.
    pub const ALL: [NotImportedKind; 10] = [
        NotImportedKind::Scheduled,
        NotImportedKind::Budgets,
        NotImportedKind::Business,
        NotImportedKind::Lots,
        NotImportedKind::Links,
        NotImportedKind::Online,
        NotImportedKind::AccountOptions,
        NotImportedKind::QuoteSettings,
        NotImportedKind::BookOptions,
        NotImportedKind::ReportSettings,
    ];

    /// The kind with this `code`.
    #[must_use]
    pub fn from_code(code: &str) -> Option<NotImportedKind> {
        NotImportedKind::ALL.into_iter().find(|k| k.code() == code)
    }

    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            NotImportedKind::Scheduled => "scheduled",
            NotImportedKind::Budgets => "budgets",
            NotImportedKind::Business => "business",
            NotImportedKind::Lots => "lots",
            NotImportedKind::Links => "links",
            NotImportedKind::Online => "online",
            NotImportedKind::AccountOptions => "account_options",
            NotImportedKind::QuoteSettings => "quote_settings",
            NotImportedKind::BookOptions => "book_options",
            NotImportedKind::ReportSettings => "report_settings",
        }
    }
}

/// The result of a check (FEAT-IMPORT-GNUCASH 9.1).
#[derive(Debug)]
pub enum CheckOutcome {
    Ready(Box<ImportedBook>),
    Blocked {
        problems: Vec<Problem>,
        report: Box<ImportReport>,
    },
}

impl CheckOutcome {
    #[must_use]
    pub fn report(&self) -> &ImportReport {
        match self {
            CheckOutcome::Ready(book) => &book.report,
            CheckOutcome::Blocked { report, .. } => report,
        }
    }
}

/// Catalog texts an import writes into the book, in the UI language
/// (FEAT-IMPORT-GNUCASH 5.6, 5.7, 6.7). The transport passes them from the UI's catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportTexts {
    /// "Unnamed account".
    pub unnamed_account: String,
    /// "Voided in GnuCash".
    pub voided_in_gnucash: String,
    /// "{field} in GnuCash: {text}".
    pub in_gnucash: String,
    /// The field labels, in `TextField` declaration order. The split labels contain
    /// `{account}`, e.g. "Memo ({account})".
    pub labels: [String; 7],
}

impl ImportTexts {
    /// The English source texts (the catalog's `en`).
    #[must_use]
    pub fn english() -> ImportTexts {
        ImportTexts {
            unnamed_account: "Unnamed account".to_owned(),
            voided_in_gnucash: "Voided in GnuCash".to_owned(),
            in_gnucash: "{field} in GnuCash: {text}".to_owned(),
            labels: [
                "Name".to_owned(),
                "Code".to_owned(),
                "Description".to_owned(),
                "Number".to_owned(),
                "Description".to_owned(),
                "Memo ({account})".to_owned(),
                "Action ({account})".to_owned(),
            ],
        }
    }

    /// The notes line that keeps a shortened text: "{label} in GnuCash: {full}".
    #[must_use]
    pub fn note_line(&self, field: TextField, account: Option<&str>, full: &str) -> String {
        let label = self.labels[field as usize].replace("{account}", account.unwrap_or(""));
        self.in_gnucash
            .replace("{field}", &label)
            .replace("{text}", full)
    }
}

/// What a check needs from its environment.
pub struct ImportEnv<'a> {
    pub clock: &'a dyn Clock,
    pub ids: &'a dyn IdSource,
    pub texts: ImportTexts,
}

/// An importer of foreign books (ADR 0012). Importer crates implement it.
pub trait ForeignBookReader: Send + Sync {
    /// The format of the file at `path`, or `None` when this reader doesn't know it.
    fn identify(&self, path: &Path) -> Result<Option<ForeignFormat>, ImportError>;
    /// Reads and checks the whole file without writing anything (FEAT-IMPORT-GNUCASH 9.1).
    fn check(
        &self,
        path: &Path,
        file_name: &str,
        env: &ImportEnv<'_>,
        job: &ImportJob,
    ) -> Result<CheckOutcome, ImportError>;
}
