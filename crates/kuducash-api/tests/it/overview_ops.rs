//! The overview operations (FEAT-OVERVIEW 6) through `call_book`.

use crate::common;

use common::*;
use kuducash_api::{OPERATIONS, Scope};
use serde_json::json;

const TODAY: &str = "2026-03-15";

fn book() -> Fixture {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    f.ok(
        "create_transaction",
        json!({"draft": f.draft(&checking, &food, "12.50", "-12.50")}),
    );
    f
}

#[test]
fn feat_overview_operations_are_listed() {
    for name in [
        "overview_figures",
        "overview_attention",
        "recent_transactions",
    ] {
        let op = OPERATIONS.iter().find(|o| o.name == name).unwrap();
        assert_eq!(
            (op.scope, op.list, op.web),
            (Scope::Book, false, true),
            "{name}"
        );
    }
}

#[test]
fn feat_overview_ac1_each_figure_returns_its_variant() {
    let f = book();
    let fig = |figure: &str| {
        f.ok(
            "overview_figures",
            json!({"today": TODAY, "figure": figure, "period": "this_month"}),
        )
    };
    let nw = fig("net_worth");
    assert_eq!(nw["kind"], json!("net_worth"));
    assert_eq!(nw["today"]["known"]["amount"], json!("-12.50"));
    assert!(nw["points"].is_array());
    let tm = fig("income_spending");
    assert_eq!(tm["kind"], json!("income_spending"));
    assert_eq!(tm["spending"]["known"]["amount"], json!("12.50"));
    let ts = fig("top_spending");
    assert_eq!(ts["kind"], json!("top_spending"));
    assert_eq!(
        ts["categories"][0]["total"]["known"]["amount"],
        json!("12.50")
    );
    assert!(ts["categories"][0]["account"].is_string());
    assert_eq!(ts["total"]["known"]["amount"], json!("12.50"));
    assert!(ts["category"].is_null());
}

#[test]
fn feat_overview_ac16_the_request_carries_the_period() {
    let f = book();
    let r = f.ok(
        "overview_figures",
        json!({"today": TODAY, "figure": "income_spending", "period": "this_year"}),
    );
    assert_eq!(r["kind"], json!("income_spending"));
    assert_eq!(r["spending"]["known"]["amount"], json!("12.50"));
    let err = f.call(
        kuducash_app::Origin::Desktop,
        "overview_figures",
        json!({"today": TODAY, "figure": "net_worth"}),
    );
    assert!(err.is_err());
}

#[test]
fn feat_overview_ac4_attention_answers() {
    let f = book();
    let a = f.ok("overview_attention", json!({"today": TODAY}));
    assert_eq!(a["missing_prices"], json!([]));
    assert_eq!(a["stale_prices"], json!([]));
    assert_eq!(a["reconciliations"], json!([]));
    assert_eq!(a["coming_up_total"], json!(0));
    assert_eq!(a["coming_up"], json!([]));
}

#[test]
fn feat_overview_ac9_recent_transactions_answer() {
    let f = book();
    let rows = f.ok("recent_transactions", json!({"today": TODAY, "limit": 5}));
    assert_eq!(rows.as_array().unwrap().len(), 1);
}

#[test]
fn feat_overview_an_empty_book_has_no_figures_and_no_rows() {
    let f = Fixture::new();
    for figure in ["net_worth", "income_spending", "top_spending"] {
        assert_eq!(
            f.ok(
                "overview_figures",
                json!({"today": TODAY, "figure": figure, "period": "this_year"})
            ),
            json!({"kind": "empty_book"}),
            "{figure}"
        );
    }
    assert_eq!(
        f.ok("recent_transactions", json!({"today": TODAY, "limit": 5})),
        json!([])
    );
}

#[test]
fn feat_overview_ac9_limit_is_bounded() {
    let f = book();
    for limit in [0, 51] {
        let err = f
            .call(
                kuducash_app::Origin::Desktop,
                "recent_transactions",
                json!({"today": TODAY, "limit": limit}),
            )
            .unwrap_err();
        assert_eq!(err.code, "overview.limit", "{limit}");
    }
}
