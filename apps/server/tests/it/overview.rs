//! FEAT-OVERVIEW's operations are routed in web mode like every book operation.

use crate::common;

use common::{TestApp, config, encrypted_book};
use serde_json::json;

#[tokio::test]
async fn feat_overview_operations_are_routed() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let s = app.unlock("enc.kuducash", &key).await;

    let r = app
        .call(&s, "overview_attention", json!({"today": "2026-04-09"}))
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["coming_up_total"], 0);

    let r = app
        .call(
            &s,
            "overview_figures",
            json!({"today": "2026-04-09", "figure": "net_worth", "period": "this_year"}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());

    let r = app
        .call(
            &s,
            "recent_transactions",
            json!({"today": "2026-04-09", "limit": 51}),
        )
        .await;
    assert_eq!(r.status, 422, "{}", r.text());
    assert_eq!(r.code(), "overview.limit");
}
