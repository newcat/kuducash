//! Reading GnuCash books (XML, compressed or not, and SQLite) for FEAT-IMPORT-GNUCASH.
//! The crate reads a GnuCash file into a raw model and maps it to KuduCash's import model;
//! `kuducash-app` writes, proves and records the book (ADR 0012).
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]

pub mod raw;
pub mod slots;
pub mod source;
pub mod sqlite;
pub mod xml;

use std::path::Path;

use kuducash_app::import::{ForeignFormat, ImportError, ImportJob};

use crate::raw::GncBook;
use crate::source::{Detected, Limits, detect, lock_file_exists, open_gnucash_sqlite};

/// Reads the GnuCash book at `path`, whichever format it has.
pub fn read_book(
    path: &Path,
    limits: Limits,
    job: &ImportJob,
) -> Result<(GncBook, ForeignFormat), ImportError> {
    let (detected, format) = detect(path, limits)?;
    let book = match detected {
        Detected::Xml(reader) => {
            if format == (ForeignFormat::GnucashXml { compressed: false }) {
                job.set_total(std::fs::metadata(path).map_or(0, |m| m.len()));
            }
            let mut book = xml::read_xml(reader, job)?;
            book.locked = lock_file_exists(path);
            book
        }
        Detected::Sqlite(p) => sqlite::read_sqlite(&open_gnucash_sqlite(&p)?, job)?,
    };
    Ok((book, format))
}

pub mod map;

use kuducash_app::import::{CheckOutcome, ForeignBookReader, ImportEnv};

/// The GnuCash importer, as `kuducash-app` sees it.
#[derive(Debug, Default, Clone, Copy)]
pub struct GnucashReader;

impl ForeignBookReader for GnucashReader {
    fn identify(&self, path: &Path) -> Result<Option<ForeignFormat>, ImportError> {
        match detect(path, Limits::DEFAULT) {
            Ok((_, format)) => Ok(Some(format)),
            Err(ImportError::NotAGnucashBook) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn check(
        &self,
        path: &Path,
        file_name: &str,
        env: &ImportEnv<'_>,
        job: &ImportJob,
    ) -> Result<CheckOutcome, ImportError> {
        let (book, format) = read_book(path, Limits::DEFAULT, job)?;
        map::map(&book, file_name, format, env, job)
    }
}
