//! Spending over time: top-level Expense categories per bucket (FEAT-REPORTS-BASIC 7).

use std::collections::HashSet;

use jiff::civil::Date;
use kuducash_domain::account::AccountClass;
use kuducash_domain::ids::AccountId;
use kuducash_domain::money::Money;
use kuducash_domain::price::AggregateValuation;
use kuducash_domain::report::rank::{COLOURED_CATEGORIES, rank_positive};
use kuducash_domain::report::{ReportPeriod, ResolvedPeriod};
use rust_decimal::Decimal;

use super::{
    MissingPrice, ReportContext, ReportSide, add, flow_value, load, missing_ranges, within,
};
use crate::AppError;
use crate::ports::{BookStore, FlowSum};
use crate::session::BookSession;

/// The colour of "Other" (`--k-color-chart-8`).
const OTHER_COLOUR: u8 = 8;

/// One category (or Other) across the buckets. Cells hold the real value, which may be
/// negative, and the table and tooltip show them; the chart draws `stack`.
#[derive(Clone, PartialEq, Eq)]
pub struct SeriesRow {
    /// `None` = Other.
    pub account: Option<AccountId>,
    /// 1..=8; 8 = Other.
    pub colour: u8,
    pub cells: Vec<AggregateValuation>,
    /// What the column chart stacks per bucket: the positive known part of each cell
    /// (7.4), keeping the cell's unconverted amounts and status. Never negative.
    pub stack: Vec<AggregateValuation>,
    pub total: AggregateValuation,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SpendingOverTimeReport {
    pub period: ResolvedPeriod,
    /// At most 7 coloured categories in rank order, then Other if any.
    pub series: Vec<SeriesRow>,
    /// The categories inside Other, for the table (colour 8).
    pub folded: Vec<SeriesRow>,
    pub column_totals: Vec<AggregateValuation>,
    pub total: AggregateValuation,
    pub missing: Vec<MissingPrice>,
    pub empty_period: bool,
}

redacted_debug!(SeriesRow, SpendingOverTimeReport);

/// `accounts` valued per bucket, from the date slices of `flows`.
fn per_bucket(
    ctx: &ReportContext,
    flows: &[FlowSum],
    accounts: &HashSet<AccountId>,
) -> Result<Vec<AggregateValuation>, AppError> {
    ctx.period
        .buckets
        .iter()
        .map(|b| {
            flow_value(
                ctx,
                within(flows, b.first, b.last),
                accounts,
                b.first,
                b.last,
                ReportSide::Spending,
            )
        })
        .collect()
}

/// A cell as it is stacked: negative known spending contributes zero (7.4).
fn stacked(cell: &AggregateValuation) -> AggregateValuation {
    let mut s = cell.clone();
    if s.known.amount() < Decimal::ZERO {
        s.known = Money::new(Decimal::ZERO, s.known.commodity());
    }
    s
}

/// Nothing at all in any bucket: zero known and nothing unconverted.
fn is_always_zero(row: &SeriesRow) -> bool {
    row.cells
        .iter()
        .all(|c| c.known.amount().is_zero() && c.unconverted.is_empty())
}

/// The sum of rows' cells, stacks and totals, as one row.
fn sum_rows(rows: &[SeriesRow]) -> Result<Option<SeriesRow>, AppError> {
    let Some((head, rest)) = rows.split_first() else {
        return Ok(None);
    };
    let mut cells = head.cells.clone();
    let mut stack = head.stack.clone();
    let mut total = head.total.clone();
    for row in rest {
        for (cell, other) in cells.iter_mut().zip(&row.cells) {
            *cell = add(cell, other)?;
        }
        for (cell, other) in stack.iter_mut().zip(&row.stack) {
            *cell = add(cell, other)?;
        }
        total = add(&total, &row.total)?;
    }
    Ok(Some(SeriesRow {
        account: None,
        colour: OTHER_COLOUR,
        cells,
        stack,
        total,
    }))
}

impl<S: BookStore> BookSession<S> {
    /// Spending per top-level Expense category and bucket (FEAT-REPORTS-BASIC 7). The 7
    /// categories with the largest known spending over the whole period are coloured;
    /// every other top-level category, including those with zero or negative totals,
    /// folds into Other. `None` for a book without transactions (9.1).
    pub fn report_spending_over_time(
        &self,
        period: ReportPeriod,
        today: Date,
    ) -> Result<Option<SpendingOverTimeReport>, AppError> {
        self.store().read(|r| {
            let Some(ctx) = load(r, period, today, false)? else {
                return Ok(None);
            };
            let (first, last) = (ctx.period.first, ctx.period.last);
            let flows = r.category_flows(first, last)?;
            let tops: Vec<_> = ctx
                .tree
                .children(None)
                .into_iter()
                .filter(|a| a.class == AccountClass::Expense)
                .collect();

            let mut rows: Vec<SeriesRow> = Vec::with_capacity(tops.len());
            let mut keyed: Vec<(usize, Decimal, (String, AccountId))> = Vec::new();
            for (i, a) in tops.iter().enumerate() {
                let mut accounts: HashSet<AccountId> =
                    ctx.tree.descendants(a.id).into_iter().collect();
                accounts.insert(a.id);
                let total = flow_value(&ctx, &flows, &accounts, first, last, ReportSide::Spending)?;
                keyed.push((i, total.known.amount(), (a.name.key(), a.id)));
                let cells = per_bucket(&ctx, &flows, &accounts)?;
                rows.push(SeriesRow {
                    account: Some(a.id),
                    colour: OTHER_COLOUR,
                    stack: cells.iter().map(stacked).collect(),
                    cells,
                    total,
                });
            }

            let ranked = rank_positive(&keyed, COLOURED_CATEGORIES);
            // Everything not shown: the ranked positives, then zero and negative totals.
            let mut inside: Vec<usize> = ranked.folded;
            let mut rest: Vec<&(usize, Decimal, (String, AccountId))> =
                keyed.iter().filter(|k| k.1 <= Decimal::ZERO).collect();
            rest.sort_by(|a, b| a.2.cmp(&b.2));
            inside.extend(rest.into_iter().map(|k| k.0));

            let mut series = Vec::with_capacity(COLOURED_CATEGORIES + 1);
            for (colour, &i) in (1u8..).zip(&ranked.shown) {
                let mut row = rows[i].clone();
                row.colour = colour;
                series.push(row);
            }
            // A folded category with nothing in any bucket adds nothing (7.7).
            let folded: Vec<SeriesRow> = inside
                .iter()
                .map(|&i| rows[i].clone())
                .filter(|r| !is_always_zero(r))
                .collect();
            if let Some(other) = sum_rows(&folded)? {
                series.push(other);
            }

            let expense: HashSet<AccountId> = ctx
                .classes
                .iter()
                .filter(|(_, c)| **c == AccountClass::Expense)
                .map(|(id, _)| *id)
                .collect();
            let column_totals = per_bucket(&ctx, &flows, &expense)?;
            let total = flow_value(&ctx, &flows, &expense, first, last, ReportSide::Spending)?;
            let refs: Vec<&AggregateValuation> = column_totals.iter().collect();
            let missing = missing_ranges(&refs);
            Ok(Some(SpendingOverTimeReport {
                period: ctx.period.clone(),
                series,
                folded,
                column_totals,
                total,
                missing,
                empty_period: ctx.empty_period,
            }))
        })
    }
}
