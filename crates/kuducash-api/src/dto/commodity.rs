//! Commodities: currencies and securities (DOM-MONEY).

use kuducash_app::queries::securities::{ScaleCheck, SecuritiesPage, SecurityRow, SecurityUsage};
use kuducash_app::session::{CreatedSecurity, SecurityAccountDraft, SecurityInput};
use kuducash_domain::account::AccountName;
use kuducash_domain::ids::AccountId;
use kuducash_domain::money::Commodity;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::dto::account::AccountDto;
use crate::dto::id;
use crate::dto::price::PriceUpdateRowDto;
use crate::dto::price_provider::{ParamDto, params_dto};
use crate::dto::sidebar::MoneyDto;
use crate::error::ApiError;
use crate::wire::{DateText, IdText};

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

/// A security as entered (FEAT-COMMODITIES 2.2).
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SecurityDraftDto {
    pub name: String,
    pub isin: Option<String>,
    pub symbol: Option<String>,
    /// The exchange, as typed.
    pub namespace: Option<String>,
    pub scale: u8,
}

impl From<SecurityDraftDto> for SecurityInput {
    fn from(s: SecurityDraftDto) -> Self {
        SecurityInput {
            name: s.name,
            isin: s.isin,
            symbol: s.symbol,
            exchange: s.namespace,
            scale: s.scale,
        }
    }
}

/// The account to create with a security, to hold it (FEAT-COMMODITIES 2.5).
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SecurityAccountDto {
    pub name: String,
    pub parent: Option<IdText>,
}

impl TryFrom<SecurityAccountDto> for SecurityAccountDraft {
    type Error = ApiError;

    fn try_from(a: SecurityAccountDto) -> Result<Self, ApiError> {
        Ok(SecurityAccountDraft {
            name: AccountName::parse(&a.name).map_err(|e| ApiError::new(e.code()))?,
            parent: a
                .parent
                .as_ref()
                .map(|p| id(p, "account.parent", AccountId::from_uuid))
                .transpose()?,
        })
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct CreatedSecurityDto {
    pub security: CommodityDto,
    pub account: Option<AccountDto>,
}

impl From<CreatedSecurity> for CreatedSecurityDto {
    fn from(c: CreatedSecurity) -> Self {
        CreatedSecurityDto {
            security: c.security.into(),
            account: c.account.map(Into::into),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct SecurityUpdatedDto {
    /// The history entry; `null` when nothing changed.
    pub seq: Option<i64>,
    pub security: CommodityDto,
}

/// One security of the list (FEAT-COMMODITIES 1).
#[derive(Serialize, Deserialize, TS)]
pub struct SecurityRowDto {
    /// The accounts in the security.
    pub accounts: u64,
    pub price: PriceUpdateRowDto,
}

impl From<SecurityRow> for SecurityRowDto {
    fn from(r: SecurityRow) -> Self {
        SecurityRowDto {
            accounts: r.accounts,
            price: r.price.into(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct SecuritiesPageDto {
    pub total: u64,
    /// Held ones among them; they come first.
    pub held_total: u64,
    pub offset: u64,
    pub rows: Vec<SecurityRowDto>,
}

impl From<SecuritiesPage> for SecuritiesPageDto {
    fn from(p: SecuritiesPage) -> Self {
        SecuritiesPageDto {
            total: p.total,
            held_total: p.held_total,
            offset: p.offset,
            rows: p.rows.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct SecurityBalanceDto {
    pub account: IdText,
    pub balance: MoneyDto,
}

/// What uses a security (FEAT-COMMODITIES 3.4, 4.4).
#[derive(Serialize, Deserialize, TS)]
pub struct SecurityUsageDto {
    pub accounts: Vec<SecurityBalanceDto>,
    pub prices: u64,
}

impl From<SecurityUsage> for SecurityUsageDto {
    fn from(u: SecurityUsage) -> Self {
        SecurityUsageDto {
            accounts: u
                .accounts
                .iter()
                .map(|(account, balance)| SecurityBalanceDto {
                    account: account.as_uuid().into(),
                    balance: balance.into(),
                })
                .collect(),
            prices: u.prices,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct ScaleBlockerDto {
    pub date: DateText,
    pub description: String,
}

/// The transactions that don't fit fewer decimal places (FEAT-COMMODITIES 4.3).
#[derive(Serialize, Deserialize, TS)]
pub struct ScaleCheckDto {
    pub transactions: u64,
    /// The oldest of them, at most five.
    pub first: Vec<ScaleBlockerDto>,
}

impl From<ScaleCheck> for ScaleCheckDto {
    fn from(c: ScaleCheck) -> Self {
        ScaleCheckDto {
            transactions: c.transactions,
            first: c
                .first
                .into_iter()
                .map(|(date, description)| ScaleBlockerDto {
                    date: date.into(),
                    description,
                })
                .collect(),
        }
    }
}
