//! Integration tests of the Luau engine through the `PriceScripts` port.

mod decimal;
mod example;
mod guide;
mod http;
mod json;
mod limits;
mod sandbox;

use std::sync::Arc;

use kuducash_app::price_run::fake::{FakeHttp, FakeMonotonic};
use kuducash_app::price_run::ports::{
    Monotonic, PriceScripts, RunCancel, ScriptCommodity, ScriptEnd, ScriptJob, ScriptRun,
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
    run_with(source, &["api.example.com"], &FakeHttp::new())
}

/// Runs `source` once with these allowed hosts and network.
pub fn run_with(source: &str, hosts: &[&str], http: &FakeHttp) -> ScriptRun {
    run_job(
        source,
        hosts,
        http,
        Arc::new(FakeMonotonic::new()),
        &RunCancel::new(),
    )
}

/// Runs `source` once with these allowed hosts, network, clock and cancellation flag.
pub fn run_job(
    source: &str,
    hosts: &[&str],
    http: &FakeHttp,
    clock: Arc<dyn Monotonic>,
    cancel: &RunCancel,
) -> ScriptRun {
    let hosts = AllowedHosts::new(hosts.iter().map(|h| (*h).to_owned()).collect()).unwrap();
    LuauScripts::new().run(ScriptJob {
        source,
        allowed_hosts: &hosts,
        commodity: commodity(),
        currency: "EUR".into(),
        date: "2026-12-21".parse().unwrap(),
        monotonic: clock,
        http,
        cancel,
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

/// `expr` as text, through `tostring`, for a script that may raise: the error message of
/// a failing expression comes back as `Err`.
pub fn eval(expr: &str) -> Result<String, String> {
    let source = format!(
        "function fetch(commodity, request)\n  return {{ price = \"1\", currency = tostring({expr}) }}\nend"
    );
    match run(&source).end {
        ScriptEnd::Returned(raw) => Ok(raw.currency.unwrap_or_default()),
        ScriptEnd::ScriptError { message, .. } => Err(message),
        other => panic!("unexpected end {other:?}"),
    }
}

/// The caught error message of `expr`, through `pcall`.
pub fn caught(expr: &str) -> String {
    let expr = format!(
        "(function() local ok, e = pcall(function() return {expr} end) return ok and 'no error' or e end)()"
    );
    let message = eval(&expr).unwrap();
    // Drop the `provider:LINE: ` position Luau puts before a message.
    match message.strip_prefix("provider:") {
        Some(rest) => rest
            .split_once(": ")
            .map_or(message.clone(), |(_, text)| text.to_owned()),
        None => message,
    }
}
