//! The prices views: the price list of one commodity (FEAT-PRICES 4) and the update
//! rows (FEAT-PRICES 3).

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::fmt;

use jiff::civil::Date;
use kuducash_domain::account::AccountClass;
use kuducash_domain::ids::{AccountId, CommodityId, PriceId};
use kuducash_domain::money::{Commodity, Money, MoneyError};
use kuducash_domain::price::{Price, PriceLookup, PriceSource, PriceTable, source_rank};
use rust_decimal::Decimal;

use super::register::check_limit;
use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, StoreRead};
use crate::session::BookSession;

/// Which commodity's list, and whether only prices the user entered.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct PriceListQuery {
    pub commodity: CommodityId,
    pub user_only: bool,
}

/// One row of a price list.
#[derive(Clone, PartialEq, Eq)]
pub struct PriceListRow {
    pub price: Price,
    /// The price is stored the other way round: it is a price of the other commodity,
    /// in the listed one.
    pub inverse: bool,
    /// Several prices share its pair and date, and this is the one DOM-PRICE rule 9 picks.
    pub used: bool,
    /// For a `Transaction` price: the account to open its transaction in.
    pub go_to_account: Option<AccountId>,
}

impl fmt::Debug for PriceListRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PriceListRow")
            .field("price", &self.price)
            .field("inverse", &self.inverse)
            .field("used", &self.used)
            .field("go_to_account", &self.go_to_account)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceListPage {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<PriceListRow>,
}

/// The tail of DOM-PRICE rule 9's ordering, seen from the listed commodity.
type UsedKey = (
    bool,
    u8,
    Reverse<jiff::Timestamp>,
    Reverse<Option<kuducash_domain::ids::TransactionId>>,
);

fn used_key(p: &Price, listed: CommodityId) -> UsedKey {
    (
        p.commodity != listed,
        source_rank(p.source),
        Reverse(p.entered_at),
        Reverse(p.transaction),
    )
}

/// The unordered pair of a price, with a date: what "several prices for one date" means.
fn group_of(p: &Price) -> (CommodityId, CommodityId, Date) {
    let (a, b) = if p.commodity <= p.currency {
        (p.commodity, p.currency)
    } else {
        (p.currency, p.commodity)
    };
    (a, b, p.date)
}

fn is_category(class: AccountClass) -> bool {
    matches!(class, AccountClass::Income | AccountClass::Expense)
}

impl<S: BookStore> BookSession<S> {
    /// A page of a commodity's price list (FEAT-PRICES 4.3, 4.4, 4.5).
    pub fn price_list(
        &self,
        q: &PriceListQuery,
        offset: u64,
        limit: u32,
    ) -> Result<PriceListPage, AppError> {
        check_limit(limit)?;
        self.store().read(|r| {
            if !r.commodities()?.iter().any(|c| c.id() == q.commodity) {
                return Err(AppError::NotFound {
                    entity: EntityType::Commodity,
                });
            }
            let total = r.commodity_prices_len(q.commodity, q.user_only)?;
            let prices = r.commodity_prices(q.commodity, q.user_only, offset, limit)?;
            let dates: Vec<Date> = prices
                .iter()
                .map(|p| p.date)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let mut groups: HashMap<_, Vec<Price>> = HashMap::new();
            for p in r.commodity_prices_on(q.commodity, &dates)? {
                groups.entry(group_of(&p)).or_default().push(p);
            }
            let winners: HashMap<_, _> = groups
                .into_iter()
                .filter(|(_, g)| g.len() >= 2)
                .filter_map(|(k, g)| {
                    let id = g.iter().min_by_key(|p| used_key(p, q.commodity))?.id;
                    Some((k, id))
                })
                .collect();
            let mut rows = Vec::with_capacity(prices.len());
            for price in prices {
                let used = winners.get(&group_of(&price)) == Some(&price.id);
                let go_to_account = match price.transaction {
                    Some(t) => go_to_account(r, t, q.commodity)?,
                    None => None,
                };
                rows.push(PriceListRow {
                    inverse: price.commodity != q.commodity,
                    used,
                    go_to_account,
                    price,
                });
            }
            Ok(PriceListPage {
                total,
                offset,
                rows,
            })
        })
    }
}

/// The account of the first split in the listed commodity, else the first outside the
/// categories, else the first split (FEAT-PRICES 4.3).
fn go_to_account(
    r: &dyn StoreRead,
    transaction: kuducash_domain::ids::TransactionId,
    commodity: CommodityId,
) -> Result<Option<AccountId>, AppError> {
    let Some(txn) = r.transaction(transaction)? else {
        return Ok(None);
    };
    let ids: Vec<AccountId> = txn.splits.iter().map(|s| s.account).collect();
    let accounts: HashMap<_, _> = r
        .accounts_by_id(&ids)?
        .into_iter()
        .map(|a| (a.id, a))
        .collect();
    let first = |keep: &dyn Fn(&kuducash_domain::account::Account) -> bool| {
        ids.iter()
            .find(|id| accounts.get(id).is_some_and(keep))
            .copied()
    };
    Ok(first(&|a| a.commodity == commodity)
        .or_else(|| first(&|a| !is_category(a.class)))
        .or_else(|| ids.first().copied()))
}

// --- the update rows (FEAT-PRICES 3) ---

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum RowGroup {
    Security,
    Currency,
}

/// A price a rate came from, and whether it was used as `1 / value`.
#[derive(Clone, PartialEq, Eq)]
pub struct UsedPrice {
    pub price: Price,
    pub inverse: bool,
}

impl fmt::Debug for UsedPrice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UsedPrice")
            .field("price", &self.price)
            .field("inverse", &self.inverse)
            .finish()
    }
}

/// The price a row shows: the rate on the chosen date, the date of the price it came from
/// that lies farthest from the chosen date (the one that makes it stale, DOM-PRICE rule 11)
/// and its age.
#[derive(Clone, PartialEq, Eq)]
pub struct LastPrice {
    pub rate: Decimal,
    pub date: Date,
    /// Days from `date` to the chosen date; `None` when `date` is after the chosen date
    /// (a later price, which isn't "old").
    pub age_days: Option<u32>,
    pub stale: bool,
    /// One price, or two through an intermediate currency (DOM-PRICE rule 10).
    pub used: Vec<UsedPrice>,
}

impl fmt::Debug for LastPrice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LastPrice")
            .field("rate", &"[redacted]")
            .field("date", &self.date)
            .field("age_days", &self.age_days)
            .field("stale", &self.stale)
            .field("used", &self.used)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct PriceUpdateRow {
    pub commodity: CommodityId,
    pub group: RowGroup,
    pub held: bool,
    /// In the commodity, at its scale; negative when overdrawn.
    pub quantity: Decimal,
    /// The currency the row is priced in (decision 2 of the M11 plan).
    pub currency: CommodityId,
    /// `None`: no price yet.
    pub last: Option<LastPrice>,
    /// `None` when `last` is.
    pub value: Option<Money>,
    /// The commodity names a price provider, which may since have been deleted
    /// (DOM-PRICE-PROVIDER 2).
    pub has_provider_reference: bool,
}

impl fmt::Debug for PriceUpdateRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PriceUpdateRow")
            .field("commodity", &self.commodity)
            .field("group", &self.group)
            .field("held", &self.held)
            .field("quantity", &"[redacted]")
            .field("currency", &self.currency)
            .field("last", &self.last)
            .field("value", &"[redacted]")
            .field("has_provider_reference", &self.has_provider_reference)
            .finish()
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct PriceUpdateQuery {
    pub date: Date,
    pub show_all: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceUpdatePage {
    /// Rows the query lists.
    pub total: u64,
    /// Held rows among them.
    pub held_total: u64,
    /// The book has a security or foreign currency at all (the empty state, 3.9).
    pub has_priceable: bool,
    pub offset: u64,
    pub rows: Vec<PriceUpdateRow>,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct RowPosition {
    pub position: u64,
    pub held: bool,
}

/// One book read, shared by the update queries.
pub(super) struct UpdateCtx {
    default: CommodityId,
    commodities: HashMap<CommodityId, Commodity>,
    quantities: HashMap<CommodityId, Decimal>,
    /// The number of accounts in each commodity that has any.
    in_accounts: HashMap<CommodityId, u64>,
    prices: Vec<Price>,
    /// Index into `prices` by id, built once per read.
    by_id: HashMap<PriceId, usize>,
    table: PriceTable,
    policy: kuducash_domain::book::PricePolicy,
}

impl UpdateCtx {
    pub(super) fn load(r: &dyn StoreRead, date: Date) -> Result<UpdateCtx, AppError> {
        let settings = r.settings()?;
        let commodities: HashMap<CommodityId, Commodity> =
            r.commodities()?.into_iter().map(|c| (c.id(), c)).collect();
        let default = settings.default_currency;
        let mut quantities: HashMap<CommodityId, Decimal> = HashMap::new();
        let mut in_accounts: HashMap<CommodityId, u64> = HashMap::new();
        for a in r.accounts()? {
            *in_accounts.entry(a.commodity).or_default() += 1;
            // The default currency never gets a price, so its quantity is never read: skip the
            // balance query for those accounts (most of a book).
            if a.commodity == default {
                continue;
            }
            let own = r.own_balance_as_of(a.id, date)?;
            let total = quantities.entry(a.commodity).or_default();
            *total = total
                .checked_add(own)
                .ok_or(AppError::Money(MoneyError::Overflow))?;
        }
        let prices = r.prices()?;
        let policy = settings.price_policy;
        let table = PriceTable::new(prices.clone(), commodities.clone(), settings);
        let by_id = prices.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        Ok(UpdateCtx {
            default,
            commodities,
            quantities,
            in_accounts,
            prices,
            by_id,
            table,
            policy,
        })
    }

    fn quantity(&self, c: CommodityId) -> Decimal {
        self.quantities.get(&c).copied().unwrap_or_default()
    }

    pub(super) fn account_count(&self, c: CommodityId) -> u64 {
        self.in_accounts.get(&c).copied().unwrap_or_default()
    }

    /// Every security of the book, in no particular order.
    pub(super) fn securities(&self) -> Vec<&Commodity> {
        self.commodities
            .values()
            .filter(|c| !c.is_currency())
            .collect()
    }

    pub(super) fn held(&self, c: CommodityId) -> bool {
        !self.quantity(c).is_zero()
    }

    /// The rows a query lists, in order: held, then (with `show_all`) not held; in each
    /// part securities, then currencies, by symbol (decision 1). Not held, `show_all` lists
    /// every security, and the currencies that have a price or an account.
    fn candidates(&self, show_all: bool) -> Vec<CommodityId> {
        let priced: BTreeSet<CommodityId> = self
            .prices
            .iter()
            .flat_map(|p| [p.commodity, p.currency])
            .collect();
        let mut listed: Vec<&Commodity> = self
            .commodities
            .values()
            .filter(|c| c.id() != self.default)
            .filter(|c| {
                self.held(c.id())
                    || (show_all
                        && (!c.is_currency()
                            || priced.contains(&c.id())
                            || self.in_accounts.contains_key(&c.id())))
            })
            .collect();
        listed.sort_by(|a, b| {
            (
                !self.held(a.id()),
                a.is_currency(),
                a.symbol().as_bytes(),
                a.id(),
            )
                .cmp(&(
                    !self.held(b.id()),
                    b.is_currency(),
                    b.symbol().as_bytes(),
                    b.id(),
                ))
        });
        listed.into_iter().map(Commodity::id).collect()
    }

    /// A security's row currency: the currency of its best direct price on any date
    /// (decision 2); a currency's is the default currency. `Online` prices are ignored: a
    /// provider's currency never sets the row's (FEAT-PRICE-PROVIDERS-AC9).
    fn row_currency(&self, c: &Commodity) -> CommodityId {
        if c.is_currency() {
            return self.default;
        }
        self.prices
            .iter()
            .filter(|p| p.commodity == c.id() && p.source != PriceSource::Online)
            .min_by_key(|p| {
                (
                    Reverse(p.date),
                    source_rank(p.source),
                    Reverse(p.entered_at),
                    Reverse(p.transaction),
                )
            })
            .map_or(self.default, |p| p.currency)
    }

    /// The price a row shows for `id` in `currency` on `date`; `None`: no price yet.
    fn last_price(&self, id: CommodityId, currency: CommodityId, date: Date) -> Option<LastPrice> {
        match self.table.price_at(id, currency, date, self.policy) {
            PriceLookup::Missing => None,
            PriceLookup::Found(rate) => {
                let days_before = |d: Date| date.duration_since(d).as_hours() / 24;
                let farthest = rate
                    .prices_used
                    .iter()
                    .map(|u| u.date)
                    .max_by_key(|d| (days_before(*d).abs(), Reverse(*d)))
                    .unwrap_or(date);
                let days = days_before(farthest);
                Some(LastPrice {
                    rate: rate.value,
                    date: farthest,
                    age_days: (days >= 0).then(|| u32::try_from(days).unwrap_or(u32::MAX)),
                    stale: rate.stale,
                    used: rate
                        .prices_used
                        .iter()
                        .filter_map(|u| {
                            self.by_id.get(&u.id).map(|i| UsedPrice {
                                price: self.prices[*i].clone(),
                                inverse: u.inverse,
                            })
                        })
                        .collect(),
                })
            }
        }
    }

    pub(super) fn row(&self, id: CommodityId, date: Date) -> Result<PriceUpdateRow, AppError> {
        let c = &self.commodities[&id];
        let currency = self.row_currency(c);
        let mut quantity = self.quantity(id);
        quantity.rescale(u32::from(c.scale().get()));
        let last = self.last_price(id, currency, date);
        let value = if last.is_some() {
            self.table
                .value_of(Money::new(quantity, id), currency, date, self.policy)
                .map_err(|e| AppError::Price(vec![e]))?
                .amount
        } else {
            None
        };
        Ok(PriceUpdateRow {
            commodity: id,
            group: if c.is_currency() {
                RowGroup::Currency
            } else {
                RowGroup::Security
            },
            held: self.held(id),
            quantity,
            currency,
            last,
            value,
            has_provider_reference: c.lookup().provider.is_some(),
        })
    }
}

/// The held commodities in Update prices' order with the price each shows today
/// (`None`: no price at all); the base of FEAT-OVERVIEW's missing and stale lists.
pub(crate) fn held_price_states(
    r: &dyn StoreRead,
    date: Date,
) -> Result<Vec<(CommodityId, Option<LastPrice>)>, AppError> {
    let ctx = UpdateCtx::load(r, date)?;
    ctx.candidates(false)
        .into_iter()
        .map(|c| {
            Ok((
                c,
                ctx.last_price(c, ctx.row_currency(&ctx.commodities[&c]), date),
            ))
        })
        .collect()
}

impl<S: BookStore> BookSession<S> {
    /// A page of the Update prices rows (FEAT-PRICES 3).
    pub fn price_update_page(
        &self,
        q: &PriceUpdateQuery,
        offset: u64,
        limit: u32,
    ) -> Result<PriceUpdatePage, AppError> {
        check_limit(limit)?;
        self.store().read(|r| {
            let ctx = UpdateCtx::load(r, q.date)?;
            let all = ctx.candidates(q.show_all);
            let held_total = all.iter().filter(|c| ctx.held(**c)).count() as u64;
            let start = usize::try_from(offset).unwrap_or(usize::MAX).min(all.len());
            let end = start.saturating_add(limit as usize).min(all.len());
            let rows = all[start..end]
                .iter()
                .map(|c| ctx.row(*c, q.date))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(PriceUpdatePage {
                total: all.len() as u64,
                held_total,
                has_priceable: ctx.commodities.keys().any(|c| *c != ctx.default),
                offset,
                rows,
            })
        })
    }

    /// One commodity's row, held or not (the price list's summary line, FEAT-PRICES 4.2).
    pub fn price_update_row(
        &self,
        commodity: CommodityId,
        date: Date,
    ) -> Result<PriceUpdateRow, AppError> {
        self.store().read(|r| {
            let ctx = UpdateCtx::load(r, date)?;
            if commodity == ctx.default || !ctx.commodities.contains_key(&commodity) {
                return Err(AppError::NotFound {
                    entity: EntityType::Commodity,
                });
            }
            ctx.row(commodity, date)
        })
    }

    /// Where a commodity's row is, for `focus` (decision 13). `None` for the default
    /// currency, an unknown id, or a commodity the query doesn't list.
    pub fn price_update_position(
        &self,
        q: &PriceUpdateQuery,
        commodity: CommodityId,
    ) -> Result<Option<RowPosition>, AppError> {
        self.store().read(|r| {
            let ctx = UpdateCtx::load(r, q.date)?;
            Ok(ctx
                .candidates(q.show_all)
                .iter()
                .position(|c| *c == commodity)
                .map(|i| RowPosition {
                    position: i as u64,
                    held: ctx.held(commodity),
                }))
        })
    }
}
