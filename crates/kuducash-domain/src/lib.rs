//! KuduCash domain core: money, accounts and transactions with their invariants.
//!
//! Pure Rust without I/O, clock or randomness (ADR 0003). Ids and timestamps are passed in.
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]
// Pure functions whose result is ignored are almost always a bug in accounting code.
#![warn(clippy::must_use_candidate, clippy::return_self_not_must_use)]

pub mod account;
pub mod book;
pub mod fraction;
pub mod ids;
pub mod money;
pub mod price;
pub mod price_provider;
pub mod report;
pub mod search;
pub mod suggestion;
pub mod text;
pub mod transaction;
