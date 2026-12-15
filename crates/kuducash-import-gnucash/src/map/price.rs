//! Prices (FEAT-IMPORT-GNUCASH 7): source `Import`, one per commodity, currency and day,
//! exact where possible, otherwise rounded like DOM-PRICE rule 4.

use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_app::import::{AdjustmentKind, ImportEnv, ImportError, ItemRef, ProblemKind};
use kuducash_domain::ids::{CommodityId, PriceId};
use kuducash_domain::money::{Commodity, RoundingRule, round_significant};
use kuducash_domain::price::{Price, PriceSource, validate_price};
use rust_decimal::Decimal;

use super::amount::to_decimal;
use super::commodity::{CommodityMap, Resolved};
use super::transaction::post_date;
use super::{Collect, new_id};
use crate::raw::{GncBook, GncPrice, Rational};

/// Significant digits of a rounded price (DOM-PRICE rule 4).
const PRICE_DIGITS: u32 = 16;
const FIRST_DATE: Date = jiff::civil::date(1900, 1, 1);
const LAST_DATE: Date = jiff::civil::date(9999, 12, 31);

/// The exact decimal of a positive rational, if it has one within 28 digits.
fn exact(r: Rational) -> Option<Decimal> {
    (0..=28).find_map(|scale| to_decimal(r, scale).ok().map(|d| d.normalize()))
}

fn item(p: &GncPrice, date: Date) -> ItemRef {
    ItemRef::Price {
        commodity: p.commodity.1.clone(),
        currency: p.currency.1.clone(),
        date,
    }
}

pub(crate) fn map(
    book: &GncBook,
    commodities: &CommodityMap,
    env: &ImportEnv<'_>,
    collect: &mut Collect,
) -> Result<Vec<Price>, ImportError> {
    // The prices kept per (commodity, currency, day): the latest timestamp wins. The
    // input is sorted by time, so a later one replaces an earlier one.
    let mut kept: HashMap<(CommodityId, CommodityId, Date), (usize, Price, bool)> = HashMap::new();
    for (index, p) in book.prices.iter().enumerate() {
        let guid = format!("price-{index:08}");
        if p.commodity.0 == "template" || p.currency.0 == "template" {
            continue;
        }
        let date = post_date(p.time);
        let item = item(p, date);
        let resolve = |r| match commodities.resolve(r) {
            Resolved::Ok(i) => Ok(Some(commodities.get(i))),
            Resolved::Unsupported => Ok(None),
            Resolved::Missing => Err(()),
        };
        let (commodity, currency): (&Commodity, &Commodity) =
            match (resolve(&p.commodity), resolve(&p.currency)) {
                (Ok(Some(a)), Ok(Some(b))) => (a, b),
                // The unsupported currency is reported once for the whole book.
                (Ok(_), Ok(_)) => continue,
                _ => {
                    collect.problem(ProblemKind::MissingReference, item, None, None, &guid);
                    continue;
                }
            };
        if p.value.denom <= 0 {
            collect.problem(ProblemKind::MissingReference, item, None, None, &guid);
            continue;
        }
        let skip = commodity.id() == currency.id()
            || !currency.is_currency()
            || p.value.num <= 0
            || !(FIRST_DATE..=LAST_DATE).contains(&date);
        if skip {
            collect.adjust(AdjustmentKind::PriceSkipped, item, None, None, &guid);
            continue;
        }
        let (value, rounded) = match exact(p.value) {
            Some(v) => (v, false),
            None => {
                let ratio = Decimal::from(p.value.num) / Decimal::from(p.value.denom);
                (
                    round_significant(ratio, PRICE_DIGITS, RoundingRule::HalfEven),
                    true,
                )
            }
        };
        let price = Price {
            id: PriceId::from_uuid(new_id(env)?),
            commodity: commodity.id(),
            currency: currency.id(),
            date,
            value,
            source: PriceSource::Import,
            transaction: None,
            entered_at: p.time,
        };
        let key = (price.commodity, price.currency, date);
        if let Some((earlier, _, _)) = kept.insert(key, (index, price, rounded)) {
            let p = &book.prices[earlier];
            collect.adjust(
                AdjustmentKind::PricesMerged,
                self::item(p, date),
                None,
                None,
                &format!("price-{earlier:08}"),
            );
        }
    }
    let mut prices: Vec<(usize, Price, bool)> = kept.into_values().collect();
    prices.sort_by_key(|(index, _, _)| *index);
    let map: HashMap<CommodityId, Commodity> = commodities
        .list
        .iter()
        .map(|c| (c.id(), c.clone()))
        .collect();
    let mut out = Vec::with_capacity(prices.len());
    for (index, price, rounded) in prices {
        let p = &book.prices[index];
        let guid = format!("price-{index:08}");
        if rounded {
            collect.adjust(
                AdjustmentKind::PriceRounded,
                item(p, price.date),
                Some(format!("{}/{}", p.value.num, p.value.denom)),
                Some(price.value.to_string()),
                &guid,
            );
        }
        if validate_price(&price, &map).is_err() {
            collect.problem(
                ProblemKind::MissingReference,
                item(p, price.date),
                None,
                None,
                &guid,
            );
            continue;
        }
        out.push(price);
    }
    Ok(out)
}
