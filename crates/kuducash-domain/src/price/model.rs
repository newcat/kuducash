use std::collections::HashMap;
use std::fmt;

use jiff::Timestamp;
use jiff::civil::Date;
use rust_decimal::Decimal;

use super::{PriceError, TransactionPrice};
use crate::ids::{CommodityId, PriceId, TransactionId};
use crate::money::{Commodity, significant_digits};
use crate::transaction::{FIRST_POST_DATE, LAST_POST_DATE, Transaction};

/// Where a price came from (DOM-PRICE rule 1).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum PriceSource {
    User,
    Transaction,
    Import,
    Online,
}

/// One unit of `commodity` is worth `value` units of `currency` on `date`.
#[derive(Clone, PartialEq, Eq)]
pub struct Price {
    pub id: PriceId,
    pub commodity: CommodityId,
    pub currency: CommodityId,
    pub date: Date,
    pub value: Decimal,
    pub source: PriceSource,
    pub transaction: Option<TransactionId>,
    pub entered_at: Timestamp,
}

impl Price {
    /// The stored form of a price derived from `txn` (DOM-PRICE rules 4 and 5).
    ///
    /// `entered_at` is the transaction's: rule 9.5 orders same-date transaction prices by
    /// the transaction's canonical order, and with equal dates that is
    /// (`entered_at`, transaction id), which never changes on edit.
    #[must_use]
    pub fn from_transaction(id: PriceId, txn: &Transaction, tp: &TransactionPrice) -> Price {
        Price {
            id,
            commodity: tp.commodity,
            currency: tp.currency,
            date: tp.date,
            value: tp.value,
            source: PriceSource::Transaction,
            transaction: Some(txn.id),
            entered_at: txn.entered_at,
        }
    }
}

impl fmt::Debug for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Price")
            .field("id", &self.id)
            .field("commodity", &self.commodity)
            .field("currency", &self.currency)
            .field("date", &self.date)
            .field("value", &"[redacted]")
            .field("source", &self.source)
            .field("transaction", &self.transaction)
            .field("entered_at", &self.entered_at)
            .finish()
    }
}

/// Checks the rules of DOM-PRICE rule 1 and AC14, returning every violation.
pub fn validate_price(
    price: &Price,
    commodities: &HashMap<CommodityId, Commodity>,
) -> Result<(), Vec<PriceError>> {
    let mut errors = Vec::new();
    if price.value <= Decimal::ZERO {
        errors.push(PriceError::NotPositive);
    }
    if significant_digits(price.value.normalize()) > crate::money::MAX_DIGITS {
        errors.push(PriceError::TooManyDigits);
    }
    if price.commodity == price.currency {
        errors.push(PriceError::SameCommodity);
    }
    let currency = commodities.get(&price.currency);
    if commodities.get(&price.commodity).is_none() || currency.is_none() {
        errors.push(PriceError::UnknownCommodity);
    }
    if currency.is_some_and(|c| !c.is_currency()) {
        errors.push(PriceError::CurrencyNotACurrency);
    }
    if !(FIRST_POST_DATE..=LAST_POST_DATE).contains(&price.date) {
        errors.push(PriceError::DateOutOfRange);
    }
    if (price.source == PriceSource::Transaction) != price.transaction.is_some() {
        errors.push(PriceError::TransactionLink);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
