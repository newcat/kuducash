//! The integration tests of `kuducash-app`, in one test binary: one binary per test file
//! would link every dependency once per file, which costs link time and disk.

mod common;

mod account_delete;
mod account_queries;
mod accounts;
mod bank_import;
mod book_settings;
mod commodities;
mod crash;
mod csv_import;
mod entry;
mod env;
mod fixture;
mod history;
mod history_filters;
mod history_model;
mod history_shorten;
mod history_views;
mod integrity;
mod library;
mod library_create;
mod library_rewrite;
mod overview;
mod price_provider;
mod price_run;
mod prices;
mod properties;
mod reconcile;
mod recovery_key;
mod register;
mod reports;
mod search;
mod securities;
mod setup;
mod sidebar;
mod starting_balances;
mod statement_review;
mod statement_suggestions;
mod strength;
mod transactions;
mod undo;
