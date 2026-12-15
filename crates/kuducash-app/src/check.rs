//! Re-checking entities after undo or redo wrote them (DOM-HISTORY rule 7): they run as
//! normal commands, validated against the domain invariants.

use std::collections::HashMap;

use kuducash_domain::account::AccountError;
use kuducash_domain::price::validate_price;
use kuducash_domain::transaction;

use crate::AppError;
use crate::context::StoreContext;
use crate::history::{Change, EntityState};
use crate::ports::StoreRead;

/// Validates every entity that `changes` leave in place, against the book as it now is.
pub(crate) fn touched(r: &dyn StoreRead, changes: &[Change]) -> Result<(), AppError> {
    let commodities: HashMap<_, _> = r.commodities()?.into_iter().map(|c| (c.id(), c)).collect();
    for state in changes.iter().filter_map(|c| c.after.as_ref()) {
        match state {
            EntityState::Transaction(t) => {
                let accounts: Vec<_> = t.splits.iter().map(|s| s.account).collect();
                let ctx = StoreContext::load(r, &accounts)?;
                transaction::validate(t, &ctx).map_err(AppError::Transaction)?;
            }
            EntityState::Account(a) => {
                let commodity = commodities
                    .get(&a.commodity)
                    .ok_or(AccountError::CommodityMustBeCurrency)?;
                a.validate_fields(commodity)?;
                if let Some(parent) = a.parent {
                    let parent = r
                        .accounts_by_id(&[parent])?
                        .pop()
                        .ok_or(AccountError::ParentNotFound)?;
                    if parent.class != a.class {
                        return Err(AccountError::ClassMismatch.into());
                    }
                }
            }
            EntityState::Price(p) => validate_price(p, &commodities).map_err(AppError::Price)?,
            EntityState::BookSettings(s) => s.validate(&commodities)?,
            EntityState::Commodity(_) | EntityState::BookMeta(_) => {}
        }
    }
    Ok(())
}
