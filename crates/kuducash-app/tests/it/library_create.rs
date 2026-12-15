//! Creating books through the library (FEAT-BOOK-CREATE 2, DOM-BOOK rules 8–10).

use std::sync::Arc;

use kuducash_app::library::Library;
use kuducash_app::open::OpenOutcome;
use kuducash_app::secret::{NewEncryption, Passphrase};
use kuducash_app::{AppError, Origin, RandomIds, SystemClock};
use kuducash_domain::book::BookName;
use kuducash_storage_sqlite::SqliteBookFiles;

fn library() -> Library<SqliteBookFiles> {
    Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds))
}

fn name(n: &str) -> BookName {
    BookName::parse(n).unwrap()
}

#[test]
fn feat_book_create_ac4_protected_book_needs_key_after_close() {
    let dir = tempfile::tempdir().unwrap();
    let lib = library();
    let created = lib
        .create(
            dir.path(),
            name("My finances"),
            "EUR",
            NewEncryption::Passphrase(Passphrase::new("glacier tulip mortar violin").unwrap()),
            Origin::Desktop,
        )
        .unwrap();
    assert_eq!(created.file_name, "My finances.kuducash");
    let path = created.handle.path.clone();
    lib.release(created.handle).unwrap();
    assert!(matches!(
        lib.open(&path, None).unwrap(),
        OpenOutcome::NeedsKey
    ));
}

#[test]
fn feat_book_create_ac4_unprotected_book_opens_without_key() {
    let dir = tempfile::tempdir().unwrap();
    let lib = library();
    let created = lib
        .create(
            dir.path(),
            name("Haus: 2026/27?"),
            "EUR",
            NewEncryption::None,
            Origin::Desktop,
        )
        .unwrap();
    assert_eq!(created.file_name, "Haus- 2026-27-.kuducash");
    let path = created.handle.path.clone();
    lib.release(created.handle).unwrap();
    assert!(matches!(
        lib.open(&path, None).unwrap(),
        OpenOutcome::Opened(_)
    ));
}

#[test]
fn library_create_registers_the_book_as_open() {
    let dir = tempfile::tempdir().unwrap();
    let lib = library();
    let created = lib
        .create(
            dir.path(),
            name("Household"),
            "USD",
            NewEncryption::None,
            Origin::Web,
        )
        .unwrap();
    assert!(lib.is_open(&created.handle.path));
    let book_name = lib
        .with_session(&created.handle, |s| s.store().read(|r| r.meta()))
        .unwrap()
        .unwrap();
    assert_eq!(book_name.name.as_str(), "Household");
}

#[test]
fn library_create_next_to_an_existing_file_numbers_it() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Household.kuducash"), b"keep").unwrap();
    let lib = library();
    let created = lib
        .create(
            dir.path(),
            name("Household"),
            "EUR",
            NewEncryption::None,
            Origin::Desktop,
        )
        .unwrap();
    assert_eq!(created.file_name, "Household (2).kuducash");
    assert_eq!(
        std::fs::read(dir.path().join("Household.kuducash")).unwrap(),
        b"keep"
    );
}

#[test]
fn library_create_in_missing_folder_is_folder_not_writable() {
    let dir = tempfile::tempdir().unwrap();
    let lib = library();
    let err = lib
        .create(
            &dir.path().join("gone"),
            name("Household"),
            "EUR",
            NewEncryption::None,
            Origin::Desktop,
        )
        .err()
        .unwrap();
    assert!(
        matches!(
            err,
            AppError::Store {
                code: "storage.folder_not_writable"
            }
        ),
        "{err:?}"
    );
}
