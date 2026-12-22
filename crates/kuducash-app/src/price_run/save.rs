//! Saving fetched prices (FEAT-PRICE-PROVIDERS 7.5): one command, one history entry.

use std::cell::RefCell;
use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_domain::ids::{CommodityId, PriceId};
use kuducash_domain::money::{Commodity, Namespace};
use kuducash_domain::price::{Price, PriceSource, validate_price};
use kuducash_domain::price_provider::{
    RawPrice, RawResult, ResultField, ResultReason, check_request_date, validate_result,
};

use crate::history::{Change, EntityState, Seq, Summary};
use crate::ports::BookStore;
use crate::session::{BookSession, Outcome};
use crate::{AppError, Origin, summary};

/// A fetched price the user chose to save. `value` is decimal text, `currency` an ISO
/// code that may not be in the book yet, `request_date` the date the run asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchedResult {
    pub commodity: CommodityId,
    pub value: String,
    pub currency: String,
    pub date: Date,
    pub request_date: Date,
}

/// Why a result was not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// The commodity was deleted while the run was going (AC17).
    CommodityGone,
    /// The result failed DOM-PRICE-PROVIDER 3.4 when checked again.
    Invalid(ResultField, ResultReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedFetch {
    pub saved: u32,
    pub skipped: Vec<(CommodityId, SkipReason)>,
}

impl<S: BookStore> BookSession<S> {
    /// Saves fetched prices as `Online` prices in one command. A price with the same key
    /// replaces the existing `Online` one, keeping its id; a `User` price on the same date
    /// is untouched and wins (DOM-PRICE rule 9). Each result is checked again, a currency
    /// the book doesn't have is added in the same command (DOM-MONEY rule 2). When no
    /// result is valid nothing is written (no history entry, `None` for the entry's seq),
    /// and the skipped list still says why each row was left out (AC17).
    pub fn save_fetched_prices(
        &self,
        origin: Origin,
        results: Vec<FetchedResult>,
    ) -> Result<(Option<Seq>, SavedFetch), AppError> {
        let nothing_valid: RefCell<Option<Vec<(CommodityId, SkipReason)>>> = RefCell::new(None);
        let committed = self.command(origin, "save_fetched_prices", |w| {
            let mut commodities = w.commodities()?;
            let stale = w.settings()?.stale;
            let mut changes = Vec::new();
            let mut skipped = Vec::new();
            // Prices to write, by key, so two results for one key keep the later one.
            let mut order: Vec<(CommodityId, CommodityId, Date)> = Vec::new();
            let mut pending: HashMap<(CommodityId, CommodityId, Date), Price> = HashMap::new();
            let mut replaced: HashMap<(CommodityId, CommodityId, Date), Option<Price>> =
                HashMap::new();
            for result in results {
                let Some(commodity) = commodities
                    .iter()
                    .find(|c| c.id() == result.commodity)
                    .cloned()
                else {
                    skipped.push((result.commodity, SkipReason::CommodityGone));
                    continue;
                };
                // The request date comes from the client: check it against the clock
                // again, as `fetch_price` did (DOM-PRICE-PROVIDER 3.3).
                if check_request_date(result.request_date, self.clock().now()).is_err() {
                    skipped.push((
                        result.commodity,
                        SkipReason::Invalid(ResultField::Date, ResultReason::AfterRequest),
                    ));
                    continue;
                }
                let raw = RawResult {
                    price: RawPrice::Text(result.value.clone()),
                    currency: Some(result.currency.clone()),
                    date: Some(result.date.to_string()),
                    ..Default::default()
                };
                let fetched = match validate_result(&raw, &commodity, result.request_date, &stale) {
                    Ok(f) => f,
                    Err((field, reason)) => {
                        skipped.push((result.commodity, SkipReason::Invalid(field, reason)));
                        continue;
                    }
                };
                let currency = match commodities.iter().find(|c| {
                    *c.namespace() == Namespace::Currency && c.symbol() == fetched.currency
                }) {
                    Some(c) => c.id(),
                    None => {
                        let c = Commodity::currency(
                            CommodityId::from_uuid(self.new_id()?),
                            &fetched.currency,
                        )?;
                        let id = c.id();
                        changes.push(Change::create(EntityState::Commodity(c.clone())));
                        commodities.push(c);
                        id
                    }
                };
                let key = (commodity.id(), currency, fetched.date);
                let existing = match replaced.get(&key) {
                    Some(old) => old.clone(),
                    None => {
                        let old = w.price_by_key(key.0, key.1, key.2, PriceSource::Online)?;
                        replaced.insert(key, old.clone());
                        old
                    }
                };
                let price = Price {
                    id: match &existing {
                        Some(p) => p.id,
                        None => pending
                            .get(&key)
                            .map_or_else(|| self.new_id().map(PriceId::from_uuid), |p| Ok(p.id))?,
                    },
                    commodity: key.0,
                    currency: key.1,
                    date: key.2,
                    value: fetched.value,
                    source: PriceSource::Online,
                    transaction: None,
                    entered_at: self.clock().now(),
                };
                let by_id: HashMap<_, _> =
                    commodities.iter().map(|c| (c.id(), c.clone())).collect();
                validate_price(&price, &by_id).map_err(AppError::Price)?;
                if pending.insert(key, price).is_none() {
                    order.push(key);
                }
            }
            if pending.is_empty() {
                *nothing_valid.borrow_mut() = Some(skipped);
                return Err(AppError::InvalidRequest {
                    code: "price_run.nothing_to_save",
                });
            }
            for key in &order {
                let price = pending[key].clone();
                changes.push(match &replaced[key] {
                    Some(old) => {
                        Change::update(EntityState::Price(old.clone()), EntityState::Price(price))
                    }
                    None => Change::create(EntityState::Price(price)),
                });
            }
            let saved = u32::try_from(order.len()).unwrap_or(u32::MAX);
            Ok(Outcome {
                summary: Summary::new(summary::PRICES_FETCHED).with("count", saved.to_string()),
                changes,
                value: SavedFetch { saved, skipped },
            })
        });
        match committed {
            Ok(c) => Ok((Some(c.seq), c.value)),
            Err(e) => match nothing_valid.take() {
                Some(skipped) => Ok((None, SavedFetch { saved: 0, skipped })),
                None => Err(e),
            },
        }
    }
}
