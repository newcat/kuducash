//! The desktop's keychain follow-ups after protection changes, and the "Remember on this
//! device" switch (FEAT-BOOK-ENCRYPTION 5.4, 7.3, 8; NFR-SECURITY 8.1).

use crate::common;

use std::sync::Arc;

use common::{Harness, PASSPHRASE, code, history_len, ok};
use kuducash_desktop::keychain::{KeyStore, KeyStoreError, MemoryKeyStore};
use serde_json::json;
use zeroize::Zeroizing;

const NEW_PASSPHRASE: &str = "harbor lantern quiver ember";

fn current() -> serde_json::Value {
    json!({"kind": "passphrase", "passphrase": PASSPHRASE})
}

#[test]
fn feat_book_encryption_ac9_change_passphrase_replaces_keychain_key() {
    let h = Harness::new();
    let main = h.window("main");
    let (_, id) = h.create_protected(&main, "Safe", true);
    let old = h.keys.get(&id).unwrap().expect("remembered");
    ok(
        &main,
        "change_passphrase",
        json!({"current": current(), "passphrase": NEW_PASSPHRASE}),
    );
    // NFR-SECURITY-AC21 (plan decision 16): the old key is gone, the new one is stored.
    let new = h.keys.get(&id).unwrap().expect("still remembered");
    assert_ne!(new.as_slice(), old.as_slice());
    let raw = h
        .desktop()
        .library
        .raw_key_of(&h.desktop().handle_of("main").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(new.as_slice(), raw.as_bytes());
    assert!(
        h.keys
            .entries()
            .iter()
            .all(|(_, v)| v.as_slice() != old.as_slice())
    );
}

#[test]
fn change_passphrase_of_a_book_not_remembered_stores_nothing() {
    let h = Harness::new();
    let main = h.window("main");
    h.create_protected(&main, "Safe", false);
    ok(
        &main,
        "change_passphrase",
        json!({"current": current(), "passphrase": NEW_PASSPHRASE}),
    );
    assert!(h.keys.entries().is_empty());
}

#[test]
fn feat_book_encryption_ac12_remove_protection_removes_keychain_entry() {
    let h = Harness::new();
    let main = h.window("main");
    h.create_protected(&main, "Safe", true);
    assert_eq!(h.keys.entries().len(), 2);
    let out = ok(&main, "remove_protection", json!({"current": current()}));
    assert_eq!(out["recovery_key"], json!(null));
    assert!(h.keys.entries().is_empty(), "{:?}", h.keys.entries().len());
}

#[test]
fn feat_book_encryption_ac15_remember_on_and_off_without_history() {
    let h = Harness::new();
    let main = h.window("main");
    let (_, id) = h.create_protected(&main, "Safe", false);
    let before = history_len(&main);
    let status = ok(&main, "device_status", json!({}));
    assert_eq!(
        status,
        json!({"remembered": false, "keychain_available": true})
    );
    ok(&main, "remember_device", json!({"on": true}));
    assert!(h.keys.get(&id).unwrap().is_some());
    assert_eq!(ok(&main, "device_status", json!({}))["remembered"], true);
    ok(&main, "remember_device", json!({"on": false}));
    assert!(h.keys.entries().is_empty());
    assert_eq!(ok(&main, "device_status", json!({}))["remembered"], false);
    assert_eq!(history_len(&main), before, "no history entry");
}

#[test]
fn remember_device_needs_a_book_and_a_protected_one() {
    let h = Harness::new();
    let main = h.window("main");
    assert_eq!(
        code(&main, "remember_device", json!({"on": true})),
        "session.missing"
    );
    h.create_plain(&main, "Open");
    assert_eq!(
        code(&main, "remember_device", json!({"on": true})),
        "app.not_protected"
    );
}

struct NoKeychain;

impl KeyStore for NoKeychain {
    fn available(&self) -> bool {
        false
    }
    fn get(&self, _: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        Err(KeyStoreError::Unavailable)
    }
    fn set(&self, _: &str, _: &[u8]) -> Result<(), KeyStoreError> {
        Err(KeyStoreError::Unavailable)
    }
    fn delete(&self, _: &str) -> Result<(), KeyStoreError> {
        Err(KeyStoreError::Unavailable)
    }
}

#[test]
fn remember_device_without_keychain_is_refused() {
    let h = Harness::with_store(Arc::new(MemoryKeyStore::default()), Box::new(NoKeychain));
    let main = h.window("main");
    h.create_protected(&main, "Safe", false);
    assert_eq!(
        code(&main, "remember_device", json!({"on": true})),
        "keychain.unavailable"
    );
    assert_eq!(
        ok(&main, "device_status", json!({})),
        json!({"remembered": false, "keychain_available": false})
    );
}

#[cfg(unix)]
#[test]
fn save_recovery_key_writes_0600() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("chosen.txt");
    let mut asked = None;
    let saved = kuducash_desktop::dialogs::save_secret_with(
        |name| {
            asked = Some(name.to_owned());
            Some(target.clone())
        },
        "KuduCash recovery key - Safe.txt",
        "ABCD-EFGH",
    )
    .unwrap();
    assert!(saved);
    assert_eq!(asked.as_deref(), Some("KuduCash recovery key - Safe.txt"));
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "ABCD-EFGH");
    let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    // Cancelled: nothing written.
    assert!(!kuducash_desktop::dialogs::save_secret_with(|_| None, "x.txt", "y").unwrap());
}
