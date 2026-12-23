//! The securities operations of FEAT-COMMODITIES 6, through dispatch (ADR 0003).

use crate::common;

use common::Fixture;
use kuducash_api::ApiError;
use kuducash_app::{AppError, Origin};
use kuducash_domain::ids::AccountId;
use serde_json::{Value, json};

fn draft(name: &str, symbol: &str) -> Value {
    json!({"name": name, "isin": null, "symbol": symbol, "namespace": "XETRA", "scale": 4})
}

fn add(f: &Fixture, name: &str, symbol: &str) -> String {
    let r = f.ok("create_security", json!({"draft": draft(name, symbol)}));
    r["value"]["security"]["id"].as_str().unwrap().to_owned()
}

fn set_price(f: &Fixture, commodity: &str, date: &str) {
    f.ok(
        "set_price",
        json!({"draft": {"commodity": commodity, "currency": f.eur, "date": date,
            "value": "98.41", "source": "user"}, "not_after": null}),
    );
}

#[test]
fn feat_commodities_ac8_create_returns_the_security_and_its_account() {
    let f = Fixture::new();
    let parent = f.account("My broker", "asset");
    let r = f.ok(
        "create_security",
        json!({"draft": draft("Vanguard FTSE All-World", "VWCE"),
            "account": {"name": "VWCE", "parent": parent}}),
    );
    let value = &r["value"];
    assert_eq!(value["account"]["commodity"], value["security"]["id"]);
    assert_eq!(value["account"]["kind"], json!("investment"));
    assert_eq!(value["account"]["parent"], json!(parent));
    assert_eq!(value["security"]["namespace"], json!("XETRA"));
    assert!(r["seq"].is_number());
}

#[test]
fn update_security_reports_no_seq_without_a_change() {
    let f = Fixture::new();
    let vwce = add(&f, "Vanguard", "VWCE");
    let same = f.ok(
        "update_security",
        json!({"id": vwce, "draft": draft("Vanguard", "VWCE")}),
    );
    assert_eq!(same["seq"], json!(null));
    assert_eq!(same["security"]["name"], json!("Vanguard"));
    let renamed = f.ok(
        "update_security",
        json!({"id": vwce, "draft": draft("Vanguard FTSE", "VWCE")}),
    );
    assert!(renamed["seq"].is_number());
    assert_eq!(renamed["security"]["name"], json!("Vanguard FTSE"));
}

#[test]
fn feat_commodities_ac16_the_count_is_an_error_param() {
    let f = Fixture::new();
    let vwce = add(&f, "Vanguard", "VWCE");
    for day in 1..=25 {
        set_price(&f, &vwce, &format!("2026-11-{day:02}"));
    }
    let err = f
        .call(
            Origin::Desktop,
            "delete_commodity",
            json!({"id": vwce, "prices": 24}),
        )
        .unwrap_err();
    assert_eq!(err.code, "security.price_count_changed");
    assert_eq!(err.params["count"], "25");
    f.ok("delete_commodity", json!({"id": vwce, "prices": 25}));
}

/// Only currency accounts can be reconciled, so no command reaches this error today: the
/// conversion is checked on its own.
#[test]
fn feat_commodities_ac22_the_error_names_the_account_by_id() {
    let f = Fixture::new();
    let id = f.account("Secret broker", "asset");
    let account = AccountId::from_uuid(id.parse().unwrap());
    let err = ApiError::from(AppError::StatementNeedsPlaces { account });
    assert_eq!(err.code, "security.statement_needs_places");
    assert_eq!(err.params["account"], id);
    assert!(!serde_json::to_string(&err).unwrap().contains("Secret"));
}

#[test]
fn feat_commodities_ac9_rejected_input_names_the_field_and_creates_nothing() {
    let f = Fixture::new();
    let id = f.account("Checking", "asset");
    let with_account =
        |account: Value| json!({"draft": draft("Vanguard", "VWCE"), "account": account});
    let cases = [
        (
            "create_security",
            with_account(json!({"name": "World", "parent": "not-an-id"})),
            "api.bad_request",
            Some("account.parent"),
        ),
        (
            "create_security",
            with_account(json!({"name": "  ", "parent": null})),
            "account.invalid_name",
            None,
        ),
        (
            "create_security",
            with_account(json!({"name": "World", "parent": null, "hidden": true})),
            "api.bad_request",
            None,
        ),
        (
            "security_usage",
            json!({"id": id, "today": "23.12.2026"}),
            "api.bad_request",
            Some("today"),
        ),
    ];
    for (operation, request, code, field) in cases {
        let err = f.call(Origin::Desktop, operation, request).unwrap_err();
        assert_eq!(err.code, code, "{operation}: {:?}", err.params);
        assert_eq!(
            err.params.get("field").map(String::as_str),
            field,
            "{operation}: {code}"
        );
    }
    let page = f.ok(
        "securities_page",
        json!({"date": "2026-12-23", "language": "en", "offset": 0, "limit": 10}),
    );
    assert_eq!(page["total"], json!(0));
}

#[test]
fn feat_commodities_ac1_securities_page_and_usage_round_trip() {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let r = f.ok(
        "create_security",
        json!({"draft": draft("Vanguard FTSE All-World", "VWCE"),
            "account": {"name": "World", "parent": null}}),
    );
    let vwce = r["value"]["security"]["id"].clone();
    let world = r["value"]["account"]["id"].clone();
    // Moved in for no money, so no price derives from it.
    let mut gift = f.draft(&checking, world.as_str().unwrap(), "0", "0");
    gift["splits"][1]["amount"] = json!("12.375");
    f.ok("create_transaction", json!({"draft": gift}));
    set_price(&f, vwce.as_str().unwrap(), "2026-12-23");

    let page = f.ok(
        "securities_page",
        json!({"date": "2026-12-23", "language": "en", "offset": 0, "limit": 10}),
    );
    assert_eq!(
        (&page["total"], &page["held_total"], &page["offset"]),
        (&json!(1), &json!(1), &json!(0))
    );
    let row = &page["rows"][0];
    assert_eq!(row["accounts"], json!(1));
    assert_eq!(row["price"]["commodity"], vwce);
    assert_eq!(row["price"]["held"], json!(true));
    assert_eq!(row["price"]["quantity"], json!("12.3750"));
    assert_eq!(row["price"]["last"]["rate"], json!("98.41"));

    let usage = f.ok("security_usage", json!({"id": vwce, "today": "2026-12-23"}));
    assert_eq!(
        usage,
        json!({"accounts": [{"account": world,
            "balance": {"amount": "12.3750", "commodity": vwce}}], "prices": 1})
    );

    let check = f.ok("security_scale_check", json!({"id": vwce, "scale": 2}));
    assert_eq!(
        check,
        json!({"transactions": 1,
            "first": [{"date": "2026-03-01", "description": "Bakery"}]})
    );
}
