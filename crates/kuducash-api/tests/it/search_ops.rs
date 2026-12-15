//! The search operations (FEAT-SEARCH 3–5, 8.1) through `call_book`, which the Tauri
//! command and the HTTP route both call.

use crate::common;

use common::*;
use kuducash_api::{OPERATIONS, Scope};
use serde_json::{Value, json};

fn criteria(terms: Value) -> Value {
    json!({
        "terms": terms, "close_matches": false, "from": null, "to": null, "account": null,
        "amount_from": null, "amount_to": null, "status": null,
        "sort": {"key": "date", "descending": true}, "language": "en", "sign": "plain"
    })
}

fn book() -> (Fixture, String) {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    f.ok(
        "create_transaction",
        json!({"draft": f.draft(&checking, &food, "12.50", "-12.50")}),
    );
    (f, checking)
}

fn word(text: &str) -> Value {
    json!({"kind": "word", "text": text, "amount": null})
}

#[test]
fn feat_search_search_operations_are_listed() {
    let page = OPERATIONS.iter().find(|o| o.name == "search_page").unwrap();
    assert_eq!((page.scope, page.list, page.web), (Scope::Book, true, true));
    let total = OPERATIONS
        .iter()
        .find(|o| o.name == "search_total")
        .unwrap();
    assert_eq!(
        (total.scope, total.list, total.web),
        (Scope::Book, false, true)
    );
}

#[test]
fn search_page_over_both_transports() {
    let (f, _) = book();
    let page = f.ok(
        "search_page",
        json!({"criteria": criteria(json!([word("bake")])), "today": "2026-04-09",
               "offset": 0, "limit": 50}),
    );
    assert_eq!(page["total"], json!(1));
    let row = &page["rows"][0];
    assert_eq!(
        row["description"],
        json!([{"text": "Bake", "marked": true},
                                           {"text": "ry", "marked": false}])
    );
    assert_eq!(row["amount"]["amount"], json!("12.50"));
    assert_eq!(row["post_date"], json!("2026-03-01"));
    assert!(row["open_account"].is_string());
    // The same through the other origin.
    let web = f.call(
        kuducash_app::Origin::Web,
        "search_page",
        json!({"criteria": criteria(json!([word("bake")])), "today": "2026-04-09",
               "offset": 0, "limit": 50}),
    );
    assert_eq!(web.unwrap()["total"], json!(1));
}

#[test]
fn search_terms_decode_words_phrases_and_amounts() {
    let (f, _) = book();
    let run = |terms: Value| {
        f.call(
            kuducash_app::Origin::Desktop,
            "search_page",
            json!({"criteria": criteria(terms), "today": "2026-04-09", "offset": 0, "limit": 5}),
        )
    };
    let by_amount = run(json!([{"kind": "word", "text": "12,5", "amount": "12.50"}])).unwrap();
    assert_eq!(by_amount["total"], json!(1));
    let phrase = run(json!([{"kind": "phrase", "text": "bakery", "amount": null}])).unwrap();
    assert_eq!(phrase["total"], json!(1));
    let none = run(json!([{"kind": "phrase", "text": "bakery x", "amount": null}])).unwrap();
    assert_eq!(none["total"], json!(0));
    // A phrase never carries an amount.
    let err = run(json!([{"kind": "phrase", "text": "12.50", "amount": "12.50"}])).unwrap_err();
    assert_eq!(err.code, "api.bad_request");
    let err = run(json!([{"kind": "word", "text": "x", "amount": "12,5"}])).unwrap_err();
    assert_eq!(err.code, "api.bad_request");
}

#[test]
fn search_total_over_both_transports() {
    let (f, checking) = book();
    let flows = f.ok(
        "search_total",
        json!({"criteria": criteria(json!([])), "today": "2026-04-09"}),
    );
    assert_eq!(flows["kind"], json!("flows"));
    assert_eq!(flows["spent"]["known"]["amount"], json!("12.50"));
    assert_eq!(flows["received"]["known"]["amount"], json!("0"));
    let mut c = criteria(json!([]));
    c["account"] = json!({"account": checking, "include_subaccounts": false});
    let account = f.ok(
        "search_total",
        json!({"criteria": c, "today": "2026-04-09"}),
    );
    assert_eq!(account["kind"], json!("account"));
    assert_eq!(account["total"]["known"]["amount"], json!("-12.50"));
}

#[test]
fn search_rejects_501_rows() {
    let (f, _) = book();
    for limit in [0, 501] {
        let err = f
            .call(
                kuducash_app::Origin::Desktop,
                "search_page",
                json!({"criteria": criteria(json!([])), "today": "2026-04-09",
                       "offset": 0, "limit": limit}),
            )
            .unwrap_err();
        assert_eq!(err.code, "app.page_size");
    }
}

#[test]
fn amount_range_error_has_a_message_key() {
    let (f, _) = book();
    let mut c = criteria(json!([]));
    c["amount_from"] = json!("20.00");
    c["amount_to"] = json!("10.00");
    let err = f
        .call(
            kuducash_app::Origin::Desktop,
            "search_page",
            json!({"criteria": c, "today": "2026-04-09", "offset": 0, "limit": 5}),
        )
        .unwrap_err();
    assert_eq!(err.code, "search.amount_range");
    let keys = kuducash_api::message_keys::scan(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    );
    assert!(keys.errors.contains("search.amount_range"));
    assert!(keys.errors.contains("search.status_category"));
}

#[test]
fn register_filter_and_reconcile_query_carry_terms() {
    let (f, checking) = book();
    let page = f.ok(
        "register_page",
        json!({"query": {"scope": {"account": checking, "include_subaccounts": false},
                         "order": "newest_first", "sign": "plain",
                         "filter": {"from": null, "to": null, "status": null,
                                    "terms": [{"kind": "word", "text": "12,5", "amount": "12.50"}]}},
               "offset": 0, "limit": 50}),
    );
    assert_eq!(page["matched"], json!(1));
    let err = f
        .call(
            kuducash_app::Origin::Desktop,
            "register_page",
            json!({"query": {"scope": {"account": checking, "include_subaccounts": false},
                             "order": "newest_first", "sign": "plain",
                             "filter": {"from": null, "to": null, "status": null, "text": "x", "amount": null,
                                        "terms": []}},
                   "offset": 0, "limit": 50}),
        )
        .unwrap_err();
    assert_eq!(err.code, "api.bad_request");
}
