//! Protection operations in web mode (FEAT-BOOK-ENCRYPTION 4, 6, 9).

use crate::common;

use common::{TestApp, config, encrypted_book};
use serde_json::json;

const PASS: &str = "glacier tulip mortar violin";

#[tokio::test]
async fn feat_book_encryption_ac10_change_ends_other_sessions_and_keeps_current() {
    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "enc.kuducash", "Book");
    let app = TestApp::new(config(dir.path()));
    let a = app.unlock("enc.kuducash", &key).await;
    let b = app.unlock("enc.kuducash", &key).await;
    let r = app
        .call(
            &a,
            "change_passphrase",
            json!({"current": {"kind": "passphrase", "passphrase": PASS}, "passphrase": "new pass words here"}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["recovery_key"].as_str().unwrap().len(), 69);
    let r = app.call(&b, "book_overview", json!({})).await;
    assert_eq!(r.status, 401, "{}", r.text());
    assert_eq!(r.code(), "session.locked_elsewhere");
    let r = app.call(&a, "book_overview", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.text());
}

#[tokio::test]
async fn feat_book_encryption_ac13_protect_and_remove_are_404_in_web_mode() {
    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "enc.kuducash", "Book");
    let app = TestApp::new(config(dir.path()));
    let a = app.unlock("enc.kuducash", &key).await;
    let r = app
        .call(
            &a,
            "protect_book",
            json!({"passphrase": "x y z w", "delete_backups": false}),
        )
        .await;
    assert_eq!(r.status, 404, "{}", r.text());
    assert_eq!(r.code(), "api.unknown_operation");
    let r = app
        .call(
            &a,
            "remove_protection",
            json!({"current": {"kind": "passphrase", "passphrase": PASS}}),
        )
        .await;
    assert_eq!(r.status, 404, "{}", r.text());
}

#[tokio::test]
async fn verify_key_wrong_counts_toward_rate_limit() {
    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "enc.kuducash", "Book");
    let app = TestApp::new(config(dir.path()));
    let a = app.unlock("enc.kuducash", &key).await;
    let wrong = json!({"current": {"kind": "passphrase", "passphrase": "not it"}});
    for _ in 0..5 {
        let r = app.call(&a, "verify_key", wrong.clone()).await;
        assert_eq!(r.status, 422, "{}", r.text());
        assert_eq!(r.code(), "app.wrong_key");
    }
    let r = app.call(&a, "verify_key", wrong).await;
    assert_eq!(r.status, 429, "{}", r.text());
    let r = app
        .call(&a, "show_recovery_key", json!({"passphrase": PASS}))
        .await;
    assert_eq!(r.status, 429, "the limit applies to every secret operation");
}

#[tokio::test]
async fn show_recovery_key_returns_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "enc.kuducash", "Book");
    let app = TestApp::new(config(dir.path()));
    let a = app.unlock("enc.kuducash", &key).await;
    let r = app
        .call(&a, "show_recovery_key", json!({"passphrase": PASS}))
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["recovery_key"], key);
}
