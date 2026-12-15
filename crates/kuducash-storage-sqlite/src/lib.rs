//! SQLite storage for KuduCash books (DOM-DATA-MODEL, DOM-BOOK, ADR 0004, ADR 0010).
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]
// Pure functions whose result is ignored are almost always a bug in accounting code.
#![warn(clippy::must_use_candidate, clippy::return_self_not_must_use)]

#[doc(hidden)]
pub mod codec;
mod error;

pub use error::StorageError;
pub use kuducash_app::{BackupReason, Clock, SystemClock};
mod schema;
mod sql;

pub use schema::{APPLICATION_ID, VMAX, apply_schema_for_tests};
mod backup;
mod book;
mod checkpoint;
mod connection;
mod csv_layout_json;
mod files;
mod history;
mod history_json;
mod import;
mod integrity;
mod key;
mod migrate;
mod quickfill;
mod registry;
mod repo;
mod report_json;
mod rewrite;
mod scan_read;
mod statement;
mod store;
mod text_index;

pub use book::{
    Book, BookMeta, BookReader, BookWriter, DumpScope, Encryption, NewBook, OpenOutcome, Pragmas,
    RawChange, create_book, create_book_with_ids, open_book,
};
pub use files::SqliteBookFiles;
pub use integrity::{DamageReport, IntegrityProblem};
pub use key::{BookKey, KeyError, Passphrase, RawKey, derive_raw_key};
pub use migrate::migrate_book;
pub use registry::BookRegistry;

/// `BookFiles::export_to` with a hook that runs between the export and its verification,
/// so tests can damage the copy (FEAT-BOOK-ENCRYPTION-AC3).
#[doc(hidden)]
pub fn export_with_hook_for_tests(
    book: &Book,
    target: &kuducash_app::secret::NewEncryption,
    cancel: &kuducash_app::rewrite::CancelFlag,
    before_verify: impl FnOnce(&std::path::Path),
) -> Result<std::path::PathBuf, StorageError> {
    rewrite::export(book, target, cancel, before_verify)
}
