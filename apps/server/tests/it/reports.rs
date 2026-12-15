//! FEAT-REPORTS-BASIC's operations are routed in web mode like every book operation.

use crate::common;

use common::{TestApp, config, encrypted_book, transaction};
use serde_json::json;

#[tokio::test]
async fn feat_reports_basic_operations_are_routed() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let s = app.unlock("enc.kuducash", &key).await;
    let period = json!({"kind": "custom", "from": "2026-01", "to": "2026-03"});
    let net = json!({"period": period, "today": "2026-04-09", "sign": null});

    // An empty book has no report.
    let r = app.call(&s, "report_net_worth", net.clone()).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["kind"], "empty_book");

    let (from, to, eur) = app.accounts(&s).await;
    let created = app
        .call(
            &s,
            "create_transaction",
            json!({"draft": transaction(&from, &to, &eur, "Bakery", "12.50")}),
        )
        .await;
    assert_eq!(created.status, 200, "{}", created.text());
    let r = app.call(&s, "report_net_worth", net).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["kind"], "ready");
    assert_eq!(r.json()["report"]["today_net"]["known"]["amount"], "-12.50");

    let reversed = json!({"period": {"kind": "custom", "from": "2026-03", "to": "2026-01"}, "today": "2026-04-09"});
    let r = app.call(&s, "report_spending_over_time", reversed).await;
    assert_eq!(r.status, 422, "{}", r.text());
    assert_eq!(r.code(), "report.period_reversed");
}
