//! Decoding a CSV file and splitting it into rows of cells (FEAT-IMPORT-CSV 2.3, 2.4).

use kuducash_app::import::{ImportError, ImportJob};
use kuducash_app::statement::{CsvTable, MAX_STATEMENT_LINES};
use kuducash_domain::account::{CsvEncoding, CsvFileSettings, MAX_CSV_COLUMNS};

use super::charset;
use crate::encoding::decode;

/// The most bytes one field may have (FEAT-IMPORT-CSV 8.1).
const MAX_FIELD_BYTES: usize = 65_536;
/// How often the job is checked for cancellation.
const CHECK_EVERY: usize = 1_000;

/// `bytes` decoded, split by RFC 4180, with empty lines dropped, the lines to skip at
/// the top and bottom removed, and the header row taken apart if the settings say so.
pub(crate) fn split_table(
    bytes: &[u8],
    settings: &CsvFileSettings,
    job: &ImportJob,
) -> Result<CsvTable, ImportError> {
    // A NUL is the sign of a binary file, except in UTF-16 where every other byte may be.
    let wide = matches!(
        settings.encoding,
        CsvEncoding::Utf16Le | CsvEncoding::Utf16Be
    );
    if !wide && bytes.contains(&0) {
        return Err(ImportError::NotAStatement);
    }
    let text = decode(bytes, charset(settings.encoding))?;
    if text.contains('\0') {
        return Err(ImportError::NotAStatement);
    }
    let mut records = records(&text, settings.separator.as_byte() as char, job)?;
    // Skipping counts non-empty lines only: the empty ones are already gone.
    let top = usize::from(settings.skip_top).min(records.len());
    records.drain(..top);
    let bottom = usize::from(settings.skip_bottom).min(records.len());
    records.truncate(records.len() - bottom);
    let header = (settings.header && !records.is_empty()).then(|| records.remove(0));
    if records.len() > MAX_STATEMENT_LINES {
        return Err(ImportError::TooLarge);
    }
    let columns = header.as_ref().or(records.first()).map_or(0, Vec::len);
    Ok(CsvTable {
        header,
        rows: records,
        columns,
    })
}

/// The non-empty records of `text`. A quote left open at the end is `Unreadable`.
pub(crate) fn records(
    text: &str,
    separator: char,
    job: &ImportJob,
) -> Result<Vec<Vec<String>>, ImportError> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    // Whether the current field started with a quote and is still inside it.
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let mut at_field_start = true;

    let end_field = |record: &mut Vec<String>, field: &mut String| -> Result<(), ImportError> {
        if field.len() > MAX_FIELD_BYTES || record.len() >= MAX_CSV_COLUMNS {
            return Err(ImportError::TooLarge);
        }
        record.push(std::mem::take(field));
        Ok(())
    };

    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            if field.len() > MAX_FIELD_BYTES {
                return Err(ImportError::TooLarge);
            }
            continue;
        }
        match c {
            '"' if at_field_start => {
                quoted = true;
                at_field_start = false;
            }
            c if c == separator => {
                end_field(&mut record, &mut field)?;
                at_field_start = true;
            }
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                end_field(&mut record, &mut field)?;
                finish_record(&mut out, &mut record, job)?;
                at_field_start = true;
            }
            c => {
                field.push(c);
                at_field_start = false;
                if field.len() > MAX_FIELD_BYTES {
                    return Err(ImportError::TooLarge);
                }
            }
        }
    }
    if quoted {
        return Err(ImportError::Unreadable);
    }
    if !field.is_empty() || !record.is_empty() {
        end_field(&mut record, &mut field)?;
        finish_record(&mut out, &mut record, job)?;
    }
    Ok(out)
}

/// Keeps a record unless the line was empty (no fields, or one empty field).
fn finish_record(
    out: &mut Vec<Vec<String>>,
    record: &mut Vec<String>,
    job: &ImportJob,
) -> Result<(), ImportError> {
    let done = std::mem::take(record);
    if done.is_empty() || (done.len() == 1 && done[0].is_empty()) {
        return Ok(());
    }
    out.push(done);
    if out.len().is_multiple_of(CHECK_EVERY) {
        job.check().map_err(|_| ImportError::Cancelled)?;
    }
    if out.len() > MAX_STATEMENT_LINES + 2 * 101 {
        // Beyond every possible skip: this file can't fit the line limit.
        return Err(ImportError::TooLarge);
    }
    Ok(())
}
