//! The total over all search results (FEAT-SEARCH 5, decision 18).

use std::fmt;

use jiff::civil::Date;
use kuducash_domain::account::AccountClass;
use kuducash_domain::ids::CommodityId;
use kuducash_domain::money::{Commodity, Money};
use kuducash_domain::price::{
    AggregateValuation, FlowItem, PriceError, PriceTable, ValuationStatus,
};

use super::search::{Matched, SearchCriteria, is_category_scope, matching};
use crate::AppError;
use crate::ports::BookStore;
use crate::session::BookSession;

/// The total of a search.
#[derive(Clone, PartialEq, Eq)]
pub enum SearchTotal {
    /// With an account or category filter: the scope's split amounts in its commodity,
    /// in the register's display sign.
    Account { total: AggregateValuation },
    /// Without: expenses and income in the default currency (income as a positive).
    Flows {
        spent: AggregateValuation,
        received: AggregateValuation,
    },
}

impl fmt::Debug for SearchTotal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SearchTotal::Account { .. } => "SearchTotal::Account([redacted])",
            SearchTotal::Flows { .. } => "SearchTotal::Flows([redacted])",
        })
    }
}

fn price_error(e: PriceError) -> AppError {
    AppError::Price(vec![e])
}

/// The total of a security account's scope: its shares (a price converts into a currency
/// only, so shares of other commodities in the scope are listed as unconverted).
fn share_total(
    items: impl Iterator<Item = Money>,
    target: CommodityId,
) -> Result<AggregateValuation, AppError> {
    let mut known = rust_decimal::Decimal::ZERO;
    let mut others: std::collections::BTreeMap<CommodityId, rust_decimal::Decimal> =
        std::collections::BTreeMap::new();
    for item in items {
        let sum = if item.commodity() == target {
            &mut known
        } else {
            others.entry(item.commodity()).or_default()
        };
        *sum = sum
            .checked_add(item.amount())
            .ok_or_else(super::register::overflow)?;
    }
    let unconverted: Vec<Money> = others
        .into_iter()
        .filter(|(_, a)| !a.is_zero())
        .map(|(c, a)| Money::new(a, c))
        .collect();
    Ok(AggregateValuation {
        status: if unconverted.is_empty() {
            ValuationStatus::Exact
        } else {
            ValuationStatus::Missing
        },
        known: Money::new(known, target),
        unconverted,
        prices_used: Vec::new(),
    })
}

fn negated(mut a: AggregateValuation) -> AggregateValuation {
    fn flip(m: Money) -> Money {
        Money::new(-m.amount(), m.commodity())
    }
    a.known = flip(a.known);
    a.unconverted = a.unconverted.into_iter().map(flip).collect();
    a
}

impl<S: BookStore> BookSession<S> {
    /// The total over every result of the search, as of `today` (the device's local date).
    pub fn search_total(&self, c: &SearchCriteria, today: Date) -> Result<SearchTotal, AppError> {
        self.store().read(|r| {
            let m = matching(r, c)?;
            let settings = r.settings()?;
            let (policy, default) = (settings.price_policy, settings.default_currency);
            let commodities: std::collections::HashMap<CommodityId, Commodity> =
                r.commodities()?.into_iter().map(|c| (c.id(), c)).collect();
            let is_currency =
                |id: CommodityId| commodities.get(&id).is_some_and(Commodity::is_currency);
            let table = PriceTable::new(r.prices()?, commodities.clone(), settings);
            match (&c.account, &m.scope) {
                (Some(chosen), Some(info)) => {
                    // The chosen account's own commodity, a security included (FEAT-SEARCH
                    // 5.2): then the total is a sum of shares.
                    let target = m.fact(chosen.account)?.commodity;
                    let total = if is_category_scope(info) {
                        table
                            .flow_total(scope_flows(&m, 1)?, target, policy)
                            .map_err(price_error)?
                    } else {
                        // Asset, Liability and Equity are accounts, not categories: valued as
                        // of today (DOM-PRICE rule 13), not at each post date.
                        let items = scope_flows(&m, 1)?.into_iter().map(|i| i.amount);
                        if is_currency(target) {
                            table
                                .value_total(items, target, today, policy)
                                .map_err(price_error)?
                        } else {
                            share_total(items, target)?
                        }
                    };
                    Ok(SearchTotal::Account {
                        total: if info.negate(c.sign) {
                            negated(total)
                        } else {
                            total
                        },
                    })
                }
                _ => {
                    let spent = table
                        .flow_total(class_flows(&m, AccountClass::Expense, 1)?, default, policy)
                        .map_err(price_error)?;
                    let received = table
                        .flow_total(class_flows(&m, AccountClass::Income, -1)?, default, policy)
                        .map_err(price_error)?;
                    Ok(SearchTotal::Flows { spent, received })
                }
            }
        })
    }
}

fn flow(
    m: &Matched,
    row: &crate::ports::ScanRow,
    s: &crate::ports::ScanSplit,
    sign: i64,
) -> Result<FlowItem, AppError> {
    let commodity = m.fact(s.account)?.commodity;
    let (amount, value) = (
        s.amount * rust_decimal::Decimal::from(sign),
        s.value * rust_decimal::Decimal::from(sign),
    );
    Ok(FlowItem {
        date: row.post_date,
        amount: Money::new(amount, commodity),
        value: Money::new(value, row.currency),
    })
}

/// The scope's splits of every transaction that isn't voided (voided count as zero).
fn scope_flows(m: &Matched, sign: i64) -> Result<Vec<FlowItem>, AppError> {
    let mut items = Vec::new();
    for row in m.rows.iter().filter(|r| !r.void) {
        for s in row.splits.iter().filter(|s| m.in_scope(s.account)) {
            items.push(flow(m, row, s, sign)?);
        }
    }
    Ok(items)
}

/// The splits in accounts of one class, of transactions that aren't voided.
fn class_flows(m: &Matched, class: AccountClass, sign: i64) -> Result<Vec<FlowItem>, AppError> {
    let mut items = Vec::new();
    for row in m.rows.iter().filter(|r| !r.void) {
        for s in &row.splits {
            if m.facts.get(&s.account).is_some_and(|f| f.class == class) {
                items.push(flow(m, row, s, sign)?);
            }
        }
    }
    Ok(items)
}
