//! Accounts, the account tree and balances (DOM-ACCOUNT).

mod model;

pub use model::{Account, AccountClass, AccountKind, AccountName, Statement};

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
}

impl AccountError {
    /// Stable error code (NFR-I18N 7.5).
    pub fn code(&self) -> &'static str {
        match self {
            AccountError::InvalidName => "account.invalid_name",
            AccountError::KindNotAllowed => "account.kind_not_allowed",
            AccountError::CommodityMustBeCurrency => "account.commodity_must_be_currency",
            AccountError::FieldTooLong { .. } => "account.field_too_long",
        }
    }
}
