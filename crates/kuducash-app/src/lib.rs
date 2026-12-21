//! The application layer of KuduCash: commands, queries and the ports they use (ADR 0003).
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]
// Pure functions whose result is ignored are almost always a bug in accounting code.
#![warn(clippy::must_use_candidate, clippy::return_self_not_must_use)]

mod check;
mod commands;
mod context;
mod env;
mod error;
pub mod files;
pub mod history;
pub mod import;
pub mod integrity;
pub mod library;
pub mod open;
pub mod ports;
pub mod price_run;
pub mod queries;
pub mod reconcile;
pub mod recovery_key;
pub mod rewrite;
pub mod secret;
pub mod session;
pub mod statement;
pub mod strength;
pub mod summary;
pub mod templates;

pub use commands::compaction::Compaction;
pub use commands::undo::{BULK_UNDO_THRESHOLD, Preview};
pub use env::{BackupReason, Clock, IdSource, Origin, RandomIds, SystemClock};
pub use error::AppError;
