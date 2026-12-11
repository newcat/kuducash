//! Net worth over time and the balance sheet (FEAT-REPORTS-BASIC 4).

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use jiff::civil::Date;
use ocash_domain::account::{AccountClass, plain_display, total_balance};
use ocash_domain::ids::{AccountId, CommodityId};
use ocash_domain::money::{Money, MoneyError};
use ocash_domain::price::AggregateValuation;
use ocash_domain::report::{Bucket, ReportPeriod, ResolvedPeriod};
use rust_decimal::Decimal;

use super::{MissingPrice, ReportContext, add, load, missing_ranges, price_error};
use crate::AppError;
use crate::ports::{BookStore, StoreRead};
use crate::queries::sidebar::SignMode;
use crate::session::BookSession;

/// One bucket: the balances on its last day (4.2).
#[derive(Clone, PartialEq, Eq)]
pub struct NetWorthPoint {
    pub bucket: Bucket,
    /// Asset balances.
    pub own: AggregateValuation,
    /// Liability balances (negative).
    pub owe: AggregateValuation,
    /// `own + owe` (decision 4).
    pub net: AggregateValuation,
}

/// One account of the balance sheet, with its total (own balance and sub-accounts)
/// converted on the period's last day.
#[derive(Clone, PartialEq, Eq)]
pub struct BalanceRow {
    pub account: AccountId,
    pub depth: u8,
    pub value: AggregateValuation,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NetWorthReport {
    pub period: ResolvedPeriod,
    pub points: Vec<NetWorthPoint>,
    /// Net worth today (4.3).
    pub today_net: AggregateValuation,
    /// Net worth on the period's last day less that on the day before its first
    /// (decision 5).
    pub change: AggregateValuation,
    /// The tree in order: the Asset accounts, then the Liability accounts.
    pub balance_sheet: Vec<BalanceRow>,
    pub missing: Vec<MissingPrice>,
    /// Nothing was posted on or before the period's last day (decision 7).
    pub empty_period: bool,
}

macro_rules! redacted_debug {
    ($($t:ident),*) => {$(
        impl fmt::Debug for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!(stringify!($t), "([redacted])"))
            }
        }
    )*};
}

redacted_debug!(NetWorthPoint, BalanceRow, NetWorthReport);

fn overflow() -> AppError {
    AppError::Money(MoneyError::Overflow)
}

fn negate(m: &Money) -> Result<Money, AppError> {
    let amount = Decimal::ZERO.checked_sub(m.amount()).ok_or_else(overflow)?;
    Ok(Money::new(amount, m.commodity()))
}

/// `a - b`: `b` negated, then added (decision 5), so incomplete if either side is.
fn subtract(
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

/// The Asset and Liability balances of `own` valued on `date`, as (own, owe).
fn sides(
    ctx: &ReportContext,
    own: &HashMap<AccountId, Decimal>,
    date: Date,
) -> Result<(AggregateValuation, AggregateValuation), AppError> {
    let mut assets: BTreeMap<CommodityId, Decimal> = BTreeMap::new();
    let mut debts: BTreeMap<CommodityId, Decimal> = BTreeMap::new();
    for (id, amount) in own {
        let (Some(class), Some(commodity)) = (ctx.classes.get(id), ctx.commodity_of.get(id)) else {
            continue;
        };
        let side = match class {
            AccountClass::Asset => &mut assets,
            AccountClass::Liability => &mut debts,
            _ => continue,
        };
        let sum = side.entry(*commodity).or_insert(Decimal::ZERO);
        *sum = sum.checked_add(*amount).ok_or_else(overflow)?;
    }
    let value = |side: BTreeMap<CommodityId, Decimal>| {
        ctx.table
            .value_total(
                side.into_iter().map(|(c, a)| Money::new(a, c)),
                ctx.default,
                date,
                ctx.policy,
            )
            .map_err(price_error)
    };
    Ok((value(assets)?, value(debts)?))
}

fn net_at(
    ctx: &ReportContext,
    r: &dyn StoreRead,
    date: Date,
) -> Result<AggregateValuation, AppError> {
    let (own, owe) = sides(ctx, &r.own_balances_as_of(date)?, date)?;
    add(&own, &owe)
}

fn display(mode: SignMode, class: AccountClass, v: AggregateValuation) -> AggregateValuation {
    if mode == SignMode::Expert {
        return v;
    }
    let shown = |m: &Money| Money::new(plain_display(class, m.amount()), m.commodity());
    AggregateValuation {
        known: shown(&v.known),
        unconverted: v.unconverted.iter().map(shown).collect(),
        ..v
    }
}

fn balance_sheet(
    ctx: &ReportContext,
    own: &HashMap<AccountId, Decimal>,
    sign: SignMode,
) -> Result<Vec<BalanceRow>, AppError> {
    let mut rows = Vec::new();
    for class in [AccountClass::Asset, AccountClass::Liability] {
        let mut pending: Vec<(AccountId, u8)> = ctx
            .tree
            .children(None)
            .into_iter()
            .filter(|a| a.class == class)
            .map(|a| (a.id, 0))
            .rev()
            .collect();
        while let Some((id, depth)) = pending.pop() {
            let totals = total_balance(&ctx.tree, id, own).map_err(AppError::Money)?;
            let value = ctx
                .table
                .value_total(
                    totals.into_iter().map(|(c, a)| Money::new(a, c)),
                    ctx.default,
                    ctx.period.last,
                    ctx.policy,
                )
                .map_err(price_error)?;
            rows.push(BalanceRow {
                account: id,
                depth,
                value: display(sign, class, value),
            });
            pending.extend(
                ctx.tree
                    .children(Some(id))
                    .into_iter()
                    .map(|a| (a.id, depth.saturating_add(1)))
                    .rev(),
            );
        }
    }
    Ok(rows)
}

impl<S: BookStore> BookSession<S> {
    /// Net worth per bucket, the headline and the balance sheet on the period's last day
    /// (FEAT-REPORTS-BASIC 4). `None` for a book without transactions (9.1).
    pub fn report_net_worth(
        &self,
        period: ReportPeriod,
        today: Date,
        sign: SignMode,
    ) -> Result<Option<NetWorthReport>, AppError> {
        self.store().read(|r| {
            let Some(ctx) = load(r, period, today, true)? else {
                return Ok(None);
            };
            let mut points = Vec::with_capacity(ctx.period.buckets.len());
            for bucket in &ctx.period.buckets {
                let (own, owe) = sides(&ctx, &r.own_balances_as_of(bucket.last)?, bucket.last)?;
                let net = add(&own, &owe)?;
                points.push(NetWorthPoint {
                    bucket: *bucket,
                    own,
                    owe,
                    net,
                });
            }
            let today_net = match points.iter().find(|p| p.bucket.last == today) {
                Some(p) => p.net.clone(),
                None => net_at(&ctx, r, today)?,
            };
            let last_net = match points.last() {
                Some(p) if p.bucket.last == ctx.period.last => p.net.clone(),
                _ => net_at(&ctx, r, ctx.period.last)?,
            };
            // Nothing lies before the first representable day: it starts from zero.
            let before = match ctx.period.first.yesterday() {
                Ok(day) => net_at(&ctx, r, day)?,
                Err(_) => {
                    sides(&ctx, &HashMap::new(), ctx.period.first).and_then(|(a, b)| add(&a, &b))?
                }
            };
            let change = subtract(&last_net, &before)?;
            let balance_sheet = balance_sheet(&ctx, &r.own_balances_as_of(ctx.period.last)?, sign)?;
            let nets: Vec<&AggregateValuation> = points.iter().map(|p| &p.net).collect();
            let missing = missing_ranges(&nets);
            Ok(Some(NetWorthReport {
                period: ctx.period.clone(),
                points,
                today_net,
                change,
                balance_sheet,
                missing,
                empty_period: ctx.empty_period,
            }))
        })
    }
}
