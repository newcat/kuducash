//! The suggested converted amount of an entry line (FEAT-REGISTER 5.8, M7b plan
//! decision 5).

use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_domain::ids::CommodityId;
use kuducash_domain::money::{RoundingRule, round};
use kuducash_domain::price::{PriceLookup, PriceTable};
use rust_decimal::Decimal;

use crate::AppError;
use crate::history::EntityType;
use crate::ports::BookStore;
use crate::session::BookSession;

/// Exactly one of `value` (in `currency`) and `amount` (in `commodity`) is given; the
/// other is suggested from the book's price of `commodity` in `currency` on `date`.
#[derive(Clone, PartialEq, Eq)]
pub struct ConversionRequest {
    pub commodity: CommodityId,
    pub currency: CommodityId,
    pub date: Date,
    pub value: Option<Decimal>,
    pub amount: Option<Decimal>,
}

/// A suggestion: both sides as magnitudes, the rate (`currency` units per unit of
/// `commodity`) and the earliest date of the prices used.
#[derive(Clone, PartialEq, Eq)]
pub struct Conversion {
    pub rate: Decimal,
    pub rate_date: Date,
    pub value: Decimal,
    pub amount: Decimal,
}

// Amounts are financial data (NFR-SECURITY 9).
impl std::fmt::Debug for ConversionRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConversionRequest")
            .field("commodity", &self.commodity)
            .field("currency", &self.currency)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Conversion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Conversion(..)")
    }
}

fn overflow() -> AppError {
    AppError::Transaction(vec![
        kuducash_domain::transaction::TransactionError::Overflow,
    ])
}

impl<S: BookStore> BookSession<S> {
    /// The suggestion for a converted amount, or `None` without a price (DOM-PRICE
    /// rule 6, with the book's policy). Results round `HalfEven` to the target's scale.
    pub fn suggest_conversion(
        &self,
        req: ConversionRequest,
    ) -> Result<Option<Conversion>, AppError> {
        if req.value.is_some() == req.amount.is_some() {
            return Err(AppError::InvalidRequest {
                code: "entry.conversion_request",
            });
        }
        self.store().read(|r| {
            let settings = r.settings()?;
            let policy = settings.price_policy;
            let commodities: HashMap<_, _> =
                r.commodities()?.into_iter().map(|c| (c.id(), c)).collect();
            let scale_of = |id: CommodityId| {
                commodities
                    .get(&id)
                    .map(|c| c.scale())
                    .ok_or(AppError::NotFound {
                        entity: EntityType::Commodity,
                    })
            };
            let commodity_scale = scale_of(req.commodity)?;
            let currency_scale = scale_of(req.currency)?;
            let table = PriceTable::new(r.prices()?, commodities.clone(), settings);
            let PriceLookup::Found(rate) =
                table.price_at(req.commodity, req.currency, req.date, policy)
            else {
                return Ok(None);
            };
            if rate.value.is_zero() {
                return Ok(None);
            }
            let rate_date = rate
                .prices_used
                .iter()
                .map(|u| u.date)
                .min()
                .unwrap_or(req.date);
            let (value, amount) = if let Some(v) = req.value {
                let v = v.abs();
                let a = v.checked_div(rate.value).ok_or_else(overflow)?;
                (v, round(a, commodity_scale, RoundingRule::HalfEven))
            } else {
                let a = req.amount.unwrap_or_default().abs();
                let v = a.checked_mul(rate.value).ok_or_else(overflow)?;
                (round(v, currency_scale, RoundingRule::HalfEven), a)
            };
            Ok(Some(Conversion {
                rate: rate.value,
                rate_date,
                value,
                amount,
            }))
        })
    }
}
