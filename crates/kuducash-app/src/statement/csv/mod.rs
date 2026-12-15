//! The layout half of CSV statement import (FEAT-IMPORT-CSV): reading cells as dates and
//! amounts, applying a `CsvLayout` to a table of cells. Pure functions, no I/O.

mod apply;
mod fit;
mod reference;
mod values;

use std::fmt;

use jiff::civil::Date;
use kuducash_domain::account::{
    CsvDateFormat, CsvFileSettings, CsvLayout, CsvMissing, CsvRole, DecimalSeparator,
};

pub use apply::{CsvContext, CsvRead, CsvResultRow, apply_layout, result_rows};
pub use fit::layout_fits;
pub use reference::derived_refs;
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

/// What the CSV part of a statement `open` brings (FEAT-IMPORT-CSV 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvOpen {
    /// The layout the user chose in the Columns step; without one the account's saved
    /// layout is tried, then the guesses.
    pub layout: Option<CsvLayout>,
    pub hints: CsvHints,
}

/// The preview of the Columns step: the file's first rows and how they read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvPreview {
    /// The header texts, or empty texts for a file without a header.
    pub columns: Vec<String>,
    /// The first rows of the table (`CSV_PREVIEW_ROWS`).
    pub rows: Vec<Vec<String>>,
    /// The first lines as the review would show them.
    pub results: Vec<CsvResultRow>,
    /// The data rows of the whole file.
    pub total: u64,
    /// Rows that can't be read with the layout; none while the layout is incomplete.
    pub problems: u64,
    /// What the layout still lacks.
    pub missing: Option<CsvMissing>,
}

/// The Columns step: a layout to show with the preview it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvColumns {
    pub layout: CsvLayout,
    /// A saved layout was pre-filled, but the file doesn't fit it (1.3).
    pub looks_different: bool,
    /// Several date formats fit the file (4.4).
    pub date_ambiguous: bool,
    pub preview: CsvPreview,
}

/// The layout a CSV review reads its lines with, and whether it was the saved one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvReviewed {
    pub layout: CsvLayout,
    pub saved: bool,
}

/// How many data rows the preview shows (FEAT-IMPORT-CSV 3.1).
pub const CSV_PREVIEW_ROWS: usize = 50;

/// `layout` made to fit `table`: one role per column (new columns are Ignore) and the
/// table's header texts. An empty table leaves the layout as it is.
#[must_use]
pub fn fit_layout(mut layout: CsvLayout, table: &CsvTable) -> CsvLayout {
    if table.columns == 0 {
        return layout;
    }
    layout.roles.resize(table.columns, CsvRole::Ignore);
    layout.header_texts = layout
        .settings
        .header
        .then(|| table.header.clone())
        .flatten();
    layout
}

/// The preview of `table` read with `layout`, which has been fitted to the table.
#[must_use]
pub fn preview(table: &CsvTable, layout: &CsvLayout, ctx: &CsvContext<'_>) -> CsvPreview {
    let read = apply_layout(table, layout, ctx);
    let missing = layout.missing();
    let mut results = result_rows(&read, CSV_PREVIEW_ROWS);
    let problems = if missing.is_some() {
        // Nothing is wrong with the lines yet: the layout isn't finished.
        for r in &mut results {
            r.problem = None;
            r.problem_column = None;
        }
        0
    } else {
        read.problems
    };
    CsvPreview {
        columns: table
            .header
            .clone()
            .unwrap_or_else(|| vec![String::new(); table.columns]),
        rows: table.rows.iter().take(CSV_PREVIEW_ROWS).cloned().collect(),
        results,
        total: table.rows.len() as u64,
        problems,
        missing,
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use kuducash_domain::account::{
        CsvDateFormat, CsvEncoding, CsvFileSettings, CsvLayout, CsvRole, CsvSeparator,
        DecimalSeparator,
    };

    use super::CsvTable;

    /// A layout with these roles and the defaults of a headerless UTF-8 file.
    pub fn layout(roles: &[CsvRole]) -> CsvLayout {
        CsvLayout {
            settings: CsvFileSettings {
                encoding: CsvEncoding::Utf8,
                separator: CsvSeparator::Comma,
                skip_top: 0,
                skip_bottom: 0,
                header: false,
            },
            roles: roles.to_vec(),
            header_texts: None,
            reverse_signs: false,
            direction_in: String::new(),
            direction_out: String::new(),
            date_format: CsvDateFormat::Ymd,
            decimal: DecimalSeparator::Point,
        }
    }

    pub fn table(header: Option<&[&str]>, rows: &[&[&str]]) -> CsvTable {
        let cells = |r: &[&str]| r.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
        let header = header.map(cells);
        let rows: Vec<Vec<String>> = rows.iter().map(|r| cells(r)).collect();
        let columns = header.as_ref().or(rows.first()).map_or(0, Vec::len);
        CsvTable {
            header,
            rows,
            columns,
        }
    }
}
