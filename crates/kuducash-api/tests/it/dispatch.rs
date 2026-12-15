//! Book operations through the JSON dispatcher (ADR 0003).

use crate::common;

use common::Fixture;
use kuducash_app::Origin;
use serde_json::json;

fn query(account: &str, filter: Option<serde_json::Value>) -> serde_json::Value {
    json!({
        "scope": {"account": account, "include_subaccounts": false},
        "order": "newest_first",
        "sign": "plain",
        "filter": filter,
    })
}

#[test]
fn create_then_page_the_register_through_json() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    let created = f.ok(
        "create_transaction",
        json!({"draft": f.draft(&checking, &food, "12.50", "-12.50")}),
    );
    assert!(created["seq"].as_i64().unwrap() > 0);
    let page = f.ok(
        "register_page",
        json!({"query": query(&checking, None), "offset": 0, "limit": 10}),
    );
    assert_eq!(page["total"], json!(1));
    assert_eq!(page["rows"][0]["amounts"][0]["amount"], json!("-12.50"));
    assert_eq!(page["rows"][0]["status"], json!("not_reconciled"));
    assert_eq!(page["matched"], json!(1));
    assert_eq!(page["rows"][0]["balance"], json!("-12.50"));
    assert_eq!(
        page["rows"][0]["transaction"]["description"],
        json!("Bakery")
    );
}

#[test]
fn undo_through_json_returns_its_summary() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    f.ok(
        "create_transaction",
        json!({"draft": f.draft(&checking, &food, "1", "-1")}),
    );
    let peek = f.ok("peek_undo", json!({}));
    assert_eq!(peek["command"], json!("create_transaction"));
    let undone = f.ok("undo", json!({}));
    assert_eq!(undone["value"]["key"], json!("history.undo"));
    assert_eq!(
        undone["value"]["params"]["target_key"],
        peek["summary"]["key"]
    );
    let page = f.ok(
        "register_page",
        json!({"query": query(&checking, None), "offset": 0, "limit": 10}),
    );
    assert_eq!(page["total"], json!(0));
}

#[test]
fn domain_errors_come_back_as_codes() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    let err = f
        .call(
            Origin::Desktop,
            "create_transaction",
            json!({"draft": f.draft(&checking, &food, "12.50", "-12.00")}),
        )
        .unwrap_err();
    assert_eq!(err.code, "transaction.invalid");
    assert!(!err.details.is_empty());
}

#[test]
fn unknown_operation_and_bad_json() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let code = |name: &str, req| f.call(Origin::Desktop, name, req).unwrap_err().code;
    assert_eq!(code("nope", json!({})), "api.unknown_operation");
    assert_eq!(code("unlock", json!({})), "api.unknown_operation");
    assert_eq!(
        code("estimate_passphrase", json!({})),
        "api.unknown_operation"
    );
    assert_eq!(
        code(
            "register_page",
            json!({"query": query(&checking, None), "offset": 0, "limit": "ten"})
        ),
        "api.bad_request"
    );
    assert_eq!(
        code(
            "register_page",
            json!({"query": query(&checking, None), "offset": 0, "limit": 5, "x": 1})
        ),
        "api.bad_request"
    );
    assert_eq!(code("undo", json!("x")), "api.bad_request");
    assert_eq!(
        code(
            "register_page",
            json!({"query": query("not-a-uuid", None), "offset": 0, "limit": 5})
        ),
        "api.bad_request"
    );
}

#[test]
fn origin_is_recorded_from_the_transport() {
    let f = Fixture::new();
    f.call(Origin::Web, "rename_book", json!({"name": "Renamed"}))
        .unwrap();
    let history = f.ok(
        "history",
        json!({"before_seq": null, "limit": 1, "filter": {}}),
    );
    assert_eq!(history[0]["command"], json!("rename_book"));
    assert_eq!(history[0]["origin"], json!("web"));
}

#[test]
fn estimate_passphrase_needs_no_book() {
    let r = kuducash_api::call_any(
        "estimate_passphrase",
        json!({"passphrase": "correcthorse", "book_name": "Haushalt", "file_name": "Haushalt.kuducash"}),
    )
    .unwrap();
    assert_eq!(r["weak"], json!(true));
    let err = kuducash_api::call_any(
        "estimate_passphrase",
        json!({"passphrase": "", "book_name": "x", "file_name": "x.kuducash"}),
    )
    .unwrap_err();
    assert_eq!(err.code, "key.empty");
    assert_eq!(
        kuducash_api::call_any("undo", json!({})).unwrap_err().code,
        "api.unknown_operation"
    );
}

#[test]
fn register_page_round_trips_a_filtered_query() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    for amount in [("12.50", "-12.50"), ("3.00", "-3.00")] {
        f.ok(
            "create_transaction",
            json!({"draft": f.draft(&checking, &food, amount.0, amount.1)}),
        );
    }
    let filter = json!({"terms": [{"kind": "word", "text": "bakery", "amount": "3.00"}], "from": null, "to": null, "status": null});
    let page = f.ok(
        "register_page",
        json!({"query": query(&checking, Some(filter)), "offset": 0, "limit": 50}),
    );
    assert_eq!(page["total"], json!(2));
    assert_eq!(page["matched"], json!(2));
    assert_eq!(page["rows"][0]["balance"], json!("-15.50"));
    let filter = json!({"terms": [{"kind": "word", "text": "3.00", "amount": "3.00"}], "from": null, "to": null, "status": null});
    let page = f.ok(
        "register_page",
        json!({"query": query(&checking, Some(filter)), "offset": 0, "limit": 50}),
    );
    assert_eq!(page["matched"], json!(1));
    assert_eq!(page["rows"][0]["amounts"][0]["amount"], json!("-3.00"));
    let pos = f.ok(
        "register_position_of",
        json!({"query": query(&checking, None), "transaction": page["rows"][0]["transaction"]["id"]}),
    );
    assert_eq!(pos, json!(0));
    let pos = f.ok(
        "register_go_to_date",
        json!({"query": query(&checking, None), "date": "2026-03-01"}),
    );
    assert_eq!(pos, json!(0));
}

#[test]
fn set_cleared_on_a_reconciled_split_reports_its_code() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    let mut draft = f.draft(&checking, &food, "1", "-1");
    draft["splits"][0]["reconcile"] = json!({"kind": "reconciled", "on": "2026-03-31"});
    let created = f.ok("create_transaction", json!({"draft": draft}));
    let id = created["value"]["id"].clone();
    let err = f
        .call(
            Origin::Desktop,
            "set_cleared",
            json!({"account": checking, "transactions": [id], "cleared": false}),
        )
        .unwrap_err();
    assert_eq!(err.code, "transaction.reconciled_not_toggled");
    let created = f.ok(
        "create_transaction",
        json!({"draft": f.draft(&checking, &food, "2", "-2")}),
    );
    let done = f.ok(
        "set_cleared",
        json!({"account": checking, "transactions": [created["value"]["id"]], "cleared": true}),
    );
    assert_eq!(
        done["value"][0]["splits"][0]["reconcile"],
        json!({"kind": "cleared"})
    );
}

#[test]
fn register_summary_takes_the_devices_today() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    f.ok(
        "create_transaction",
        json!({"draft": f.draft(&checking, &food, "12.50", "-12.50")}),
    );
    let scope = json!({"account": checking, "include_subaccounts": false});
    let before = f.ok(
        "register_summary",
        json!({"scope": scope, "sign": "plain", "today": "2026-02-28"}),
    );
    assert_eq!(before["balance"][0]["amount"], json!("0"));
    assert_eq!(before["including_upcoming"][0]["amount"], json!("-12.50"));
    let after = f.ok(
        "register_summary",
        json!({"scope": scope, "sign": "plain", "today": "2026-03-01"}),
    );
    assert_eq!(after["balance"][0]["amount"], json!("-12.50"));
    assert_eq!(after["including_upcoming"], json!(null));
    assert_eq!(after["has_numbers"], json!(false));
}

fn entry_form(account: &str, other: &str, total: &str, portion: &str) -> serde_json::Value {
    json!({
        "transaction": null, "account": account, "sign": "plain", "post_date": "2026-03-01",
        "number": null, "description": "REWE Markt", "memo": "weekly",
        "notes": "Weekly\nshop",
        "total": {"value": total, "amount": null},
        "lines": [{"split": null, "account": other, "memo": "",
                   "portion": {"value": portion, "amount": null}}],
    })
}

#[test]
fn save_entry_round_trips_and_reports_unassigned() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    let err = f
        .call(
            Origin::Desktop,
            "save_entry",
            json!({"cleared": false, "form": entry_form(&checking, &food, "-100.00", "-88.00")}),
        )
        .unwrap_err();
    assert_eq!(err.code, "entry.unassigned");
    assert!(err.params.is_empty(), "no amounts in errors");
    let saved = f.ok(
        "save_entry",
        json!({"cleared": false, "form": entry_form(&checking, &food, "-42.50", "-42.50")}),
    );
    let t = &saved["value"]["transaction"];
    assert_eq!(t["splits"][0]["value"], json!("-42.50"));
    assert_eq!(t["splits"][1]["value"], json!("42.50"));
    assert_eq!(saved["value"]["reconciled_split_changed"], json!(false));
}

#[test]
fn entry_form_and_quickfill_return_display_signed_strings() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    let saved = f.ok(
        "save_entry",
        json!({"cleared": false, "form": entry_form(&checking, &food, "-42.50", "-42.50")}),
    );
    let id = saved["value"]["transaction"]["id"].clone();
    let view = f.ok(
        "entry_form",
        json!({"transaction": id, "account": food, "sign": "plain"}),
    );
    assert_eq!(view["reconciled"], json!(false));
    assert_eq!(view["form"]["notes"], json!("Weekly\nshop"));
    assert_eq!(view["form"]["total"]["value"], json!("42.50"));
    assert_eq!(view["form"]["lines"][0]["portion"]["value"], json!("42.50"));
    let qf = f.ok(
        "quickfill",
        json!({"account": checking, "sign": "plain", "description": "REWE Markt"}),
    );
    assert_eq!(qf["transaction"], json!(null));
    assert_eq!(qf["memo"], json!("weekly"));
    assert_eq!(qf["notes"], json!("Weekly\nshop"));
    assert_eq!(qf["total"]["value"], json!("-42.50"));
    let none = f.ok(
        "quickfill",
        json!({"account": checking, "sign": "plain", "description": "Nope"}),
    );
    assert_eq!(none, json!(null));
    let list = f.ok(
        "description_suggestions",
        json!({"account": checking, "query": "rew", "limit": 8}),
    );
    assert_eq!(list, json!(["REWE Markt"]));
}

#[test]
fn suggest_conversion_answers_and_checks_its_request() {
    let f = Fixture::new();
    let got = f.call(
        Origin::Desktop,
        "suggest_conversion",
        json!({"commodity": f.eur, "currency": f.eur, "date": "2026-03-01",
               "value": "1.00", "amount": null}),
    );
    // EUR in EUR is the identity rate.
    assert_eq!(got.unwrap()["amount"], json!("1.00"));
    let err = f
        .call(
            Origin::Desktop,
            "suggest_conversion",
            json!({"commodity": f.eur, "currency": f.eur, "date": "2026-03-01",
                   "value": null, "amount": null}),
        )
        .unwrap_err();
    assert_eq!(err.code, "entry.conversion_request");
}

#[test]
fn entry_requests_reject_unknown_fields() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let err = f
        .call(
            Origin::Desktop,
            "description_suggestions",
            json!({"account": checking, "query": "a", "limit": 8, "extra": 1}),
        )
        .unwrap_err();
    assert_eq!(err.code, "api.bad_request");
}
