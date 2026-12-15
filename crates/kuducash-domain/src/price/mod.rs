//! The price database and valuation (DOM-PRICE).

mod derive;
mod flows;
mod lookup;
mod model;
mod valuation;

pub use derive::{TransactionPrice, transaction_prices};
pub use flows::FlowItem;
pub use lookup::{PriceLookup, PriceTable, PriceUse, Rate, source_rank};
pub use model::{Price, PriceSource, validate_price};
pub use valuation::{AggregateValuation, Valuation, ValuationStatus};

/// Prices and rates keep 16 significant digits (DOM-PRICE rules 4, 8 and 10).
pub const PRICE_DIGITS: u32 = 16;

/// Errors of the price module. Variants carry no values (NFR-SECURITY 9).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PriceError {
    #[error("a price must be greater than zero")]
    NotPositive,
    #[error("commodity and currency must differ")]
    SameCommodity,
    #[error("the currency must be a currency")]
    CurrencyNotACurrency,
    #[error("unknown commodity")]
    UnknownCommodity,
    #[error("date out of range")]
    DateOutOfRange,
    #[error("more than 28 significant digits")]
    TooManyDigits,
    #[error("a transaction link is required exactly for transaction prices")]
    TransactionLink,
    #[error("unknown account")]
    UnknownAccount,
    #[error("result out of range")]
    Overflow,
}

impl PriceError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            PriceError::NotPositive => "price.not_positive",
            PriceError::SameCommodity => "price.same_commodity",
            PriceError::CurrencyNotACurrency => "price.currency_not_a_currency",
            PriceError::UnknownCommodity => "price.unknown_commodity",
            PriceError::DateOutOfRange => "price.date_out_of_range",
            PriceError::TooManyDigits => "price.too_many_digits",
            PriceError::TransactionLink => "price.transaction_link",
            PriceError::UnknownAccount => "price.unknown_account",
            PriceError::Overflow => "price.overflow",
        }
    }
}
