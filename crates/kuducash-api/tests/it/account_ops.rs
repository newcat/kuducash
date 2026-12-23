//! Managing accounts over the JSON contract (FEAT-ACCOUNTS, M6b).

use crate::common;

use common::Fixture;
use kuducash_app::Origin;
use serde_json::{Value, json};

fn labels() -> Value {
    json!({"account_name": "Starting balances", "description": "Starting balance"})
}

fn draft(name: &str, class: &str, kind: &str, parent: Value) -> Value {
    json!({
        "name": name, "class": class, "kind": kind,
        "commodity": {"kind": "currency", "code": "EUR"},
        "parent": parent, "placeholder": false, "hidden": false,
        "code": null, "description": null, "notes": null
    })
}

fn create(f: &Fixture, name: &str, class: &str, kind: &str, parent: Value) -> String {
    let out = f.ok(
        "create_account",
        json!({"draft": draft(name, class, kind, parent), "starting_balance": null}),
    );
    out["value"]["id"].as_str().unwrap().to_owned()
}

#[test]
fn create_account_with_starting_balance_round_trips() {
    let f = Fixture::new();
    let out = f.ok(
        "create_account",
        json!({
            "draft": draft("Checking", "asset", "bank", Value::Null),
            "starting_balance": {"amount": "1250.00", "as_of": "2026-11-01", "labels": labels()}
        }),
    );
    let id = out["value"]["id"].as_str().unwrap();
    let rows = f.ok("starting_balances", json!({}));
    assert_eq!(rows[0]["account"], json!(id));
    assert_eq!(rows[0]["amount"], json!("1250.00"));
    assert_eq!(rows[0]["date"], json!("2026-11-01"));
    let usage = f.ok("account_usage", json!({"id": id, "today": "2026-12-07"}));
    assert_eq!(usage["transactions"], json!(1));
    assert_eq!(usage["balances"][0]["amount"], json!("1250.00"));
}

#[test]
fn create_account_refuses_the_reserved_kind() {
    let f = Fixture::new();
    let err = f
        .call(
            Origin::Desktop,
            "create_account",
            json!({"draft": draft("Mine", "equity", "opening_balance", Value::Null), "starting_balance": null}),
        )
        .unwrap_err();
    assert_eq!(err.code, "account.kind_reserved");
}

#[test]
fn rename_move_and_hide_over_the_contract() {
    let f = Fixture::new();
    let food = create(&f, "Food", "expense", "category", Value::Null);
    let coffee = create(&f, "Coffee", "expense", "category", Value::Null);
    let r = f.ok("rename_account", json!({"id": coffee, "name": "Café"}));
    assert_eq!(r["value"]["name"], json!("Café"));
    let r = f.ok("move_account", json!({"id": coffee, "parent": food}));
    assert_eq!(r["value"]["parent"], json!(food));
    let r = f.ok("set_account_hidden", json!({"id": coffee, "hidden": true}));
    assert_eq!(r["value"]["hidden"], json!(true));
    let free = f.ok(
        "account_name_free",
        json!({"parent": food, "name": "CAFÉ", "except": null}),
    );
    assert_eq!(free, json!(false));
    let err = f
        .call(
            Origin::Desktop,
            "account_name_free",
            json!({"parent": null, "name": "  ", "except": null}),
        )
        .unwrap_err();
    assert_eq!(err.code, "account.invalid_name");
}

#[test]
fn delete_account_moving_maps_parent_choice() {
    let f = Fixture::new();
    let fun = create(&f, "Fun", "expense", "category", Value::Null);
    let other = create(&f, "Other", "expense", "category", Value::Null);
    let cinema = create(&f, "Cinema", "expense", "category", json!(fun));
    let targets = f.ok("account_targets", json!({"id": fun, "purpose": "children"}));
    assert_eq!(targets, json!([other]));
    f.ok(
        "delete_account_moving",
        json!({"id": fun, "transactions_to": null, "children_to": {"kind": "account", "id": other}}),
    );
    let accounts = f.ok("list_accounts", json!({"offset": 0, "limit": 100}));
    let moved = accounts["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == json!(cinema))
        .unwrap()
        .clone();
    assert_eq!(moved["parent"], json!(other));
    let lonely = create(&f, "Lonely", "expense", "category", Value::Null);
    let child = create(&f, "Child", "expense", "category", json!(lonely));
    f.ok(
        "delete_account_moving",
        json!({"id": lonely, "transactions_to": null, "children_to": {"kind": "top_level"}}),
    );
    let _ = child;
}

#[test]
fn duplicate_child_name_names_the_child_by_id() {
    let f = Fixture::new();
    let fun = create(&f, "Fun", "expense", "category", Value::Null);
    let child = create(&f, "Savings", "expense", "category", json!(fun));
    create(&f, "Savings", "expense", "category", Value::Null);
    let err = f
        .call(
            Origin::Desktop,
            "delete_account_moving",
            json!({"id": fun, "transactions_to": null, "children_to": {"kind": "top_level"}}),
        )
        .unwrap_err();
    assert_eq!(err.code, "account.duplicate_name");
    assert_eq!(err.params["account"], child);
}

#[test]
fn account_targets_rejects_unknown_purpose() {
    let f = Fixture::new();
    let fun = create(&f, "Fun", "expense", "category", Value::Null);
    let err = f
        .call(
            Origin::Desktop,
            "account_targets",
            json!({"id": fun, "purpose": "anything"}),
        )
        .unwrap_err();
    assert_eq!(err.code, "api.bad_request");
}

#[test]
fn set_starting_balance_zero_returns_null() {
    let f = Fixture::new();
    let out = f.ok(
        "create_account",
        json!({
            "draft": draft("Checking", "asset", "bank", Value::Null),
            "starting_balance": {"amount": "10.00", "as_of": "2026-11-01", "labels": labels()}
        }),
    );
    let id = out["value"]["id"].as_str().unwrap();
    let rows = f.ok("starting_balances", json!({}));
    let txn = rows[0]["transaction"].clone();
    let out = f.ok(
        "set_starting_balance",
        json!({"account": id, "transaction": txn, "amount": "12.00", "as_of": "2026-11-02", "labels": labels()}),
    );
    assert_eq!(out["value"], txn);
    let out = f.ok(
        "set_starting_balance",
        json!({"account": id, "transaction": txn, "amount": "0", "as_of": "2026-11-02", "labels": labels()}),
    );
    assert_eq!(out["value"], Value::Null);
}

#[test]
fn sidebar_valued_row_has_holding() {
    let f = Fixture::new();
    let sec = f.ok(
        "create_security",
        json!({"draft": {"namespace": "XETRA", "symbol": "VWCE", "name": "Vanguard", "scale": 4}}),
    );
    let sec_id = sec["value"]["security"]["id"].as_str().unwrap();
    let out = f.ok(
        "create_account",
        json!({"draft": {
            "name": "VWCE", "class": "asset", "kind": "investment",
            "commodity": {"kind": "existing", "id": sec_id},
            "parent": null, "placeholder": false, "hidden": false,
            "code": null, "description": null, "notes": null
        }, "starting_balance": null}),
    );
    let id = out["value"]["id"].as_str().unwrap();
    let b = f.ok(
        "sidebar_balances",
        json!({"today": "2026-12-07", "period": "this_month", "sign_mode": "plain", "offset": 0, "limit": 100}),
    );
    let row = b["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["account"] == json!(id))
        .unwrap()
        .clone();
    assert_eq!(row["value"]["kind"], json!("valued"));
    assert_eq!(
        row["value"]["holding"]["quantity"]["amount"],
        json!("0.0000")
    );
    assert_eq!(row["value"]["holding"]["unit_price"], Value::Null);
    assert_eq!(row["value"]["holding"]["price_date"], Value::Null);
}
