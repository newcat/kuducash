//! M7d's reconcile operations are routed in web mode like every book operation.

use crate::common;

use common::{TestApp, config, encrypted_book};
use serde_json::json;

#[tokio::test]
async fn m7d_reconcile_operations_are_routed() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let s = app.unlock("enc.kuducash", &key).await;
    let (checking, _, _) = app.accounts(&s).await;
    let r = app
        .call(
            &s,
            "start_reconciliation",
            json!({"account": checking, "input": {"date": "2026-11-30", "balance": "0.00", "sign": "plain"}}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let r = app
        .call(
            &s,
            "reconcile_summary",
            json!({"account": checking, "include_later": false}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["balanced"], true);
    assert_eq!(r.json()["statement"]["date"], "2026-11-30");
}
