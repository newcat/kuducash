//! The price provider and price run operations over the JSON contract
//! (FEAT-PRICE-PROVIDERS 7; ADR 0003).

use crate::common;

use std::collections::HashSet;
use std::sync::Arc;

use common::Fixture;
use kuducash_api::dto::price_provider::PriceOutcomeDto;
use kuducash_api::price_run::{PriceRunCall, price_run_call};
use kuducash_api::{ApiError, ErrorKind, OPERATIONS, Scope};
use kuducash_app::price_run::fake::{FakeHttp, FakeMonotonic, FakeReply, FakeScripts};
use kuducash_app::price_run::ports::{Limit, SyntaxError};
use kuducash_app::price_run::{MemoryApprovals, PriceEnv, PriceOutcome, PriceRuns, ScriptEnd};
use kuducash_domain::price_provider::{
    FetchWarning, FetchedPrice, RawPrice, RawResult, ResultField, ResultReason,
};
use rust_decimal_macros::dec;
use serde_json::{Value, json};

const RUN: &str = "00000000-0000-4000-8000-000000000001";
const DAY: &str = "2026-03-01";

fn env(scripts: FakeScripts) -> (Arc<PriceEnv>, Arc<FakeScripts>) {
    env_with_http(scripts, FakeHttp::new())
}

fn env_with_http(scripts: FakeScripts, http: FakeHttp) -> (Arc<PriceEnv>, Arc<FakeScripts>) {
    let scripts = Arc::new(scripts);
    let env = Arc::new(PriceEnv {
        scripts: scripts.clone(),
        http: Arc::new(http),
        approvals: Arc::new(MemoryApprovals::default()),
        runs: PriceRuns::new(4),
        monotonic: Arc::new(FakeMonotonic::new()),
    });
    (env, scripts)
}

fn returned(price: RawPrice) -> ScriptEnd {
    ScriptEnd::Returned(RawResult {
        price,
        currency: Some("EUR".into()),
        ..Default::default()
    })
}

fn draft(name: &str) -> Value {
    json!({"name": name, "source": "function fetch() end", "allowed_hosts": ["api.example.com"]})
}

fn security(f: &Fixture) -> String {
    let r = f.ok(
        "create_security",
        json!({"draft": {"namespace": "XETRA", "symbol": "VWCE", "name": "Vanguard", "scale": 3}}),
    );
    r["value"]["security"]["id"].as_str().unwrap().to_owned()
}

fn provider(f: &Fixture, name: &str) -> String {
    f.ok("create_price_provider", draft(name))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn lookup(f: &Fixture, commodity: &str, provider: &str) {
    f.ok(
        "set_price_lookup",
        json!({"commodity_id": commodity, "provider_id": provider, "isin": "ie00bk5bqt80",
               "params": [{"key": "fund_id", "value": "12345"}]}),
    );
}

fn run_call(f: &Fixture, name: &str, request: Value) -> Result<Value, ApiError> {
    price_run_call(
        &PriceRunCall {
            library: &f.library,
            handle: &f.handle,
            owner: "window-1",
            slot: "book-1",
        },
        name,
        request,
    )
}

fn test_run(f: &Fixture, commodity: &str) -> Result<Value, ApiError> {
    run_call(
        f,
        "test_price_provider",
        json!({"run_id": RUN, "provider_id": null, "source": "function fetch() end",
               "allowed_hosts": ["api.example.com"], "commodity_id": commodity,
               "isin": "IE00BK5BQT80", "params": [{"key": "fund_id", "value": "1"}],
               "currency_id": f.eur, "date": DAY}),
    )
}

fn fetch(f: &Fixture, commodity: &str) -> Result<Value, ApiError> {
    run_call(
        f,
        "fetch_price",
        json!({"run_id": RUN, "commodity_id": commodity, "currency_id": f.eur, "date": DAY}),
    )
}

#[test]
fn feat_price_providers_ac1_provider_round_trip() {
    let (env, _) = env(FakeScripts::returning(ScriptEnd::TimedOut));
    let f = Fixture::with_price_env(env);
    let vwce = security(&f);

    let created = f.ok("create_price_provider", draft("My bank"));
    let id = created["id"].as_str().unwrap().to_owned();
    assert_eq!(created["name"], "My bank");
    assert_eq!(created["allowed_hosts"], json!(["api.example.com"]));
    assert_eq!(created["approved"], true, "the creating device approves it");
    assert_eq!(created["uses"], json!([]));

    lookup(&f, &vwce, &id);
    let listed = f.ok("list_price_providers", json!({}));
    assert_eq!(listed[0]["id"], id.as_str());
    assert_eq!(
        (&listed[0]["securities"], &listed[0]["currencies"]),
        (&json!(1), &json!(0))
    );
    assert!(listed[0].get("source").is_none(), "the list has no scripts");

    let got = f.ok("get_price_provider", json!({"id": id}));
    assert_eq!(got["uses"][0]["symbol"], "VWCE");
    assert_eq!(got["source"], "function fetch() end");
    assert_eq!(got["securities"], 1);

    // An edit that changes the script drops the approval only where it wasn't given.
    let updated = f.ok(
        "update_price_provider",
        json!({"id": id, "draft": {"name": "Bank", "source": "-- v2\nfunction fetch() end", "allowed_hosts": ["api.example.com"]}}),
    );
    assert_eq!(updated["name"], "Bank");
    assert_eq!(updated["approved"], true);
    let approved = f.ok("approve_price_provider", json!({"id": id}));
    assert_eq!(approved["approved"], true);

    f.ok("delete_price_provider", json!({"id": id}));
    assert_eq!(f.ok("list_price_providers", json!({})), json!([]));
    // The commodity keeps the dangling reference, and the price list says so.
    let page = f.ok(
        "price_list",
        json!({"commodity": vwce, "user_only": false, "offset": 0, "limit": 10}),
    );
    assert_eq!(page["lookup"]["provider"], id.as_str());
    assert_eq!(page["lookup"]["provider_deleted"], true);
    assert_eq!(page["lookup"]["provider_name"], Value::Null);
    assert_eq!(page["lookup"]["any_providers"], false);
}

#[test]
fn feat_price_providers_ac6_set_price_lookup_and_commodity_fields() {
    let (env, _) = env(FakeScripts::returning(ScriptEnd::TimedOut));
    let f = Fixture::with_price_env(env);
    let vwce = security(&f);
    let id = provider(&f, "My bank");
    let set = f.ok(
        "set_price_lookup",
        json!({"commodity_id": vwce, "provider_id": id, "isin": "ie00bk5bqt80",
               "params": [{"key": "fund_id", "value": "12345"}]}),
    );
    assert!(set["seq"].as_i64().is_some());
    let commodity = &set["value"];
    assert_eq!(commodity["isin"], "IE00BK5BQT80", "normalised");
    assert_eq!(commodity["price_provider"], id.as_str());
    assert_eq!(
        commodity["provider_params"],
        json!([{"key": "fund_id", "value": "12345"}])
    );
    let page = f.ok(
        "price_list",
        json!({"commodity": vwce, "user_only": false, "offset": 0, "limit": 10}),
    );
    assert_eq!(page["lookup"]["provider_name"], "My bank");
    assert_eq!(page["lookup"]["provider_deleted"], false);
    assert_eq!(page["lookup"]["any_providers"], true);
    assert_eq!(page["lookup"]["isin"], "IE00BK5BQT80");
}

#[test]
fn price_update_row_has_provider_reference() {
    let (env, _) = env(FakeScripts::returning(ScriptEnd::TimedOut));
    let f = Fixture::with_price_env(env);
    let vwce = security(&f);
    let row = |f: &Fixture| f.ok("price_update_row", json!({"commodity": vwce, "date": DAY}));
    assert_eq!(row(&f)["has_provider_reference"], false);
    let id = provider(&f, "My bank");
    lookup(&f, &vwce, &id);
    assert_eq!(row(&f)["has_provider_reference"], true);
    f.ok("delete_price_provider", json!({"id": id}));
    assert_eq!(
        row(&f)["has_provider_reference"],
        true,
        "dangling still counts"
    );
}

#[test]
fn feat_price_providers_ac3_save_refuses_a_syntax_error_with_its_line() {
    let (env, _) = env(
        FakeScripts::returning(ScriptEnd::TimedOut).with_syntax_error(SyntaxError {
            line: 3,
            message: "unexpected symbol".into(),
        }),
    );
    let f = Fixture::with_price_env(env);
    let err = f
        .call(
            kuducash_app::Origin::Desktop,
            "create_price_provider",
            draft("A"),
        )
        .unwrap_err();
    assert_eq!(err.code, "price_provider.syntax");
    assert_eq!(err.params["line"], "3");
    assert_eq!(err.params["message"], "unexpected symbol");
    assert_eq!(f.ok("list_price_providers", json!({})), json!([]));
}

#[test]
fn dom_price_provider_ac1_error_codes_carry_indexes() {
    let (env, _) = env(FakeScripts::returning(ScriptEnd::TimedOut));
    let f = Fixture::with_price_env(env);
    let err = |request: Value| {
        f.call(
            kuducash_app::Origin::Desktop,
            "create_price_provider",
            request,
        )
        .unwrap_err()
    };
    let mut bad_host = draft("A");
    bad_host["allowed_hosts"] = json!(["ok.example.com", "not a host"]);
    let e = err(bad_host);
    assert_eq!(
        (e.code.as_str(), e.params["index"].as_str()),
        ("price_provider.invalid_host", "1")
    );
    let mut address = draft("A");
    address["allowed_hosts"] = json!(["10.0.0.1"]);
    assert_eq!(err(address).code, "price_provider.host_is_address");
    let mut none = draft("A");
    none["allowed_hosts"] = json!([]);
    assert_eq!(err(none).code, "price_provider.no_hosts");
    provider(&f, "Dup");
    assert_eq!(err(draft("dup")).code, "price_provider.duplicate_name");

    let vwce = security(&f);
    let lookup_err = |isin: Value, params: Value| {
        f.call(
            kuducash_app::Origin::Desktop,
            "set_price_lookup",
            json!({"commodity_id": vwce, "provider_id": null, "isin": isin, "params": params}),
        )
        .unwrap_err()
    };
    assert_eq!(
        lookup_err(json!("XX"), json!([])).code,
        "price_lookup.invalid_isin"
    );
    let e = lookup_err(
        json!(null),
        json!([{"key": "a", "value": "1"}, {"key": "a", "value": "2"}]),
    );
    assert_eq!(
        (e.code.as_str(), e.params["index"].as_str()),
        ("price_lookup.duplicate_param_key", "1")
    );
    let on_currency = f
        .call(
            kuducash_app::Origin::Desktop,
            "set_price_lookup",
            json!({"commodity_id": f.eur, "provider_id": null, "isin": "IE00BK5BQT80", "params": []}),
        )
        .unwrap_err();
    assert_eq!(on_currency.code, "price_lookup.isin_on_currency");
}

#[test]
fn providers_are_unavailable_without_a_price_environment() {
    let f = Fixture::new();
    let err = f
        .call(
            kuducash_app::Origin::Desktop,
            "create_price_provider",
            draft("A"),
        )
        .unwrap_err();
    assert_eq!(err.code, "provider.unavailable");
}

#[test]
fn feat_price_providers_ac7_fetch_price_returns_the_price_as_a_string() {
    let (env, scripts) = env(FakeScripts::returning(returned(RawPrice::Decimal(dec!(
        98.4120
    )))));
    let f = Fixture::with_price_env(env);
    let vwce = security(&f);
    let id = provider(&f, "My bank");
    lookup(&f, &vwce, &id);
    let out = fetch(&f, &vwce).unwrap();
    assert_eq!(
        out,
        json!({"kind": "fetched", "price": "98.412", "currency": "EUR", "date": DAY, "warnings": []})
    );
    assert_eq!(scripts.call_count(), 1);
}

#[test]
fn feat_price_providers_ac17_save_fetched_prices_round_trip() {
    let (env, _) = env(FakeScripts::returning(ScriptEnd::TimedOut));
    let f = Fixture::with_price_env(env);
    let vwce = security(&f);
    let gone = "00000000-0000-4000-8000-0000000000ff";
    let saved = f.ok(
        "save_fetched_prices",
        json!({"results": [
            {"commodity_id": vwce, "price": "98.412", "currency": "EUR", "date": DAY, "request_date": DAY},
            {"commodity_id": vwce, "price": "-1", "currency": "EUR", "date": DAY, "request_date": DAY},
            {"commodity_id": gone, "price": "1", "currency": "EUR", "date": DAY, "request_date": DAY},
        ]}),
    );
    assert!(saved["seq"].as_i64().is_some());
    assert_eq!(saved["saved"], 1);
    let reasons: Vec<_> = saved["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["reason"].as_str().unwrap(), s["field"].clone()))
        .collect();
    assert!(reasons.contains(&("commodity_gone", Value::Null)));
    assert!(reasons.contains(&("not_positive", json!("price"))));
    let page = f.ok(
        "price_list",
        json!({"commodity": vwce, "user_only": false, "offset": 0, "limit": 10}),
    );
    assert_eq!(page["rows"][0]["price"]["value"], "98.412");
    assert_eq!(page["rows"][0]["price"]["source"], "online");

    // Nothing valid: nothing written, no entry.
    let none = f.ok(
        "save_fetched_prices",
        json!({"results": [
            {"commodity_id": gone, "price": "1", "currency": "EUR", "date": DAY, "request_date": DAY},
        ]}),
    );
    assert_eq!(
        (none["seq"].clone(), none["saved"].clone()),
        (Value::Null, json!(0))
    );
    // The per-row reason is still reported (AC17).
    assert_eq!(none["skipped"][0]["reason"], "commodity_gone");
    assert_eq!(none["skipped"][0]["commodity_id"], gone);
}

#[test]
fn feat_price_providers_ac2_test_price_provider_returns_outcome_log_and_requests() {
    let (env, scripts) = env(FakeScripts::returning(returned(RawPrice::Text(
        "12.5".into(),
    ))));
    let f = Fixture::with_price_env(env);
    let vwce = security(&f);
    let out = test_run(&f, &vwce).unwrap();
    assert_eq!(out["outcome"]["kind"], "fetched");
    assert_eq!(out["outcome"]["price"], "12.5");
    assert_eq!(out["log"], "");
    assert_eq!(out["requests"], json!([]));
    let call = &scripts.calls()[0];
    assert_eq!(call.commodity.isin.as_deref(), Some("IE00BK5BQT80"));
    assert_eq!(
        call.commodity.params,
        [("fund_id".to_owned(), "1".to_owned())]
    );
}

fn kind(outcome: &PriceOutcome) -> Value {
    serde_json::to_value(PriceOutcomeDto::from(outcome)).unwrap()
}

#[test]
fn feat_price_providers_ac7_outcome_wire_names() {
    let date = jiff::civil::date(2026, 12, 19);
    let fetched = kind(&PriceOutcome::Fetched(FetchedPrice {
        value: dec!(98.412),
        currency: "EUR".into(),
        date,
        warnings: vec![FetchWarning::PriceIsOld { date }],
    }));
    assert_eq!(
        fetched,
        json!({"kind": "fetched", "price": "98.412", "currency": "EUR", "date": "2026-12-19",
               "warnings": [{"kind": "price_is_old", "date": "2026-12-19"}]})
    );
    assert_eq!(
        kind(&PriceOutcome::NoProvider),
        json!({"kind": "no_provider"})
    );
    assert_eq!(
        kind(&PriceOutcome::NeedsApproval),
        json!({"kind": "needs_approval"})
    );
    assert_eq!(
        kind(&PriceOutcome::InvalidRequest { date }),
        json!({"kind": "invalid_request", "date": "2026-12-19"})
    );
    assert_eq!(
        kind(&PriceOutcome::ScriptError {
            message: "boom".into(),
            line: Some(4)
        }),
        json!({"kind": "script_error", "message": "boom", "line": 4})
    );
    assert_eq!(
        kind(&PriceOutcome::ScriptError {
            message: "boom".into(),
            line: None
        }),
        json!({"kind": "script_error", "message": "boom", "line": null})
    );
    assert_eq!(
        kind(&PriceOutcome::InvalidResult {
            field: ResultField::Currency,
            reason: ResultReason::UnknownCurrency
        }),
        json!({"kind": "invalid_result", "field": "currency", "reason": "unknown_currency"})
    );
    assert_eq!(
        kind(&PriceOutcome::NetworkError {
            host: "a.example.com".into(),
            reason: "refused".into()
        }),
        json!({"kind": "network_error", "host": "a.example.com", "reason": "refused"})
    );
    assert_eq!(kind(&PriceOutcome::TimedOut), json!({"kind": "timed_out"}));
    for (limit, name) in [
        (Limit::Memory, "memory"),
        (Limit::Requests, "requests"),
        (Limit::ResponseSize, "response_size"),
    ] {
        assert_eq!(
            kind(&PriceOutcome::LimitExceeded(limit)),
            json!({"kind": "limit_exceeded", "limit": name})
        );
    }
}

#[test]
fn feat_price_providers_ac18_cancel_price_run_ends_a_test_whose_request_never_answers() {
    let (env, _) = env_with_http(
        FakeScripts::requesting("https://api.example.com/q", ScriptEnd::TimedOut),
        FakeHttp::always(FakeReply::BlockUntilCancelled),
    );
    let runs = env.clone();
    let f = Fixture::with_price_env(env);
    let vwce = security(&f);
    std::thread::scope(|scope| {
        let testing = scope.spawn(|| test_run(&f, &vwce));
        // Only the outcome is asserted: wait until the run holds its slot, then cancel.
        while runs.runs.counts("book-1") != (1, 0) {
            std::thread::yield_now();
        }
        let done = run_call(&f, "cancel_price_run", json!({"run_id": RUN})).unwrap();
        assert_eq!(done, json!({}));
        let err = testing.join().unwrap().unwrap_err();
        assert_eq!(err.code, "price_run.cancelled");
        assert_eq!(err.kind(), ErrorKind::Cancelled);
    });
    // An unknown or finished run is ignored.
    run_call(&f, "cancel_price_run", json!({"run_id": RUN})).unwrap();
}

#[test]
fn price_run_a_live_run_id_is_refused() {
    let (env, _) = env(FakeScripts::blocking());
    let runs = env.clone();
    let f = Fixture::with_price_env(env);
    let vwce = security(&f);
    let id = provider(&f, "My bank");
    lookup(&f, &vwce, &id);
    std::thread::scope(|scope| {
        let first = scope.spawn(|| fetch(&f, &vwce));
        while runs.runs.counts("book-1") != (1, 0) {
            std::thread::yield_now();
        }
        let err = fetch(&f, &vwce).unwrap_err();
        assert_eq!(err.code, "price_run.duplicate_id");
        run_call(&f, "cancel_price_run", json!({"run_id": RUN})).unwrap();
        assert_eq!(
            first.join().unwrap().unwrap_err().code,
            "price_run.cancelled"
        );
    });
}

#[test]
fn feat_price_providers_ac13_operations_listed_once() {
    let names: Vec<_> = OPERATIONS.iter().map(|o| o.name).collect();
    assert_eq!(names.len(), names.iter().collect::<HashSet<_>>().len());
    for name in ["fetch_price", "test_price_provider", "cancel_price_run"] {
        let op = OPERATIONS.iter().find(|o| o.name == name).unwrap();
        assert_eq!(op.scope, Scope::PriceRun, "{name}");
        assert!(op.web, "{name}");
    }
    for name in [
        "list_price_providers",
        "get_price_provider",
        "create_price_provider",
        "update_price_provider",
        "delete_price_provider",
        "approve_price_provider",
        "set_price_lookup",
        "save_fetched_prices",
    ] {
        let op = OPERATIONS.iter().find(|o| o.name == name).unwrap();
        assert_eq!((op.scope, op.web), (Scope::Book, true), "{name}");
    }
}
