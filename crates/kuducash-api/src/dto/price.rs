//! Prices (DOM-PRICE).

use kuducash_app::queries::prices::{
    PriceListPage, PriceUpdatePage, PriceUpdateRow, RowGroup, RowPosition,
};
use kuducash_app::session::{PriceDraft, PriceSet};
use kuducash_domain::ids::CommodityId;
use kuducash_domain::price::{Price, PriceSource};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::id;
use super::price_provider::PriceLookupDto;
use super::sidebar::MoneyDto;
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText, TimestampText};

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum PriceSourceDto {
    User,
    Transaction,
    Import,
    Online,
}

impl From<PriceSource> for PriceSourceDto {
    fn from(s: PriceSource) -> Self {
        match s {
            PriceSource::User => PriceSourceDto::User,
            PriceSource::Transaction => PriceSourceDto::Transaction,
            PriceSource::Import => PriceSourceDto::Import,
            PriceSource::Online => PriceSourceDto::Online,
        }
    }
}

impl From<PriceSourceDto> for PriceSource {
    fn from(s: PriceSourceDto) -> Self {
        match s {
            PriceSourceDto::User => PriceSource::User,
            PriceSourceDto::Transaction => PriceSource::Transaction,
            PriceSourceDto::Import => PriceSource::Import,
            PriceSourceDto::Online => PriceSource::Online,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct PriceDto {
    pub id: IdText,
    pub commodity: IdText,
    pub currency: IdText,
    pub date: DateText,
    pub value: DecimalText,
    pub source: PriceSourceDto,
    pub transaction: Option<IdText>,
    pub entered_at: TimestampText,
}

impl From<&Price> for PriceDto {
    fn from(p: &Price) -> Self {
        PriceDto {
            id: p.id.as_uuid().into(),
            commodity: p.commodity.as_uuid().into(),
            currency: p.currency.as_uuid().into(),
            date: p.date.into(),
            value: p.value.into(),
            source: p.source.into(),
            transaction: p.transaction.map(|t| t.as_uuid().into()),
            entered_at: p.entered_at.into(),
        }
    }
}

impl From<Price> for PriceDto {
    fn from(p: Price) -> Self {
        PriceDto::from(&p)
    }
}

/// A price as entered.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PriceDraftDto {
    pub commodity: IdText,
    pub currency: IdText,
    pub date: DateText,
    pub value: DecimalText,
    pub source: PriceSourceDto,
}

impl TryFrom<PriceDraftDto> for PriceDraft {
    type Error = ApiError;

    fn try_from(p: PriceDraftDto) -> Result<PriceDraft, ApiError> {
        Ok(PriceDraft {
            commodity: id(&p.commodity, "commodity", CommodityId::from_uuid)?,
            currency: id(&p.currency, "currency", CommodityId::from_uuid)?,
            date: p.date.parse("date")?,
            value: p.value.parse("value")?,
            source: p.source.into(),
        })
    }
}

/// A saved price, and the one it replaced (FEAT-PRICES 3.6).
#[derive(Serialize, Deserialize, TS)]
pub struct PriceSetDto {
    pub price: PriceDto,
    pub replaced: Option<PriceDto>,
}

impl From<PriceSet> for PriceSetDto {
    fn from(s: PriceSet) -> Self {
        PriceSetDto {
            price: s.price.into(),
            replaced: s.replaced.map(Into::into),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct PriceListRowDto {
    pub price: PriceDto,
    pub inverse: bool,
    pub used: bool,
    pub go_to_account: Option<IdText>,
}

#[derive(Serialize, Deserialize, TS)]
pub struct PriceListPageDto {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<PriceListRowDto>,
    /// The commodity's online price setting.
    pub lookup: PriceLookupDto,
}

impl PriceListPageDto {
    #[must_use]
    pub fn new(p: PriceListPage, lookup: PriceLookupDto) -> Self {
        PriceListPageDto {
            lookup,
            total: p.total,
            offset: p.offset,
            rows: p
                .rows
                .into_iter()
                .map(|r| PriceListRowDto {
                    price: r.price.into(),
                    inverse: r.inverse,
                    used: r.used,
                    go_to_account: r.go_to_account.map(|a| a.as_uuid().into()),
                })
                .collect(),
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum RowGroupDto {
    Security,
    Currency,
}

#[derive(Serialize, Deserialize, TS)]
pub struct UsedPriceDto {
    pub price: PriceDto,
    pub inverse: bool,
}

#[derive(Serialize, Deserialize, TS)]
pub struct LastPriceDto {
    pub rate: DecimalText,
    pub date: DateText,
    /// `None`: the price is dated after the chosen date.
    pub age_days: Option<u32>,
    pub stale: bool,
    pub used: Vec<UsedPriceDto>,
}

#[derive(Serialize, Deserialize, TS)]
pub struct PriceUpdateRowDto {
    pub commodity: IdText,
    pub group: RowGroupDto,
    pub held: bool,
    pub quantity: DecimalText,
    pub currency: IdText,
    pub last: Option<LastPriceDto>,
    pub value: Option<MoneyDto>,
    /// The commodity names a price provider (which may since have been deleted).
    pub has_provider_reference: bool,
}

impl From<PriceUpdateRow> for PriceUpdateRowDto {
    fn from(r: PriceUpdateRow) -> Self {
        PriceUpdateRowDto {
            commodity: r.commodity.as_uuid().into(),
            group: match r.group {
                RowGroup::Security => RowGroupDto::Security,
                RowGroup::Currency => RowGroupDto::Currency,
            },
            held: r.held,
            quantity: r.quantity.into(),
            currency: r.currency.as_uuid().into(),
            last: r.last.map(|l| LastPriceDto {
                rate: l.rate.into(),
                date: l.date.into(),
                age_days: l.age_days,
                stale: l.stale,
                used: l
                    .used
                    .into_iter()
                    .map(|u| UsedPriceDto {
                        price: u.price.into(),
                        inverse: u.inverse,
                    })
                    .collect(),
            }),
            value: r.value.as_ref().map(MoneyDto::from),
            has_provider_reference: r.has_provider_reference,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct PriceUpdatePageDto {
    pub total: u64,
    pub held_total: u64,
    pub has_priceable: bool,
    pub offset: u64,
    pub rows: Vec<PriceUpdateRowDto>,
}

impl From<PriceUpdatePage> for PriceUpdatePageDto {
    fn from(p: PriceUpdatePage) -> Self {
        PriceUpdatePageDto {
            total: p.total,
            held_total: p.held_total,
            has_priceable: p.has_priceable,
            offset: p.offset,
            rows: p.rows.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct RowPositionDto {
    pub position: u64,
    pub held: bool,
}

impl From<RowPosition> for RowPositionDto {
    fn from(p: RowPosition) -> Self {
        RowPositionDto {
            position: p.position,
            held: p.held,
        }
    }
}
