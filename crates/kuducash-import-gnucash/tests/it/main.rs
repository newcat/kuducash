//! The integration tests of `kuducash-import-gnucash`, in one test binary: one binary per test file
//! would link every dependency once per file, which costs link time and disk.

mod support;

mod import_book;
mod import_sources;
mod map_accounts;
mod map_prices;
mod map_transactions;
mod parity;
mod perf;
mod property;
mod source;
mod xml;
