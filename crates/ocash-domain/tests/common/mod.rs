//! Fixtures shared by the test files. Each file uses only some of them.
#![allow(dead_code)]

use ocash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use ocash_domain::ids::{AccountId, CommodityId, TransactionId};
use ocash_domain::money::Commodity;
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
