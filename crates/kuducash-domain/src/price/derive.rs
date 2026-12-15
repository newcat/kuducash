use std::collections::BTreeMap;
use std::fmt;

use jiff::civil::Date;
use rust_decimal::Decimal;

use super::{PRICE_DIGITS, PriceError};
use crate::ids::CommodityId;
use crate::money::{RoundingRule, exact_add, round_significant};
use crate::transaction::{Transaction, TransactionContext};

/// A price implied by a transaction, before it gets an id (DOM-PRICE rule 4).
#[derive(Clone, PartialEq, Eq)]
pub struct TransactionPrice {
    pub commodity: CommodityId,
    pub currency: CommodityId,
    pub date: Date,
    pub value: Decimal,
}

impl fmt::Debug for TransactionPrice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransactionPrice")
            .field("commodity", &self.commodity)
            .field("currency", &self.currency)
            .field("date", &self.date)
            .field("value", &"[redacted]")
            .finish()
    }
}

/// The prices `txn` records: one per commodity other than the transaction currency that
/// has splits with a non-zero value and a non-zero amount, `|Σ value| / |Σ amount|` over
/// those splits, rounded `HalfEven` to 16 significant digits. Sorted by commodity id.
///
/// When the sums cancel out (e.g. shares moved between two accounts of the same
/// commodity), there is no meaningful rate and no price is recorded.
pub fn transaction_prices(
    txn: &Transaction,
    ctx: &impl TransactionContext,
) -> Result<Vec<TransactionPrice>, PriceError> {
    let mut sums: BTreeMap<CommodityId, (Decimal, Decimal)> = BTreeMap::new();
    for split in &txn.splits {
        let account = ctx
            .account(split.account)
            .ok_or(PriceError::UnknownAccount)?;
        let commodity = account.commodity;
        if commodity == txn.currency || split.value.is_zero() || split.amount.is_zero() {
            continue;
        }
        let entry = sums
            .entry(commodity)
            .or_insert((Decimal::ZERO, Decimal::ZERO));
        entry.0 = exact_add(entry.0, split.value).map_err(|_| PriceError::Overflow)?;
        entry.1 = exact_add(entry.1, split.amount).map_err(|_| PriceError::Overflow)?;
    }
    let mut prices = Vec::new();
    for (commodity, (values, amounts)) in sums {
        if values.is_zero() || amounts.is_zero() {
            continue;
        }
        let ratio = values
            .abs()
            .checked_div(amounts.abs())
            .ok_or(PriceError::Overflow)?;
        prices.push(TransactionPrice {
            commodity,
            currency: txn.currency,
            date: txn.post_date,
            value: round_significant(ratio, PRICE_DIGITS, RoundingRule::HalfEven),
        });
    }
    Ok(prices)
}
