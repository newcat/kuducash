//! Price commands (DOM-PRICE rules 1–3).

use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_domain::ids::{CommodityId, PriceId};
use kuducash_domain::money::format_price;
use kuducash_domain::price::{Price, PriceSource, validate_price};

use crate::history::{Change, EntityState, EntityType, Summary};
use crate::ports::{BookStore, StoreRead};
use crate::session::{BookSession, Committed, Outcome, PriceDraft, PriceEdit, PriceSet};
use crate::{AppError, Origin, summary};

fn price_summary(key: &str, p: &Price) -> Summary {
    Summary::new(key)
        .with("commodity", p.commodity.to_string())
        .with("currency", p.currency.to_string())
        .with("date", p.date.to_string())
        .with("value", format_price(p.value))
}

fn check_not_after(date: Date, not_after: Option<Date>) -> Result<(), AppError> {
    match not_after {
        Some(limit) if date > limit => Err(AppError::FuturePrice),
        _ => Ok(()),
    }
}

fn validate(r: &dyn StoreRead, price: &Price) -> Result<(), AppError> {
    let commodities: HashMap<_, _> = r.commodities()?.into_iter().map(|c| (c.id(), c)).collect();
    validate_price(price, &commodities).map_err(AppError::Price)
}

impl<S: BookStore> BookSession<S> {
    /// Adds a `User`, `Import` or `Online` price. One for the same pair, date and source
    /// is replaced in place, keeping its id (DOM-PRICE rule 2); the replaced price is
    /// reported (FEAT-PRICES 3.6). With `not_after`, a later date is refused (5.1).
    pub fn set_price(
        &self,
        origin: Origin,
        draft: PriceDraft,
        not_after: Option<Date>,
    ) -> Result<Committed<PriceSet>, AppError> {
        if draft.source == PriceSource::Transaction {
            return Err(AppError::DerivedPrice);
        }
        check_not_after(draft.date, not_after)?;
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
            validate(w, &price)?;
            let change = match &existing {
                Some(old) => Change::update(
                    EntityState::Price(old.clone()),
                    EntityState::Price(price.clone()),
                ),
                None => Change::create(EntityState::Price(price.clone())),
            };
            Ok(Outcome {
                summary: price_summary(summary::SET_PRICE, &price),
                changes: vec![change],
                value: PriceSet {
                    price,
                    replaced: existing,
                },
            })
        })
    }

    /// Changes a `User` or `Import` price into a `User` price with the edited currency,
    /// date and value; the id stays (FEAT-PRICES 6.3). A `User` price already on the new
    /// pair and date is deleted in the same command, so one Undo restores both.
    pub fn edit_price(
        &self,
        origin: Origin,
        id: PriceId,
        edit: PriceEdit,
        not_after: Option<Date>,
    ) -> Result<Committed<PriceSet>, AppError> {
        check_not_after(edit.date, not_after)?;
        self.command(origin, "edit_price", |w| {
            let old = w.price(id)?.ok_or(AppError::NotFound {
                entity: EntityType::Price,
            })?;
            match old.source {
                PriceSource::Transaction => return Err(AppError::DerivedPrice),
                PriceSource::Online => return Err(AppError::PriceNotEditable),
                PriceSource::User | PriceSource::Import => {}
            }
            let price = Price {
                currency: edit.currency,
                date: edit.date,
                value: edit.value,
                source: PriceSource::User,
                transaction: None,
                entered_at: self.clock().now(),
                ..old.clone()
            };
            validate(w, &price)?;
            let replaced = w
                .price_by_key(
                    price.commodity,
                    price.currency,
                    price.date,
                    PriceSource::User,
                )?
                .filter(|other| other.id != id);
            let mut changes = Vec::new();
            if let Some(other) = &replaced {
                changes.push(Change::delete(EntityState::Price(other.clone())));
            }
            changes.push(Change::update(
                EntityState::Price(old),
                EntityState::Price(price.clone()),
            ));
            Ok(Outcome {
                summary: price_summary(summary::EDIT_PRICE, &price),
                changes,
                value: PriceSet { price, replaced },
            })
        })
    }

    /// The `User` price of a pair on a date other than `except` (the replace check of
    /// FEAT-PRICES 6.4).
    pub fn user_price_on(
        &self,
        commodity: CommodityId,
        currency: CommodityId,
        date: Date,
        except: Option<PriceId>,
    ) -> Result<Option<Price>, AppError> {
        self.store().read(|r| {
            Ok(
                r.price_by_key(commodity, currency, date, PriceSource::User)?
                    .filter(|p| Some(p.id) != except),
            )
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
