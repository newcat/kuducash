//! Commodity commands (DOM-MONEY).

use kuducash_domain::ids::CommodityId;
use kuducash_domain::money::{Commodity, check_unique};

use crate::history::{Change, EntityState, EntityType, Summary};
use crate::ports::BookStore;
use crate::session::{BookSession, Committed, Outcome, SecurityDraft};
use crate::{AppError, Origin, summary};

impl<S: BookStore> BookSession<S> {
    /// Creates a security (DOM-MONEY rule 3); namespace and symbol are unique.
    pub fn create_security(
        &self,
        origin: Origin,
        draft: SecurityDraft,
    ) -> Result<Committed<Commodity>, AppError> {
        self.command(origin, "create_security", |w| {
            let c = Commodity::security(
                CommodityId::from_uuid(self.new_id()?),
                &draft.namespace,
                &draft.symbol,
                &draft.name,
                draft.scale,
            )?;
            check_unique(&w.commodities()?, &c)?;
            Ok(Outcome {
                summary: Summary::new(summary::CREATE_SECURITY).with("symbol", c.symbol()),
                changes: vec![Change::create(EntityState::Commodity(c.clone()))],
                value: c,
            })
        })
    }

    /// Changes a security's scale (DOM-MONEY rule 4): increasing always works, decreasing
    /// only while every stored amount fits; currency scales are fixed.
    pub fn set_commodity_scale(
        &self,
        origin: Origin,
        id: CommodityId,
        scale: u8,
    ) -> Result<Committed<Commodity>, AppError> {
        self.command(origin, "set_commodity_scale", |w| {
            let old = find(w.commodities()?, id)?;
            let new = old.with_scale(scale, w.commodity_amounts(id)?)?;
            Ok(Outcome {
                summary: Summary::new(summary::SET_COMMODITY_SCALE)
                    .with("symbol", new.symbol())
                    .with("scale", scale.to_string()),
                changes: vec![Change::update(
                    EntityState::Commodity(old),
                    EntityState::Commodity(new.clone()),
                )],
                value: new,
            })
        })
    }

    /// Deletes a commodity nothing refers to (DOM-MONEY rule 5).
    pub fn delete_commodity(
        &self,
        origin: Origin,
        id: CommodityId,
    ) -> Result<Committed<()>, AppError> {
        self.command(origin, "delete_commodity", |w| {
            let old = find(w.commodities()?, id)?;
            if w.commodity_in_use(id)? {
                return Err(AppError::CommodityInUse);
            }
            Ok(Outcome {
                summary: Summary::new(summary::DELETE_COMMODITY).with("symbol", old.symbol()),
                changes: vec![Change::delete(EntityState::Commodity(old))],
                value: (),
            })
        })
    }
}

fn find(all: Vec<Commodity>, id: CommodityId) -> Result<Commodity, AppError> {
    all.into_iter()
        .find(|c| c.id() == id)
        .ok_or(AppError::NotFound {
            entity: EntityType::Commodity,
        })
}
