//! Converting money into one currency (DOM-PRICE rules 12 and 13).

use std::collections::BTreeMap;

use jiff::civil::Date;
use rust_decimal::Decimal;

use super::{PriceError, PriceLookup, PriceTable, PriceUse};
use crate::book::PricePolicy;
use crate::ids::CommodityId;
use crate::money::{Money, RoundingRule, Scale, exact_add, round};

/// How a value was obtained, from best to worst; the worst of several is their `max`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValuationStatus {
    Exact,
    Converted,
    Stale,
    Missing,
}

/// A single converted amount (rule 12). `amount` is absent exactly when `Missing`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Valuation {
    pub status: ValuationStatus,
    pub amount: Option<Money>,
    pub prices_used: Vec<PriceUse>,
}

/// A total over several amounts (rule 13). A missing part is listed in `unconverted`,
/// never counted as zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateValuation {
    pub status: ValuationStatus,
    pub known: Money,
    pub unconverted: Vec<Money>,
    pub prices_used: Vec<PriceUse>,
}

impl AggregateValuation {
    /// Some part couldn't be converted, so `known` is only part of the total.
    #[must_use]
    pub fn is_incomplete(&self) -> bool {
        self.status == ValuationStatus::Missing
    }
}

impl PriceTable {
    /// `money` in `target` on `date`: `amount × rate`, rounded `HalfEven` to the target
    /// currency's scale.
    pub fn value_of(
        &self,
        money: Money,
        target: CommodityId,
        date: Date,
        policy: PricePolicy,
    ) -> Result<Valuation, PriceError> {
        let scale = self.target_scale(target)?;
        if money.commodity() == target {
            return Ok(Valuation {
                status: ValuationStatus::Exact,
                amount: Some(Money::new(
                    round(money.amount(), scale, RoundingRule::HalfEven),
                    target,
                )),
                prices_used: Vec::new(),
            });
        }
        match self.price_at(money.commodity(), target, date, policy) {
            PriceLookup::Missing => Ok(Valuation {
                status: ValuationStatus::Missing,
                amount: None,
                prices_used: Vec::new(),
            }),
            PriceLookup::Found(rate) => {
                let product = money
                    .amount()
                    .checked_mul(rate.value)
                    .ok_or(PriceError::Overflow)?;
                Ok(Valuation {
                    status: if rate.stale {
                        ValuationStatus::Stale
                    } else {
                        ValuationStatus::Converted
                    },
                    amount: Some(Money::new(
                        round(product, scale, RoundingRule::HalfEven),
                        target,
                    )),
                    prices_used: rate.prices_used,
                })
            }
        }
    }

    /// The total of `items` in `target`: grouped by commodity first, each group
    /// converted once, then added (rule 13, AC13). A group that sums to zero counts as
    /// exactly zero (AC16).
    pub fn value_total(
        &self,
        items: impl IntoIterator<Item = Money>,
        target: CommodityId,
        date: Date,
        policy: PricePolicy,
    ) -> Result<AggregateValuation, PriceError> {
        self.target_scale(target)?;
        let mut groups: BTreeMap<CommodityId, Decimal> = BTreeMap::new();
        for item in items {
            let sum = groups.entry(item.commodity()).or_insert(Decimal::ZERO);
            *sum = exact_add(*sum, item.amount()).map_err(|_| PriceError::Overflow)?;
        }
        let mut total = AggregateValuation {
            status: ValuationStatus::Exact,
            known: Money::zero(target),
            unconverted: Vec::new(),
            prices_used: Vec::new(),
        };
        for (commodity, amount) in groups {
            // Zero is zero at any rate: a zero holding needs no price and never makes the
            // total stale or incomplete (DOM-PRICE rule 13).
            if amount.is_zero() {
                continue;
            }
            let part = self.value_of(Money::new(amount, commodity), target, date, policy)?;
            total.status = total.status.max(part.status);
            match part.amount {
                None => total.unconverted.push(Money::new(amount, commodity)),
                Some(converted) => {
                    let sum = exact_add(total.known.amount(), converted.amount())
                        .map_err(|_| PriceError::Overflow)?;
                    total.known = Money::new(sum, target);
                }
            }
            for used in part.prices_used {
                if !total.prices_used.iter().any(|u| u.id == used.id) {
                    total.prices_used.push(used);
                }
            }
        }
        Ok(total)
    }

    fn target_scale(&self, target: CommodityId) -> Result<Scale, PriceError> {
        let commodity = self
            .commodities
            .get(&target)
            .ok_or(PriceError::UnknownCommodity)?;
        if !commodity.is_currency() {
            return Err(PriceError::CurrencyNotACurrency);
        }
        Ok(commodity.scale())
    }
}
