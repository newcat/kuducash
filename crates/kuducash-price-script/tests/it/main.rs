//! Integration tests of the Luau engine through the `PriceScripts` port.

mod sandbox;

use kuducash_app::price_run::fake::{FakeHttp, FakeMonotonic};
use kuducash_app::price_run::ports::{
    PriceScripts, RunCancel, ScriptCommodity, ScriptEnd, ScriptJob, ScriptRun,
};
use kuducash_domain::price_provider::{AllowedHosts, RawResult};
use kuducash_price_script::LuauScripts;

pub fn commodity() -> ScriptCommodity {
    ScriptCommodity {
        namespace: "FUND".into(),
        symbol: "VWCE".into(),
        name: "Vanguard FTSE All-World".into(),
        isin: Some("IE00BK5BQT80".into()),
        params: vec![("fund_id".into(), "12345".into())],
    }
}

/// Runs `source` once with fakes for everything outside the VM.
pub fn run(source: &str) -> ScriptRun {
    let hosts = AllowedHosts::new(vec!["api.example.com".into()]).unwrap();
    let http = FakeHttp::new();
    let clock = FakeMonotonic::new();
    let cancel = RunCancel::new();
    LuauScripts::new().run(ScriptJob {
        source,
        allowed_hosts: &hosts,
        commodity: commodity(),
        currency: "EUR".into(),
        date: "2026-12-21".parse().unwrap(),
        monotonic: &clock,
        http: &http,
        cancel: &cancel,
    })
}

/// The `RawResult` of a run that returned.
pub fn returned(source: &str) -> RawResult {
    match run(source).end {
        ScriptEnd::Returned(raw) => raw,
        other => panic!("expected a result, got {other:?}"),
    }
}

/// The message and line of a run that raised a script error.
pub fn script_error(source: &str) -> (String, Option<u32>) {
    match run(source).end {
        ScriptEnd::ScriptError { message, line } => (message, line),
        other => panic!("expected a script error, got {other:?}"),
    }
}

/// A script whose `fetch` returns `expr` as the currency, so `expr` can be inspected.
pub fn eval_text(expr: &str) -> String {
    let source = format!(
        "function fetch(commodity, request) return {{ price = \"1\", currency = {expr} }} end"
    );
    returned(&source)
        .currency
        .expect("expression gave no string")
}
