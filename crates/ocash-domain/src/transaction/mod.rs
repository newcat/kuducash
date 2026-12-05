//! Transactions, splits and their invariants (DOM-TRANSACTION).

use std::fmt;

use rust_decimal::Decimal;

mod model;
mod validate;

pub use model::{ReconcileState, Split, SplitOriginal, Transaction, VoidRecord};
pub use validate::{Catalog, TransactionContext, validate};

/// Errors of the transaction module. `split` is the index of the split in the
/// transaction. Variants carry typed parameters, never sentences.
#[derive(Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransactionError {
    #[error("a transaction needs at least two splits")]
    TooFewSplits,
    #[error("the split values don't sum to zero")]
    Unbalanced { imbalance: Decimal },
    #[error("the transaction currency isn't a currency")]
    CurrencyNotACurrency,
    #[error("unknown commodity")]
    UnknownCommodity,
    #[error("split {split}: unknown account")]
    UnknownAccount { split: usize },
    #[error("split {split}: placeholder account")]
    PlaceholderAccount { split: usize },
    #[error("split {split}: amount differs from value in the transaction currency")]
    AmountNotEqualValue { split: usize },
    #[error("split {split}: value and amount have different signs")]
    InconsistentSigns { split: usize },
    #[error("split {split}: value has too many decimal places or digits")]
    ValuePrecision { split: usize },
    #[error("split {split}: amount has too many decimal places or digits")]
    AmountPrecision { split: usize },
    #[error("the sum of the split values exceeds 28 significant digits")]
    Overflow,
    #[error("post date out of range")]
    PostDateOutOfRange,
    #[error("field too long: {field}")]
    FieldTooLong { field: &'static str },
}

impl TransactionError {
    /// Stable error code (NFR-I18N 7.5).
    pub fn code(&self) -> &'static str {
        match self {
            TransactionError::TooFewSplits => "transaction.too_few_splits",
            TransactionError::Unbalanced { .. } => "transaction.unbalanced",
            TransactionError::CurrencyNotACurrency => "transaction.currency_not_a_currency",
            TransactionError::UnknownCommodity => "transaction.unknown_commodity",
            TransactionError::UnknownAccount { .. } => "transaction.unknown_account",
            TransactionError::PlaceholderAccount { .. } => "transaction.placeholder_account",
            TransactionError::AmountNotEqualValue { .. } => "transaction.amount_not_equal_value",
            TransactionError::InconsistentSigns { .. } => "transaction.inconsistent_signs",
            TransactionError::ValuePrecision { .. } => "transaction.value_precision",
            TransactionError::AmountPrecision { .. } => "transaction.amount_precision",
            TransactionError::Overflow => "transaction.overflow",
            TransactionError::PostDateOutOfRange => "transaction.post_date_out_of_range",
            TransactionError::FieldTooLong { .. } => "transaction.field_too_long",
        }
    }
}

/// Prints the code and the non-financial parameters; the imbalance is redacted
/// (NFR-SECURITY 9.3).
impl fmt::Debug for TransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransactionError::Unbalanced { .. } => {
                f.write_str("Unbalanced { imbalance: [redacted] }")
            }
            TransactionError::UnknownAccount { split }
            | TransactionError::PlaceholderAccount { split }
            | TransactionError::AmountNotEqualValue { split }
            | TransactionError::InconsistentSigns { split }
            | TransactionError::ValuePrecision { split }
            | TransactionError::AmountPrecision { split } => {
                write!(f, "{} {{ split: {split} }}", self.code())
            }
            TransactionError::FieldTooLong { field } => {
                write!(f, "{} {{ field: {field} }}", self.code())
            }
            _ => f.write_str(self.code()),
        }
    }
}
