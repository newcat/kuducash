//! FEAT-OVERVIEW: the Overview view's queries.

use jiff::civil::Date;

use ocash_domain::account::{AccountClass, AccountTree};
use ocash_domain::ids::{AccountId, CommodityId};

use super::prices::held_price_states;
use super::search::{
    SearchCriteria, SearchResultRow, SearchSort, SearchSortKey, page_in, rows_for,
};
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

impl<S: BookStore> BookSession<S> {
    /// Missing and stale prices of held commodities, reconciliations in progress and the
    /// transactions of the next 7 days (FEAT-OVERVIEW AC4-AC8). `today` is the device's
    /// local date.
    pub fn overview_attention(&self, today: Date) -> Result<OverviewAttention, AppError> {
        let tomorrow = today.tomorrow().map_err(|_| AppError::InvalidRequest {
            code: "overview.date",
        })?;
        let last = today
            .checked_add(jiff::Span::new().days(COMING_UP_DAYS))
            .map_err(|_| AppError::InvalidRequest {
                code: "overview.date",
            })?;
        self.store().read(|r| {
            let mut missing_prices = Vec::new();
            let mut stale_prices = Vec::new();
            for (commodity, price) in held_price_states(r, today)? {
                match price {
                    None => missing_prices.push(commodity),
                    Some(p) if p.stale => stale_prices.push(StalePrice {
                        commodity,
                        age_days: p.age_days.unwrap_or(0),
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
            let criteria = SearchCriteria {
                terms: Vec::new(),
                close_matches: false,
                from: Some(tomorrow),
                to: Some(last),
                account: None,
                amount_from: None,
                amount_to: None,
                status: None,
                sort: SearchSort {
                    key: SearchSortKey::Date,
                    descending: false,
                },
                language: "en".into(),
                sign: SignMode::Plain,
            };
            let page = page_in(r, &criteria, today, 0, COMING_UP_ROWS)?;
            Ok(OverviewAttention {
                missing_prices,
                stale_prices,
                reconciliations,
                coming_up_total: page.total,
                coming_up: page.rows,
            })
        })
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
