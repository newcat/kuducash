//! Commodity commands (DOM-MONEY).

use std::cell::RefCell;

use kuducash_domain::account::{Account, AccountClass, AccountKind};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::{Commodity, check_unique};
use kuducash_domain::price_provider::{Isin, PriceLookup};

use super::starting_balance::Working;
use crate::history::{Change, EntityState, EntityType, Seq, Summary};
use crate::ports::{BookStore, StoreRead};
use crate::session::{
    BookSession, Committed, CreatedSecurity, Outcome, SecurityAccountDraft, SecurityDraft,
    SecurityInput,
};
use crate::{AppError, Origin, summary};

/// The namespace of a security entered without an exchange (FEAT-COMMODITIES 2.3).
pub const NO_EXCHANGE: &str = "OTHER";

/// The security `input` describes, with the defaults of FEAT-COMMODITIES 2.3: without a
/// symbol the ISIN is the symbol, and the exchange is normalised into a namespace.
fn build(id: CommodityId, input: &SecurityInput) -> Result<Commodity, AppError> {
    let isin: String = input
        .isin
        .iter()
        .flat_map(|text| text.chars())
        .filter(|c| !c.is_whitespace())
        .collect();
    let isin = (!isin.is_empty()).then(|| Isin::parse(&isin)).transpose()?;
    let symbol = input
        .symbol
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| isin.as_ref().map(Isin::as_str))
        .ok_or(AppError::SecurityNeedsCode)?
        .to_owned();
    let security = Commodity::security(
        id,
        &namespace(input.exchange.as_deref())?,
        &symbol,
        input.name.trim(),
        input.scale,
    )?;
    Ok(security.with_lookup(PriceLookup {
        isin,
        ..PriceLookup::default()
    })?)
}

/// The namespace for an exchange as typed: uppercase, every character outside `A-Z0-9_`
/// as `_` (as FEAT-IMPORT-GNUCASH 4.3 does).
fn namespace(exchange: Option<&str>) -> Result<String, AppError> {
    let namespace: String = exchange
        .unwrap_or_default()
        .trim()
        .to_uppercase()
        .chars()
        .map(|c| match c {
            'A'..='Z' | '0'..='9' | '_' => c,
            _ => '_',
        })
        .collect();
    match namespace.as_str() {
        "" => Ok(NO_EXCHANGE.to_owned()),
        "CURRENCY" => Err(AppError::ReservedExchange),
        _ => Ok(namespace),
    }
}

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

    /// Creates a security as a user enters it and, if asked for, the account that holds
    /// it, as one command (FEAT-COMMODITIES 2.6). Tools and fixtures use
    /// [`Self::create_security`].
    pub fn add_security(
        &self,
        origin: Origin,
        input: SecurityInput,
        account: Option<SecurityAccountDraft>,
    ) -> Result<Committed<CreatedSecurity>, AppError> {
        self.command(origin, "create_security", |w| {
            let mut wk = Working::load(w)?;
            let security = build(CommodityId::from_uuid(self.new_id()?), &input)?;
            check_unique(&wk.commodities, &security)?;
            // The security comes first: undo runs in reverse and removes the account
            // before what it holds.
            wk.changes
                .push(Change::create(EntityState::Commodity(security.clone())));
            wk.commodities.push(security.clone());
            let account = match account {
                Some(draft) => {
                    let account = Account::new(
                        AccountId::from_uuid(self.new_id()?),
                        draft.name,
                        AccountClass::Asset,
                        Some(AccountKind::Investment),
                        &security,
                        draft.parent,
                    )?;
                    Some(wk.add_account(account)?)
                }
                None => None,
            };
            Ok(Outcome {
                summary: Summary::new(summary::CREATE_SECURITY).with("symbol", security.symbol()),
                changes: wk.changes,
                value: CreatedSecurity { security, account },
            })
        })
    }

    /// Changes every detail of a security, also while it is in use (FEAT-COMMODITIES
    /// 4.1-4.3); the price provider and its parameters are kept. When nothing changes,
    /// nothing is written (no history entry, `None` for the entry's seq).
    pub fn update_security(
        &self,
        origin: Origin,
        id: CommodityId,
        input: SecurityInput,
    ) -> Result<(Option<Seq>, Commodity), AppError> {
        let unchanged: RefCell<Option<Commodity>> = RefCell::new(None);
        let committed = self.command(origin, "update_security", |w| {
            let all = w.commodities()?;
            let old = find(all.clone(), id)?;
            if old.is_currency() {
                return Err(AppError::NotASecurity);
            }
            let built = build(id, &input)?;
            check_unique(&all, &built)?;
            // `build` already holds the new scale; this checks that the amounts fit it.
            rescaled(w, &old, input.scale)?;
            let lookup = PriceLookup {
                isin: built.lookup().isin.clone(),
                ..old.lookup().clone()
            };
            let new = built.with_lookup(lookup)?;
            if new == old {
                *unchanged.borrow_mut() = Some(old);
                // Rolls the command back; the error is replaced below.
                return Err(AppError::InvalidRequest {
                    code: "security.unchanged",
                });
            }
            Ok(Outcome {
                summary: Summary::new(summary::UPDATE_SECURITY).with("symbol", new.symbol()),
                changes: vec![Change::update(
                    EntityState::Commodity(old),
                    EntityState::Commodity(new.clone()),
                )],
                value: new,
            })
        });
        match committed {
            Ok(c) => Ok((Some(c.seq), c.value)),
            Err(e) => match unchanged.take() {
                Some(old) => Ok((None, old)),
                None => Err(e),
            },
        }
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
            let new = rescaled(w, &old, scale)?;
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

    /// Deletes a commodity nothing refers to; a security's own prices go with it, in the
    /// same entry (DOM-MONEY rule 5). `prices` is the number of them the user agreed to
    /// delete: any other number deletes nothing (FEAT-COMMODITIES 6.5).
    pub fn delete_commodity(
        &self,
        origin: Origin,
        id: CommodityId,
        prices: u64,
    ) -> Result<Committed<()>, AppError> {
        self.command(origin, "delete_commodity", |w| {
            let old = find(w.commodities()?, id)?;
            // A currency's own prices keep it in use; a security's don't.
            if w.commodity_in_use(id, old.is_currency())? {
                return Err(AppError::CommodityInUse);
            }
            // Nothing is priced in an unused commodity, so these are its own prices.
            let own = w.commodity_prices(id, false, 0, u32::MAX)?;
            let count = own.len() as u64;
            if count != prices {
                return Err(AppError::PriceCountChanged { count });
            }
            let summary = Summary::new(summary::DELETE_COMMODITY).with("symbol", old.symbol());
            // The prices come first: they refer to the commodity, and undo runs in reverse.
            let mut changes: Vec<Change> = own
                .into_iter()
                .map(|p| Change::delete(EntityState::Price(p)))
                .collect();
            changes.push(Change::delete(EntityState::Commodity(old)));
            Ok(Outcome {
                summary,
                changes,
                value: (),
            })
        })
    }
}

/// `old` with `scale` (DOM-MONEY rule 4). Lowering works only if every stored amount fits,
/// the statement balances of the commodity's accounts included.
fn rescaled(r: &dyn StoreRead, old: &Commodity, scale: u8) -> Result<Commodity, AppError> {
    // Only fewer decimal places can be refused, so only then are the amounts read.
    let stored = if scale < old.scale().get() {
        r.commodity_amounts(old.id())?
    } else {
        Vec::new()
    };
    let new = old.with_scale(scale, stored)?;
    if new.scale() < old.scale() {
        let too_fine = r.accounts()?.into_iter().find(|a| {
            a.commodity == old.id()
                && [&a.last_statement, &a.pending_statement]
                    .into_iter()
                    .flatten()
                    .any(|s| s.ending_balance.normalize().scale() > u32::from(scale))
        });
        if let Some(account) = too_fine {
            return Err(AppError::StatementNeedsPlaces {
                account: account.id,
            });
        }
    }
    Ok(new)
}

/// The commodity `id` names among `all`.
pub(crate) fn find(all: Vec<Commodity>, id: CommodityId) -> Result<Commodity, AppError> {
    all.into_iter()
        .find(|c| c.id() == id)
        .ok_or(AppError::NotFound {
            entity: EntityType::Commodity,
        })
}
