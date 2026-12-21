//! Commodities: currencies and securities (DOM-MONEY).

use kuducash_app::session::SecurityDraft;
use kuducash_domain::money::Commodity;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::dto::price_provider::{ParamDto, params_dto};
use crate::wire::IdText;

#[derive(Serialize, Deserialize, TS)]
pub struct CommodityDto {
    pub id: IdText,
    /// `CURRENCY` for currencies, otherwise the security's namespace (an exchange).
    pub namespace: String,
    pub symbol: String,
    pub name: String,
    pub scale: u8,
    pub is_currency: bool,
    /// The ISIN, normalised (DOM-PRICE-PROVIDER 2).
    pub isin: Option<String>,
    /// The price provider the commodity names. It may since have been deleted.
    pub price_provider: Option<IdText>,
    pub provider_params: Vec<ParamDto>,
}

impl From<&Commodity> for CommodityDto {
    fn from(c: &Commodity) -> Self {
        CommodityDto {
            id: c.id().as_uuid().into(),
            namespace: c.namespace().as_str().to_owned(),
            symbol: c.symbol().to_owned(),
            name: c.name().to_owned(),
            scale: c.scale().get(),
            is_currency: c.is_currency(),
            isin: c.lookup().isin.as_ref().map(|i| i.as_str().to_owned()),
            price_provider: c.lookup().provider.map(|p| p.as_uuid().into()),
            provider_params: params_dto(c.lookup()),
        }
    }
}

impl From<Commodity> for CommodityDto {
    fn from(c: Commodity) -> Self {
        CommodityDto::from(&c)
    }
}

/// A new security as entered.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SecurityDraftDto {
    pub namespace: String,
    pub symbol: String,
    pub name: String,
    pub scale: u8,
}

impl From<SecurityDraftDto> for SecurityDraft {
    fn from(s: SecurityDraftDto) -> Self {
        SecurityDraft {
            namespace: s.namespace,
            symbol: s.symbol,
            name: s.name,
            scale: s.scale,
        }
    }
}
