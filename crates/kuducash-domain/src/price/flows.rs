//! Converting flows at their post dates (FEAT-REPORTS-BASIC 3.4, DOM-PRICE rule 13).

use std::collections::BTreeMap;

use jiff::civil::Date;
use rust_decimal::Decimal;

use super::{AggregateValuation, PriceError, PriceTable, ValuationStatus};
use crate::book::PricePolicy;
use crate::ids::CommodityId;
use crate::money::{Money, exact_add};

/// One split's flow: its post date, its amount in the account's commodity, and its
/// value in the transaction currency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowItem {
    pub date: Date,
    pub amount: Money,
    pub value: Money,
}

impl PriceTable {
    /// The total of `items` in `target`. An amount in the target is taken as is; else a
    /// value in the target (the transaction currency is the target) is taken as is;
    /// the rest is grouped by (commodity, post date) and each group converted once at
    /// its date (DOM-PRICE rule 13). Zero groups need no price.
    pub fn flow_total(
        &self,
        items: impl IntoIterator<Item = FlowItem>,
        target: CommodityId,
        policy: PricePolicy,
    ) -> Result<AggregateValuation, PriceError> {
        let mut total = AggregateValuation {
            status: ValuationStatus::Exact,
            known: Money::zero(target),
            unconverted: Vec::new(),
            prices_used: Vec::new(),
        };
        // Validates the target (a known currency) even for no items.
        self.value_of(
            Money::zero(target),
            target,
            Date::constant(2000, 1, 1),
            policy,
        )?;
        let mut direct = Decimal::ZERO;
        let mut groups: BTreeMap<(CommodityId, Date), Decimal> = BTreeMap::new();
        for item in items {
            if item.amount.commodity() == target {
                direct =
                    exact_add(direct, item.amount.amount()).map_err(|_| PriceError::Overflow)?;
            } else if item.value.commodity() == target {
                direct =
                    exact_add(direct, item.value.amount()).map_err(|_| PriceError::Overflow)?;
            } else {
                let sum = groups
                    .entry((item.amount.commodity(), item.date))
                    .or_insert(Decimal::ZERO);
                *sum = exact_add(*sum, item.amount.amount()).map_err(|_| PriceError::Overflow)?;
            }
        }
        total.known = Money::new(direct, target);
        let mut unconverted: BTreeMap<CommodityId, Decimal> = BTreeMap::new();
        for ((commodity, date), amount) in groups {
            if amount.is_zero() {
                continue;
            }
            let part = self.value_of(Money::new(amount, commodity), target, date, policy)?;
            match part.amount {
                None => {
                    let sum = unconverted.entry(commodity).or_insert(Decimal::ZERO);
                    *sum = exact_add(*sum, amount).map_err(|_| PriceError::Overflow)?;
                }
                Some(converted) => {
                    total.status = total.status.max(part.status);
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
        // One entry per commodity with its net sum. A net of zero stays listed and keeps
        // the total incomplete: the rates of different dates differ, so the value is unknown.
        total.unconverted = unconverted
            .into_iter()
            .map(|(commodity, amount)| Money::new(amount, commodity))
            .collect();
        if !total.unconverted.is_empty() {
            total.status = ValuationStatus::Missing;
        }
        Ok(total)
    }
}
