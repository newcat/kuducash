//! Price commands (DOM-PRICE rules 1–3).

use std::collections::HashMap;

use ocash_domain::ids::PriceId;
use ocash_domain::money::format_price;
use ocash_domain::price::{Price, PriceSource, validate_price};

use crate::history::{Change, EntityState, EntityType, Summary};
use crate::ports::BookStore;
use crate::session::{BookSession, Committed, Outcome, PriceDraft};
use crate::{AppError, Origin, summary};

fn price_summary(key: &str, p: &Price) -> Summary {
    Summary::new(key)
        .with("commodity", p.commodity.to_string())
        .with("currency", p.currency.to_string())
        .with("date", p.date.to_string())
        .with("value", format_price(p.value))
}

impl<S: BookStore> BookSession<S> {
    /// Adds a `User`, `Import` or `Online` price. One for the same pair, date and source
    /// is replaced in place, keeping its id (DOM-PRICE rule 2).
    pub fn set_price(
        &self,
        origin: Origin,
        draft: PriceDraft,
    ) -> Result<Committed<Price>, AppError> {
        if draft.source == PriceSource::Transaction {
            return Err(AppError::DerivedPrice);
        }
        self.command(origin, "set_price", |w| {
            let existing =
                w.price_by_key(draft.commodity, draft.currency, draft.date, draft.source)?;
            let id = match &existing {
                Some(p) => p.id,
                None => PriceId::from_uuid(self.new_id()?),
            };
            let price = Price {
                id,
                commodity: draft.commodity,
                currency: draft.currency,
                date: draft.date,
                value: draft.value,
                source: draft.source,
                transaction: None,
                entered_at: self.clock().now(),
            };
            let commodities: HashMap<_, _> =
                w.commodities()?.into_iter().map(|c| (c.id(), c)).collect();
            validate_price(&price, &commodities).map_err(AppError::Price)?;
            let change = match existing {
                Some(old) => {
                    Change::update(EntityState::Price(old), EntityState::Price(price.clone()))
                }
                None => Change::create(EntityState::Price(price.clone())),
            };
            Ok(Outcome {
                summary: price_summary(summary::SET_PRICE, &price),
                changes: vec![change],
                value: price,
            })
        })
    }

    /// Deletes a `User`, `Import` or `Online` price (DOM-PRICE rule 3).
    pub fn delete_price(&self, origin: Origin, id: PriceId) -> Result<Committed<()>, AppError> {
        self.command(origin, "delete_price", |w| {
            let old = w.price(id)?.ok_or(AppError::NotFound {
                entity: EntityType::Price,
            })?;
            if old.source == PriceSource::Transaction {
                return Err(AppError::DerivedPrice);
            }
            Ok(Outcome {
                summary: price_summary(summary::DELETE_PRICE, &old),
                changes: vec![Change::delete(EntityState::Price(old))],
                value: (),
            })
        })
    }
}
