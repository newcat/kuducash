use crate::common;
use std::fs;
use std::path::Path;

use common::*;
use kuducash_domain::book::BookName;
use kuducash_storage_sqlite::{
    BookKey, Encryption, NewBook, Passphrase, RawKey, create_book, derive_raw_key, open_book,
};

const GOOD: &str = "glacier tulip mortar violin";

fn pass(s: &str) -> Passphrase {
    Passphrase::new(s).unwrap()
}

fn create_encrypted(path: &Path, passphrase: &str, name: &str) {
    create_book(
        NewBook {
            path,
            name: Some(BookName::parse(name).unwrap()),
            default_currency: "EUR",
            encryption: Encryption::Passphrase(pass(passphrase)),
            origin: kuducash_app::Origin::Desktop,
        },
        &clock(),
    )
    .unwrap()
    .close()
    .unwrap();
}

fn salt_of(path: &Path) -> [u8; 16] {
    fs::read(path).unwrap()[..16].try_into().unwrap()
}

#[test]
fn dom_book_ac4_needs_key_wrong_key_passphrase_and_recovery_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "E");
    create_encrypted(&path, GOOD, "Encrypted");
    assert_eq!(outcome_name(&open_book(&path, None).unwrap()), "NeedsKey");
    assert_eq!(
        outcome_name(&open_book(&path, Some(BookKey::Passphrase(pass("wrong")))).unwrap()),
        "WrongKey"
    );
    let book = opened(open_book(&path, Some(BookKey::Passphrase(pass(GOOD)))).unwrap());
    let book_id = book.read(|r| r.meta()).unwrap().book_id;
    assert!(book.raw_key().is_some());
    book.close().unwrap();
    let raw = derive_raw_key(&pass(GOOD), &salt_of(&path));
    let book = opened(open_book(&path, Some(BookKey::Raw(raw))).unwrap());
    assert_eq!(book.read(|r| r.meta()).unwrap().book_id, book_id);
    book.close().unwrap();
    assert_eq!(
        outcome_name(&open_book(&path, Some(BookKey::Raw(RawKey::from_bytes([9; 32])))).unwrap()),
        "WrongKey"
    );
    assert_eq!(files_in(dir.path()), vec!["E.kuducash"]);
}

#[test]
fn dom_data_model_ac13_encrypted_book_opens_with_plain_sqlcipher_pragma_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "E");
    create_encrypted(&path, GOOD, "Encrypted");
    let c = rusqlite::Connection::open(&path).unwrap();
    c.execute_batch(&format!("PRAGMA key = '{GOOD}';")).unwrap();
    let name: String = c
        .query_row("SELECT name FROM book_meta", [], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "Encrypted");
}

#[test]
fn encrypted_file_has_no_plaintext_header_or_book_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "E");
    create_encrypted(&path, GOOD, "Secret Household");
    let bytes = fs::read(&path).unwrap();
    assert!(!bytes.starts_with(b"SQLite format 3\0"));
    assert!(!bytes.windows(16).any(|w| w == b"Secret Household"));
}

#[test]
fn nfr_security_ac1_composed_and_decomposed_passphrases_open_the_same_book() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "E");
    create_encrypted(&path, "caf\u{e9} tulip", "Encrypted");
    opened(open_book(&path, Some(BookKey::Passphrase(pass("cafe\u{301} tulip")))).unwrap())
        .close()
        .unwrap();
}

#[test]
fn nfr_security_ac3_empty_passphrase_rejected_single_character_accepted() {
    assert_eq!(Passphrase::new("").unwrap_err().code(), "key.empty");
    assert!(Passphrase::new("x").is_ok());
    assert!(Passphrase::new(" ").is_ok()); // no trimming
    assert!(Passphrase::new(&"é".repeat(1024)).is_ok());
    assert_eq!(
        Passphrase::new(&"é".repeat(1025)).unwrap_err().code(),
        "key.too_long"
    );
}

#[test]
fn passphrases_with_quotes_backslashes_and_unicode_work() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "E");
    let tricky = r#"it's "x" \ é ü 漢字 ; --"#;
    create_encrypted(&path, tricky, "Encrypted");
    opened(open_book(&path, Some(BookKey::Passphrase(pass(tricky)))).unwrap())
        .close()
        .unwrap();
}

#[test]
fn an_unencrypted_file_shorter_than_a_header_with_a_key_is_a_wrong_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tiny.kuducash");
    fs::write(&path, b"abc").unwrap();
    assert_eq!(outcome_name(&open_book(&path, None).unwrap()), "NeedsKey");
    assert_eq!(
        outcome_name(&open_book(&path, Some(BookKey::Raw(RawKey::from_bytes([1; 32])))).unwrap()),
        "WrongKey"
    );
    assert_eq!(fs::read(&path).unwrap(), b"abc");
}

#[test]
fn key_types_never_print_secrets() {
    assert_eq!(format!("{:?}", pass("hunter2")), "[redacted]");
    assert_eq!(format!("{:?}", RawKey::from_bytes([7; 32])), "[redacted]");
    assert_eq!(
        format!("{:?}", BookKey::Passphrase(pass("hunter2"))),
        "[redacted]"
    );
}
