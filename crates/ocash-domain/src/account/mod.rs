//! Accounts, the account tree and balances (DOM-ACCOUNT).

mod balance;
mod csv_layout;
mod model;
mod tree;

pub use balance::{own_balance, plain_display, total_balance};
pub use csv_layout::{
    AmountForm, CsvDateFormat, CsvEncoding, CsvFileSettings, CsvLayout, CsvLayoutError, CsvMissing,
    CsvRole, CsvSeparator, DecimalSeparator, MAX_CSV_COLUMNS, MAX_CSV_SKIP,
};
pub use model::{Account, AccountClass, AccountKind, AccountName, Statement};
pub use tree::AccountTree;

/// Errors of the account module. Variants carry typed parameters, never sentences.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AccountError {
    #[error("invalid account name")]
    InvalidName,
    #[error("kind not allowed for the class")]
    KindNotAllowed,
    #[error("this kind of account needs a currency")]
    CommodityMustBeCurrency,
    #[error("field too long: {field}")]
    FieldTooLong { field: &'static str },
    #[error("account not found")]
    NotFound,
    #[error("parent account not found")]
    ParentNotFound,
    #[error("class differs from the parent's")]
    ClassMismatch,
    #[error("a sibling has this name")]
    DuplicateName,
    #[error("an account can't be moved below itself")]
    Cycle,
    #[error("class can't change while the account has children")]
    ClassChangeWithChildren,
    #[error("commodity can't change while the account has splits")]
    CommodityChangeWithSplits,
    #[error("an account with splits can't be a placeholder")]
    PlaceholderWithSplits,
    #[error("an account with splits can't be deleted")]
    DeleteWithSplits,
    #[error("an account with children can't be deleted")]
    DeleteWithChildren,
    #[error("an opening balance account exists for this commodity")]
    DuplicateOpeningBalance,
}

impl AccountError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            AccountError::InvalidName => "account.invalid_name",
            AccountError::KindNotAllowed => "account.kind_not_allowed",
            AccountError::CommodityMustBeCurrency => "account.commodity_must_be_currency",
            AccountError::FieldTooLong { .. } => "account.field_too_long",
            AccountError::NotFound => "account.not_found",
            AccountError::ParentNotFound => "account.parent_not_found",
            AccountError::ClassMismatch => "account.class_mismatch",
            AccountError::DuplicateName => "account.duplicate_name",
            AccountError::Cycle => "account.cycle",
            AccountError::ClassChangeWithChildren => "account.class_change_with_children",
            AccountError::CommodityChangeWithSplits => "account.commodity_change_with_splits",
            AccountError::PlaceholderWithSplits => "account.placeholder_with_splits",
            AccountError::DeleteWithSplits => "account.delete_with_splits",
            AccountError::DeleteWithChildren => "account.delete_with_children",
            AccountError::DuplicateOpeningBalance => "account.duplicate_opening_balance",
        }
    }
}
