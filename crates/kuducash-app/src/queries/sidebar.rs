//! Balances for the sidebar tree, in one query (FEAT-ACCOUNTS 3.3–3.6, NFR-PERFORMANCE
//! 3.2).

use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_domain::account::{Account, AccountClass, AccountTree, plain_display, total_balance};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::{Commodity, Money, MoneyError};
use kuducash_domain::price::{AggregateValuation, PriceLookup, PriceTable, Valuation};
use rust_decimal::Decimal;

use crate::AppError;
use crate::ports::BookStore;
use crate::session::BookSession;

/// The period of category totals (FEAT-ACCOUNTS 3.4, an app preference).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum CategoryPeriod {
    ThisMonth,
    ThisYear,
    None,
}

/// Plain signs (DOM-ACCOUNT rule 17: Income and Equity negated) or raw debit-positive
/// signs (expert mode).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SignMode {
    Plain,
    Expert,
}

/// What one sidebar row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarValue {
    /// A leaf account in a currency: its balance.
    Balance(Money),
    /// A leaf account holding a security: the holding's value, and what the tooltip
    /// shows (FEAT-ACCOUNTS 3.3).
    Valued {
        valuation: Valuation,
        holding: Holding,
    },
    /// An account with sub-accounts: the total, converted.
    Aggregate(AggregateValuation),
    /// Category totals are switched off.
    NotShown,
}

/// A holding's quantity and the price it was valued with: "5.0000 VWCE × 200.00 EUR,
/// 28 Nov 2026". Without a price, `unit_price` and `price_date` are `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holding {
    /// In the security, at its scale.
    pub quantity: Money,
    /// One unit of the security in the target currency.
    pub unit_price: Option<Money>,
    /// The date of the oldest price the rate came from.
    pub price_date: Option<Date>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarRow {
    pub account: AccountId,
    pub value: SidebarValue,
}

/// One row per account (in id order) and the net worth for the "Accounts" header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarBalances {
    pub rows: Vec<SidebarRow>,
    pub net_worth: AggregateValuation,
}

fn is_category(class: AccountClass) -> bool {
    matches!(class, AccountClass::Income | AccountClass::Expense)
}

/// The day before a category period starts. `None` when totals are off, or when the
/// period starts on the first representable day (nothing lies before it).
fn day_before_period(today: Date, period: CategoryPeriod) -> Option<Date> {
    let start = match period {
        CategoryPeriod::None => return None,
        CategoryPeriod::ThisMonth => today.first_of_month(),
        CategoryPeriod::ThisYear => today.first_of_year(),
    };
    start.yesterday().ok()
}

struct Signs {
    mode: SignMode,
}

impl Signs {
    fn amount(&self, class: AccountClass, raw: Decimal) -> Decimal {
        match self.mode {
            SignMode::Plain => plain_display(class, raw),
            SignMode::Expert => raw,
        }
    }

    fn money(&self, class: AccountClass, m: Money) -> Money {
        Money::new(self.amount(class, m.amount()), m.commodity())
    }

    fn valuation(&self, class: AccountClass, mut v: Valuation) -> Valuation {
        v.amount = v.amount.map(|m| self.money(class, m));
        v
    }

    fn aggregate(&self, class: AccountClass, mut a: AggregateValuation) -> AggregateValuation {
        a.known = self.money(class, a.known);
        a.unconverted = a
            .unconverted
            .into_iter()
            .map(|m| self.money(class, m))
            .collect();
        a
    }
}

fn price_error(e: kuducash_domain::price::PriceError) -> AppError {
    AppError::Price(vec![e])
}

impl<S: BookStore> BookSession<S> {
    /// Every sidebar balance as of `today` (the device's local date): accounts as of
    /// today, categories over `period`, holdings valued, parents converted, and the net
    /// worth of assets and liabilities in the default currency.
    pub fn sidebar_balances(
        &self,
        today: Date,
        period: CategoryPeriod,
        signs: SignMode,
    ) -> Result<SidebarBalances, AppError> {
        let signs = Signs { mode: signs };
        let before_period = day_before_period(today, period);
        self.store().read(|r| {
            let settings = r.settings()?;
            let commodities: HashMap<CommodityId, Commodity> =
                r.commodities()?.into_iter().map(|c| (c.id(), c)).collect();
            let accounts = r.accounts()?;
            let tree = AccountTree::new(accounts.clone(), []);
            let now = r.own_balances_as_of(today)?;
            let earlier = match before_period {
                Some(d) => r.own_balances_as_of(d)?,
                None => HashMap::new(),
            };
            let get = |m: &HashMap<AccountId, Decimal>, id| m.get(&id).copied().unwrap_or_default();
            let mut amounts: HashMap<AccountId, Decimal> = HashMap::new();
            for a in &accounts {
                let amount = if is_category(a.class) {
                    get(&now, a.id)
                        .checked_sub(get(&earlier, a.id))
                        .ok_or(AppError::Money(MoneyError::Overflow))?
                } else {
                    get(&now, a.id)
                };
                amounts.insert(a.id, amount);
            }
            let policy = settings.price_policy;
            let default = settings.default_currency;
            let table = PriceTable::new(r.prices()?, commodities.clone(), settings);
            let is_currency =
                |id: CommodityId| commodities.get(&id).is_some_and(Commodity::is_currency);
            let target_of = |a: &Account| -> CommodityId {
                if is_currency(a.commodity) {
                    a.commodity
                } else {
                    default
                }
            };
            let mut rows = Vec::with_capacity(accounts.len());
            for a in &accounts {
                let value = if is_category(a.class) && period == CategoryPeriod::None {
                    SidebarValue::NotShown
                } else if tree.children(Some(a.id)).is_empty() {
                    let money = Money::new(amounts[&a.id], a.commodity);
                    if is_currency(a.commodity) {
                        SidebarValue::Balance(signs.money(a.class, money))
                    } else {
                        // A holding is valued in its parent's currency, or the default
                        // currency at the top level (FEAT-ACCOUNTS 3.3).
                        let target = a
                            .parent
                            .and_then(|p| tree.get(p))
                            .map(|p| p.commodity)
                            .filter(|c| is_currency(*c))
                            .unwrap_or(default);
                        let v = table
                            .value_of(money, target, today, policy)
                            .map_err(price_error)?;
                        // The same lookup value_of uses, so the two can't disagree.
                        let (unit_price, price_date) =
                            match table.price_at(a.commodity, target, today, policy) {
                                PriceLookup::Found(rate) => (
                                    Some(Money::new(rate.value, target)),
                                    rate.prices_used.iter().map(|u| u.date).min(),
                                ),
                                PriceLookup::Missing => (None, None),
                            };
                        let mut quantity = signs.amount(a.class, amounts[&a.id]);
                        if let Some(c) = commodities.get(&a.commodity) {
                            quantity.rescale(u32::from(c.scale().get()));
                        }
                        SidebarValue::Valued {
                            valuation: signs.valuation(a.class, v),
                            holding: Holding {
                                quantity: Money::new(quantity, a.commodity),
                                unit_price,
                                price_date,
                            },
                        }
                    }
                } else {
                    let totals = total_balance(&tree, a.id, &amounts).map_err(AppError::Money)?;
                    let items = totals.into_iter().map(|(c, amount)| Money::new(amount, c));
                    let v = table
                        .value_total(items, target_of(a), today, policy)
                        .map_err(price_error)?;
                    SidebarValue::Aggregate(signs.aggregate(a.class, v))
                };
                rows.push(SidebarRow {
                    account: a.id,
                    value,
                });
            }
            let holdings = accounts
                .iter()
                .filter(|a| matches!(a.class, AccountClass::Asset | AccountClass::Liability))
                .map(|a| Money::new(get(&now, a.id), a.commodity));
            let net_worth = table
                .value_total(holdings, default, today, policy)
                .map_err(price_error)?;
            Ok(SidebarBalances { rows, net_worth })
        })
    }
}
