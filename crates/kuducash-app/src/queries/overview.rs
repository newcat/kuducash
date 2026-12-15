//! FEAT-OVERVIEW: the Overview view's queries.

use jiff::civil::Date;

use kuducash_domain::account::{AccountClass, AccountTree};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::price::AggregateValuation;
use kuducash_domain::report::{ReportPeriod, YearMonth};

use super::prices::held_price_states;
use super::report::{BarKind, ReportSide, subtract};
use super::search::{SearchCriteria, SearchPage, SearchResultRow, page_in, rows_for};
use super::sidebar::SignMode;
use crate::AppError;
use crate::ports::BookStore;
use crate::session::BookSession;

/// The most transactions `recent_transactions` returns.
pub const RECENT_LIMIT_MAX: u32 = 50;

/// How many Coming up transactions the view shows as sub-lines.
const COMING_UP_ROWS: u32 = 3;
/// Coming up covers tomorrow through today plus this many days.
const COMING_UP_DAYS: i8 = 7;

/// A held commodity whose price is stale today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StalePrice {
    pub commodity: CommodityId,
    /// Days from the price's date to today; 0 for a price dated after today, which has
    /// no age.
    pub age_days: u32,
}

/// An account with a reconciliation in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingReconciliation {
    pub account: AccountId,
    pub statement_date: Date,
}

/// What needs the user's attention (FEAT-OVERVIEW 3).
#[derive(Clone, PartialEq, Eq)]
pub struct OverviewAttention {
    /// Held commodities without any price, in Update prices' order (3.1).
    pub missing_prices: Vec<CommodityId>,
    /// Held commodities whose price is stale today, in Update prices' order (3.2).
    pub stale_prices: Vec<StalePrice>,
    /// In sidebar (tree) order (3.3).
    pub reconciliations: Vec<PendingReconciliation>,
    /// Transactions dated tomorrow through today + 7, voided ones included (3.4).
    pub coming_up_total: u64,
    /// The first 3 of them, date ascending.
    pub coming_up: Vec<SearchResultRow>,
}

impl std::fmt::Debug for OverviewAttention {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OverviewAttention([redacted])")
    }
}

/// The period of the key figures (FEAT-OVERVIEW 1.6): the current month or the current
/// year, both through today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverviewPeriod {
    ThisMonth,
    ThisYear,
}

/// Net worth today, its change over the period and the last 12 month-end values
/// (FEAT-OVERVIEW 2.1).
#[derive(Clone, PartialEq, Eq)]
pub struct OverviewNetWorth {
    pub today: AggregateValuation,
    /// Today against the day before the period began.
    pub change: AggregateValuation,
    /// 12 points; the last equals `today`.
    pub points: Vec<AggregateValuation>,
}

/// The period's income and spending (FEAT-OVERVIEW 2.2).
#[derive(Clone, PartialEq, Eq)]
pub struct OverviewIncomeSpending {
    pub income: AggregateValuation,
    pub spending: AggregateValuation,
    pub difference: AggregateValuation,
}

/// A top-level spending category of the period.
#[derive(Clone, PartialEq, Eq)]
pub struct TopCategory {
    pub account: AccountId,
    pub total: AggregateValuation,
}

/// The period's biggest spending categories (FEAT-OVERVIEW 2.3).
#[derive(Clone, PartialEq, Eq)]
pub struct OverviewTopSpending {
    /// At most 3, largest first, each with a positive known part.
    pub categories: Vec<TopCategory>,
    /// The period's whole spending, not only the listed categories.
    pub total: AggregateValuation,
    /// The category the tile is drilled into (AC18); `None` at the top level.
    pub category: Option<AccountId>,
}

macro_rules! redacted_debug {
    ($($t:ident),*) => {$(
        impl std::fmt::Debug for $t {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(concat!(stringify!($t), "([redacted])"))
            }
        }
    )*};
}
redacted_debug!(
    OverviewNetWorth,
    OverviewIncomeSpending,
    TopCategory,
    OverviewTopSpending
);

/// The number of top categories the tile lists.
const TOP_CATEGORIES: usize = 3;

/// The current month as a one-month custom period.
fn month_period(today: Date) -> Result<ReportPeriod, AppError> {
    let m = YearMonth::new(today.year(), today.month())
        .map_err(|e| AppError::InvalidRequest { code: e.code() })?;
    Ok(ReportPeriod::Custom { from: m, to: m })
}

/// The report period of the key figures. The year uses the reports' This year, so the
/// tiles equal those reports opened with it.
fn figures_period(today: Date, period: OverviewPeriod) -> Result<ReportPeriod, AppError> {
    match period {
        OverviewPeriod::ThisMonth => month_period(today),
        OverviewPeriod::ThisYear => Ok(ReportPeriod::ThisYear),
    }
}

/// Tomorrow through today + 7, clamped to the last representable date; `None` when
/// tomorrow itself isn't representable.
fn coming_up_window(today: Date) -> Option<(Date, Date)> {
    let tomorrow = today.tomorrow().ok()?;
    let last = today
        .checked_add(jiff::Span::new().days(COMING_UP_DAYS))
        .unwrap_or(Date::MAX);
    Some((tomorrow, last))
}

/// The absolute distance in days between two dates.
fn distance_days(a: Date, b: Date) -> u32 {
    let hours = a.duration_since(b).as_hours() / 24;
    u32::try_from(hours.unsigned_abs()).unwrap_or(u32::MAX)
}

impl<S: BookStore> BookSession<S> {
    /// Missing and stale prices of held commodities, reconciliations in progress and the
    /// transactions of the next 7 days (FEAT-OVERVIEW AC4-AC8). `today` is the device's
    /// local date.
    pub fn overview_attention(&self, today: Date) -> Result<OverviewAttention, AppError> {
        let window = coming_up_window(today);
        self.store().read(|r| {
            let mut missing_prices = Vec::new();
            let mut stale_prices = Vec::new();
            for (commodity, price) in held_price_states(r, today)? {
                match price {
                    None => missing_prices.push(commodity),
                    Some(p) if p.stale => stale_prices.push(StalePrice {
                        commodity,
                        age_days: p.age_days.unwrap_or_else(|| distance_days(today, p.date)),
                    }),
                    Some(_) => {}
                }
            }
            let tree = AccountTree::new(r.accounts()?, []);
            let mut reconciliations = Vec::new();
            for class in [AccountClass::Asset, AccountClass::Liability] {
                let mut pending: Vec<_> = tree
                    .children(None)
                    .into_iter()
                    .filter(|a| a.class == class)
                    .rev()
                    .collect();
                while let Some(a) = pending.pop() {
                    if let Some(s) = &a.pending_statement {
                        reconciliations.push(PendingReconciliation {
                            account: a.id,
                            statement_date: s.date,
                        });
                    }
                    pending.extend(tree.children(Some(a.id)).into_iter().rev());
                }
            }
            let criteria = SearchCriteria::plain(window.map(|w| w.0), window.map(|w| w.1), false);
            let page = if window.is_some() {
                page_in(r, &criteria, today, 0, COMING_UP_ROWS)?
            } else {
                // Tomorrow isn't representable: nothing can come up.
                SearchPage {
                    total: 0,
                    offset: 0,
                    rows: Vec::new(),
                }
            };
            Ok(OverviewAttention {
                missing_prices,
                stale_prices,
                reconciliations,
                coming_up_total: page.total,
                coming_up: page.rows,
            })
        })
    }

    /// Net worth today, its change since the day before the period began and the last 12
    /// points (FEAT-OVERVIEW AC1, AC4, AC16), from the Net worth report. `None` for an
    /// empty book.
    pub fn overview_net_worth(
        &self,
        today: Date,
        period: OverviewPeriod,
    ) -> Result<Option<OverviewNetWorth>, AppError> {
        let Some(report) =
            self.report_net_worth(ReportPeriod::LastTwelveMonths, today, SignMode::Plain)?
        else {
            return Ok(None);
        };
        let change = match period {
            OverviewPeriod::ThisMonth => {
                let points: Vec<&AggregateValuation> =
                    report.points.iter().map(|p| &p.net).collect();
                let (Some(last), Some(before)) = (
                    points.last(),
                    points.len().checked_sub(2).and_then(|i| points.get(i)),
                ) else {
                    return Err(AppError::InvalidRequest {
                        code: "report.period_empty",
                    });
                };
                subtract(last, before)?
            }
            // The 12 points need not reach back to 31 December (in December they start
            // in January), so the This year report supplies the change.
            OverviewPeriod::ThisYear => {
                self.report_net_worth(ReportPeriod::ThisYear, today, SignMode::Plain)?
                    .ok_or(AppError::InvalidRequest {
                        code: "report.period_empty",
                    })?
                    .change
            }
        };
        let points: Vec<AggregateValuation> = report.points.into_iter().map(|p| p.net).collect();
        Ok(Some(OverviewNetWorth {
            today: report.today_net,
            change,
            points,
        }))
    }

    /// The period's income, spending and difference (FEAT-OVERVIEW AC2, AC15, AC16), from
    /// the Income and spending report. `None` for an empty book.
    pub fn overview_income_spending(
        &self,
        today: Date,
        period: OverviewPeriod,
    ) -> Result<Option<OverviewIncomeSpending>, AppError> {
        let Some(r) = self.report_income_and_spending(figures_period(today, period)?, today)?
        else {
            return Ok(None);
        };
        Ok(Some(OverviewIncomeSpending {
            income: r.income,
            spending: r.spending,
            difference: r.difference,
        }))
    }

    /// The period's top 3 spending categories with a positive known part, in Where the
    /// money goes' order (FEAT-OVERVIEW AC3, AC16). `None` for an empty book.
    pub fn overview_top_spending(
        &self,
        today: Date,
        period: OverviewPeriod,
    ) -> Result<Option<OverviewTopSpending>, AppError> {
        let category = self.single_expense_chain()?;
        let Some(r) = self.report_where_the_money_goes(
            figures_period(today, period)?,
            today,
            ReportSide::Spending,
            category,
        )?
        else {
            return Ok(None);
        };
        let categories = r
            .bars
            .into_iter()
            .filter(|b| matches!(b.kind, BarKind::Category { .. }))
            .filter(|b| {
                b.total.known.amount().is_sign_positive() && !b.total.known.amount().is_zero()
            })
            .filter_map(|b| {
                Some(TopCategory {
                    account: b.account?,
                    total: b.total,
                })
            })
            .take(TOP_CATEGORIES)
            .collect();
        Ok(Some(OverviewTopSpending {
            categories,
            total: r.total,
            category,
        }))
    }

    /// The category Top spending drills into: from the top level of the Expense class, a
    /// level with exactly one category (hidden and placeholder ones included) that has
    /// sub-categories is descended into, repeatedly (FEAT-OVERVIEW 2.3, AC18). Depends on
    /// the account tree only.
    fn single_expense_chain(&self) -> Result<Option<AccountId>, AppError> {
        let tree = self
            .store()
            .read(|r| Ok(AccountTree::new(r.accounts()?, [])))?;
        let mut drilled = None;
        loop {
            let level: Vec<_> = tree
                .children(drilled)
                .into_iter()
                .filter(|a| a.class == AccountClass::Expense)
                .collect();
            let [only] = level.as_slice() else {
                return Ok(drilled);
            };
            if tree.children(Some(only.id)).is_empty() {
                return Ok(drilled);
            }
            drilled = Some(only.id);
        }
    }

    /// The `limit` transactions entered last (newest first, voided ones included) as
    /// Search result rows (FEAT-OVERVIEW AC9). `today` is the device's local date.
    pub fn recent_transactions(
        &self,
        today: Date,
        limit: u32,
    ) -> Result<Vec<SearchResultRow>, AppError> {
        if limit == 0 || limit > RECENT_LIMIT_MAX {
            return Err(AppError::InvalidRequest {
                code: "overview.limit",
            });
        }
        self.store().read(|r| {
            let ids = r.recent_transaction_ids(limit)?;
            rows_for(r, &ids, today)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn coming_up_window_clamps_at_the_last_date() {
        assert_eq!(
            coming_up_window(date(2026, 12, 9)),
            Some((date(2026, 12, 10), date(2026, 12, 16)))
        );
        let near = Date::MAX.yesterday().unwrap();
        assert_eq!(coming_up_window(near), Some((Date::MAX, Date::MAX)));
        assert_eq!(coming_up_window(Date::MAX), None);
    }
}
