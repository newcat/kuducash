//! Recognising, decoding and splitting CSV files (FEAT-IMPORT-CSV 1.1, 2).

use std::path::PathBuf;

use kuducash_app::import::{ImportError, ImportJob};
use kuducash_app::statement::{CsvTable, StatementFormat, StatementReader};
use kuducash_domain::account::{CsvEncoding, CsvFileSettings, CsvSeparator};
use kuducash_import_bank::BankStatementReader;

fn statements_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/import/statements")
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(statements_dir().join(name)).unwrap()
}

fn settings(encoding: CsvEncoding, separator: CsvSeparator) -> CsvFileSettings {
    CsvFileSettings {
        encoding,
        separator,
        skip_top: 0,
        skip_bottom: 0,
        header: false,
    }
}

fn split(bytes: &[u8], s: &CsvFileSettings) -> Result<CsvTable, ImportError> {
    BankStatementReader.csv_table(bytes, s, &ImportJob::new())
}

fn utf8(text: &str, separator: CsvSeparator) -> Result<CsvTable, ImportError> {
    split(text.as_bytes(), &settings(CsvEncoding::Utf8, separator))
}

#[test]
fn feat_import_csv_ac1_text_is_csv_binary_is_not() {
    for name in [
        "csv/image.png",
        "not-a-statement/statement.pdf",
        "not-a-statement/book.kuducash",
    ] {
        assert_eq!(
            BankStatementReader.identify(&statements_dir().join(name)),
            Ok(None),
            "{name}"
        );
    }
    for name in [
        "csv/lines.csv",
        "csv/camt052.xml",
        "csv/camt053-14.xml",
        "csv/sparkasse-1252.csv",
    ] {
        assert_eq!(
            BankStatementReader.identify(&statements_dir().join(name)),
            Ok(Some(StatementFormat::Csv)),
            "{name}"
        );
    }
    // OFX and CAMT keep their formats.
    assert_eq!(
        BankStatementReader.identify(&statements_dir().join("ofx-card.ofx")),
        Ok(Some(StatementFormat::Ofx1))
    );
}

#[test]
fn feat_import_csv_ac2_windows_1252_umlaut() {
    let mut s = settings(CsvEncoding::Windows1252, CsvSeparator::Semicolon);
    s.skip_top = 4;
    s.header = true;
    let t = split(&fixture("csv/sparkasse-1252.csv"), &s).unwrap();
    let header = t.header.unwrap();
    assert_eq!(header[1], "Empfänger");
    assert_eq!(t.columns, 5);
    assert_eq!(t.rows.len(), 8);
    assert_eq!(t.rows[0][1], "REWE Markt GmbH");
    assert_eq!(t.rows[4][1], "Café Sonnenschein");
}

#[test]
fn feat_import_csv_ac4_quotes_and_line_breaks() {
    let mut s = settings(CsvEncoding::Utf8, CsvSeparator::Comma);
    s.header = true;
    let t = split(&fixture("csv/utf8-bom-quoted.csv"), &s).unwrap();
    assert_eq!(t.header.unwrap()[0], "Date", "the BOM is dropped");
    assert_eq!(t.rows.len(), 5);
    assert_eq!(t.rows[0][1], "Smith, John \"JJ\"");
    assert_eq!(t.rows[1][3], "line one\nline two");
    assert_eq!(t.rows[2][3], "");
}

#[test]
fn utf16le_with_bom_reads() {
    let mut s = settings(CsvEncoding::Utf16Le, CsvSeparator::Comma);
    s.header = true;
    let t = split(&fixture("csv/utf16le.csv"), &s).unwrap();
    assert_eq!(t.header.unwrap(), ["Date", "Amount"]);
    assert_eq!(
        t.rows,
        [["2026-11-03", "-12.00"], ["2026-11-04", "1200.00"]]
    );
}

#[test]
fn skip_bottom_and_empty_lines() {
    let text = "preamble;x\n\nd;a\n1;2\n\n3;4\n5;6\ntotal;9\nend;0\n";
    let mut s = settings(CsvEncoding::Utf8, CsvSeparator::Semicolon);
    s.skip_top = 1;
    s.skip_bottom = 2;
    s.header = true;
    let t = split(text.as_bytes(), &s).unwrap();
    assert_eq!(t.header.unwrap(), ["d", "a"]);
    assert_eq!(t.rows, [["1", "2"], ["3", "4"], ["5", "6"]]);
    assert_eq!(t.columns, 2);
}

#[test]
fn without_a_header_the_first_row_gives_the_columns() {
    let t = utf8("a,b,c\n1,2,3\n", CsvSeparator::Comma).unwrap();
    assert_eq!((t.header, t.columns, t.rows.len()), (None, 3, 2));
    let empty = utf8("\n\n", CsvSeparator::Comma).unwrap();
    assert_eq!((empty.columns, empty.rows.len()), (0, 0));
}

#[test]
fn feat_import_csv_ac19_too_many_columns_or_too_long_a_field() {
    let wide = |n: usize| vec!["x"; n].join(",");
    assert!(utf8(&wide(500), CsvSeparator::Comma).is_ok());
    assert_eq!(
        utf8(&wide(501), CsvSeparator::Comma),
        Err(ImportError::TooLarge)
    );
    let field = |n: usize| format!("a,{}\n", "y".repeat(n));
    assert!(utf8(&field(65_536), CsvSeparator::Comma).is_ok());
    assert_eq!(
        utf8(&field(65_537), CsvSeparator::Comma),
        Err(ImportError::TooLarge)
    );
}

#[test]
fn nul_inside_file_is_not_a_statement() {
    assert_eq!(
        utf8("a,b\n1,2\0\n", CsvSeparator::Comma),
        Err(ImportError::NotAStatement)
    );
}

#[test]
fn unclosed_quote_is_unreadable() {
    assert_eq!(
        utf8("a,b\n1,\"2\n3,4\n", CsvSeparator::Comma),
        Err(ImportError::Unreadable)
    );
}

#[test]
fn cr_only_line_ends() {
    let t = utf8("a;b\r1;2\r3;4", CsvSeparator::Semicolon).unwrap();
    assert_eq!(t.rows, [["a", "b"], ["1", "2"], ["3", "4"]]);
    let crlf = utf8("a;b\r\n1;2\r\n", CsvSeparator::Semicolon).unwrap();
    assert_eq!(crlf.rows.len(), 2);
}

#[test]
fn iso_8859_15_has_the_euro_sign() {
    let s = settings(CsvEncoding::Iso8859_15, CsvSeparator::Semicolon);
    let t = split(&[b'1', b';', 0xA4, b';', 0xE9, b'\n'], &s).unwrap();
    assert_eq!(t.rows[0], ["1", "€", "é"]);
    let latin1 = settings(CsvEncoding::Iso8859_1, CsvSeparator::Semicolon);
    assert_eq!(split(&[0xA4, b'\n'], &latin1).unwrap().rows[0][0], "¤");
}

#[test]
fn a_cancelled_job_stops_the_split() {
    let job = ImportJob::new();
    job.cancel();
    let big = "a,b\n".repeat(5_000);
    let s = settings(CsvEncoding::Utf8, CsvSeparator::Comma);
    assert_eq!(
        BankStatementReader.csv_table(big.as_bytes(), &s, &job),
        Err(ImportError::Cancelled)
    );
}
