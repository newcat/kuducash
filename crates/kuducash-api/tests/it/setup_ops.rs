//! The setup flow's operations over the JSON contract (FEAT-BOOK-CREATE 3).

use crate::common;

use common::Fixture;
use kuducash_app::Origin;
use serde_json::{Value, json};

fn labels() -> Value {
    json!({"account_name": "Starting balances", "description": "Starting balance"})
}

#[test]
fn feat_book_create_ac6_set_up_accounts_over_the_contract() {
    let f = Fixture::new();
    let out = f.ok(
        "set_up_accounts",
        json!({
            "rows": [
                {"name": "Checking", "class": "asset", "kind": "bank", "currency": "EUR", "starting_balance": "1250.00"},
                {"name": "Visa", "class": "liability", "kind": "credit_card", "currency": "EUR", "starting_balance": null}
            ],
            "as_of": "2026-12-01",
            "labels": labels()
        }),
    );
    let accounts = out["value"].as_array().unwrap();
    assert_eq!(accounts.len(), 2);
    let checking = accounts[0]["id"].as_str().unwrap();
    let page = f.ok(
        "register_page",
        json!({"query": {"scope": {"account": checking, "include_subaccounts": false}, "order": "newest_first", "sign": "plain", "filter": null}, "offset": 0, "limit": 10}),
    );
    assert_eq!(page["rows"][0]["balance"], json!("1250.00"));
}

#[test]
fn set_up_accounts_row_error_has_index_param() {
    let f = Fixture::new();
    let row = json!({"name": "Checking", "class": "asset", "kind": "bank", "currency": "EUR", "starting_balance": null});
    let err = f
        .call(
            Origin::Desktop,
            "set_up_accounts",
            json!({"rows": [row.clone(), row], "as_of": "2026-12-01", "labels": labels()}),
        )
        .unwrap_err();
    assert_eq!(err.code, "app.batch");
    assert_eq!(err.params["index"], "1");
    assert_eq!(err.details[0].code, "account.duplicate_name");
}

#[test]
fn set_up_categories_and_starter_template_over_the_contract() {
    let f = Fixture::new();
    let template =
        kuducash_api::call_any("starter_template", json!({"template": "minimal"})).unwrap();
    let nodes = template["nodes"].as_array().unwrap();
    assert!(!nodes.is_empty());
    let categories: Vec<Value> = nodes
        .iter()
        .map(|n| json!({"slug": n["slug"], "name": n["slug"]}))
        .collect();
    let out = f.ok(
        "set_up_categories",
        json!({"template": "minimal", "categories": categories}),
    );
    assert_eq!(out["value"].as_array().unwrap().len(), nodes.len());
}
