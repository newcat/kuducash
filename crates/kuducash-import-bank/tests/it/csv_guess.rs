//! Guessing the settings of a CSV file (FEAT-IMPORT-CSV 4).

use std::path::PathBuf;

use jiff::civil::date;
use kuducash_app::import::ImportJob;
use kuducash_app::statement::{CsvGuess, CsvHints, StatementReader};
use kuducash_domain::account::{CsvDateFormat, CsvEncoding, CsvSeparator, DecimalSeparator};
use kuducash_import_bank::BankStatementReader;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/import/statements/csv")
            .join(name),
    )
    .unwrap()
}

fn hints(date_format: Option<CsvDateFormat>, decimal: DecimalSeparator) -> CsvHints {
    CsvHints {
        today: date(2026, 12, 10),
        date_format,
        decimal,
    }
}

fn guess(bytes: &[u8], h: &CsvHints) -> CsvGuess {
    BankStatementReader
        .csv_guess(bytes, h, &ImportJob::new())
        .unwrap()
}

#[test]
fn feat_import_csv_ac2_guesses_for_the_sparkasse_file() {
    let g = guess(
        &fixture("sparkasse-1252.csv"),
        &hints(Some(CsvDateFormat::DmyDot), DecimalSeparator::Comma),
    );
    assert_eq!(g.settings.encoding, CsvEncoding::Windows1252);
    assert_eq!(g.settings.separator, CsvSeparator::Semicolon);
    assert_eq!(g.settings.skip_top, 4);
    assert_eq!(g.settings.skip_bottom, 0);
    assert!(g.settings.header);
    assert_eq!(g.date_format, CsvDateFormat::DmyDot);
    assert!(!g.date_ambiguous);
    assert_eq!(g.decimal, DecimalSeparator::Comma);
    assert_eq!(g.columns, 5);
}

#[test]
fn feat_import_csv_ac10_ambiguous_dates() {
    let file = fixture("dmy-ambiguous.csv");
    let g = guess(
        &file,
        &hints(Some(CsvDateFormat::DmyDot), DecimalSeparator::Point),
    );
    assert_eq!(g.date_format, CsvDateFormat::DmySlash);
    assert!(g.date_ambiguous);
    let g = guess(
        &file,
        &hints(Some(CsvDateFormat::MdySlash), DecimalSeparator::Point),
    );
    assert_eq!(g.date_format, CsvDateFormat::MdySlash);
    assert!(g.date_ambiguous);
    let g = guess(
        &fixture("dmy-25.csv"),
        &hints(Some(CsvDateFormat::MdySlash), DecimalSeparator::Point),
    );
    assert_eq!(g.date_format, CsvDateFormat::DmySlash);
    assert!(!g.date_ambiguous);
}

#[test]
fn us_file_guesses_comma_and_point() {
    // The user's own settings are German: the file decides.
    let g = guess(
        &fixture("us-mdy.csv"),
        &hints(Some(CsvDateFormat::DmyDot), DecimalSeparator::Comma),
    );
    assert_eq!(g.settings.encoding, CsvEncoding::Utf8);
    assert_eq!(g.settings.separator, CsvSeparator::Comma);
    assert_eq!(g.settings.skip_top, 0);
    assert!(g.settings.header);
    assert_eq!(g.decimal, DecimalSeparator::Point);
    assert_eq!(g.date_format, CsvDateFormat::MdySlash);
    assert!(!g.date_ambiguous);
    assert_eq!(g.columns, 4);
}

#[test]
fn stray_high_byte_falls_back_to_windows_1252() {
    // UTF-8 apart from one Latin-1 byte: not valid UTF-8, so Windows-1252, not a failure.
    let mut file = b"Date,Text,Amount\n".to_vec();
    for day in 1..=6 {
        file.extend_from_slice(format!("2026-11-0{day},Caf").as_bytes());
        file.push(0xE4);
        file.extend_from_slice(b",-3.20\n");
    }
    let g = guess(&file, &hints(None, DecimalSeparator::Point));
    assert_eq!(g.settings.encoding, CsvEncoding::Windows1252);
    assert_eq!(g.date_format, CsvDateFormat::Ymd);
    // An undefined Windows-1252 byte means ISO-8859-1.
    file.push(0x81);
    file.extend_from_slice(b"\n");
    let g = guess(&file, &hints(None, DecimalSeparator::Point));
    assert_eq!(g.settings.encoding, CsvEncoding::Iso8859_1);
}

#[test]
fn trailing_total_line_doesnt_change_guesses() {
    let with = fixture("trailing-total.csv");
    let text = String::from_utf8(with.clone()).unwrap();
    let without = text.rsplit_once("Kontostand").unwrap().0.to_owned();
    let h = hints(Some(CsvDateFormat::DmyDot), DecimalSeparator::Comma);
    let a = guess(&with, &h);
    let b = guess(without.as_bytes(), &h);
    assert_eq!(a, b);
    assert_eq!(a.settings.skip_top, 2);
    assert!(a.settings.header);
    assert_eq!(a.settings.separator, CsvSeparator::Semicolon);
}

#[test]
fn decimal_tie_uses_hint() {
    let file =
        b"Date,Amount\n2026-11-01,10\n2026-11-02,20\n2026-11-03,30\n2026-11-04,40\n2026-11-05,50\n";
    let g = guess(file, &hints(None, DecimalSeparator::Comma));
    assert_eq!(g.decimal, DecimalSeparator::Comma);
    let g = guess(file, &hints(None, DecimalSeparator::Point));
    assert_eq!(g.decimal, DecimalSeparator::Point);
}

#[test]
fn utf16_bom_decides_the_encoding_and_no_date_keeps_the_hint() {
    let g = guess(
        &fixture("utf16le.csv"),
        &hints(Some(CsvDateFormat::DmyDot), DecimalSeparator::Point),
    );
    assert_eq!(g.settings.encoding, CsvEncoding::Utf16Le);
    assert_eq!(g.settings.separator, CsvSeparator::Comma);
    // Two data rows fit a date column in ISO format.
    assert_eq!(g.date_format, CsvDateFormat::Ymd);
    let none = guess(
        b"a,b\nc,d\n",
        &hints(Some(CsvDateFormat::DmyDot), DecimalSeparator::Point),
    );
    assert_eq!(none.date_format, CsvDateFormat::DmyDot);
    assert!(!none.date_ambiguous);
    let none = guess(b"a,b\nc,d\n", &hints(None, DecimalSeparator::Point));
    assert_eq!(none.date_format, CsvDateFormat::Ymd);
}
