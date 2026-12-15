//! Storage errors. Messages carry codes, table and column names and paths, never user
//! data (NFR-SECURITY 9).

use std::path::PathBuf;

/// An error of the storage layer.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("SQLite error")]
    Sqlite(#[source] rusqlite::Error),
    #[error("file system error")]
    Io(#[from] std::io::Error),
    #[error("a file already exists at {path}")]
    AlreadyExists { path: PathBuf },
    #[error("a database constraint was violated")]
    Constraint,
    #[error("a stored value doesn't decode ({table}.{column})")]
    CorruptRow {
        table: &'static str,
        column: &'static str,
    },
    #[error("not found")]
    NotFound,
    #[error("timestamps are stored with millisecond precision")]
    TimestampPrecision,
    #[error("a value can't be stored")]
    InvalidInput,
    #[error("the migration failed; the backup is at {backup}")]
    MigrationFailed { backup: PathBuf },
    #[error("the book is not in a state that allows this")]
    WrongState,
    #[error("the rewrite was cancelled")]
    RewriteCancelled,
    #[error("the rewritten copy didn't match the book")]
    RewriteVerifyFailed,
}

impl StorageError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            StorageError::Sqlite(_) => "storage.sqlite",
            StorageError::Io(_) => "storage.io",
            StorageError::AlreadyExists { .. } => "storage.already_exists",
            StorageError::Constraint => "storage.constraint",
            StorageError::CorruptRow { .. } => "storage.corrupt_row",
            StorageError::NotFound => "storage.not_found",
            StorageError::TimestampPrecision => "storage.timestamp_precision",
            StorageError::InvalidInput => "storage.invalid_input",
            StorageError::MigrationFailed { .. } => "storage.migration_failed",
            StorageError::WrongState => "storage.wrong_state",
            StorageError::RewriteCancelled => "storage.rewrite_cancelled",
            StorageError::RewriteVerifyFailed => "storage.rewrite_verify_failed",
        }
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::ConstraintViolation) => StorageError::Constraint,
            _ => StorageError::Sqlite(error),
        }
    }
}

impl From<StorageError> for kuducash_app::AppError {
    fn from(e: StorageError) -> Self {
        kuducash_app::AppError::Store { code: e.code() }
    }
}
