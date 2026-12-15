//! The Overview view (FEAT-OVERVIEW): its three key figures, the attention list and the
//! recent transactions. Values are `AggregateValuationDto` (FEAT-OVERVIEW 6) and rows are
//! Search result rows.

use kuducash_app::queries::overview::{
    OverviewAttention, OverviewIncomeSpending, OverviewNetWorth, OverviewPeriod,
    OverviewTopSpending, PendingReconciliation, StalePrice, TopCategory,
};
use kuducash_domain::ids::{AccountId, CommodityId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::search::SearchResultRowDto;
use super::sidebar::AggregateValuationDto;
use crate::wire::{DateText, IdText};

/// Which key figure to compute.
#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverviewFigureDto {
    NetWorth,
    IncomeSpending,
    TopSpending,
}

/// The period of the key figures (FEAT-OVERVIEW 1.6).
#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverviewPeriodDto {
    ThisMonth,
    ThisYear,
}

impl From<OverviewPeriodDto> for OverviewPeriod {
    fn from(p: OverviewPeriodDto) -> Self {
        match p {
            OverviewPeriodDto::ThisMonth => OverviewPeriod::ThisMonth,
            OverviewPeriodDto::ThisYear => OverviewPeriod::ThisYear,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct OverviewFiguresRequest {
    pub today: DateText,
    pub figure: OverviewFigureDto,
    pub period: OverviewPeriodDto,
}

#[derive(Serialize, Deserialize, TS)]
pub struct TopCategoryDto {
    pub account: IdText,
    pub total: AggregateValuationDto,
}

/// One key figure, or the empty book (no Accounts to show).
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OverviewFigureResultDto {
    EmptyBook,
    NetWorth {
        today: AggregateValuationDto,
        change: AggregateValuationDto,
        points: Vec<AggregateValuationDto>,
    },
    IncomeSpending {
        income: AggregateValuationDto,
        spending: AggregateValuationDto,
        difference: AggregateValuationDto,
    },
    TopSpending {
        categories: Vec<TopCategoryDto>,
        total: AggregateValuationDto,
        /// The category the tile is drilled into; `null` at the top level.
        category: Option<IdText>,
    },
}

impl From<&OverviewNetWorth> for OverviewFigureResultDto {
    fn from(n: &OverviewNetWorth) -> Self {
        OverviewFigureResultDto::NetWorth {
            today: (&n.today).into(),
            change: (&n.change).into(),
            points: n.points.iter().map(Into::into).collect(),
        }
    }
}

impl From<&OverviewIncomeSpending> for OverviewFigureResultDto {
    fn from(m: &OverviewIncomeSpending) -> Self {
        OverviewFigureResultDto::IncomeSpending {
            income: (&m.income).into(),
            spending: (&m.spending).into(),
            difference: (&m.difference).into(),
        }
    }
}

impl From<&OverviewTopSpending> for OverviewFigureResultDto {
    fn from(t: &OverviewTopSpending) -> Self {
        OverviewFigureResultDto::TopSpending {
            categories: t.categories.iter().map(Into::into).collect(),
            total: (&t.total).into(),
            category: t.category.map(account_id),
        }
    }
}

impl From<&TopCategory> for TopCategoryDto {
    fn from(c: &TopCategory) -> Self {
        TopCategoryDto {
            account: account_id(c.account),
            total: (&c.total).into(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct OverviewAttentionRequest {
    pub today: DateText,
}

#[derive(Serialize, Deserialize, TS)]
pub struct StalePriceDto {
    pub commodity: IdText,
    pub age_days: u32,
}

#[derive(Serialize, Deserialize, TS)]
pub struct PendingReconciliationDto {
    pub account: IdText,
    pub statement_date: DateText,
}

#[derive(Serialize, Deserialize, TS)]
pub struct OverviewAttentionDto {
    pub missing_prices: Vec<IdText>,
    pub stale_prices: Vec<StalePriceDto>,
    pub reconciliations: Vec<PendingReconciliationDto>,
    pub coming_up_total: u64,
    pub coming_up: Vec<SearchResultRowDto>,
}

fn account_id(a: AccountId) -> IdText {
    a.as_uuid().into()
}

fn commodity_id(c: CommodityId) -> IdText {
    c.as_uuid().into()
}

impl From<&StalePrice> for StalePriceDto {
    fn from(s: &StalePrice) -> Self {
        StalePriceDto {
            commodity: commodity_id(s.commodity),
            age_days: s.age_days,
        }
    }
}

impl From<&PendingReconciliation> for PendingReconciliationDto {
    fn from(p: &PendingReconciliation) -> Self {
        PendingReconciliationDto {
            account: account_id(p.account),
            statement_date: p.statement_date.into(),
        }
    }
}

impl From<&OverviewAttention> for OverviewAttentionDto {
    fn from(a: &OverviewAttention) -> Self {
        OverviewAttentionDto {
            missing_prices: a.missing_prices.iter().map(|c| commodity_id(*c)).collect(),
            stale_prices: a.stale_prices.iter().map(Into::into).collect(),
            reconciliations: a.reconciliations.iter().map(Into::into).collect(),
            coming_up_total: a.coming_up_total,
            coming_up: a.coming_up.iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct RecentTransactionsRequest {
    pub today: DateText,
    pub limit: u32,
}
