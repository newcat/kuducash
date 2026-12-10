//! The prices views: the price list of one commodity (FEAT-PRICES 4) and the update
//! rows (FEAT-PRICES 3).

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::fmt;

use jiff::civil::Date;
use ocash_domain::account::AccountClass;
use ocash_domain::ids::{AccountId, CommodityId};
use ocash_domain::price::{Price, source_rank};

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
    Reverse<Option<ocash_domain::ids::TransactionId>>,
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
    transaction: ocash_domain::ids::TransactionId,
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
    let first = |keep: &dyn Fn(&ocash_domain::account::Account) -> bool| {
        ids.iter()
            .find(|id| accounts.get(id).is_some_and(keep))
            .copied()
    };
    Ok(first(&|a| a.commodity == commodity)
        .or_else(|| first(&|a| !is_category(a.class)))
        .or_else(|| ids.first().copied()))
}
