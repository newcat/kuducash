//! FEAT-COMMODITIES' operations in web mode.

use crate::common;

use common::{TestApp, config, encrypted_book};
use serde_json::json;

#[tokio::test]
async fn securities_work_over_http() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let s = app.unlock("enc.kuducash", &key).await;
    let draft = |name: &str| json!({"name": name, "isin": null, "symbol": "VWCE", "namespace": "XETRA", "scale": 4});

    let r = app
        .call(
            &s,
            "create_security",
            json!({"draft": draft("Vanguard"), "account": {"name": "World", "parent": null}}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let id = r.json()["value"]["security"]["id"].clone();

    let r = app
        .call(
            &s,
            "securities_page",
            json!({"date": "2026-12-23", "language": "de", "offset": 0, "limit": 10}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["total"], json!(1));
    assert_eq!(r.json()["rows"][0]["accounts"], json!(1));

    let r = app
        .call(
            &s,
            "update_security",
            json!({"id": id, "draft": draft("Vanguard FTSE")}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["security"]["name"], json!("Vanguard FTSE"));

    let r = app
        .call(&s, "delete_commodity", json!({"id": id, "prices": 0}))
        .await;
    assert_eq!(r.status, 422, "{}", r.text());
    assert_eq!(r.code(), "app.commodity_in_use");
}
