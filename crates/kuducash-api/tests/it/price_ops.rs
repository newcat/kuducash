//! The prices operations of FEAT-PRICES, through dispatch (ADR 0003).

use crate::common;

use common::Fixture;
use serde_json::json;

fn security(f: &Fixture) -> String {
    let r = f.ok(
        "create_security",
        json!({"draft": {"namespace": "XETRA", "symbol": "VWCE", "name": "Vanguard", "scale": 3}}),
    );
    r["value"]["security"]["id"].as_str().unwrap().to_owned()
}

fn draft(f: &Fixture, commodity: &str, date: &str, value: &str) -> serde_json::Value {
    json!({"commodity": commodity, "currency": f.eur, "date": date, "value": value, "source": "user"})
}

#[test]
fn set_price_returns_replaced() {
    let f = Fixture::new();
    let vwce = security(&f);
    let first = f.ok(
        "set_price",
        json!({"draft": draft(&f, &vwce, "2026-12-09", "98.41"), "not_after": "2026-12-09"}),
    );
    assert_eq!(first["value"]["replaced"], json!(null));
    let second = f.ok(
        "set_price",
        json!({"draft": draft(&f, &vwce, "2026-12-09", "98.50"), "not_after": "2026-12-09"}),
    );
    assert_eq!(second["value"]["replaced"]["value"], json!("98.41"));
    assert_eq!(second["value"]["price"]["value"], json!("98.50"));
    assert_eq!(
        second["value"]["price"]["id"],
        first["value"]["price"]["id"]
    );
}

#[test]
fn set_price_refuses_a_future_date() {
    let f = Fixture::new();
    let vwce = security(&f);
    let err = f
        .call(
            kuducash_app::Origin::Desktop,
            "set_price",
            json!({"draft": draft(&f, &vwce, "2026-12-10", "98"), "not_after": "2026-12-09"}),
        )
        .unwrap_err();
    assert_eq!(err.code, "price.future_date");
}

#[test]
fn edit_price_round_trip() {
    let f = Fixture::new();
    let vwce = security(&f);
    let mut d = draft(&f, &vwce, "2026-12-01", "101");
    d["source"] = json!("import");
    let set = f.ok("set_price", json!({"draft": d, "not_after": null}));
    let id = set["value"]["price"]["id"].clone();
    let edited = f.ok(
        "edit_price",
        json!({"id": id, "currency": f.eur, "date": "2026-12-01", "value": "100", "not_after": null}),
    );
    assert_eq!(edited["value"]["price"]["source"], json!("user"));
    assert_eq!(edited["value"]["price"]["id"], id);
    let on = f.ok(
        "user_price_on",
        json!({"commodity": vwce, "currency": f.eur, "date": "2026-12-01", "except": id}),
    );
    assert_eq!(on, json!(null));
    let on = f.ok(
        "user_price_on",
        json!({"commodity": vwce, "currency": f.eur, "date": "2026-12-01", "except": null}),
    );
    assert_eq!(on["value"], json!("100"));
}

#[test]
fn price_list_round_trip() {
    let f = Fixture::new();
    let vwce = security(&f);
    f.ok(
        "set_price",
        json!({"draft": draft(&f, &vwce, "2026-12-01", "98"), "not_after": null}),
    );
    let page = f.ok(
        "price_list",
        json!({"commodity": vwce, "user_only": false, "offset": 0, "limit": 10}),
    );
    assert_eq!(page["total"], json!(1));
    assert_eq!(page["rows"][0]["price"]["value"], json!("98"));
    assert_eq!(page["rows"][0]["inverse"], json!(false));
    assert_eq!(page["rows"][0]["used"], json!(false));
    assert_eq!(page["rows"][0]["go_to_account"], json!(null));
}

#[test]
fn price_update_round_trip() {
    let f = Fixture::new();
    let vwce = security(&f);
    f.ok(
        "set_price",
        json!({"draft": draft(&f, &vwce, "2026-12-01", "98"), "not_after": null}),
    );
    let page = f.ok(
        "price_update_page",
        json!({"date": "2026-12-09", "show_all": true, "offset": 0, "limit": 10}),
    );
    assert_eq!(page["total"], json!(1));
    assert_eq!(page["held_total"], json!(0));
    assert_eq!(page["has_priceable"], json!(true));
    let row = &page["rows"][0];
    assert_eq!(row["group"], json!("security"));
    assert_eq!(row["held"], json!(false));
    assert_eq!(row["last"]["rate"], json!("98"));
    assert_eq!(row["last"]["age_days"], json!(8));
    let one = f.ok(
        "price_update_row",
        json!({"commodity": vwce, "date": "2026-12-09"}),
    );
    assert_eq!(one["currency"], json!(f.eur));
    let pos = f.ok(
        "price_update_position",
        json!({"date": "2026-12-09", "show_all": true, "commodity": vwce}),
    );
    assert_eq!(pos, json!({"position": 0, "held": false}));
}
