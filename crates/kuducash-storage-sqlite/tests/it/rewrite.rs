//! Rewriting a book file safely: export to a temporary file, verify, replace
//! (FEAT-BOOK-ENCRYPTION 7, NFR-SECURITY 10).
use crate::common;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use common::*;
use kuducash_app::ports::BookFiles;
use kuducash_app::rewrite::CancelFlag;
use kuducash_app::secret::{BookKey, NewEncryption, Passphrase, RawKey};
use kuducash_app::session::{AccountDraft, BookSession, CommodityChoice};
use kuducash_app::{Origin, RandomIds, SystemClock};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_storage_sqlite::{
    BackupReason, Book, DumpScope, Encryption, NewBook, SqliteBookFiles, create_book,
    export_with_hook_for_tests, open_book,
};

const FILES: SqliteBookFiles = SqliteBookFiles;

fn pass(p: &str) -> Passphrase {
    Passphrase::new(p).unwrap()
}

/// A book with one account, so there is data to compare.
fn book_with_data(dir: &Path, passphrase: Option<&str>) -> Book {
    let book = create_book(
        NewBook {
            path: &dir.join("Data.kuducash"),
            name: None,
            default_currency: "EUR",
            encryption: match passphrase {
                Some(p) => Encryption::Passphrase(pass(p)),
                None => Encryption::None,
            },
            origin: Origin::Desktop,
        },
        &SystemClock,
    )
    .unwrap();
    let session = BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));
    session
        .create_account(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse("Checking").unwrap(),
                class: AccountClass::Asset,
                kind: Some(AccountKind::Bank),
                commodity: CommodityChoice::Currency("EUR".into()),
                parent: None,
                placeholder: false,
                hidden: false,
                code: None,
                description: None,
                notes: None,
                statement_ref: None,
            },
        )
        .unwrap();
    session.into_store()
}

fn temps_in(dir: &Path) -> Vec<String> {
    files_in(dir)
        .into_iter()
        .filter(|f| f.ends_with(".tmp"))
        .collect()
}

fn raw_copy(k: &RawKey) -> RawKey {
    RawKey::from_bytes(*k.as_bytes())
}

#[test]
fn feat_book_encryption_ac1_protect_encrypts_with_identical_rows() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_data(dir.path(), None);
    let before = book.logical_dump_for_tests(DumpScope::All).unwrap();
    let path = book.path().to_owned();
    let target = NewEncryption::Passphrase(pass("glacier tulip"));
    let temp = FILES
        .export_to(&book, &target, &CancelFlag::default())
        .unwrap();
    assert!(
        temp.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("Data.rewrite-")
    );
    let book = FILES
        .replace(
            book,
            &temp,
            Some(BookKey::Passphrase(pass("glacier tulip"))),
        )
        .map_err(|(_, e)| e)
        .unwrap();
    assert!(book.raw_key().is_some());
    FILES.close(book).unwrap();
    assert_eq!(outcome_name(&open_book(&path, None).unwrap()), "NeedsKey");
    let reopened =
        opened(open_book(&path, Some(BookKey::Passphrase(pass("glacier tulip")))).unwrap());
    assert_eq!(
        reopened.logical_dump_for_tests(DumpScope::All).unwrap(),
        before
    );
    assert!(temps_in(dir.path()).is_empty());
}

#[test]
fn feat_book_encryption_ac12_remove_protection_gives_plain_book_with_identical_rows() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_data(dir.path(), Some("old pass"));
    let before = book.logical_dump_for_tests(DumpScope::All).unwrap();
    let path = book.path().to_owned();
    let temp = FILES
        .export_to(&book, &NewEncryption::None, &CancelFlag::default())
        .unwrap();
    let book = FILES
        .replace(book, &temp, None)
        .map_err(|(_, e)| e)
        .unwrap();
    assert!(book.raw_key().is_none());
    FILES.close(book).unwrap();
    let reopened = opened(open_book(&path, None).unwrap());
    assert_eq!(
        reopened.logical_dump_for_tests(DumpScope::All).unwrap(),
        before
    );
    assert_eq!(
        FILES.probe(&path).unwrap(),
        Some(kuducash_app::ports::FileKind::Plain)
    );
}

#[test]
fn feat_book_encryption_ac7_change_passphrase_old_key_and_old_raw_key_fail() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_data(dir.path(), Some("old pass"));
    let old_raw = raw_copy(book.raw_key().unwrap());
    let path = book.path().to_owned();
    let temp = FILES
        .export_to(
            &book,
            &NewEncryption::Passphrase(pass("new pass")),
            &CancelFlag::default(),
        )
        .unwrap();
    let book = FILES
        .replace(book, &temp, Some(BookKey::Passphrase(pass("new pass"))))
        .map_err(|(_, e)| e)
        .unwrap();
    let new_raw = raw_copy(book.raw_key().unwrap());
    assert!(!new_raw.matches(&old_raw));
    FILES.close(book).unwrap();
    let name = |k: BookKey| outcome_name(&open_book(&path, Some(k)).unwrap());
    assert_eq!(name(BookKey::Passphrase(pass("old pass"))), "WrongKey");
    assert_eq!(name(BookKey::Raw(old_raw)), "WrongKey");
    assert_eq!(name(BookKey::Raw(new_raw)), "Opened");
    assert_eq!(name(BookKey::Passphrase(pass("new pass"))), "Opened");
}

#[test]
fn feat_book_encryption_ac3_failed_verify_leaves_original_and_no_temp() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_data(dir.path(), None);
    let before = book.logical_dump_for_tests(DumpScope::All).unwrap();
    // Damage the copy between export and verification: a row goes missing.
    let err = export_with_hook_for_tests(
        &book,
        &NewEncryption::None,
        &CancelFlag::default(),
        |temp| {
            raw(temp).execute("DELETE FROM account", []).unwrap();
        },
    )
    .unwrap_err();
    assert_eq!(err.code(), "storage.rewrite_verify_failed");
    assert!(temps_in(dir.path()).is_empty());
    assert_eq!(book.logical_dump_for_tests(DumpScope::All).unwrap(), before);
}

#[test]
fn rename_failure_keeps_original_open() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_data(dir.path(), None);
    let temp = FILES
        .export_to(&book, &NewEncryption::None, &CancelFlag::default())
        .unwrap();
    fs::remove_file(&temp).unwrap();
    let (back, err) = FILES.replace(book, &temp, None).err().unwrap();
    assert_eq!(err.code(), "storage.io");
    let back = back.expect("the original is open again");
    assert_eq!(back.read(|r| r.accounts()).unwrap().len(), 1);
}

#[test]
fn cancel_during_export_removes_temp() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_data(dir.path(), None);
    let cancel = CancelFlag::default();
    cancel.cancel();
    let err = FILES
        .export_to(&book, &NewEncryption::None, &cancel)
        .unwrap_err();
    assert_eq!(err.code(), "storage.rewrite_cancelled");
    assert!(temps_in(dir.path()).is_empty());
    assert_eq!(book.read(|r| r.accounts()).unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn nfr_security_ac22_rewrite_temp_and_result_are_0600() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_data(dir.path(), None);
    let path = book.path().to_owned();
    let temp = FILES
        .export_to(
            &book,
            &NewEncryption::Passphrase(pass("p")),
            &CancelFlag::default(),
        )
        .unwrap();
    assert_eq!(
        fs::metadata(&temp).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let book = FILES
        .replace(book, &temp, Some(BookKey::Passphrase(pass("p"))))
        .map_err(|(_, e)| e)
        .unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    FILES.close(book).unwrap();
}

#[test]
fn feat_book_encryption_ac2_own_backups_lists_only_kuducash_backups() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_data(dir.path(), None);
    let first = book
        .backup(BackupReason::Migration, &FixedAt("2026-01-01T10:00:00Z"))
        .unwrap();
    let second = book
        .backup(BackupReason::Migration, &FixedAt("2026-01-02T10:00:00Z"))
        .unwrap();
    fs::write(
        dir.path()
            .join("Data.backup-20260103-100000-migration.kuducash"),
        b"not ours",
    )
    .unwrap();
    let mut own = FILES.own_backups(&book).unwrap();
    own.sort();
    assert_eq!(own, vec![first.clone(), second.clone()]);
    FILES.delete_files(&own).unwrap();
    assert!(!first.exists() && !second.exists());
    assert!(
        dir.path()
            .join("Data.backup-20260103-100000-migration.kuducash")
            .exists()
    );
}

#[test]
fn free_space_and_file_size_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_data(dir.path(), None);
    assert!(FILES.free_space(dir.path()).unwrap() > 0);
    assert!(FILES.file_size(&book).unwrap() > 0);
}

struct FixedAt(&'static str);

impl kuducash_app::Clock for FixedAt {
    fn now(&self) -> jiff::Timestamp {
        self.0.parse().unwrap()
    }
}
