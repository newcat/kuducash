//! Book settings and identity (DOM-BOOK rules 1 and 2).

use kuducash_app::history::BookMetaState;
use kuducash_domain::book::{BookSettings, FiscalYearStart, PricePolicy, StaleThresholds};
use kuducash_domain::ids::CommodityId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::id;
use crate::error::ApiError;
use crate::wire::{IdText, TimestampText};

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum PricePolicyDto {
    NearestInTime,
    LatestOnOrBefore,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BookSettingsDto {
    pub default_currency: IdText,
    /// `MM-DD`.
    pub fiscal_year_start: String,
    pub price_policy: PricePolicyDto,
    pub stale_securities_days: u16,
    pub stale_currencies_days: u16,
}

impl From<&BookSettings> for BookSettingsDto {
    fn from(s: &BookSettings) -> Self {
        BookSettingsDto {
            default_currency: s.default_currency.as_uuid().into(),
            fiscal_year_start: s.fiscal_year_start.to_string(),
            price_policy: match s.price_policy {
                PricePolicy::NearestInTime => PricePolicyDto::NearestInTime,
                PricePolicy::LatestOnOrBefore => PricePolicyDto::LatestOnOrBefore,
            },
            stale_securities_days: s.stale.securities_days(),
            stale_currencies_days: s.stale.currencies_days(),
        }
    }
}

impl From<BookSettings> for BookSettingsDto {
    fn from(s: BookSettings) -> Self {
        BookSettingsDto::from(&s)
    }
}

impl TryFrom<BookSettingsDto> for BookSettings {
    type Error = ApiError;

    fn try_from(s: BookSettingsDto) -> Result<BookSettings, ApiError> {
        let book = |e: kuducash_domain::book::BookError| ApiError::new(e.code());
        Ok(BookSettings {
            default_currency: id(
                &s.default_currency,
                "default_currency",
                CommodityId::from_uuid,
            )?,
            fiscal_year_start: FiscalYearStart::parse(&s.fiscal_year_start).map_err(book)?,
            price_policy: match s.price_policy {
                PricePolicyDto::NearestInTime => PricePolicy::NearestInTime,
                PricePolicyDto::LatestOnOrBefore => PricePolicy::LatestOnOrBefore,
            },
            stale: StaleThresholds::new(s.stale_securities_days, s.stale_currencies_days)
                .map_err(book)?,
        })
    }
}

/// The book's identity as the history records it.
#[derive(Serialize, Deserialize, TS)]
pub struct BookMetaDto {
    pub book_id: IdText,
    pub name: String,
    pub created_at: TimestampText,
    pub created_with: String,
}

impl From<&BookMetaState> for BookMetaDto {
    fn from(m: &BookMetaState) -> Self {
        BookMetaDto {
            book_id: m.book_id.as_uuid().into(),
            name: m.name.as_str().to_owned(),
            created_at: m.created_at.into(),
            created_with: m.created_with.clone(),
        }
    }
}
