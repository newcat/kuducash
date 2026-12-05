//! Money, commodities, rounding and the canonical text form (DOM-MONEY).

mod canonical;
mod rounding;
mod scale;

pub use canonical::{format_amount, format_price, parse_amount, parse_price, significant_digits};
pub use rounding::{RoundingRule, round};
pub use scale::Scale;

/// Errors of the money module. Variants carry typed parameters, never sentences.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MoneyError {
    #[error("scale must be between 0 and 18")]
    InvalidScale,
    #[error("text is not in canonical form")]
    NotCanonical,
    #[error("value has more decimal places than the scale allows ({max})")]
    ScaleExceeded { max: u8 },
}

impl MoneyError {
    /// Stable error code (NFR-I18N 7.5).
    pub fn code(&self) -> &'static str {
        match self {
            MoneyError::InvalidScale => "money.invalid_scale",
            MoneyError::NotCanonical => "money.not_canonical",
            MoneyError::ScaleExceeded { .. } => "money.scale_exceeded",
        }
    }
}
