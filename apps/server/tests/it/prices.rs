//! FEAT-PRICES' operations are routed in web mode like every book operation.

use crate::common;

use common::{TestApp, config, encrypted_book};
use serde_json::json;

#[tokio::test]
async fn feat_prices_operations_are_routed() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let s = app.unlock("enc.kuducash", &key).await;
    let r = app
        .call(
            &s,
            "price_update_page",
            json!({"date": "2026-12-09", "show_all": true, "offset": 0, "limit": 10}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["total"], json!(0));
    let r = app
        .call(
            &s,
            "price_update_page",
            json!({"date": "2026-12-09", "show_all": true, "offset": 0, "limit": 501}),
        )
        .await;
    assert_eq!(r.status, 422, "{}", r.text());
    assert_eq!(r.code(), "app.page_size");
}
