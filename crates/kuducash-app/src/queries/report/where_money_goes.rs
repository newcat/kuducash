//! Where the money goes: the ranked categories of one level (FEAT-REPORTS-BASIC 6).

use std::collections::HashSet;

use jiff::civil::Date;
use kuducash_domain::account::AccountClass;
use kuducash_domain::ids::AccountId;
use kuducash_domain::price::AggregateValuation;
use kuducash_domain::report::rank::{BAR_LIMIT, Ranked, Share, rank_positive, share};
use kuducash_domain::report::{ReportPeriod, ResolvedPeriod};
use rust_decimal::Decimal;

use super::{
    MissingPrice, ReportContext, ReportSide, add, flow_value, load, missing_ranges, within,
};
use crate::AppError;
use crate::ports::{BookStore, FlowSum};
use crate::session::BookSession;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BarKind {
    /// A category of the level; `has_children` means it drills down.
    Category { has_children: bool },
    /// Splits on the drilled-into category itself.
    Directly,
    /// The positive categories beyond the tenth, folded.
    Other { count: u32 },
}

#[derive(Clone, PartialEq, Eq)]
pub struct Bar {
    pub kind: BarKind,
    pub account: Option<AccountId>,
    pub total: AggregateValuation,
    pub share: Option<Share>,
}

/// A category of the level or one of its sub-categories, for the table (6.7).
#[derive(Clone, PartialEq, Eq)]
pub struct LevelRow {
    pub account: AccountId,
    /// 0 for the level's own items.
    pub depth: u8,
    /// The splits on the drilled-into category itself.
    pub directly: bool,
    pub total: AggregateValuation,
    pub share: Option<Share>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct WhereMoneyGoesReport {
    pub period: ResolvedPeriod,
    pub side: ReportSide,
    pub category: Option<AccountId>,
    /// Breadcrumb from the top level down to `category`.
    pub path: Vec<AccountId>,
    /// At most ten categories, then Other.
    pub bars: Vec<Bar>,
    pub rows: Vec<LevelRow>,
    /// The level's net total.
    pub total: AggregateValuation,
    pub missing: Vec<MissingPrice>,
    pub empty_period: bool,
}

redacted_debug!(Bar, LevelRow, WhereMoneyGoesReport);

/// An item of the level before ranking.
struct Item {
    account: AccountId,
    kind: BarKind,
    total: AggregateValuation,
    tie: (String, AccountId),
}

fn with_descendants(ctx: &ReportContext, id: AccountId) -> HashSet<AccountId> {
    let mut accounts: HashSet<AccountId> = ctx.tree.descendants(id).into_iter().collect();
    accounts.insert(id);
    accounts
}

fn level_share(part: &AggregateValuation, net: Decimal) -> Option<Share> {
    share(part.known.amount(), net)
}

fn is_zero(v: &AggregateValuation) -> bool {
    v.known.amount().is_zero() && v.unconverted.is_empty()
}

/// The rows of `id`'s subtree in tree order, `id` at `depth`.
fn subtree_rows(
    ctx: &ReportContext,
    flows: &[FlowSum],
    side: ReportSide,
    net: Decimal,
    id: AccountId,
    rows: &mut Vec<LevelRow>,
) -> Result<(), AppError> {
    let mut pending = vec![(id, 0u8)];
    while let Some((id, depth)) = pending.pop() {
        let total = flow_value(
            ctx,
            flows,
            &with_descendants(ctx, id),
            ctx.period.first,
            ctx.period.last,
            side,
        )?;
        rows.push(LevelRow {
            account: id,
            depth,
            directly: false,
            share: level_share(&total, net),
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
    /// The categories of one level of `side`, largest first (FEAT-REPORTS-BASIC 6).
    /// `category` drills into that category; `None` shows the top level. `None` for a
    /// book without transactions (9.1).
    pub fn report_where_the_money_goes(
        &self,
        period: ReportPeriod,
        today: Date,
        side: ReportSide,
        category: Option<AccountId>,
    ) -> Result<Option<WhereMoneyGoesReport>, AppError> {
        self.store().read(|r| {
            let Some(ctx) = load(r, period, today, false)? else {
                return Ok(None);
            };
            let class = match side {
                ReportSide::Spending => AccountClass::Expense,
                ReportSide::Income => AccountClass::Income,
            };
            let bad = AppError::InvalidRequest {
                code: "report.category",
            };
            let mut path = Vec::new();
            if let Some(id) = category {
                match ctx.tree.get(id) {
                    Some(a) if a.class == class => {}
                    _ => return Err(bad),
                }
                let mut current = Some(id);
                while let Some(c) = current {
                    path.push(c);
                    current = ctx.tree.get(c).and_then(|a| a.parent);
                }
                path.reverse();
            }
            let (first, last) = (ctx.period.first, ctx.period.last);
            let flows = r.category_flows(first, last)?;
            let children: Vec<_> = ctx
                .tree
                .children(category)
                .into_iter()
                .filter(|a| a.class == class)
                .collect();

            // The level's net total and, per bucket, its totals for the missing ranges.
            let mut level_accounts: HashSet<AccountId> = HashSet::new();
            for a in &children {
                level_accounts.extend(with_descendants(&ctx, a.id));
            }
            level_accounts.extend(category);
            let total = flow_value(&ctx, &flows, &level_accounts, first, last, side)?;
            let net = total.known.amount();

            let mut items = Vec::new();
            for a in &children {
                items.push(Item {
                    account: a.id,
                    kind: BarKind::Category {
                        has_children: !ctx.tree.children(Some(a.id)).is_empty(),
                    },
                    total: flow_value(
                        &ctx,
                        &flows,
                        &with_descendants(&ctx, a.id),
                        first,
                        last,
                        side,
                    )?,
                    tie: (a.name.key(), a.id),
                });
            }
            let mut rows = Vec::new();
            for a in &children {
                subtree_rows(&ctx, &flows, side, net, a.id, &mut rows)?;
            }
            if let Some(id) = category {
                let own: HashSet<AccountId> = [id].into();
                let directly = flow_value(&ctx, &flows, &own, first, last, side)?;
                if !is_zero(&directly) {
                    rows.push(LevelRow {
                        account: id,
                        depth: 0,
                        directly: true,
                        share: level_share(&directly, net),
                        total: directly.clone(),
                    });
                    let name = ctx.tree.get(id).map(|a| a.name.key()).unwrap_or_default();
                    items.push(Item {
                        account: id,
                        kind: BarKind::Directly,
                        total: directly,
                        tie: (name, id),
                    });
                }
            }

            let keyed: Vec<(usize, Decimal, (String, AccountId))> = items
                .iter()
                .enumerate()
                .map(|(i, item)| (i, item.total.known.amount(), item.tie.clone()))
                .collect();
            let Ranked { shown, folded } = rank_positive(&keyed, BAR_LIMIT);
            let mut bars: Vec<Bar> = shown
                .iter()
                .map(|&i| Bar {
                    kind: items[i].kind,
                    account: Some(items[i].account),
                    share: level_share(&items[i].total, net),
                    total: items[i].total.clone(),
                })
                .collect();
            if let Some((&head, rest)) = folded.split_first() {
                let mut other = items[head].total.clone();
                for &i in rest {
                    other = add(&other, &items[i].total)?;
                }
                bars.push(Bar {
                    kind: BarKind::Other {
                        count: u32::try_from(folded.len()).unwrap_or(u32::MAX),
                    },
                    account: None,
                    share: level_share(&other, net),
                    total: other,
                });
            }

            // Missing prices over the period's buckets, as in income and spending.
            let mut per_bucket = Vec::with_capacity(ctx.period.buckets.len());
            for b in &ctx.period.buckets {
                per_bucket.push(flow_value(
                    &ctx,
                    within(&flows, b.first, b.last),
                    &level_accounts,
                    b.first,
                    b.last,
                    side,
                )?);
            }
            let refs: Vec<&AggregateValuation> = per_bucket.iter().collect();
            let missing = missing_ranges(&refs);
            Ok(Some(WhereMoneyGoesReport {
                period: ctx.period.clone(),
                side,
                category,
                path,
                bars,
                rows,
                total,
                missing,
                empty_period: ctx.empty_period,
            }))
        })
    }
}
