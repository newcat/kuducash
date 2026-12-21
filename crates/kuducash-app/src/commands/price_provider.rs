//! Price-provider commands and a commodity's price lookup (DOM-PRICE-PROVIDER).
//!
//! Providers are configuration: their commands write no history entry (AC4). Setting a
//! commodity's lookup changes the commodity, so it is one history-recorded command.

use std::cmp::Ordering;

use icu_collator::Collator;
use icu_collator::options::{CollatorOptions, Strength};
use icu_locale_core::locale;
use kuducash_domain::ids::{CommodityId, PriceProviderId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price_provider::{
    AllowedHosts, Isin, PriceLookup, PriceProvider, ProviderName, ProviderParams, ProviderSource,
    check_unique_name,
};

use crate::history::{Change, EntityState, EntityType, Summary};
use crate::ports::BookStore;
use crate::session::{BookSession, Committed, LookupDraft, Outcome, ProviderDraft};
use crate::{AppError, Origin, summary};

impl<S: BookStore> BookSession<S> {
    /// Creates a provider (DOM-PRICE-PROVIDER 1). The name is unique ignoring case.
    pub fn create_price_provider(&self, draft: ProviderDraft) -> Result<PriceProvider, AppError> {
        self.configure(|w| {
            let name = ProviderName::new(&draft.name)?;
            let source = ProviderSource::new(draft.source)?;
            let allowed_hosts = AllowedHosts::new(draft.allowed_hosts)?;
            check_unique_name(&w.price_providers()?, &name, None)?;
            let now = self.clock().now();
            let provider = PriceProvider {
                id: PriceProviderId::from_uuid(self.new_id()?),
                name,
                source,
                allowed_hosts,
                created_at: now,
                updated_at: now,
            };
            w.put_price_provider(&provider)?;
            Ok(provider)
        })
    }

    /// Replaces a provider's name, source and hosts; its id and creation time stay.
    pub fn update_price_provider(
        &self,
        id: PriceProviderId,
        draft: ProviderDraft,
    ) -> Result<PriceProvider, AppError> {
        self.configure(|w| {
            let old = w.price_provider(id)?.ok_or(AppError::ProviderNotFound)?;
            let name = ProviderName::new(&draft.name)?;
            let source = ProviderSource::new(draft.source)?;
            let allowed_hosts = AllowedHosts::new(draft.allowed_hosts)?;
            check_unique_name(&w.price_providers()?, &name, Some(id))?;
            let provider = PriceProvider {
                name,
                source,
                allowed_hosts,
                updated_at: self.clock().now(),
                ..old
            };
            w.put_price_provider(&provider)?;
            Ok(provider)
        })
    }

    /// Deletes a provider. Commodities that name it keep the reference (AC3).
    pub fn delete_price_provider(&self, id: PriceProviderId) -> Result<(), AppError> {
        self.configure(|w| {
            w.price_provider(id)?.ok_or(AppError::ProviderNotFound)?;
            w.delete_price_provider(id)
        })
    }

    /// All providers, sorted by name.
    pub fn price_providers(&self) -> Result<Vec<PriceProvider>, AppError> {
        let mut all = self.store().read(|r| r.price_providers())?;
        let mut options = CollatorOptions::default();
        options.strength = Some(Strength::Tertiary);
        match Collator::try_new(locale!("en").into(), options) {
            Ok(c) => all.sort_by(|a, b| c.compare(a.name.as_str(), b.name.as_str())),
            Err(_) => all.sort_by(|a, b| plain(a.name.as_str(), b.name.as_str())),
        }
        Ok(all)
    }

    pub fn price_provider(&self, id: PriceProviderId) -> Result<PriceProvider, AppError> {
        self.store()
            .read(|r| r.price_provider(id))?
            .ok_or(AppError::ProviderNotFound)
    }

    /// Sets a commodity's ISIN, provider and parameters (DOM-PRICE-PROVIDER 2). The
    /// provider must exist when it is changed; a dangling reference left as it was is fine.
    pub fn set_price_lookup(
        &self,
        origin: Origin,
        commodity: CommodityId,
        lookup: LookupDraft,
    ) -> Result<Committed<Commodity>, AppError> {
        self.command(origin, "set_price_lookup", |w| {
            let old = w
                .commodities()?
                .into_iter()
                .find(|c| c.id() == commodity)
                .ok_or(AppError::NotFound {
                    entity: EntityType::Commodity,
                })?;
            if let Some(provider) = lookup.provider
                && old.lookup().provider != Some(provider)
                && w.price_provider(provider)?.is_none()
            {
                return Err(AppError::LookupProviderMissing);
            }
            let new_lookup = PriceLookup {
                isin: lookup.isin.as_deref().map(Isin::parse).transpose()?,
                provider: lookup.provider,
                params: ProviderParams::new(lookup.params)?,
            };
            let new = old.clone().with_lookup(new_lookup)?;
            Ok(Outcome {
                summary: Summary::new(summary::SET_PRICE_LOOKUP).with("symbol", new.symbol()),
                changes: vec![Change::update(
                    EntityState::Commodity(old),
                    EntityState::Commodity(new.clone()),
                )],
                value: new,
            })
        })
    }
}

fn plain(a: &str, b: &str) -> Ordering {
    a.cmp(b)
}
