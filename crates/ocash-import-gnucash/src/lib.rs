//! Reading GnuCash books (XML, compressed or not, and SQLite) for FEAT-IMPORT-GNUCASH.
//! The crate reads a GnuCash file into a raw model and maps it to ocash's import model;
//! `ocash-app` writes, proves and records the book (ADR 0012).
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]

pub mod source;
pub mod raw;
pub mod slots;
pub mod xml;
pub mod sqlite;

use std::path::Path;

use ocash_app::import::{ForeignFormat, ImportError, ImportJob};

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
