//! Sidebar balances (FEAT-ACCOUNTS §3.3–3.6).

use kuducash_app::queries::sidebar::{
    CategoryPeriod, Holding, SidebarBalances, SidebarValue, SignMode,
};
use kuducash_domain::money::Money;
use kuducash_domain::price::{AggregateValuation, PriceUse, Valuation, ValuationStatus};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::wire::{DateText, DecimalText, IdText};

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum CategoryPeriodDto {
    ThisMonth,
    ThisYear,
    None,
}

impl From<CategoryPeriodDto> for CategoryPeriod {
    fn from(p: CategoryPeriodDto) -> Self {
        match p {
            CategoryPeriodDto::ThisMonth => CategoryPeriod::ThisMonth,
            CategoryPeriodDto::ThisYear => CategoryPeriod::ThisYear,
            CategoryPeriodDto::None => CategoryPeriod::None,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum SignModeDto {
    Plain,
    Expert,
}

impl From<SignMode> for SignModeDto {
    fn from(s: SignMode) -> Self {
        match s {
            SignMode::Plain => SignModeDto::Plain,
            SignMode::Expert => SignModeDto::Expert,
        }
    }
}

impl From<SignModeDto> for SignMode {
    fn from(s: SignModeDto) -> Self {
        match s {
            SignModeDto::Plain => SignMode::Plain,
            SignModeDto::Expert => SignMode::Expert,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct MoneyDto {
    pub amount: DecimalText,
    pub commodity: IdText,
}

impl From<&Money> for MoneyDto {
    fn from(m: &Money) -> Self {
        MoneyDto {
            amount: m.amount().into(),
            commodity: m.commodity().as_uuid().into(),
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum ValuationStatusDto {
    Exact,
    Converted,
    Stale,
    Missing,
}

impl From<ValuationStatus> for ValuationStatusDto {
    fn from(s: ValuationStatus) -> Self {
        match s {
            ValuationStatus::Exact => ValuationStatusDto::Exact,
            ValuationStatus::Converted => ValuationStatusDto::Converted,
            ValuationStatus::Stale => ValuationStatusDto::Stale,
            ValuationStatus::Missing => ValuationStatusDto::Missing,
        }
    }
}

/// A price a conversion used; `inverse` when it was used as `1 / value`.
#[derive(Serialize, Deserialize, TS)]
pub struct PriceUseDto {
    pub id: IdText,
    pub date: DateText,
    pub inverse: bool,
}

fn uses(p: &[PriceUse]) -> Vec<PriceUseDto> {
    p.iter()
        .map(|u| PriceUseDto {
            id: u.id.as_uuid().into(),
            date: u.date.into(),
            inverse: u.inverse,
        })
        .collect()
}

#[derive(Serialize, Deserialize, TS)]
pub struct ValuationDto {
    pub status: ValuationStatusDto,
    pub amount: Option<MoneyDto>,
    pub prices_used: Vec<PriceUseDto>,
}

impl From<&Valuation> for ValuationDto {
    fn from(v: &Valuation) -> Self {
        ValuationDto {
            status: v.status.into(),
            amount: v.amount.as_ref().map(MoneyDto::from),
            prices_used: uses(&v.prices_used),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct AggregateValuationDto {
    pub status: ValuationStatusDto,
    pub known: MoneyDto,
    pub unconverted: Vec<MoneyDto>,
    pub prices_used: Vec<PriceUseDto>,
}

impl From<&AggregateValuation> for AggregateValuationDto {
    fn from(v: &AggregateValuation) -> Self {
        AggregateValuationDto {
            status: v.status.into(),
            known: (&v.known).into(),
            unconverted: v.unconverted.iter().map(MoneyDto::from).collect(),
            prices_used: uses(&v.prices_used),
        }
    }
}

/// A holding's quantity and the price it was valued with (FEAT-ACCOUNTS 3.3).
#[derive(Serialize, Deserialize, TS)]
pub struct HoldingDto {
    pub quantity: MoneyDto,
    pub unit_price: Option<MoneyDto>,
    pub price_date: Option<DateText>,
}

impl From<&Holding> for HoldingDto {
    fn from(h: &Holding) -> Self {
        HoldingDto {
            quantity: (&h.quantity).into(),
            unit_price: h.unit_price.as_ref().map(MoneyDto::from),
            price_date: h.price_date.map(Into::into),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SidebarValueDto {
    Balance {
        money: MoneyDto,
    },
    Valued {
        valuation: ValuationDto,
        holding: HoldingDto,
    },
    Aggregate {
        aggregate: AggregateValuationDto,
    },
    NotShown,
}

#[derive(Serialize, Deserialize, TS)]
pub struct SidebarRowDto {
    pub account: IdText,
    pub value: SidebarValueDto,
}

/// Rows `offset .. offset + rows.len()` of `total`, in account id order, and the net
/// worth, which comes with every page.
#[derive(Serialize, Deserialize, TS)]
pub struct SidebarBalancesDto {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<SidebarRowDto>,
    pub net_worth: AggregateValuationDto,
}

impl SidebarBalancesDto {
    /// One page of the balances.
    #[must_use]
    pub fn page(b: &SidebarBalances, offset: u64, limit: u32) -> SidebarBalancesDto {
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let take = usize::try_from(limit).unwrap_or(usize::MAX);
        SidebarBalancesDto {
            total: b.rows.len() as u64,
            offset,
            rows: b
                .rows
                .iter()
                .skip(start)
                .take(take)
                .map(|r| SidebarRowDto {
                    account: r.account.as_uuid().into(),
                    value: match &r.value {
                        SidebarValue::Balance(m) => SidebarValueDto::Balance { money: m.into() },
                        SidebarValue::Valued { valuation, holding } => SidebarValueDto::Valued {
                            valuation: valuation.into(),
                            holding: holding.into(),
                        },
                        SidebarValue::Aggregate(a) => SidebarValueDto::Aggregate {
                            aggregate: a.into(),
                        },
                        SidebarValue::NotShown => SidebarValueDto::NotShown,
                    },
                })
                .collect(),
            net_worth: (&b.net_worth).into(),
        }
    }
}
