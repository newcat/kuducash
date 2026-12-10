//! Reading bank statements: OFX 1.x and 2.x, QFX and CAMT.053 (FEAT-IMPORT-BANK 3, 4).
//!
//! The readers return a raw, format-neutral statement and do no accounting. A file is
//! only ever read. No file content appears in errors or logs (NFR-SECURITY 9).
#![forbid(unsafe_code)]

mod detect;
#[cfg_attr(not(test), expect(dead_code, reason = "the OFX 1.x reader uses it"))]
mod encoding;

use std::path::Path;

use ocash_app::import::{ImportError, ImportJob};
use ocash_app::statement::{
    MAX_STATEMENT_BYTES, RawStatementFile, StatementFormat, StatementReader,
};

/// The [`StatementReader`] for every supported format.
#[derive(Debug, Clone, Copy, Default)]
pub struct BankStatementReader;

impl StatementReader for BankStatementReader {
    fn identify(&self, path: &Path) -> Result<Option<StatementFormat>, ImportError> {
        let head = detect::load_head(path, MAX_STATEMENT_BYTES)?;
        Ok(detect::detect(&head))
    }

    fn read(&self, path: &Path, _job: &ImportJob) -> Result<RawStatementFile, ImportError> {
        let bytes = detect::load(path, MAX_STATEMENT_BYTES)?;
        match detect::detect(&bytes) {
            None => Err(ImportError::NotAStatement),
            // The format readers arrive with their own tasks.
            Some(_) => Err(ImportError::Unreadable),
        }
    }
}
