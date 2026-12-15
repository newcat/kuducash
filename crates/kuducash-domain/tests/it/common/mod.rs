//! Fixtures shared by the test files. Each file uses only some of them.
#![allow(dead_code)]

use std::collections::HashMap;

use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName, AccountTree};
use kuducash_domain::book::BookSettings;
use kuducash_domain::ids::{AccountId, CommodityId, PriceId, SplitId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::{Price, PriceSource, PriceTable};
use kuducash_domain::transaction::{ReconcileState, Split, Transaction};
use rust_decimal::Decimal;
use uuid::Uuid;

pub fn cid(n: u128) -> CommodityId {
    CommodityId::from_uuid(Uuid::from_u128(n))
}

pub fn tid(n: u128) -> TransactionId {
    TransactionId::from_uuid(Uuid::from_u128(n))
}

pub fn eur() -> Commodity {
    Commodity::currency(cid(1), "EUR").unwrap()
}

pub fn usd() -> Commodity {
    Commodity::currency(cid(2), "USD").unwrap()
}

pub fn jpy() -> Commodity {
    Commodity::currency(cid(3), "JPY").unwrap()
}

pub fn bhd() -> Commodity {
    Commodity::currency(cid(4), "BHD").unwrap()
}

pub fn acme() -> Commodity {
    Commodity::security(cid(10), "NASDAQ", "ACME", "Acme Corp.", 4).unwrap()
}

pub fn aid(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

pub fn name(s: &str) -> AccountName {
    AccountName::parse(s).unwrap()
}

pub fn acct(
    id: u128,
    n: &str,
    class: AccountClass,
    kind: AccountKind,
    c: &Commodity,
    parent: Option<u128>,
) -> Account {
    Account::new(aid(id), name(n), class, Some(kind), c, parent.map(aid)).unwrap()
}

pub fn date(y: i16, m: i8, d: i8) -> jiff::civil::Date {
    jiff::civil::date(y, m, d)
}

pub fn sid(n: u128) -> SplitId {
    SplitId::from_uuid(Uuid::from_u128(n))
}

pub fn ts(secs: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(secs).unwrap()
}

pub fn split(id: u128, account: u128, value: Decimal, amount: Decimal) -> Split {
    Split {
        id: sid(id),
        account: aid(account),
        value,
        amount,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
        bank_ref: None,
    }
}

pub fn txn(id: u128, currency: &Commodity, splits: Vec<Split>) -> Transaction {
    Transaction {
        id: tid(id),
        currency: currency.id(),
        post_date: date(2026, 3, 1),
        entered_at: ts(0),
        number: None,
        description: String::new(),
        notes: None,
        splits,
        void: None,
    }
}

/// Accounts 1 Checking (EUR bank), 2 Groceries (EUR expense), 3 Savings US (USD bank),
/// 4 ACME shares (ACME investment), 5 Brokerage cash (EUR bank), 6 Fees (EUR expense),
/// 7 Food (EUR expense, placeholder); commodities EUR, USD, ACME.
pub fn fixture() -> (AccountTree, HashMap<CommodityId, Commodity>) {
    use AccountClass::*;
    use AccountKind::*;
    let mut food = acct(7, "Food", Expense, Category, &eur(), None);
    food.placeholder = true;
    let tree = AccountTree::new(
        [
            acct(1, "Checking", Asset, Bank, &eur(), None),
            acct(2, "Groceries", Expense, Category, &eur(), None),
            acct(3, "Savings US", Asset, Bank, &usd(), None),
            acct(4, "ACME shares", Asset, Investment, &acme(), None),
            acct(5, "Brokerage cash", Asset, Bank, &eur(), None),
            acct(6, "Fees", Expense, Category, &eur(), None),
            food,
        ],
        [],
    );
    let commodities = [eur(), usd(), acme()]
        .into_iter()
        .map(|c| (c.id(), c))
        .collect();
    (tree, commodities)
}

pub fn pid(n: u128) -> PriceId {
    PriceId::from_uuid(Uuid::from_u128(n))
}

/// A price with `entered_at = ts(n)`, linked to transaction `n` exactly when the source is
/// `Transaction`.
pub fn price(
    n: u128,
    commodity: &Commodity,
    currency: &Commodity,
    d: jiff::civil::Date,
    value: Decimal,
    source: PriceSource,
) -> Price {
    Price {
        id: pid(n),
        commodity: commodity.id(),
        currency: currency.id(),
        date: d,
        value,
        source,
        transaction: (source == PriceSource::Transaction).then(|| tid(n)),
        entered_at: ts(i64::try_from(n).unwrap()),
    }
}

/// A price table over EUR, USD, ACME and BHD plus `extra`, with EUR as default currency.
pub fn table_with(prices: Vec<Price>, extra: &[Commodity]) -> PriceTable {
    let commodities = [eur(), usd(), acme(), bhd()]
        .into_iter()
        .chain(extra.iter().cloned())
        .map(|c| (c.id(), c))
        .collect();
    PriceTable::new(prices, commodities, BookSettings::new(eur().id()))
}

pub fn table(prices: Vec<Price>) -> PriceTable {
    table_with(prices, &[])
}
