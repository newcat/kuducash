//! ocash domain core: money, accounts and transactions with their invariants.
//!
//! Pure Rust without I/O, clock or randomness (ADR 0003). Ids and timestamps are passed in.
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]

pub mod account;
pub mod ids;
pub mod money;
pub mod text;
pub mod transaction;
