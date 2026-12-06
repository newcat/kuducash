//! Book operations through the JSON dispatcher (ADR 0003).

mod common;

use common::Fixture;
use ocash_app::Origin;
use serde_json::json;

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
        json!({"account": checking, "order": "newest_first", "offset": 0, "limit": 10}),
    );
    assert_eq!(page["total"], json!(1));
    assert_eq!(page["rows"][0]["amount"], json!("-12.50"));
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
        json!({"account": checking, "order": "newest_first", "offset": 0, "limit": 10}),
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
            json!({"account": checking, "order": "newest_first", "offset": 0, "limit": "ten"})
        ),
        "api.bad_request"
    );
    assert_eq!(
        code(
            "register_page",
            json!({"account": checking, "order": "newest_first", "offset": 0, "limit": 5, "x": 1})
        ),
        "api.bad_request"
    );
    assert_eq!(code("undo", json!("x")), "api.bad_request");
    assert_eq!(
        code(
            "register_page",
            json!({"account": "not-a-uuid", "order": "newest_first", "offset": 0, "limit": 5})
        ),
        "api.bad_request"
    );
}

#[test]
fn origin_is_recorded_from_the_transport() {
    let f = Fixture::new();
    f.call(Origin::Web, "rename_book", json!({"name": "Renamed"}))
        .unwrap();
    let history = f.ok("history", json!({"before_seq": null, "limit": 1, "from": null, "to": null, "origin": null, "command": null}));
    assert_eq!(history[0]["command"], json!("rename_book"));
    assert_eq!(history[0]["origin"], json!("web"));
}

#[test]
fn estimate_passphrase_needs_no_book() {
    let r = ocash_api::call_any(
        "estimate_passphrase",
        json!({"passphrase": "correcthorse", "book_name": "Haushalt", "file_name": "Haushalt.ocash"}),
    )
    .unwrap();
    assert_eq!(r["weak"], json!(true));
    let err = ocash_api::call_any(
        "estimate_passphrase",
        json!({"passphrase": "", "book_name": "x", "file_name": "x.ocash"}),
    )
    .unwrap_err();
    assert_eq!(err.code, "key.empty");
    assert_eq!(
        ocash_api::call_any("undo", json!({})).unwrap_err().code,
        "api.unknown_operation"
    );
}
