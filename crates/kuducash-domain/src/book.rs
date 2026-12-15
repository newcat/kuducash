//! Book identity and book settings (DOM-BOOK rules 1–3).

use std::collections::HashMap;
use std::fmt;

use crate::ids::CommodityId;
use crate::money::Commodity;
use crate::text::check_name;

/// A book-level rule violation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BookError {
    #[error("invalid book name")]
    InvalidName,
    #[error("invalid fiscal year start")]
    InvalidFiscalYearStart,
    #[error("stale-price threshold out of range")]
    ThresholdOutOfRange,
    #[error("unknown commodity")]
    UnknownCommodity,
    #[error("the default currency must be a currency")]
    DefaultCurrencyNotACurrency,
}

impl BookError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            BookError::InvalidName => "book.invalid_name",
            BookError::InvalidFiscalYearStart => "book.invalid_fiscal_year_start",
            BookError::ThresholdOutOfRange => "book.threshold_out_of_range",
            BookError::UnknownCommodity => "book.unknown_commodity",
            BookError::DefaultCurrencyNotACurrency => "book.default_currency_not_a_currency",
        }
    }
}

/// A validated book name: trimmed, 1–200 code points, no control characters.
#[derive(Clone, PartialEq, Eq)]
pub struct BookName(String);

impl BookName {
    pub fn parse(text: &str) -> Result<BookName, BookError> {
        check_name(text).map(BookName).ok_or(BookError::InvalidName)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for BookName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BookName([redacted])")
    }
}

/// Days per month in a non-leap year, so `02-29` is never a valid start.
const DAYS_IN_MONTH: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// The first day of the fiscal year, as month and day (`MM-DD`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct FiscalYearStart {
    month: u8,
    day: u8,
}

impl FiscalYearStart {
    /// Parses exactly `MM-DD`; February 29 is rejected (DOM-BOOK rule 2).
    pub fn parse(text: &str) -> Result<FiscalYearStart, BookError> {
        let bytes = text.as_bytes();
        let shape_ok = bytes.len() == 5
            && bytes[2] == b'-'
            && [0, 1, 3, 4].iter().all(|&i| bytes[i].is_ascii_digit());
        if !shape_ok {
            return Err(BookError::InvalidFiscalYearStart);
        }
        let month = (bytes[0] - b'0') * 10 + (bytes[1] - b'0');
        let day = (bytes[3] - b'0') * 10 + (bytes[4] - b'0');
        let valid =
            (1..=12).contains(&month) && (1..=DAYS_IN_MONTH[usize::from(month - 1)]).contains(&day);
        if valid {
            Ok(FiscalYearStart { month, day })
        } else {
            Err(BookError::InvalidFiscalYearStart)
        }
    }

    #[must_use]
    pub fn month(&self) -> u8 {
        self.month
    }

    #[must_use]
    pub fn day(&self) -> u8 {
        self.day
    }
}

impl Default for FiscalYearStart {
    fn default() -> Self {
        FiscalYearStart { month: 1, day: 1 }
    }
}

impl fmt::Display for FiscalYearStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}-{:02}", self.month, self.day)
    }
}

/// How a price is chosen for a date (DOM-PRICE rule 6).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum PricePolicy {
    #[default]
    NearestInTime,
    LatestOnOrBefore,
}

/// The largest allowed stale-price threshold in days.
const MAX_THRESHOLD_DAYS: u16 = 3650;

/// How far a price may lie from the valuation date before the result is stale
/// (DOM-PRICE rule 11).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct StaleThresholds {
    securities_days: u16,
    currencies_days: u16,
}

impl StaleThresholds {
    pub fn new(securities_days: u16, currencies_days: u16) -> Result<StaleThresholds, BookError> {
        if securities_days > MAX_THRESHOLD_DAYS || currencies_days > MAX_THRESHOLD_DAYS {
            return Err(BookError::ThresholdOutOfRange);
        }
        Ok(StaleThresholds {
            securities_days,
            currencies_days,
        })
    }

    #[must_use]
    pub fn securities_days(&self) -> u16 {
        self.securities_days
    }

    #[must_use]
    pub fn currencies_days(&self) -> u16 {
        self.currencies_days
    }
}

impl Default for StaleThresholds {
    fn default() -> Self {
        StaleThresholds {
            securities_days: 7,
            currencies_days: 3,
        }
    }
}

/// The settings stored in the book (DOM-BOOK rule 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookSettings {
    pub default_currency: CommodityId,
    pub fiscal_year_start: FiscalYearStart,
    pub price_policy: PricePolicy,
    pub stale: StaleThresholds,
}

impl BookSettings {
    /// The defaults of DOM-BOOK rule 2 for the given default currency.
    #[must_use]
    pub fn new(default_currency: CommodityId) -> BookSettings {
        BookSettings {
            default_currency,
            fiscal_year_start: FiscalYearStart::default(),
            price_policy: PricePolicy::default(),
            stale: StaleThresholds::default(),
        }
    }

    /// The default currency must be a known commodity in the `CURRENCY` namespace.
    pub fn validate(&self, commodities: &HashMap<CommodityId, Commodity>) -> Result<(), BookError> {
        match commodities.get(&self.default_currency) {
            None => Err(BookError::UnknownCommodity),
            Some(c) if !c.is_currency() => Err(BookError::DefaultCurrencyNotACurrency),
            Some(_) => Ok(()),
        }
    }
}
