//! Recognising statement files safely (FEAT-IMPORT-BANK 3).

use std::fs;
use std::path::{Path, PathBuf};

use kuducash_app::import::{ImportError, ImportJob};
use kuducash_app::statement::{StatementFormat, StatementReader};
use kuducash_import_bank::BankStatementReader;

fn statements_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/import/statements")
}

#[test]
fn feat_import_bank_ac3_other_files_are_not_statements() {
    let dir = statements_dir().join("not-a-statement");
    let mut seen = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name().unwrap() == "README.md" {
            continue;
        }
        seen += 1;
        assert_eq!(
            BankStatementReader.identify(&path),
            Ok(None),
            "{}",
            path.display()
        );
        assert_eq!(
            BankStatementReader
                .read(&path, &ImportJob::new())
                .unwrap_err(),
            ImportError::NotAStatement,
            "{}",
            path.display()
        );
    }
    // A PDF and a KuduCash book; every text file is a CSV file now (FEAT-IMPORT-CSV 1.1).
    assert_eq!(seen, 2);
}

#[test]
fn feat_import_bank_ac28_size_limit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.ofx");
    let file = fs::File::create(&path).unwrap();
    file.set_len(65 * 1024 * 1024).unwrap();
    assert_eq!(
        BankStatementReader.identify(&path),
        Err(ImportError::TooLarge)
    );
    assert_eq!(
        BankStatementReader
            .read(&path, &ImportJob::new())
            .unwrap_err(),
        ImportError::TooLarge
    );
}

fn mtime(path: &Path) -> std::time::SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

#[test]
fn the_file_is_not_changed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.ofx");
    let bytes = b"OFXHEADER:100\r\nDATA:OFXSGML\r\n\r\n<OFX></OFX>\r\n";
    fs::write(&path, bytes).unwrap();
    let before = mtime(&path);
    assert_eq!(
        BankStatementReader.identify(&path),
        Ok(Some(StatementFormat::Ofx1))
    );
    let _ = BankStatementReader.read(&path, &ImportJob::new());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(mtime(&path), before);
}

#[test]
fn a_missing_file_is_unreadable() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        BankStatementReader.identify(&dir.path().join("nope.ofx")),
        Err(ImportError::Unreadable)
    );
}
