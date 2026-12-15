//! Shared loading and flow conversion of the basic reports (FEAT-REPORTS-BASIC 3.3-3.5).
/// `Debug` impls that print no amounts or names (NFR-SECURITY).
macro_rules! redacted_debug {
    ($($t:ident),*) => {$(
        impl ::std::fmt::Debug for $t {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(concat!(stringify!($t), "([redacted])"))
            }
        }
    )*};
}

mod income_spending;
mod net_worth;
mod spending_over_time;
mod where_money_goes;

pub use income_spending::{CategoryRow, FlowBucket, IncomeSpendingReport};

pub use where_money_goes::{Bar, BarKind, LevelRow, WhereMoneyGoesReport};

pub use spending_over_time::{SeriesRow, SpendingOverTimeReport};

pub use net_worth::{BalanceRow, NetWorthPoint, NetWorthReport};

use std::collections::{BTreeMap, HashMap, HashSet};

use jiff::civil::Date;
use kuducash_domain::account::{AccountClass, AccountTree};
use kuducash_domain::book::PricePolicy;
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::{Commodity, Money, MoneyError};
use kuducash_domain::price::{
    AggregateValuation, FlowItem, PriceError, PriceTable, ValuationStatus,
};
use kuducash_domain::report::{ReportPeriod, ResolvedPeriod, resolve_period};
use rust_decimal::Decimal;

use crate::AppError;
use crate::ports::{FlowSum, StoreRead};

/// A commodity that couldn't be converted, and the buckets it was missing in
/// (inclusive bucket indices, maximal runs; decision 10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingPrice {
    pub commodity: CommodityId,
    pub ranges: Vec<(usize, usize)>,
}

/// Which side of the book a report counts; income is shown as a positive (3.3).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ReportSide {
    Spending,
    Income,
}

/// Everything a report query reads besides its own totals, loaded in one store read.
pub(crate) struct ReportContext {
    pub period: ResolvedPeriod,
    pub tree: AccountTree,
    pub classes: HashMap<AccountId, AccountClass>,
    pub commodity_of: HashMap<AccountId, CommodityId>,
    pub table: PriceTable,
    pub default: CommodityId,
    pub policy: PricePolicy,
    pub empty_period: bool,
}

impl ::std::fmt::Debug for ReportContext {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.write_str("ReportContext([redacted])")
    }
}

fn price_error(e: PriceError) -> AppError {
    AppError::Price(vec![e])
}

pub(crate) fn overflow() -> AppError {
    AppError::Money(MoneyError::Overflow)
}

/// Resolves the period and loads the book's structure and prices. `Ok(None)` for an
/// empty book (9.1). `balances` selects the Net worth rule for an empty period
/// (decision 7): nothing posted on or before the end, not nothing inside the period.
pub(crate) fn load(
    r: &dyn StoreRead,
    period: ReportPeriod,
    today: Date,
    balances: bool,
) -> Result<Option<ReportContext>, AppError> {
    let Some(oldest) = r.oldest_post_date()? else {
        return Ok(None);
    };
    let settings = r.settings()?;
    let resolved = resolve_period(period, today, settings.fiscal_year_start, Some(oldest))
        .map_err(|e| AppError::InvalidRequest { code: e.code() })?
        .ok_or(AppError::InvalidRequest {
            code: "report.period_empty",
        })?;
    let from = if balances { None } else { Some(resolved.first) };
    let empty_period = r.transaction_count_between(from, resolved.last)? == 0;
    let accounts = r.accounts()?;
    let classes = accounts.iter().map(|a| (a.id, a.class)).collect();
    let commodity_of = accounts.iter().map(|a| (a.id, a.commodity)).collect();
    let commodities: HashMap<CommodityId, Commodity> =
        r.commodities()?.into_iter().map(|c| (c.id(), c)).collect();
    let (default, policy) = (settings.default_currency, settings.price_policy);
    let table = PriceTable::new(r.prices()?, commodities, settings);
    Ok(Some(ReportContext {
        period: resolved,
        tree: AccountTree::new(accounts, []),
        classes,
        commodity_of,
        table,
        default,
        policy,
        empty_period,
    }))
}

/// The flows dated within `[from, to]`; `flows` is ordered by date.
pub(crate) fn within(flows: &[FlowSum], from: Date, to: Date) -> &[FlowSum] {
    let start = flows.partition_point(|f| f.date < from);
    let end = flows.partition_point(|f| f.date <= to);
    &flows[start..end.max(start)]
}

fn flip(m: Money) -> Money {
    Money::new(-m.amount(), m.commodity())
}

/// The flows in `[from, to]` of `accounts` valued in the default currency at their post
/// dates (3.4); Income is negated so it reads as a positive (3.3).
pub(crate) fn flow_value(
    ctx: &ReportContext,
    flows: &[FlowSum],
    accounts: &HashSet<AccountId>,
    from: Date,
    to: Date,
    side: ReportSide,
) -> Result<AggregateValuation, AppError> {
    let mut items = Vec::new();
    for f in flows
        .iter()
        .filter(|f| f.date >= from && f.date <= to && accounts.contains(&f.account))
    {
        let commodity = *ctx
            .commodity_of
            .get(&f.account)
            .ok_or(AppError::InvalidRequest {
                code: "report.unknown_account",
            })?;
        let mut item = FlowItem {
            date: f.date,
            amount: Money::new(f.amount, commodity),
            value: Money::new(f.value, f.currency),
        };
        if side == ReportSide::Income {
            item.amount = flip(item.amount);
            item.value = flip(item.value);
        }
        items.push(item);
    }
    ctx.table
        .flow_total(items, ctx.default, ctx.policy)
        .map_err(price_error)
}

/// Maximal runs of consecutive bucket indices per unconverted commodity (decision 10),
/// in commodity order.
pub(crate) fn missing_ranges(per_bucket: &[&AggregateValuation]) -> Vec<MissingPrice> {
    let mut runs: BTreeMap<CommodityId, Vec<(usize, usize)>> = BTreeMap::new();
    for (i, v) in per_bucket.iter().enumerate() {
        let commodities: HashSet<CommodityId> =
            v.unconverted.iter().map(Money::commodity).collect();
        for c in commodities {
            let ranges = runs.entry(c).or_default();
            match ranges.last_mut() {
                Some(last) if last.1 + 1 == i => last.1 = i,
                _ => ranges.push((i, i)),
            }
        }
    }
    runs.into_iter()
        .map(|(commodity, ranges)| MissingPrice { commodity, ranges })
        .collect()
}

/// The sum of two valuations in the same currency (decision 4): known parts added,
/// the worse status, unconverted amounts joined (summed per commodity), prices merged.
pub(crate) fn add(
    a: &AggregateValuation,
    b: &AggregateValuation,
) -> Result<AggregateValuation, AppError> {
    if a.known.commodity() != b.known.commodity() {
        return Err(AppError::Money(MoneyError::Overflow));
    }
    let known = a
        .known
        .amount()
        .checked_add(b.known.amount())
        .ok_or_else(overflow)?;
    let mut unconverted: Vec<Money> = a.unconverted.clone();
    for m in &b.unconverted {
        match unconverted
            .iter_mut()
            .find(|u| u.commodity() == m.commodity())
        {
            Some(u) => {
                let sum = u.amount().checked_add(m.amount()).ok_or_else(overflow)?;
                *u = Money::new(sum, m.commodity());
            }
            None => unconverted.push(m.clone()),
        }
    }
    let mut prices_used = a.prices_used.clone();
    for p in &b.prices_used {
        if !prices_used.contains(p) {
            prices_used.push(*p);
        }
    }
    let status = if unconverted.is_empty() {
        a.status.max(b.status)
    } else {
        ValuationStatus::Missing
    };
    Ok(AggregateValuation {
        status,
        known: Money::new(known, a.known.commodity()),
        unconverted,
        prices_used,
    })
}

fn negate(m: &Money) -> Result<Money, AppError> {
    let amount = Decimal::ZERO.checked_sub(m.amount()).ok_or_else(overflow)?;
    Ok(Money::new(amount, m.commodity()))
}

/// `a - b`: `b` negated, then added (decision 5), so incomplete if either side is.
pub(crate) fn subtract(
    a: &AggregateValuation,
    b: &AggregateValuation,
) -> Result<AggregateValuation, AppError> {
    let negated = AggregateValuation {
        status: b.status,
        known: negate(&b.known)?,
        unconverted: b.unconverted.iter().map(negate).collect::<Result<_, _>>()?,
        prices_used: b.prices_used.clone(),
    };
    add(a, &negated)
}

#[cfg(test)]
mod tests {
    use kuducash_domain::book::BookSettings;
    use kuducash_domain::ids::PriceId;
    use kuducash_domain::price::{Price, PriceSource};
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    use super::*;

    fn cid(n: u128) -> CommodityId {
        CommodityId::from_uuid(Uuid::from_u128(n))
    }
    fn aid(n: u128) -> AccountId {
        AccountId::from_uuid(Uuid::from_u128(n))
    }
    fn day(y: i16, m: i8, d: i8) -> Date {
        jiff::civil::date(y, m, d)
    }
    fn eur() -> Commodity {
        Commodity::currency(cid(1), "EUR").unwrap()
    }
    fn usd() -> Commodity {
        Commodity::currency(cid(2), "USD").unwrap()
    }
    fn btc() -> Commodity {
        Commodity::security(cid(3), "CRYPTO", "BTC", "Bitcoin", 8).unwrap()
    }
    fn price(n: u128, c: &Commodity, on: Date, value: Decimal) -> Price {
        Price {
            id: PriceId::from_uuid(Uuid::from_u128(n)),
            commodity: c.id(),
            currency: eur().id(),
            date: on,
            value,
            source: PriceSource::User,
            transaction: None,
            entered_at: jiff::Timestamp::from_second(0).unwrap(),
        }
    }

    /// Accounts: 1 Groceries (USD expense), 2 Salary (EUR income), 3 Fees (BTC expense).
    fn ctx(prices: Vec<Price>) -> ReportContext {
        use AccountClass::*;
        let commodities: HashMap<_, _> = [eur(), usd(), btc()]
            .into_iter()
            .map(|c| (c.id(), c))
            .collect();
        // Built in EUR and re-pointed: the report core only reads the commodity id.
        let acct = |id, n: &str, class, c: &Commodity| {
            let mut a = kuducash_domain::account::Account::new(
                aid(id),
                kuducash_domain::account::AccountName::parse(n).unwrap(),
                class,
                None,
                &eur(),
                None,
            )
            .unwrap();
            a.commodity = c.id();
            a
        };
        let accounts = vec![
            acct(1, "Groceries", Expense, &usd()),
            acct(2, "Salary", Income, &eur()),
            acct(3, "Fees", Expense, &btc()),
        ];
        ReportContext {
            period: resolve_period(
                ReportPeriod::ThisYear,
                day(2026, 12, 11),
                BookSettings::new(eur().id()).fiscal_year_start,
                Some(day(2026, 1, 1)),
            )
            .unwrap()
            .unwrap(),
            classes: accounts.iter().map(|a| (a.id, a.class)).collect(),
            commodity_of: accounts.iter().map(|a| (a.id, a.commodity)).collect(),
            tree: AccountTree::new(accounts, []),
            table: PriceTable::new(prices, commodities, BookSettings::new(eur().id())),
            default: eur().id(),
            policy: PricePolicy::default(),
            empty_period: false,
        }
    }

    fn sum(
        account: u128,
        on: Date,
        currency: &Commodity,
        amount: Decimal,
        value: Decimal,
    ) -> FlowSum {
        FlowSum {
            account: aid(account),
            date: on,
            currency: currency.id(),
            amount,
            value,
        }
    }

    fn all() -> HashSet<AccountId> {
        [aid(1), aid(2), aid(3)].into()
    }

    #[test]
    fn flow_value_negates_income() {
        let c = ctx(vec![]);
        // Salary is a credit: -1000 in the book, +1000 in the report.
        let flows = [sum(
            2,
            day(2026, 3, 1),
            &eur(),
            dec!(-1000.00),
            dec!(-1000.00),
        )];
        let v = flow_value(
            &c,
            &flows,
            &all(),
            day(2026, 1, 1),
            day(2026, 12, 11),
            ReportSide::Income,
        )
        .unwrap();
        assert_eq!(v.known, Money::new(dec!(1000.00), eur().id()));
        let v = flow_value(
            &c,
            &flows,
            &all(),
            day(2026, 1, 1),
            day(2026, 12, 11),
            ReportSide::Spending,
        )
        .unwrap();
        assert_eq!(v.known, Money::new(dec!(-1000.00), eur().id()));
    }

    #[test]
    fn flow_value_keeps_to_the_window_and_the_accounts() {
        let c = ctx(vec![]);
        let flows = [
            sum(2, day(2026, 3, 1), &eur(), dec!(-10.00), dec!(-10.00)),
            sum(2, day(2026, 4, 1), &eur(), dec!(-20.00), dec!(-20.00)),
            sum(2, day(2026, 4, 2), &eur(), dec!(-40.00), dec!(-40.00)),
        ];
        let only: HashSet<_> = [aid(2)].into();
        let v = flow_value(
            &c,
            &flows,
            &only,
            day(2026, 4, 1),
            day(2026, 4, 1),
            ReportSide::Income,
        )
        .unwrap();
        assert_eq!(v.known.amount(), dec!(20.00));
        let none: HashSet<_> = [aid(1)].into();
        let v = flow_value(
            &c,
            &flows,
            &none,
            day(2026, 1, 1),
            day(2026, 12, 1),
            ReportSide::Income,
        )
        .unwrap();
        assert!(v.known.amount().is_zero());
    }

    #[test]
    fn feat_reports_basic_ac19_btc_fees_at_each_post_date() {
        let c = ctx(vec![
            price(1, &btc(), day(2026, 11, 3), dec!(60000)),
            price(2, &btc(), day(2026, 11, 28), dec!(80000)),
        ]);
        // 0.001 BTC fees in a BTC transaction: value is in BTC, so the amount is converted.
        let flows = [
            sum(3, day(2026, 11, 3), &btc(), dec!(0.001), dec!(0.001)),
            sum(3, day(2026, 11, 28), &btc(), dec!(0.001), dec!(0.001)),
        ];
        let v = flow_value(
            &c,
            &flows,
            &all(),
            day(2026, 11, 1),
            day(2026, 11, 30),
            ReportSide::Spending,
        )
        .unwrap();
        assert_eq!(v.known, Money::new(dec!(140.00), eur().id()));
        assert!(v.unconverted.is_empty());
    }

    #[test]
    fn feat_reports_basic_ac19_eur_transaction_uses_value() {
        // No USD price at all: the EUR value of the transaction is used.
        let c = ctx(vec![]);
        let flows = [sum(1, day(2026, 3, 1), &eur(), dec!(50.00), dec!(46.00))];
        let v = flow_value(
            &c,
            &flows,
            &all(),
            day(2026, 1, 1),
            day(2026, 12, 11),
            ReportSide::Spending,
        )
        .unwrap();
        assert_eq!(v.known, Money::new(dec!(46.00), eur().id()));
        assert!(v.prices_used.is_empty());
        assert_eq!(v.status, ValuationStatus::Exact);
    }

    fn val(
        status: ValuationStatus,
        known: Decimal,
        unconverted: &[(u128, Decimal)],
    ) -> AggregateValuation {
        AggregateValuation {
            status,
            known: Money::new(known, eur().id()),
            unconverted: unconverted
                .iter()
                .map(|(c, a)| Money::new(*a, cid(*c)))
                .collect(),
            prices_used: Vec::new(),
        }
    }

    #[test]
    fn missing_ranges_split_at_gaps() {
        let vwce = [(9, dec!(1))];
        let have = val(ValuationStatus::Missing, dec!(0), &vwce);
        let none = val(ValuationStatus::Exact, dec!(0), &[]);
        let buckets = [&have, &have, &have, &none, &none, &have];
        assert_eq!(
            missing_ranges(&buckets),
            vec![MissingPrice {
                commodity: cid(9),
                ranges: vec![(0, 2), (5, 5)]
            }]
        );
        assert!(missing_ranges(&[&none]).is_empty());
    }

    #[test]
    fn add_joins_unconverted_and_takes_worst_status() {
        let a = val(ValuationStatus::Converted, dec!(10.00), &[(9, dec!(2))]);
        let b = val(
            ValuationStatus::Stale,
            dec!(5.50),
            &[(9, dec!(1)), (8, dec!(4))],
        );
        let s = add(&a, &b).unwrap();
        assert_eq!(s.known, Money::new(dec!(15.50), eur().id()));
        assert_eq!(s.status, ValuationStatus::Missing);
        assert_eq!(
            s.unconverted,
            vec![Money::new(dec!(3), cid(9)), Money::new(dec!(4), cid(8))]
        );
        let c = add(
            &val(ValuationStatus::Converted, dec!(1), &[]),
            &val(ValuationStatus::Stale, dec!(1), &[]),
        )
        .unwrap();
        assert_eq!(c.status, ValuationStatus::Stale);
    }
}
