//! Finding the rate between two commodities on a date (DOM-PRICE rules 6–11).

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;

use jiff::civil::Date;
use rust_decimal::Decimal;

use super::{PRICE_DIGITS, Price, PriceSource};
use crate::book::{BookSettings, PricePolicy};
use crate::ids::{CommodityId, PriceId};
use crate::money::{Commodity, RoundingRule, round_significant};

/// A price that contributed to a rate.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct PriceUse {
    pub id: PriceId,
    pub date: Date,
    /// Whether the price was used as `1 / value` (DOM-PRICE rule 8).
    pub inverse: bool,
}

/// The rate from one commodity to another, with the prices it came from.
#[derive(Clone, PartialEq, Eq)]
pub struct Rate {
    pub value: Decimal,
    pub prices_used: Vec<PriceUse>,
    /// Some price used lies further from the date than the book's threshold (rule 11).
    pub stale: bool,
}

impl fmt::Debug for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rate")
            .field("value", &"[redacted]")
            .field("prices_used", &self.prices_used)
            .field("stale", &self.stale)
            .finish()
    }
}

/// The result of a lookup: a rate, or no usable price at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriceLookup {
    Found(Rate),
    Missing,
}

/// A price as a candidate for one direction of a pair.
struct Candidate<'a> {
    price: &'a Price,
    inverse: bool,
    rate: Decimal,
    distance: i64,
}

/// The ordering of DOM-PRICE rule 9: smaller is better.
type RankKey = (
    i64,
    Date,
    bool,
    u8,
    Reverse<jiff::Timestamp>,
    Reverse<Option<crate::ids::TransactionId>>,
);

impl Candidate<'_> {
    fn key(&self) -> RankKey {
        (
            self.distance,
            self.price.date,
            self.inverse,
            source_rank(self.price.source),
            Reverse(self.price.entered_at),
            Reverse(self.price.transaction),
        )
    }

    /// The commodity on the other side of the stored price from `from`.
    fn other_side(&self) -> CommodityId {
        if self.inverse {
            self.price.commodity
        } else {
            self.price.currency
        }
    }
}

/// The rank of a source in DOM-PRICE rule 9.3: smaller wins.
#[must_use]
pub fn source_rank(source: PriceSource) -> u8 {
    match source {
        PriceSource::User => 0,
        PriceSource::Transaction => 1,
        PriceSource::Import => 2,
        PriceSource::Online => 3,
    }
}

fn days_between(a: Date, b: Date) -> i64 {
    (a.duration_since(b).as_hours() / 24).abs()
}

/// The book's prices with what lookups need: commodities and settings.
pub struct PriceTable {
    by_pair: HashMap<(CommodityId, CommodityId), Vec<Price>>,
    pub(crate) commodities: HashMap<CommodityId, Commodity>,
    pub(crate) settings: BookSettings,
}

fn pair(a: CommodityId, b: CommodityId) -> (CommodityId, CommodityId) {
    if a <= b { (a, b) } else { (b, a) }
}

impl PriceTable {
    #[must_use]
    pub fn new(
        prices: Vec<Price>,
        commodities: HashMap<CommodityId, Commodity>,
        settings: BookSettings,
    ) -> PriceTable {
        let mut by_pair: HashMap<_, Vec<Price>> = HashMap::new();
        for price in prices {
            by_pair
                .entry(pair(price.commodity, price.currency))
                .or_default()
                .push(price);
        }
        PriceTable {
            by_pair,
            commodities,
            settings,
        }
    }

    /// The rate of one unit of `commodity` in `currency` on `date` (DOM-PRICE rules 6–11).
    #[must_use]
    pub fn price_at(
        &self,
        commodity: CommodityId,
        currency: CommodityId,
        date: Date,
        policy: PricePolicy,
    ) -> PriceLookup {
        if commodity == currency {
            return PriceLookup::Found(Rate {
                value: Decimal::ONE,
                prices_used: Vec::new(),
                stale: false,
            });
        }
        if let Some(best) = self.best_direct_or_inverse(commodity, currency, date, policy) {
            let rate = best.rate;
            return PriceLookup::Found(self.rate_of(&[best], rate));
        }
        self.through_intermediate(commodity, currency, date, policy)
    }

    /// Direct and inverse candidates for `from → to`, within the policy's range.
    fn candidates(
        &self,
        from: CommodityId,
        to: CommodityId,
        date: Date,
        policy: PricePolicy,
    ) -> Vec<Candidate<'_>> {
        let Some(prices) = self.by_pair.get(&pair(from, to)) else {
            return Vec::new();
        };
        prices
            .iter()
            .filter(|p| policy == PricePolicy::NearestInTime || p.date <= date)
            .filter_map(|p| {
                let inverse = p.commodity != from;
                let rate = if inverse {
                    let inverted = Decimal::ONE.checked_div(p.value)?;
                    round_significant(inverted, PRICE_DIGITS, RoundingRule::HalfEven)
                } else {
                    p.value
                };
                Some(Candidate {
                    price: p,
                    inverse,
                    rate,
                    distance: days_between(p.date, date),
                })
            })
            .collect()
    }

    fn best_direct_or_inverse(
        &self,
        from: CommodityId,
        to: CommodityId,
        date: Date,
        policy: PricePolicy,
    ) -> Option<Candidate<'_>> {
        self.candidates(from, to, date, policy)
            .into_iter()
            .min_by_key(Candidate::key)
    }

    /// Rule 10: exactly one intermediate currency M, chosen by the best price of
    /// `commodity` in any currency other than `currency`.
    fn through_intermediate(
        &self,
        commodity: CommodityId,
        currency: CommodityId,
        date: Date,
        policy: PricePolicy,
    ) -> PriceLookup {
        let is_currency =
            |id: &CommodityId| self.commodities.get(id).is_some_and(Commodity::is_currency);
        let symbol = |id: &CommodityId| {
            self.commodities
                .get(id)
                .map_or(String::new(), |c| c.symbol().to_owned())
        };
        let middle = self
            .by_pair
            .keys()
            .filter_map(|&(a, b)| match (a == commodity, b == commodity) {
                (true, false) => Some(b),
                (false, true) => Some(a),
                _ => None,
            })
            .filter(|m| *m != currency && is_currency(m))
            .flat_map(|m| self.candidates(commodity, m, date, policy))
            .min_by_key(|c| {
                let m = c.other_side();
                (c.key(), m != self.settings.default_currency, symbol(&m))
            })
            .map(|c| c.other_side());
        let Some(middle) = middle else {
            return PriceLookup::Missing;
        };
        let first = self.best_direct_or_inverse(commodity, middle, date, policy);
        let second = self.best_direct_or_inverse(middle, currency, date, policy);
        let (Some(first), Some(second)) = (first, second) else {
            return PriceLookup::Missing;
        };
        // An out-of-range product has no usable rate; it is reported as missing, never guessed.
        let Some(product) = first.rate.checked_mul(second.rate) else {
            return PriceLookup::Missing;
        };
        let value = round_significant(product, PRICE_DIGITS, RoundingRule::HalfEven);
        PriceLookup::Found(self.rate_of(&[first, second], value))
    }

    fn rate_of(&self, used: &[Candidate<'_>], value: Decimal) -> Rate {
        Rate {
            value,
            prices_used: used
                .iter()
                .map(|c| PriceUse {
                    id: c.price.id,
                    date: c.price.date,
                    inverse: c.inverse,
                })
                .collect(),
            stale: used
                .iter()
                .any(|c| c.distance > self.threshold_days(c.price)),
        }
    }

    /// Currency-to-currency prices use the currency threshold, all others the
    /// securities threshold (DOM-BOOK rule 2, DOM-PRICE rule 11).
    fn threshold_days(&self, price: &Price) -> i64 {
        let is_currency = |id| {
            self.commodities
                .get(&id)
                .is_some_and(Commodity::is_currency)
        };
        if is_currency(price.commodity) && is_currency(price.currency) {
            i64::from(self.settings.stale.currencies_days())
        } else {
            i64::from(self.settings.stale.securities_days())
        }
    }
}
