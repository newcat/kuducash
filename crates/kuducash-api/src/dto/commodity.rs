//! Commodities: currencies and securities (DOM-MONEY).

use kuducash_app::session::SecurityDraft;
use kuducash_domain::money::Commodity;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
