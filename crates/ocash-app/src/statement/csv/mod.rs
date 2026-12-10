//! The layout half of CSV statement import (FEAT-IMPORT-CSV): reading cells as dates and
//! amounts, applying a `CsvLayout` to a table of cells. Pure functions, no I/O.

mod values;

use std::fmt;

use jiff::civil::Date;
use ocash_domain::account::{CsvDateFormat, CsvFileSettings, DecimalSeparator};

pub use values::{is_amount_like, read_amount, read_date};

/// A CSV file split into cells (FEAT-IMPORT-CSV 2): after the skipped lines, with the
/// header row apart. `columns` is the header's length, else the first row's.
#[derive(Clone, PartialEq, Eq)]
pub struct CsvTable {
    pub header: Option<Vec<String>>,
    pub rows: Vec<Vec<String>>,
    pub columns: usize,
}

// The cells are the user's file content (NFR-SECURITY 9).
impl fmt::Debug for CsvTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CsvTable")
            .field("rows", &self.rows.len())
            .field("columns", &self.columns)
            .finish_non_exhaustive()
    }
}

/// What the guesses of FEAT-IMPORT-CSV 4 may take from the user's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CsvHints {
    /// The device's date, for two-digit years.
    pub today: Date,
    /// The user's date format setting, if it is one of the nine.
    pub date_format: Option<CsvDateFormat>,
    /// The user's number format.
    pub decimal: DecimalSeparator,
}

/// The guessed settings of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CsvGuess {
    pub settings: CsvFileSettings,
    pub date_format: CsvDateFormat,
    /// Several date formats fit the file (4.4).
    pub date_ambiguous: bool,
    pub decimal: DecimalSeparator,
    /// The number of columns of the first row after the skipped lines.
    pub columns: usize,
}
