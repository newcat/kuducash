//! Fixtures shared by the test files. Each file uses only some of them.
#![allow(dead_code)]

use ocash_domain::ids::{CommodityId, TransactionId};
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
