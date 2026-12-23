//! The integration tests of `kuducash-server`, in one test binary: one binary per test file
//! would link every dependency once per file, which costs link time and disk.

mod common;

mod accounts;
mod config;
mod create_book;
mod csrf;
mod headers;
mod import;
mod limits;
mod log_scan;
mod migration;
mod overview;
mod price_providers;
mod prices;
mod protection;
mod proxy;
mod reconcile;
mod reports;
mod securities;
mod sessions;
mod shutdown;
mod smoke;
mod statement;
mod unlock;
