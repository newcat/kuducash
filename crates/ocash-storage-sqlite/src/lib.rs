//! SQLite storage for ocash books (DOM-DATA-MODEL, DOM-BOOK, ADR 0004, ADR 0010).
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]
// Pure functions whose result is ignored are almost always a bug in accounting code.
#![warn(clippy::must_use_candidate, clippy::return_self_not_must_use)]

#[doc(hidden)]
pub mod codec;
mod error;

pub use error::StorageError;
pub use ocash_app::{BackupReason, Clock, SystemClock};
mod schema;
mod sql;

pub use schema::{APPLICATION_ID, VMAX, apply_schema_for_tests};
mod backup;
mod book;
mod checkpoint;
mod connection;
mod files;
mod history;
mod history_json;
mod integrity;
mod key;
mod migrate;
mod registry;
mod repo;
mod store;

pub use book::{
    Book, BookMeta, BookReader, BookWriter, DumpScope, Encryption, NewBook, OpenOutcome, Pragmas,
    RawChange, create_book, create_book_with_ids, open_book,
};
pub use files::SqliteBookFiles;
pub use integrity::{DamageReport, IntegrityProblem};
pub use key::{BookKey, KeyError, Passphrase, RawKey, derive_raw_key};
pub use migrate::migrate_book;
pub use registry::BookRegistry;
