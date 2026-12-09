//! Reading GnuCash books (XML, compressed or not, and SQLite) for FEAT-IMPORT-GNUCASH.
//! The crate reads a GnuCash file into a raw model and maps it to ocash's import model;
//! `ocash-app` writes, proves and records the book (ADR 0012).
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]

pub mod source;
pub mod raw;
pub mod slots;
pub mod xml;
