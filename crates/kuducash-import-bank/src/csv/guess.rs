//! Guessing the file settings of a CSV file (FEAT-IMPORT-CSV 4). Roles are never guessed.

use std::collections::HashMap;

use kuducash_app::import::{ImportError, ImportJob};
use kuducash_app::statement::csv::{is_amount_like, read_amount, read_date};
use kuducash_app::statement::{CsvGuess, CsvHints};
use kuducash_domain::account::{
    CsvDateFormat, CsvEncoding, CsvFileSettings, CsvSeparator, DecimalSeparator, MAX_CSV_SKIP,
};

use super::charset;
use super::split::records;
use crate::encoding::decode;

/// At least this many consecutive lines with the same field count start the table.
const GUESS_RUN: usize = 5;
/// The candidates, in the order that breaks ties.
const SEPARATORS: [CsvSeparator; 4] = [
    CsvSeparator::Semicolon,
    CsvSeparator::Comma,
    CsvSeparator::Tab,
    CsvSeparator::Pipe,
];
/// The bytes Windows-1252 leaves undefined.
const WINDOWS_1252_UNDEFINED: [u8; 5] = [0x81, 0x8D, 0x8F, 0x90, 0x9D];

pub(crate) fn guess(
    bytes: &[u8],
    hints: &CsvHints,
    job: &ImportJob,
) -> Result<CsvGuess, ImportError> {
    let encoding = guess_encoding(bytes);
    let wide = matches!(encoding, CsvEncoding::Utf16Le | CsvEncoding::Utf16Be);
    if !wide && bytes.contains(&0) {
        return Err(ImportError::NotAStatement);
    }
    // Decoded once; every candidate separator splits the same text.
    let text = decode(bytes, charset(encoding))?;
    if text.contains('\0') {
        return Err(ImportError::NotAStatement);
    }
    let (separator, all, count) = guess_separator(&text, job)?;
    let (skip_top, header) = guess_table_start(&all, count, hints);
    let first_data = skip_top + usize::from(header);
    let data: Vec<&Vec<String>> = all
        .iter()
        .skip(first_data)
        .filter(|r| r.len() == count)
        .collect();
    let (date_format, date_ambiguous) = guess_date_format(&data, count, hints);
    let columns = all.get(skip_top).map_or(0, Vec::len);
    Ok(CsvGuess {
        settings: CsvFileSettings {
            encoding,
            separator,
            skip_top: u8::try_from(skip_top).unwrap_or(MAX_CSV_SKIP),
            skip_bottom: 0,
            header,
        },
        date_format,
        date_ambiguous,
        decimal: guess_decimal(&data, hints),
        columns,
    })
}

/// A BOM names its encoding; otherwise UTF-8 if the file is valid UTF-8, else
/// Windows-1252, or ISO-8859-1 if the file has a byte Windows-1252 doesn't define.
fn guess_encoding(bytes: &[u8]) -> CsvEncoding {
    if bytes.starts_with(b"\xFF\xFE") {
        CsvEncoding::Utf16Le
    } else if bytes.starts_with(b"\xFE\xFF") {
        CsvEncoding::Utf16Be
    } else if std::str::from_utf8(bytes).is_ok() {
        CsvEncoding::Utf8
    } else if bytes.iter().any(|b| WINDOWS_1252_UNDEFINED.contains(b)) {
        CsvEncoding::Iso8859_1
    } else {
        CsvEncoding::Windows1252
    }
}

/// The separator that splits the most lines into the same number (at least two) of
/// fields, with that table and number.
fn guess_separator(
    text: &str,
    job: &ImportJob,
) -> Result<(CsvSeparator, Vec<Vec<String>>, usize), ImportError> {
    let mut best: Option<(usize, CsvSeparator, Vec<Vec<String>>, usize)> = None;
    let mut first_error = None;
    for separator in SEPARATORS {
        let all = match records(text, separator.as_byte() as char, job) {
            Ok(all) => all,
            // A wrong separator can make a file look too wide or unbalanced; the others may fit.
            Err(ImportError::Cancelled) => return Err(ImportError::Cancelled),
            Err(e) => {
                first_error.get_or_insert(e);
                continue;
            }
        };
        let (count, lines) = most_common_count(&all);
        if best.as_ref().is_none_or(|(score, ..)| lines > *score) {
            best = Some((lines, separator, all, count));
        }
    }
    match best {
        Some((_, separator, all, count)) => Ok((separator, all, count)),
        None => Err(first_error.unwrap_or(ImportError::Unreadable)),
    }
}

/// The field count (at least two) shared by the most lines, and how many lines share it.
/// Among equal counts of lines, the wider table wins. `(0, 0)` if no line has two fields.
fn most_common_count(all: &[Vec<String>]) -> (usize, usize) {
    let mut histogram: HashMap<usize, usize> = HashMap::new();
    for r in all.iter().filter(|r| r.len() >= 2) {
        *histogram.entry(r.len()).or_default() += 1;
    }
    histogram
        .into_iter()
        .map(|(count, lines)| (lines, count))
        .max()
        .map_or((0, 0), |(lines, count)| (count, lines))
}

/// The lines to skip at the top (before the first run of five lines with `count` fields)
/// and whether the run starts with a header (no date or amount in it, while a row below
/// has one).
fn guess_table_start(all: &[Vec<String>], count: usize, hints: &CsvHints) -> (usize, bool) {
    if count == 0 {
        return (0, false);
    }
    let mut run = 0;
    let mut start = None;
    for (i, r) in all.iter().enumerate() {
        run = if r.len() == count { run + 1 } else { 0 };
        if run == GUESS_RUN {
            start = Some(i + 1 - GUESS_RUN);
            break;
        }
    }
    // Without a run, the first line of the right width starts the table.
    let start = start
        .or_else(|| all.iter().position(|r| r.len() == count))
        .unwrap_or(0);
    let typed = |cell: &String| {
        CsvDateFormat::ALL
            .iter()
            .any(|f| read_date(cell, *f, hints.today).is_some())
            || is_amount_like(cell, DecimalSeparator::Point)
            || is_amount_like(cell, DecimalSeparator::Comma)
    };
    let first_typed = all[start].iter().any(typed);
    let later_typed = all[start + 1..]
        .iter()
        .filter(|r| r.len() == count)
        .any(|r| r.iter().any(typed));
    (
        start.min(usize::from(MAX_CSV_SKIP)),
        !first_typed && later_typed,
    )
}

/// The formats under which every non-empty cell of some column reads as a date. Several:
/// the user's own, else the first in the list, flagged as ambiguous.
fn guess_date_format(
    data: &[&Vec<String>],
    columns: usize,
    hints: &CsvHints,
) -> (CsvDateFormat, bool) {
    let fits = |format: CsvDateFormat| {
        (0..columns).any(|c| {
            let mut cells = data
                .iter()
                .map(|r| r[c].trim())
                .filter(|cell| !cell.is_empty())
                .peekable();
            cells.peek().is_some()
                && cells.all(|cell| read_date(cell, format, hints.today).is_some())
        })
    };
    let fitting: Vec<CsvDateFormat> = CsvDateFormat::ALL
        .into_iter()
        .filter(|f| fits(*f))
        .collect();
    match fitting.as_slice() {
        [] => (hints.date_format.unwrap_or(CsvDateFormat::Ymd), false),
        [only] => (*only, false),
        several => {
            let chosen = hints
                .date_format
                .filter(|f| several.contains(f))
                .unwrap_or(several[0]);
            (chosen, true)
        }
    }
}

/// The decimal separator under which more cells read as amounts with at most two
/// decimals; on a tie, the user's.
fn guess_decimal(data: &[&Vec<String>], hints: &CsvHints) -> DecimalSeparator {
    let count = |decimal: DecimalSeparator| {
        data.iter()
            .flat_map(|r| r.iter())
            .filter(|cell| {
                read_amount(cell, decimal, "").is_some_and(|a| a.normalize().scale() <= 2)
            })
            .count()
    };
    let (point, comma) = (
        count(DecimalSeparator::Point),
        count(DecimalSeparator::Comma),
    );
    match point.cmp(&comma) {
        std::cmp::Ordering::Greater => DecimalSeparator::Point,
        std::cmp::Ordering::Less => DecimalSeparator::Comma,
        std::cmp::Ordering::Equal => hints.decimal,
    }
}
