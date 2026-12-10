//! The layout half of CSV statement import (FEAT-IMPORT-CSV): reading cells as dates and
//! amounts, applying a `CsvLayout` to a table of cells. Pure functions, no I/O.

mod values;

pub use values::{is_amount_like, read_amount, read_date};
