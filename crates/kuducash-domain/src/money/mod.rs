//! Money, commodities, rounding and the canonical text form (DOM-MONEY).

mod canonical;
mod commodity;
mod iso4217;
#[allow(clippy::module_inception)]
mod money;
mod rounding;
mod scale;

pub(crate) use canonical::canonical_digits;
pub use canonical::{format_amount, format_price, parse_amount, parse_price, significant_digits};
pub use commodity::{Commodity, Namespace, check_unique};
pub use iso4217::{ISO_CURRENCIES, IsoCurrency, iso_currency};
pub use money::Money;
pub(crate) use money::exact_add;
pub use rounding::{RoundingRule, round, round_significant};
pub use scale::Scale;

use crate::ids::TransactionId;

/// The largest number of significant digits an amount may have (DOM-MONEY 7).
pub(crate) const MAX_DIGITS: u32 = 28;

/// Errors of the money module. Variants carry typed parameters, never sentences.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MoneyError {
    #[error("scale must be between 0 and 18")]
    InvalidScale,
    #[error("text is not in canonical form")]
    NotCanonical,
    #[error("value has more decimal places than the scale allows ({max})")]
    ScaleExceeded { max: u8 },
    #[error("not an ISO 4217 currency")]
    UnknownCurrency,
    #[error("invalid namespace")]
    InvalidNamespace,
    #[error("invalid symbol")]
    InvalidSymbol,
    #[error("invalid name")]
    InvalidName,
    #[error("currency scales follow ISO 4217")]
    CurrencyScaleFixed,
    #[error("stored amounts don't fit the smaller scale")]
    ScaleDecreaseBlocked { transactions: Vec<TransactionId> },
    #[error("a commodity with this namespace and symbol exists")]
    DuplicateCommodity,
    #[error("commodities differ")]
    CommodityMismatch,
    #[error("more than 28 significant digits")]
    Overflow,
}

impl MoneyError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            MoneyError::InvalidScale => "money.invalid_scale",
            MoneyError::NotCanonical => "money.not_canonical",
            MoneyError::ScaleExceeded { .. } => "money.scale_exceeded",
            MoneyError::UnknownCurrency => "money.unknown_currency",
            MoneyError::InvalidNamespace => "money.invalid_namespace",
            MoneyError::InvalidSymbol => "money.invalid_symbol",
            MoneyError::InvalidName => "money.invalid_name",
            MoneyError::CurrencyScaleFixed => "money.currency_scale_fixed",
            MoneyError::ScaleDecreaseBlocked { .. } => "money.scale_decrease_blocked",
            MoneyError::DuplicateCommodity => "money.duplicate_commodity",
            MoneyError::CommodityMismatch => "money.commodity_mismatch",
            MoneyError::Overflow => "money.overflow",
        }
    }
}
