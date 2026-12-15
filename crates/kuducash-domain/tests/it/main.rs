//! The integration tests of `kuducash-domain`, in one test binary: one binary per test file
//! would link every dependency once per file, which costs link time and disk.

mod common;

mod account;
mod balance;
mod book;
mod commodity;
mod ids;
mod lifecycle;
mod money;
mod price;
mod price_lookup;
mod redaction;
mod search;
mod suggestion;
mod text;
mod transaction;
mod tree;
mod trigram;
mod valuation;
