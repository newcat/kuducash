//! Prices (DOM-PRICE).

use ocash_app::session::PriceDraft;
use ocash_domain::ids::CommodityId;
use ocash_domain::price::{Price, PriceSource};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::id;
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
