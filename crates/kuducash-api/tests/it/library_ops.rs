//! Protection operations over the JSON contract (FEAT-BOOK-ENCRYPTION, ADR 0011).

use std::sync::Arc;

use kuducash_api::wire::RecoveryKeyText;
use kuducash_app::library::{BookHandle, Library};
use kuducash_app::secret::{NewEncryption, Passphrase, RawKey};
use kuducash_app::{Origin, RandomIds, SystemClock};
use kuducash_domain::book::BookName;
use kuducash_storage_sqlite::SqliteBookFiles;
use serde_json::json;

fn protected_book(dir: &std::path::Path) -> (Library<SqliteBookFiles>, BookHandle) {
    let lib = Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds));
    let created = lib
        .create(
            dir,
            BookName::parse("Book").unwrap(),
            "EUR",
            NewEncryption::Passphrase(Passphrase::new("old pass").unwrap()),
            Origin::Desktop,
        )
        .unwrap();
    (lib, created.handle)
}

#[test]
fn change_passphrase_response_carries_a_56_char_grouped_key() {
    let dir = tempfile::tempdir().unwrap();
    let (lib, h) = protected_book(dir.path());
    let out = kuducash_api::call_library(
        &lib,
        &h,
        Origin::Desktop,
        "change_passphrase",
        json!({"current": {"kind": "passphrase", "passphrase": "old pass"}, "passphrase": "new pass"}),
    )
    .unwrap();
    let key = out["recovery_key"].as_str().unwrap();
    let re = regex::Regex::new("^([0-9A-HJKMNP-TV-Z]{4}-){13}[0-9A-HJKMNP-TV-Z]{4}$").unwrap();
    assert!(re.is_match(key), "{} chars", key.len());
}

#[test]
fn wrong_current_passphrase_is_wrong_key() {
    let dir = tempfile::tempdir().unwrap();
    let (lib, h) = protected_book(dir.path());
    let err = kuducash_api::call_library(
        &lib,
        &h,
        Origin::Desktop,
        "verify_key",
        json!({"current": {"kind": "passphrase", "passphrase": "nope"}}),
    )
    .unwrap_err();
    assert_eq!(err.code, "app.wrong_key");
}

#[test]
fn recovery_key_text_debug_is_redacted() {
    let text = RecoveryKeyText::from_raw(&RawKey::from_bytes([7; 32]));
    assert_eq!(format!("{text:?}"), "[redacted]");
    let json = serde_json::to_value(&text).unwrap();
    assert_eq!(json.as_str().unwrap().len(), 69);
}

#[test]
fn rewrite_progress_is_null_when_idle() {
    let dir = tempfile::tempdir().unwrap();
    let (lib, h) = protected_book(dir.path());
    let out = kuducash_api::call_library(&lib, &h, Origin::Desktop, "rewrite_progress", json!({}))
        .unwrap();
    assert_eq!(out, json!({"phase": null}));
    let out =
        kuducash_api::call_library(&lib, &h, Origin::Desktop, "unprotected_backups", json!({}))
            .unwrap();
    assert_eq!(out, json!({"count": 0}));
}

#[test]
fn not_enough_space_reports_size_in_bytes() {
    let e = kuducash_api::ApiError::from(kuducash_app::AppError::NotEnoughSpace { missing: 1234 });
    assert_eq!(e.code, "app.not_enough_space");
    assert_eq!(e.params["size"], "1234");
}
