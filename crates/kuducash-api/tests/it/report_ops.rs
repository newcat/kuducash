//! The report operations (FEAT-REPORTS-BASIC 8) through `call_book`, which the Tauri
//! command and the HTTP route both call.

use crate::common;

use common::*;
use kuducash_api::{OPERATIONS, Scope};
use serde_json::{Value, json};

const TODAY: &str = "2026-04-09";

fn book() -> (Fixture, String) {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    f.ok(
        "create_transaction",
        json!({"draft": f.draft(&checking, &food, "12.50", "-12.50")}),
    );
    (f, food)
}

fn this_year() -> Value {
    json!({"kind": "this_year"})
}

#[test]
fn feat_reports_basic_operations_are_listed() {
    for name in [
        "report_net_worth",
        "report_income_and_spending",
        "report_where_the_money_goes",
        "report_spending_over_time",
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
fn each_report_answers_through_dispatch() {
    let (f, food) = book();
    let nw = f.ok(
        "report_net_worth",
        json!({"period": this_year(), "today": TODAY, "sign": null}),
    );
    assert_eq!(nw["kind"], json!("ready"));
    let report = &nw["report"];
    assert_eq!(report["today_net"]["known"]["amount"], json!("-12.50"));
    assert_eq!(report["period"]["buckets"][0]["first"], json!("2026-01-01"));
    assert_eq!(report["missing"], json!([]));

    let is = f.ok(
        "report_income_and_spending",
        json!({"period": this_year(), "today": TODAY}),
    );
    assert_eq!(is["kind"], json!("ready"));
    assert_eq!(is["report"]["spending"]["known"]["amount"], json!("12.50"));

    let wg = f.ok(
        "report_where_the_money_goes",
        json!({"period": this_year(), "today": TODAY, "side": "spending", "category": null}),
    );
    assert_eq!(
        wg["report"]["bars"][0]["total"]["known"]["amount"],
        json!("12.50")
    );
    assert_eq!(
        wg["report"]["bars"][0]["share"],
        json!({"kind": "percent", "value": "100"})
    );
    assert_eq!(
        wg["report"]["bars"][0]["kind"],
        json!({"kind": "category", "has_children": false})
    );
    let drilled = f.ok(
        "report_where_the_money_goes",
        json!({"period": this_year(), "today": TODAY, "side": "spending", "category": food}),
    );
    assert_eq!(drilled["report"]["path"], json!([food]));

    let so = f.ok(
        "report_spending_over_time",
        json!({"period": this_year(), "today": TODAY}),
    );
    assert_eq!(
        so["report"]["series"][0]["total"]["known"]["amount"],
        json!("12.50")
    );
}

#[test]
fn custom_period_parses_months_and_reports_errors() {
    let (f, _) = book();
    let run = |from: &str, to: &str| {
        f.call(
            kuducash_app::Origin::Desktop,
            "report_income_and_spending",
            json!({"period": {"kind": "custom", "from": from, "to": to}, "today": TODAY}),
        )
    };
    let ok = run("2026-02", "2026-03").unwrap();
    assert_eq!(ok["report"]["period"]["first"], json!("2026-02-01"));
    assert_eq!(ok["report"]["period"]["last"], json!("2026-03-31"));
    assert_eq!(
        run("2026-03", "2026-02").unwrap_err().code,
        "report.period_reversed"
    );
    assert_eq!(
        run("2026-05", "2026-06").unwrap_err().code,
        "report.period_future"
    );
    for bad in ["2026-13", "2026-1", "2026/03", "x", "2026-00", "+026-03"] {
        assert_eq!(
            run(bad, "2026-03").unwrap_err().code,
            "report.invalid_month",
            "{bad}"
        );
    }
}

#[test]
fn fiscal_periods_need_a_fiscal_year() {
    let (f, _) = book();
    let err = f
        .call(
            kuducash_app::Origin::Desktop,
            "report_net_worth",
            json!({"period": {"kind": "this_fiscal_year"}, "today": TODAY, "sign": null}),
        )
        .unwrap_err();
    assert_eq!(err.code, "report.fiscal_not_offered");
}

#[test]
fn an_empty_book_has_no_report() {
    let f = Fixture::new();
    for (name, req) in [
        (
            "report_net_worth",
            json!({"period": this_year(), "today": TODAY, "sign": null}),
        ),
        (
            "report_income_and_spending",
            json!({"period": this_year(), "today": TODAY}),
        ),
        (
            "report_where_the_money_goes",
            json!({"period": this_year(), "today": TODAY, "side": "income", "category": null}),
        ),
        (
            "report_spending_over_time",
            json!({"period": this_year(), "today": TODAY}),
        ),
    ] {
        assert_eq!(f.ok(name, req), json!({"kind": "empty_book"}), "{name}");
    }
}

#[test]
fn the_wrong_category_is_a_report_error() {
    let (f, _) = book();
    let checking = f.account("Savings", "asset");
    let err = f
        .call(
            kuducash_app::Origin::Desktop,
            "report_where_the_money_goes",
            json!({"period": this_year(), "today": TODAY, "side": "spending", "category": checking}),
        )
        .unwrap_err();
    assert_eq!(err.code, "report.category");
}

#[test]
fn bad_requests_are_rejected() {
    let (f, _) = book();
    let err = f
        .call(
            kuducash_app::Origin::Desktop,
            "report_net_worth",
            json!({"period": this_year(), "today": "09.04.2026", "sign": null}),
        )
        .unwrap_err();
    assert_eq!(err.code, "api.bad_request");
    let keys = kuducash_api::message_keys::scan(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    );
    for k in [
        "report.invalid_month",
        "report.period_reversed",
        "report.period_future",
        "report.fiscal_not_offered",
        "report.category",
    ] {
        assert!(keys.errors.contains(k), "{k}");
    }
}
