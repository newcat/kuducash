//! The integration tests of `kuducash-api`, in one test binary: one binary per test file
//! would link every dependency once per file, which costs link time and disk.

mod common;

mod account_ops;
mod catalog;
mod contract;
mod dispatch;
mod generated;
mod history_ops;
mod import_ops;
mod library_ops;
mod message_keys;
mod overview_ops;
mod price_ops;
mod price_provider;
mod reconcile_ops;
mod report_ops;
mod search_ops;
mod security_ops;
mod setup_ops;
mod statement_ops;
mod wire;
