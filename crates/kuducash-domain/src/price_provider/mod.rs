//! Price providers: user scripts that fetch prices (DOM-PRICE-PROVIDER).

mod fetch;
mod lookup;
mod provider;

pub use fetch::{
    FetchWarning, FetchedPrice, RawPrice, RawResult, ResultField, ResultReason, check_request_date,
    validate_result,
};
pub use lookup::{Isin, PriceLookup, ProviderParams};
pub use provider::{
    AllowedHost, AllowedHosts, PriceProvider, ProviderName, ProviderSource, VersionHash,
    check_unique_name, version_hash,
};

/// Errors of the price-provider module. Variants carry typed parameters, never sentences.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("a provider name has 1 to 64 characters")]
    InvalidName,
    #[error("another provider has this name")]
    DuplicateName,
    #[error("host {index} is not a host name")]
    InvalidHost { index: usize },
    #[error("host {index} is an address")]
    HostIsAddress { index: usize },
    #[error("a provider needs at least one host")]
    NoHosts,
    #[error("a provider has at most 10 hosts")]
    TooManyHosts,
    #[error("a script has 1 to 65536 bytes")]
    InvalidSource,
    #[error("not a valid ISIN")]
    InvalidIsin,
    #[error("a currency has no ISIN")]
    IsinOnCurrency,
    #[error("parameter {index} has an invalid key")]
    InvalidParamKey { index: usize },
    #[error("parameter {index} has an invalid value")]
    InvalidParamValue { index: usize },
    #[error("parameter {index} repeats an earlier key")]
    DuplicateParamKey { index: usize },
    #[error("at most 20 parameters")]
    TooManyParams,
}

impl ProviderError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            ProviderError::InvalidName => "price_provider.invalid_name",
            ProviderError::DuplicateName => "price_provider.duplicate_name",
            ProviderError::InvalidHost { .. } => "price_provider.invalid_host",
            ProviderError::HostIsAddress { .. } => "price_provider.host_is_address",
            ProviderError::NoHosts => "price_provider.no_hosts",
            ProviderError::TooManyHosts => "price_provider.too_many_hosts",
            ProviderError::InvalidSource => "price_provider.invalid_source",
            ProviderError::InvalidIsin => "price_lookup.invalid_isin",
            ProviderError::IsinOnCurrency => "price_lookup.isin_on_currency",
            ProviderError::InvalidParamKey { .. } => "price_lookup.invalid_param_key",
            ProviderError::InvalidParamValue { .. } => "price_lookup.invalid_param_value",
            ProviderError::DuplicateParamKey { .. } => "price_lookup.duplicate_param_key",
            ProviderError::TooManyParams => "price_lookup.too_many_params",
        }
    }
}
