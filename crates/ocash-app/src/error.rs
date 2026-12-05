//! Errors of the application layer. They carry stable codes and never user data
//! (NFR-SECURITY 9).

use ocash_domain::price::PriceError;
use ocash_domain::transaction::TransactionError;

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
    /// An edited split names an id that isn't one of the transaction's splits.
    #[error("the split doesn't belong to this transaction")]
    UnknownSplit,
    /// Item `index` of a batch failed; nothing of the batch was stored.
    #[error("item {index} of the batch failed")]
    Batch { index: usize, error: Box<AppError> },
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
            AppError::NotFound { .. } => "app.not_found",
            AppError::UnknownSplit => "app.unknown_split",
            AppError::Batch { .. } => "app.batch",
        }
    }
}
