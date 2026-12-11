//! The reconcile operations (FEAT-RECONCILE), through dispatch.

mod common;

use common::*;
use ocash_app::Origin;
use serde_json::json;

/// Checking with one non-cleared −12.50 dated 2026-03-01, and a pending statement of
/// 2026-03-31 ending at −12.50.
fn setup() -> (Fixture, String, String, String) {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    let created = f.ok(
        "create_transaction",
        json!({"draft": f.draft(&checking, &food, "12.50", "-12.50")}),
    );
    let txn = created["value"]["id"].as_str().unwrap().to_owned();
    f.ok(
        "start_reconciliation",
        json!({"account": checking, "input": {"date": "2026-03-31", "balance": "-12.50", "sign": "plain"}}),
    );
    (f, checking, food, txn)
}

#[test]
fn start_and_dialog_defaults() {
    let (f, checking, _, _) = setup();
    let start = f.ok(
        "reconcile_start",
        json!({"account": checking, "sign": "plain", "today": "2026-04-09"}),
    );
    assert_eq!(start["default_date"], json!("2026-03-31"));
    assert_eq!(start["field_balance"], json!("-12.50"));
    assert_eq!(start["reconciled_balance"], json!("0"));
    assert_eq!(start["last"], json!(null));
    assert_eq!(start["changed"], json!(null));
    assert_eq!(start["since"], json!(null));
}

#[test]
fn page_and_summary_keep_decimals_as_strings() {
    let (f, checking, _, txn) = setup();
    let page = f.ok(
        "reconcile_page",
        json!({"query": {"account": checking, "sign": "plain", "include_later": false, "text": null, "amount": null},
               "offset": 0, "limit": 100}),
    );
    assert_eq!(page["total"], json!(1));
    assert_eq!(page["rows"][0]["entry"]["transaction"]["id"], json!(txn));
    assert_eq!(
        page["rows"][0]["entry"]["amounts"][0]["amount"],
        json!("-12.50")
    );
    assert_eq!(page["rows"][0]["ticked"], json!(false));
    assert_eq!(page["rows"][0]["later"], json!(false));
    let summary = f.ok(
        "reconcile_summary",
        json!({"account": checking, "include_later": false}),
    );
    assert_eq!(summary["difference"], json!("-12.50"));
    assert_eq!(summary["ending"], json!("-12.50"));
    assert_eq!(summary["statement"]["date"], json!("2026-03-31"));
    assert_eq!(summary["balanced"], json!(false));
}

#[test]
fn limit_and_unbalanced_finish_are_refused() {
    let (f, checking, _, _) = setup();
    let err = f
        .call(
            Origin::Desktop,
            "reconcile_page",
            json!({"query": {"account": checking, "sign": "plain", "include_later": false, "text": null, "amount": null},
                   "offset": 0, "limit": 501}),
        )
        .unwrap_err();
    assert_eq!(err.code, "app.page_size");
    let err = f
        .call(
            Origin::Desktop,
            "finish_reconciliation",
            json!({"account": checking, "include_later": false}),
        )
        .unwrap_err();
    assert_eq!(err.code, "reconcile.not_balanced");
}

#[test]
fn tick_by_save_adjust_finish_and_stop() {
    let (f, checking, food, _) = setup();
    let saved = f.ok(
        "save_entry",
        json!({"cleared": true, "form": {
            "transaction": null, "account": checking, "currency": null, "sign": "plain",
            "post_date": "2026-03-02", "number": null, "description": "Bakery",
            "total": {"value": "-1.00", "amount": null}, "memo": "", "notes": "",
            "lines": [{"split": null, "account": food, "portion": {"value": "-1.00", "amount": null}, "memo": ""}]
        }}),
    );
    let splits = saved["value"]["transaction"]["splits"].as_array().unwrap();
    let mine = splits
        .iter()
        .find(|s| s["account"] == json!(checking))
        .unwrap();
    assert_eq!(mine["reconcile"], json!({"kind": "cleared"}));
    let targets = f.ok(
        "account_targets",
        json!({"id": checking, "purpose": "reconcile_adjustment"}),
    );
    assert_eq!(targets, json!([food]));
    let shown = f.ok(
        "reconcile_summary",
        json!({"account": checking, "include_later": false}),
    );
    let adjusted = f.ok(
        "add_reconcile_adjustment",
        json!({"account": checking, "category": food, "description": "Reconciliation adjustment", "include_later": false, "expected_difference": shown["difference"]}),
    );
    assert_eq!(adjusted["value"]["post_date"], json!("2026-03-31"));
    let finished = f.ok(
        "finish_reconciliation",
        json!({"account": checking, "include_later": false}),
    );
    assert_eq!(
        finished["value"]["last_statement"],
        json!({"date": "2026-03-31", "ending_balance": "-12.50"})
    );
    assert_eq!(finished["value"]["pending_statement"], json!(null));
    f.ok(
        "start_reconciliation",
        json!({"account": checking, "input": {"date": "2026-04-30", "balance": "0", "sign": "expert"}}),
    );
    let stopped = f.ok("stop_reconciliation", json!({"account": checking}));
    assert_eq!(stopped["value"]["pending_statement"], json!(null));
}
