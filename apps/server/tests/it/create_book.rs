//! Creating a book in web mode (FEAT-BOOK-CREATE 2, 6).

use crate::common;

use common::{TestApp, config};
use serde_json::{Value, json};

fn create(name: &str, protection: Value) -> Value {
    json!({
        "folder": null, "name": name, "default_currency": "EUR",
        "protection": protection, "remember": false
    })
}

fn passphrase() -> Value {
    json!({"kind": "passphrase", "passphrase": "glacier tulip mortar violin"})
}

#[tokio::test]
async fn feat_book_create_ac5_web_refuses_unprotected_and_folder() {
    let dir = tempfile::tempdir().unwrap();
    let app = TestApp::new(config(dir.path()));
    let r = app
        .api("create_book", create("Home", json!({"kind": "none"})))
        .await;
    assert_eq!(r.status, 422, "{}", r.text());
    assert_eq!(r.code(), "book.protection_required");
    let mut body = create("Home", passphrase());
    body["folder"] = json!("/tmp");
    let r = app.api("create_book", body).await;
    assert_eq!(r.status, 400, "{}", r.text());
    assert_eq!(r.code(), "api.bad_request");
    assert!(
        std::fs::read_dir(dir.path()).unwrap().next().is_none(),
        "nothing created"
    );
}

#[tokio::test]
async fn feat_book_create_ac4_web_create_sets_session_and_returns_recovery_key() {
    let dir = tempfile::tempdir().unwrap();
    let app = TestApp::new(config(dir.path()));
    let r = app
        .api("create_book", create("Haus: 2026", passphrase()))
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let body = r.json();
    assert_eq!(body["file_name"], "Haus- 2026.kuducash");
    assert_eq!(body["book"]["encrypted"], true);
    assert_eq!(body["recovery_key"].as_str().unwrap().len(), 69);
    let cookie = r.session_cookie();
    assert_eq!(cookie.len(), 64);
    let r = app.call(&cookie, "book_overview", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert!(dir.path().join("Haus- 2026.kuducash").exists());
}

#[tokio::test]
async fn create_book_counts_as_an_unlock_attempt() {
    let dir = tempfile::tempdir().unwrap();
    let app = TestApp::new(config(dir.path()));
    for _ in 0..5 {
        let r = app
            .api("create_book", create("Home", json!({"kind": "none"})))
            .await;
        assert_eq!(r.status, 422, "{}", r.text());
    }
    let r = app.api("create_book", create("Home", passphrase())).await;
    assert_eq!(r.status, 429, "{}", r.text());
    assert_eq!(r.code(), "unlock.too_many_attempts");
    assert!(!r.header("retry-after").is_empty());
}

#[tokio::test]
async fn create_book_over_plain_http_from_remote_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = config(dir.path());
    c.listen = "0.0.0.0:7342".parse().unwrap();
    let app = TestApp::new(c).from("10.0.0.5:4000");
    let r = app.api("create_book", create("Home", passphrase())).await;
    assert_eq!(r.status, 403, "{}", r.text());
    assert_eq!(r.code(), "unlock.insecure_http");
}
