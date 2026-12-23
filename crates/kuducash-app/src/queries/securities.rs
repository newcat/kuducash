//! The reads of the securities screen and a security's page (FEAT-COMMODITIES 6.1, 6.2),
//! and of a refused change of decimal places (4.3).

use std::fmt;

use jiff::civil::Date;
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::{Commodity, Money, MoneyError};

use super::prices::{PriceUpdateRow, UpdateCtx};
use super::register::check_limit;
use super::search::Compare;
use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, StoreRead};
use crate::session::BookSession;

/// How many of the transactions that block fewer decimal places are named.
const NAMED: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecuritiesQuery {
    pub date: Date,
    /// The UI language, whose collation orders the names: "de", else English.
    pub language: String,
}

/// One security of the list: what Update prices shows of it, and its accounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityRow {
    pub accounts: u64,
    pub price: PriceUpdateRow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecuritiesPage {
    /// Every security of the book.
    pub total: u64,
    /// Held ones among them; they come first.
    pub held_total: u64,
    pub offset: u64,
    pub rows: Vec<SecurityRow>,
}

/// What uses a security.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityUsage {
    /// Every account in the security, with its own balance.
    pub accounts: Vec<(AccountId, Money)>,
    /// Prices of the security.
    pub prices: u64,
}

/// The transactions that don't fit a number of decimal places.
#[derive(Clone, PartialEq, Eq)]
pub struct ScaleCheck {
    pub transactions: u64,
    /// The oldest of them by post date, at most five: post date and description.
    pub first: Vec<(Date, String)>,
}

impl fmt::Debug for ScaleCheck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScaleCheck")
            .field("transactions", &self.transactions)
            .field("first", &"[redacted]")
            .finish()
    }
}

/// The security `id` names; currencies are refused.
fn security(r: &dyn StoreRead, id: CommodityId) -> Result<Commodity, AppError> {
    let commodity =
        r.commodities()?
            .into_iter()
            .find(|c| c.id() == id)
            .ok_or(AppError::NotFound {
                entity: EntityType::Commodity,
            })?;
    if commodity.is_currency() {
        return Err(AppError::NotASecurity);
    }
    Ok(commodity)
}

impl<S: BookStore> BookSession<S> {
    /// A page of every security: held first, then by name (FEAT-COMMODITIES 1.3).
    pub fn securities_page(
        &self,
        q: &SecuritiesQuery,
        offset: u64,
        limit: u32,
    ) -> Result<SecuritiesPage, AppError> {
        check_limit(limit)?;
        self.store().read(|r| {
            let ctx = UpdateCtx::load(r, q.date)?;
            let compare = Compare::new(&q.language);
            let mut all = ctx.securities();
            all.sort_by(|a, b| {
                ctx.held(b.id())
                    .cmp(&ctx.held(a.id()))
                    .then_with(|| compare.compare(a.name(), b.name()))
                    .then_with(|| a.symbol().cmp(b.symbol()))
                    .then_with(|| a.id().cmp(&b.id()))
            });
            let held_total = all.iter().filter(|c| ctx.held(c.id())).count() as u64;
            let rows = all
                .iter()
                .skip(usize::try_from(offset).unwrap_or(usize::MAX))
                .take(limit as usize)
                .map(|c| {
                    Ok(SecurityRow {
                        accounts: ctx.account_count(c.id()),
                        price: ctx.row(c.id(), q.date)?,
                    })
                })
                .collect::<Result<Vec<_>, AppError>>()?;
            Ok(SecuritiesPage {
                total: all.len() as u64,
                held_total,
                offset,
                rows,
            })
        })
    }

    /// The accounts in a security, with their balances as of `today`, and the number of
    /// its prices (FEAT-COMMODITIES 3.4, 4.4).
    pub fn security_usage(&self, id: CommodityId, today: Date) -> Result<SecurityUsage, AppError> {
        self.store().read(|r| {
            let scale = security(r, id)?.scale();
            let mut accounts = Vec::new();
            for a in r.accounts()?.into_iter().filter(|a| a.commodity == id) {
                let mut balance = r.own_balance_as_of(a.id, today)?;
                balance.rescale(u32::from(scale.get()));
                accounts.push((a.id, Money::new(balance, id)));
            }
            let prices = r.prices()?.iter().filter(|p| p.commodity == id).count() as u64;
            Ok(SecurityUsage { accounts, prices })
        })
    }

    /// Which transactions stop a security from having `scale` decimal places, by the rule
    /// of [`Commodity::with_scale`] (FEAT-COMMODITIES 4.3).
    pub fn security_scale_check(&self, id: CommodityId, scale: u8) -> Result<ScaleCheck, AppError> {
        self.store().read(|r| {
            let old = security(r, id)?;
            let blocking = match old.with_scale(scale, r.commodity_amounts(id)?) {
                Ok(_) => Vec::new(),
                Err(MoneyError::ScaleDecreaseBlocked { transactions }) => transactions,
                Err(e) => return Err(e.into()),
            };
            let mut found = r.transactions(&blocking)?;
            found.sort_by_key(|t| (t.post_date, t.entered_at, t.id));
            Ok(ScaleCheck {
                transactions: blocking.len() as u64,
                first: found
                    .into_iter()
                    .take(NAMED)
                    .map(|t| (t.post_date, t.description))
                    .collect(),
            })
        })
    }
}
