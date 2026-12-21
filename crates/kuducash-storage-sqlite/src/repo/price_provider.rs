//! Price providers (DOM-PRICE-PROVIDER 1). They write no history entries.

use std::collections::HashMap;

use kuducash_domain::ids::PriceProviderId;
use kuducash_domain::money::Namespace;
use kuducash_domain::price_provider::{AllowedHosts, PriceProvider, ProviderName, ProviderSource};
use rusqlite::{Row, params};

use super::{corrupt, expect_one, parse_id};
use crate::StorageError;
use crate::book::{BookReader, BookWriter};
use crate::codec;
use crate::sql::queries;

type ProviderRow = (String, String, String, String, String, String);

fn provider_row(r: &Row<'_>) -> rusqlite::Result<ProviderRow> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
    ))
}

/// A provider from its columns. A row that breaks the domain rules is damage.
fn decode(
    (id, name, source, hosts, created, updated): ProviderRow,
) -> Result<PriceProvider, StorageError> {
    let hosts: Vec<String> =
        serde_json::from_str(&hosts).map_err(|_| corrupt("price_provider", "allowed_hosts"))?;
    Ok(PriceProvider {
        id: parse_id(&id, PriceProviderId::parse, "price_provider", "id")?,
        name: ProviderName::new(&name).map_err(|_| corrupt("price_provider", "name"))?,
        source: ProviderSource::new(source).map_err(|_| corrupt("price_provider", "source"))?,
        allowed_hosts: AllowedHosts::new(hosts)
            .map_err(|_| corrupt("price_provider", "allowed_hosts"))?,
        created_at: codec::parse_timestamp(&created)
            .ok_or_else(|| corrupt("price_provider", "created_at"))?,
        updated_at: codec::parse_timestamp(&updated)
            .ok_or_else(|| corrupt("price_provider", "updated_at"))?,
    })
}

impl BookReader<'_> {
    /// Every provider, in id order.
    pub fn price_providers(&self) -> Result<Vec<PriceProvider>, StorageError> {
        let mut stmt = self.conn().prepare(queries::SELECT_PRICE_PROVIDERS)?;
        let rows = stmt.query_map([], provider_row)?;
        rows.map(|row| decode(row?)).collect()
    }

    pub fn price_provider(
        &self,
        id: PriceProviderId,
    ) -> Result<Option<PriceProvider>, StorageError> {
        let mut stmt = self.conn().prepare(queries::SELECT_PRICE_PROVIDER)?;
        let mut rows = stmt.query_map([id.to_string()], provider_row)?;
        rows.next().map(|row| decode(row?)).transpose()
    }

    /// How many securities and currencies name each provider, dangling ids included.
    pub fn provider_use_counts(
        &self,
    ) -> Result<HashMap<PriceProviderId, (u32, u32)>, StorageError> {
        let mut stmt = self.conn().prepare(queries::COUNT_PROVIDER_USES)?;
        let rows = stmt.query_map([Namespace::Currency.as_str()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, bool>(1)?,
                r.get::<_, u32>(2)?,
            ))
        })?;
        let mut counts: HashMap<PriceProviderId, (u32, u32)> = HashMap::new();
        for row in rows {
            let (id, is_currency, n) = row?;
            let id = parse_id(
                &id,
                PriceProviderId::parse,
                "commodity",
                "price_provider_id",
            )?;
            let entry = counts.entry(id).or_default();
            if is_currency {
                entry.1 = n;
            } else {
                entry.0 = n;
            }
        }
        Ok(counts)
    }
}

impl BookWriter<'_> {
    /// Inserts a provider or replaces the one with its id. A name already used by
    /// another provider is a constraint error.
    pub fn put_price_provider(&self, p: &PriceProvider) -> Result<(), StorageError> {
        let hosts: Vec<&str> = p
            .allowed_hosts
            .as_slice()
            .iter()
            .map(|h| h.as_str())
            .collect();
        self.conn().execute(
            queries::UPSERT_PRICE_PROVIDER,
            params![
                p.id.to_string(),
                p.name.as_str(),
                p.name.key(),
                p.source.as_str(),
                serde_json::to_string(&hosts).expect("host names always serialize"),
                codec::format_timestamp(p.created_at)?,
                codec::format_timestamp(p.updated_at)?,
            ],
        )?;
        Ok(())
    }

    pub fn delete_price_provider(&self, id: PriceProviderId) -> Result<(), StorageError> {
        expect_one(
            self.conn()
                .execute(queries::DELETE_PRICE_PROVIDER, [id.to_string()])?,
        )
    }
}
