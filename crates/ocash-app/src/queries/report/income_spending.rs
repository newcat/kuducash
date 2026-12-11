//! Income and spending per bucket and the income statement (FEAT-REPORTS-BASIC 3, 5).

use std::collections::HashSet;
use std::fmt;

use jiff::civil::Date;
use ocash_domain::account::AccountClass;
use ocash_domain::ids::AccountId;
use ocash_domain::price::AggregateValuation;
use ocash_domain::report::{Bucket, ReportPeriod, ResolvedPeriod};

use super::{MissingPrice, ReportContext, ReportSide, flow_value, load, missing_ranges, subtract};
use crate::AppError;
use crate::ports::{BookStore, FlowSum};
use crate::session::BookSession;

/// One bucket's income and spending, both positive; `difference` is income less
/// spending (positive = saved).
#[derive(Clone, PartialEq, Eq)]
pub struct FlowBucket {
    pub bucket: Bucket,
    pub income: AggregateValuation,
    pub spending: AggregateValuation,
    pub difference: AggregateValuation,
}

/// A category of the income statement with its total including sub-categories
/// (decision 9).
#[derive(Clone, PartialEq, Eq)]
pub struct CategoryRow {
    pub account: AccountId,
    pub depth: u8,
    pub total: AggregateValuation,
}

#[derive(Clone, PartialEq, Eq)]
pub struct IncomeSpendingReport {
    pub period: ResolvedPeriod,
    pub buckets: Vec<FlowBucket>,
    pub income: AggregateValuation,
    pub spending: AggregateValuation,
    pub difference: AggregateValuation,
    /// The Income tree, then the Expense tree, in tree order.
    pub income_statement: Vec<CategoryRow>,
    pub missing: Vec<MissingPrice>,
    /// No transaction dated within the period (decision 7).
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

redacted_debug!(FlowBucket, CategoryRow, IncomeSpendingReport);

/// The flows dated within `[from, to]`; `flows` is ordered by date.
fn within(flows: &[FlowSum], from: Date, to: Date) -> &[FlowSum] {
    let start = flows.partition_point(|f| f.date < from);
    let end = flows.partition_point(|f| f.date <= to);
    &flows[start..end.max(start)]
}

fn class_accounts(ctx: &ReportContext, class: AccountClass) -> HashSet<AccountId> {
    ctx.classes
        .iter()
        .filter(|(_, c)| **c == class)
        .map(|(id, _)| *id)
        .collect()
}

/// The categories of one class in tree order, each valued with its descendants.
fn statement_rows(
    ctx: &ReportContext,
    flows: &[FlowSum],
    class: AccountClass,
    side: ReportSide,
    rows: &mut Vec<CategoryRow>,
) -> Result<(), AppError> {
    let mut pending: Vec<(AccountId, u8)> = ctx
        .tree
        .children(None)
        .into_iter()
        .filter(|a| a.class == class)
        .map(|a| (a.id, 0))
        .rev()
        .collect();
    while let Some((id, depth)) = pending.pop() {
        let mut accounts: HashSet<AccountId> = ctx.tree.descendants(id).into_iter().collect();
        accounts.insert(id);
        let total = flow_value(
            ctx,
            flows,
            &accounts,
            ctx.period.first,
            ctx.period.last,
            side,
        )?;
        rows.push(CategoryRow {
            account: id,
            depth,
            total,
        });
        pending.extend(
            ctx.tree
                .children(Some(id))
                .into_iter()
                .map(|a| (a.id, depth.saturating_add(1)))
                .rev(),
        );
    }
    Ok(())
}

impl<S: BookStore> BookSession<S> {
    /// Income and spending per bucket, the period's totals and the income statement
    /// (FEAT-REPORTS-BASIC 5). `None` for a book without transactions (9.1).
    pub fn report_income_and_spending(
        &self,
        period: ReportPeriod,
        today: Date,
    ) -> Result<Option<IncomeSpendingReport>, AppError> {
        self.store().read(|r| {
            let Some(ctx) = load(r, period, today, false)? else {
                return Ok(None);
            };
            // Read once; each bucket takes its date slice.
            let flows = r.category_flows(ctx.period.first, ctx.period.last)?;
            let income_accounts = class_accounts(&ctx, AccountClass::Income);
            let spending_accounts = class_accounts(&ctx, AccountClass::Expense);
            let mut buckets = Vec::with_capacity(ctx.period.buckets.len());
            for bucket in &ctx.period.buckets {
                let slice = within(&flows, bucket.first, bucket.last);
                let income = flow_value(
                    &ctx,
                    slice,
                    &income_accounts,
                    bucket.first,
                    bucket.last,
                    ReportSide::Income,
                )?;
                let spending = flow_value(
                    &ctx,
                    slice,
                    &spending_accounts,
                    bucket.first,
                    bucket.last,
                    ReportSide::Spending,
                )?;
                let difference = subtract(&income, &spending)?;
                buckets.push(FlowBucket {
                    bucket: *bucket,
                    income,
                    spending,
                    difference,
                });
            }
            let (first, last) = (ctx.period.first, ctx.period.last);
            let income = flow_value(
                &ctx,
                &flows,
                &income_accounts,
                first,
                last,
                ReportSide::Income,
            )?;
            let spending = flow_value(
                &ctx,
                &flows,
                &spending_accounts,
                first,
                last,
                ReportSide::Spending,
            )?;
            let difference = subtract(&income, &spending)?;
            let mut income_statement = Vec::new();
            statement_rows(
                &ctx,
                &flows,
                AccountClass::Income,
                ReportSide::Income,
                &mut income_statement,
            )?;
            statement_rows(
                &ctx,
                &flows,
                AccountClass::Expense,
                ReportSide::Spending,
                &mut income_statement,
            )?;
            let differences: Vec<&AggregateValuation> =
                buckets.iter().map(|b| &b.difference).collect();
            let missing = missing_ranges(&differences);
            Ok(Some(IncomeSpendingReport {
                period: ctx.period.clone(),
                buckets,
                income,
                spending,
                difference,
                income_statement,
                missing,
                empty_period: ctx.empty_period,
            }))
        })
    }
}
