//! Price providers, a commodity's lookup and the price runs (DOM-PRICE-PROVIDER,
//! FEAT-PRICE-PROVIDERS).
//!
//! Sources, lookup values and `log` output are user data: none of these types implements
//! `Debug` (NFR-SECURITY 9.3).

use jiff::civil::Date;
use kuducash_app::price_run::ports::{HttpMethod, Limit, RequestRecord};
use kuducash_app::price_run::{
    FetchedResult, PriceOutcome, RunId, SavedFetch, SkipReason, TestDraft, TestRun,
};
use kuducash_app::session::{LookupDraft, ProviderDraft};
use kuducash_domain::ids::{CommodityId, PriceProviderId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price_provider::{
    FetchWarning, PriceLookup, PriceProvider, ResultField, ResultReason,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::dto::id;
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText};

/// One lookup parameter, in the order entered.
#[derive(Serialize, Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
pub struct ParamDto {
    pub key: String,
    pub value: String,
}

pub(crate) fn params_dto(lookup: &PriceLookup) -> Vec<ParamDto> {
    lookup
        .params
        .as_slice()
        .iter()
        .map(|(key, value)| ParamDto {
            key: key.clone(),
            value: value.clone(),
        })
        .collect()
}

fn param_pairs(params: Vec<ParamDto>) -> Vec<(String, String)> {
    params.into_iter().map(|p| (p.key, p.value)).collect()
}

/// A commodity that uses a provider.
#[derive(Serialize, Deserialize, TS)]
pub struct CommodityRefDto {
    pub id: IdText,
    pub symbol: String,
    pub name: String,
    pub is_currency: bool,
}

impl From<&Commodity> for CommodityRefDto {
    fn from(c: &Commodity) -> Self {
        CommodityRefDto {
            id: c.id().as_uuid().into(),
            symbol: c.symbol().to_owned(),
            name: c.name().to_owned(),
            is_currency: c.is_currency(),
        }
    }
}

/// A provider in the list: no script, and how many commodities use it.
#[derive(Serialize, Deserialize, TS)]
pub struct PriceProviderRowDto {
    pub id: IdText,
    pub name: String,
    pub allowed_hosts: Vec<String>,
    pub securities: u32,
    pub currencies: u32,
    /// Approved on this device (DOM-PRICE-PROVIDER 6).
    pub approved: bool,
}

#[derive(Serialize, Deserialize, TS)]
pub struct PriceProviderDto {
    pub id: IdText,
    pub name: String,
    pub source: String,
    pub allowed_hosts: Vec<String>,
    pub approved: bool,
    pub securities: u32,
    pub currencies: u32,
    pub uses: Vec<CommodityRefDto>,
}

impl PriceProviderDto {
    pub(crate) fn new(p: &PriceProvider, approved: bool, uses: Vec<CommodityRefDto>) -> Self {
        let currencies = uses.iter().filter(|u| u.is_currency).count();
        PriceProviderDto {
            id: p.id.as_uuid().into(),
            name: p.name.as_str().to_owned(),
            source: p.source.as_str().to_owned(),
            allowed_hosts: hosts(p),
            approved,
            securities: u32::try_from(uses.len() - currencies).unwrap_or(u32::MAX),
            currencies: u32::try_from(currencies).unwrap_or(u32::MAX),
            uses,
        }
    }
}

pub(crate) fn hosts(p: &PriceProvider) -> Vec<String> {
    p.allowed_hosts
        .as_slice()
        .iter()
        .map(|h| h.as_str().to_owned())
        .collect()
}

/// A provider as entered.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ProviderDraftDto {
    pub name: String,
    pub source: String,
    pub allowed_hosts: Vec<String>,
}

impl From<ProviderDraftDto> for ProviderDraft {
    fn from(d: ProviderDraftDto) -> Self {
        ProviderDraft {
            name: d.name,
            source: d.source,
            allowed_hosts: d.allowed_hosts,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UpdateProviderRequest {
    pub id: IdText,
    pub draft: ProviderDraftDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetPriceLookupRequest {
    pub commodity_id: IdText,
    pub provider_id: Option<IdText>,
    pub isin: Option<String>,
    pub params: Vec<ParamDto>,
}

impl SetPriceLookupRequest {
    pub(crate) fn into_domain(self) -> Result<(CommodityId, LookupDraft), ApiError> {
        let commodity = id(&self.commodity_id, "commodity_id", CommodityId::from_uuid)?;
        let provider = self
            .provider_id
            .as_ref()
            .map(|p| id(p, "provider_id", PriceProviderId::from_uuid))
            .transpose()?;
        Ok((
            commodity,
            LookupDraft {
                provider,
                isin: self.isin,
                params: param_pairs(self.params),
            },
        ))
    }
}

/// A commodity's online price setting, for the price list (FEAT-PRICE-PROVIDERS 5).
#[derive(Serialize, Deserialize, TS)]
pub struct PriceLookupDto {
    pub provider: Option<IdText>,
    pub provider_name: Option<String>,
    /// The commodity names a provider that no longer exists.
    pub provider_deleted: bool,
    pub isin: Option<String>,
    pub params: Vec<ParamDto>,
    /// The book has at least one provider.
    pub any_providers: bool,
}

impl PriceLookupDto {
    pub(crate) fn new(commodity: &Commodity, providers: &[PriceProvider]) -> Self {
        let lookup = commodity.lookup();
        let found = lookup
            .provider
            .and_then(|id| providers.iter().find(|p| p.id == id));
        PriceLookupDto {
            provider: lookup.provider.map(|p| p.as_uuid().into()),
            provider_name: found.map(|p| p.name.as_str().to_owned()),
            provider_deleted: lookup.provider.is_some() && found.is_none(),
            isin: lookup.isin.as_ref().map(|i| i.as_str().to_owned()),
            params: params_dto(lookup),
            any_providers: !providers.is_empty(),
        }
    }
}

/// A fetched price the user chose to save.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FetchedResultDto {
    pub commodity_id: IdText,
    pub price: DecimalText,
    pub currency: String,
    pub date: DateText,
    pub request_date: DateText,
}

impl FetchedResultDto {
    fn into_domain(self) -> Result<FetchedResult, ApiError> {
        Ok(FetchedResult {
            commodity: id(&self.commodity_id, "commodity_id", CommodityId::from_uuid)?,
            // Checked again by the command, which reports the field.
            value: self.price.0,
            currency: self.currency,
            date: self.date.parse("date")?,
            request_date: self.request_date.parse("request_date")?,
        })
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SaveFetchedRequest {
    pub results: Vec<FetchedResultDto>,
}

impl SaveFetchedRequest {
    pub(crate) fn into_domain(self) -> Result<Vec<FetchedResult>, ApiError> {
        self.results
            .into_iter()
            .map(FetchedResultDto::into_domain)
            .collect()
    }
}

/// A result that wasn't saved, and why (a message key's tail, never a sentence).
#[derive(Serialize, Deserialize, TS)]
pub struct SkippedDto {
    pub commodity_id: IdText,
    pub reason: String,
    pub field: Option<String>,
}

#[derive(Serialize, Deserialize, TS)]
pub struct SaveFetchedDto {
    /// `None` when nothing was valid and nothing was written.
    pub seq: Option<i64>,
    pub saved: u32,
    pub skipped: Vec<SkippedDto>,
}

impl SaveFetchedDto {
    pub(crate) fn new(seq: Option<i64>, saved: &SavedFetch) -> Self {
        SaveFetchedDto {
            seq,
            saved: saved.saved,
            skipped: saved
                .skipped
                .iter()
                .map(|(commodity, why)| match why {
                    SkipReason::CommodityGone => SkippedDto {
                        commodity_id: commodity.as_uuid().into(),
                        reason: "commodity_gone".to_owned(),
                        field: None,
                    },
                    SkipReason::Invalid(field, reason) => SkippedDto {
                        commodity_id: commodity.as_uuid().into(),
                        reason: reason_name(*reason).to_owned(),
                        field: Some(field_name(*field).to_owned()),
                    },
                })
                .collect(),
        }
    }
}

pub(crate) fn field_name(f: ResultField) -> &'static str {
    match f {
        ResultField::Price => "price",
        ResultField::Currency => "currency",
        ResultField::Date => "date",
    }
}

pub(crate) fn reason_name(r: ResultReason) -> &'static str {
    match r {
        ResultReason::NotDecimal => "not_decimal",
        ResultReason::NumberNotDecimal => "number_not_decimal",
        ResultReason::NotPositive => "not_positive",
        ResultReason::TooManyDigits => "too_many_digits",
        ResultReason::UnknownCurrency => "unknown_currency",
        ResultReason::SameAsCommodity => "same_as_commodity",
        ResultReason::InvalidDate => "invalid_date",
        ResultReason::AfterRequest => "after_request",
    }
}

// ---- Runs ----

fn run_id(text: &IdText) -> Result<RunId, ApiError> {
    text.parse("run_id").map(RunId)
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FetchPriceRequest {
    /// Chosen by the client, unique among its running runs; `cancel_price_run` names it.
    pub run_id: IdText,
    pub commodity_id: IdText,
    pub currency_id: IdText,
    pub date: DateText,
}

pub(crate) struct FetchPrice {
    pub run: RunId,
    pub commodity: CommodityId,
    pub currency: CommodityId,
    pub date: Date,
}

impl FetchPriceRequest {
    pub(crate) fn into_domain(self) -> Result<FetchPrice, ApiError> {
        Ok(FetchPrice {
            run: run_id(&self.run_id)?,
            commodity: id(&self.commodity_id, "commodity_id", CommodityId::from_uuid)?,
            currency: id(&self.currency_id, "currency_id", CommodityId::from_uuid)?,
            date: self.date.parse("date")?,
        })
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TestPriceProviderRequest {
    pub run_id: IdText,
    /// The saved provider being edited, if any; it must be approved on this device.
    pub provider_id: Option<IdText>,
    pub source: String,
    pub allowed_hosts: Vec<String>,
    pub commodity_id: IdText,
    pub isin: Option<String>,
    pub params: Vec<ParamDto>,
    pub currency_id: IdText,
    pub date: DateText,
}

impl TestPriceProviderRequest {
    pub(crate) fn into_domain(self) -> Result<(RunId, TestDraft), ApiError> {
        let run = run_id(&self.run_id)?;
        let provider = self
            .provider_id
            .as_ref()
            .map(|p| id(p, "provider_id", PriceProviderId::from_uuid))
            .transpose()?;
        Ok((
            run,
            TestDraft {
                provider,
                source: self.source,
                allowed_hosts: self.allowed_hosts,
                commodity: id(&self.commodity_id, "commodity_id", CommodityId::from_uuid)?,
                isin: self.isin,
                params: param_pairs(self.params),
                currency: id(&self.currency_id, "currency_id", CommodityId::from_uuid)?,
                date: self.date.parse("date")?,
            },
        ))
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CancelPriceRunRequest {
    pub run_id: IdText,
}

impl CancelPriceRunRequest {
    pub(crate) fn run(&self) -> Result<RunId, ApiError> {
        run_id(&self.run_id)
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WarningDto {
    PriceIsOld { date: DateText },
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LimitDto {
    Memory,
    Requests,
    ResponseSize,
}

impl From<Limit> for LimitDto {
    fn from(l: Limit) -> Self {
        match l {
            Limit::Memory => LimitDto::Memory,
            Limit::Requests => LimitDto::Requests,
            Limit::ResponseSize => LimitDto::ResponseSize,
        }
    }
}

/// What a run yielded (DOM-PRICE-PROVIDER 3.6).
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PriceOutcomeDto {
    Fetched {
        price: DecimalText,
        currency: String,
        date: DateText,
        warnings: Vec<WarningDto>,
    },
    NoProvider,
    NeedsApproval,
    InvalidRequest {
        date: DateText,
    },
    ScriptError {
        message: String,
        line: Option<u32>,
    },
    InvalidResult {
        field: String,
        reason: String,
    },
    NetworkError {
        host: String,
        reason: String,
    },
    TimedOut,
    LimitExceeded {
        limit: LimitDto,
    },
}

impl From<&PriceOutcome> for PriceOutcomeDto {
    fn from(o: &PriceOutcome) -> Self {
        match o {
            PriceOutcome::Fetched(f) => PriceOutcomeDto::Fetched {
                price: f.value.into(),
                currency: f.currency.clone(),
                date: f.date.into(),
                warnings: f
                    .warnings
                    .iter()
                    .map(|FetchWarning::PriceIsOld { date }| WarningDto::PriceIsOld {
                        date: (*date).into(),
                    })
                    .collect(),
            },
            PriceOutcome::NoProvider => PriceOutcomeDto::NoProvider,
            PriceOutcome::NeedsApproval => PriceOutcomeDto::NeedsApproval,
            PriceOutcome::InvalidRequest { date } => PriceOutcomeDto::InvalidRequest {
                date: (*date).into(),
            },
            PriceOutcome::ScriptError { message, line } => PriceOutcomeDto::ScriptError {
                message: message.clone(),
                line: *line,
            },
            PriceOutcome::InvalidResult { field, reason } => PriceOutcomeDto::InvalidResult {
                field: field_name(*field).to_owned(),
                reason: reason_name(*reason).to_owned(),
            },
            PriceOutcome::NetworkError { host, reason } => PriceOutcomeDto::NetworkError {
                host: host.clone(),
                reason: reason.clone(),
            },
            PriceOutcome::TimedOut => PriceOutcomeDto::TimedOut,
            PriceOutcome::LimitExceeded(l) => PriceOutcomeDto::LimitExceeded { limit: (*l).into() },
        }
    }
}

/// One request a test run made. The path leaves out the query string.
#[derive(Serialize, Deserialize, TS)]
pub struct RequestDto {
    pub method: String,
    pub host: String,
    pub path: String,
    pub status: Option<u16>,
    pub millis: u64,
}

impl From<&RequestRecord> for RequestDto {
    fn from(r: &RequestRecord) -> Self {
        RequestDto {
            method: match r.method {
                HttpMethod::Get => "GET",
                HttpMethod::Post => "POST",
            }
            .to_owned(),
            host: r.host.clone(),
            path: r.path.clone(),
            status: r.status,
            millis: u64::try_from(r.elapsed.as_millis()).unwrap_or(u64::MAX),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct TestRunDto {
    pub outcome: PriceOutcomeDto,
    pub log: String,
    pub requests: Vec<RequestDto>,
}

impl From<&TestRun> for TestRunDto {
    fn from(t: &TestRun) -> Self {
        TestRunDto {
            outcome: (&t.outcome).into(),
            log: t.log.clone(),
            requests: t.requests.iter().map(Into::into).collect(),
        }
    }
}
