//! Shared by the reader tests: fixtures and the twelve expected lines.
#![allow(dead_code)]

use std::path::PathBuf;

use jiff::civil::{Date, date};
use kuducash_app::import::{ImportError, ImportJob};
use kuducash_app::statement::{
    Candidates, RawStatementFile, StatementReader, StatementTexts, to_candidates,
};
use kuducash_import_bank::BankStatementReader;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

pub fn statements_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/import/statements")
}

pub fn fixture(relative: &str) -> PathBuf {
    statements_dir().join(relative)
}

/// What every `twelve/*` fixture holds: (date, amount, description, memo, bank reference).
pub fn twelve() -> Vec<(Date, Decimal, &'static str, &'static str, &'static str)> {
    vec![
        (
            date(2026, 11, 2),
            dec!(-42.50),
            "REWE Markt GmbH",
            "REWE SAGT DANKE 4711",
            "20261102-0001",
        ),
        (
            date(2026, 11, 3),
            dec!(1200.00),
            "Acme Corp",
            "Salary November",
            "20261103-0002",
        ),
        (
            date(2026, 11, 3),
            dec!(-9.99),
            "Streaming Service",
            "Monthly plan",
            "20261103-0003",
        ),
        (
            date(2026, 11, 4),
            dec!(-1.50),
            "Café Müller",
            "Coffee",
            "20261104-0004",
        ),
        (
            date(2026, 11, 5),
            dec!(-120.00),
            "Müller & Söhne",
            "Invoice 2026-114",
            "20261105-0005",
        ),
        (
            date(2026, 11, 6),
            dec!(-55.00),
            "Stadtwerke",
            "Electricity",
            "20261106-0006",
        ),
        (
            date(2026, 11, 9),
            dec!(15.75),
            "Refund Shop",
            "Refund order 77",
            "20261109-0007",
        ),
        (
            date(2026, 11, 10),
            dec!(-30.00),
            "Fitness Club",
            "Membership",
            "20261110-0008",
        ),
        (
            date(2026, 11, 12),
            dec!(-700.00),
            "Landlord",
            "Rent November",
            "20261112-0009",
        ),
        (
            date(2026, 11, 16),
            dec!(-12.34),
            "Pharmacy",
            "Receipt 5521",
            "20261116-0010",
        ),
        (
            date(2026, 11, 20),
            dec!(250.00),
            "Jane Doe",
            "Birthday gift",
            "20261120-0011",
        ),
        (
            date(2026, 11, 30),
            dec!(-3.00),
            "Bank",
            "Account fee",
            "20261130-0012",
        ),
    ]
}

pub fn read_path(path: &std::path::Path) -> Result<RawStatementFile, ImportError> {
    BankStatementReader.read(path, &ImportJob::new())
}

pub fn read_fixture(relative: &str) -> RawStatementFile {
    read_path(&fixture(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

/// Reads `bytes` as a file of its own.
pub fn read_bytes(bytes: &[u8]) -> Result<RawStatementFile, ImportError> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statement");
    std::fs::write(&path, bytes).unwrap();
    read_path(&path)
}

pub fn candidates(file: &RawStatementFile, statement: usize) -> Candidates {
    to_candidates(&file.statements[statement], 2, &StatementTexts::english())
}

/// The shared comparison of the twelve fixtures.
pub fn assert_twelve(file: &RawStatementFile) {
    let c = candidates(file, 0);
    let expected = twelve();
    assert_eq!(c.lines.len(), expected.len());
    for (line, (date, amount, name, memo, bank_ref)) in c.lines.iter().zip(expected) {
        assert_eq!(
            (
                line.date,
                line.amount,
                line.description.as_str(),
                line.payment_text.as_str(),
                line.bank_ref.as_deref()
            ),
            (Some(date), Some(amount), name, memo, Some(bank_ref))
        );
        assert_eq!(line.problem, None);
    }
}
