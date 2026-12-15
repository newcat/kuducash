//! M6b's account operations are routed in web mode like every book operation.

use crate::common;

use common::{TestApp, config, encrypted_book};
use serde_json::json;

#[tokio::test]
async fn m6b_account_operations_are_routed() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let s = app.unlock("enc.kuducash", &key).await;
    let (checking, _, _) = app.accounts(&s).await;
    let r = app
        .call(
            &s,
            "account_usage",
            json!({"id": checking, "today": "2026-12-07"}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["transactions"], 0);
    let r = app
        .call(
            &s,
            "rename_account",
            json!({"id": checking, "name": "Giro"}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["value"]["name"], "Giro");
}
