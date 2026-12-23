//! Price providers in web mode (FEAT-PRICE-PROVIDERS 7; DOM-PRICE-PROVIDER 4.4): the
//! operations are routed like in-process calls, a run that takes too long ends with
//! `api.timeout`, and a session that ends takes its runs with it.

use crate::common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::HeaderMap;
use common::{TestApp, config, encrypted_book, without_timestamps};
use kuducash_api::price_run::{PriceRunCall, price_run_call};
use kuducash_app::Origin;
use kuducash_app::price_run::fake::{FakeHttp, FakeMonotonic, FakeScripts};
use kuducash_app::price_run::ports::{
    HttpMethod, HttpRequest, PriceScripts, RunCancel, ScriptEnd, ScriptJob, ScriptRun, SyntaxError,
};
use kuducash_app::price_run::{MemoryApprovals, PriceEnv, PriceRuns};
use kuducash_domain::price_provider::{RawPrice, RawResult};
use serde_json::{Value, json};
use tokio::sync::Notify;

const RUN: &str = "00000000-0000-4000-8000-000000000001";
const DAY: &str = "2026-03-01";
const SOURCE: &str = "function fetch() end";

fn env(scripts: FakeScripts) -> Arc<PriceEnv> {
    Arc::new(PriceEnv {
        scripts: Arc::new(scripts),
        http: Arc::new(FakeHttp::new()),
        approvals: Arc::new(MemoryApprovals::default()),
        runs: PriceRuns::new(4),
        monotonic: Arc::new(FakeMonotonic::new()),
    })
}

fn returning_eur(price: &str) -> FakeScripts {
    FakeScripts::returning(ScriptEnd::Returned(RawResult {
        price: RawPrice::Text(price.to_owned()),
        currency: Some("EUR".to_owned()),
        ..Default::default()
    }))
}

/// A server on a fresh encrypted book, a session on it, and a security with an approved
/// provider and a lookup.
struct Web {
    app: Arc<TestApp>,
    _books: tempfile::TempDir,
    cookie: String,
    eur: String,
    vwce: String,
    provider: String,
}

async fn web(env: Arc<PriceEnv>, source: &str) -> Web {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "h.kuducash", "Household");
    let app = Arc::new(TestApp::with_price_env(config(books.path()), env));
    let cookie = app.unlock("h.kuducash", &key).await;
    let (_, _, eur) = app.accounts(&cookie).await;
    let r = app
        .call(
            &cookie,
            "create_security",
            json!({"draft": {"namespace": "XETRA", "symbol": "VWCE", "name": "Vanguard", "scale": 3}}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let vwce = r.json()["value"]["security"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = app
        .call(
            &cookie,
            "create_price_provider",
            json!({"name": "My bank", "source": source, "allowed_hosts": ["api.example.com"]}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let provider = r.json()["id"].as_str().unwrap().to_owned();
    let r = app
        .call(
            &cookie,
            "set_price_lookup",
            json!({"commodity_id": vwce, "provider_id": provider, "isin": null,
                   "params": [{"key": "fund_id", "value": "12345"}]}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    Web {
        app,
        _books: books,
        cookie,
        eur,
        vwce,
        provider,
    }
}

impl Web {
    fn fetch_body(&self, run: &str) -> Value {
        json!({"run_id": run, "commodity_id": self.vwce, "currency_id": self.eur, "date": DAY})
    }

    fn test_body(&self, run: &str) -> Value {
        json!({"run_id": run, "provider_id": null, "source": SOURCE,
               "allowed_hosts": ["api.example.com"], "commodity_id": self.vwce,
               "isin": null, "params": [{"key": "fund_id", "value": "1"}],
               "currency_id": self.eur, "date": DAY})
    }

    /// The same call, made in-process on the session's book (what the desktop does).
    async fn in_process(
        &self,
        name: &str,
        request: Value,
    ) -> Result<Value, kuducash_api::ApiError> {
        let mut headers = HeaderMap::new();
        headers.insert(
            "cookie",
            format!("kuducash_session={}", self.cookie).parse().unwrap(),
        );
        let resolved = kuducash_server::web_ops::session(&self.app.state, &headers, true)
            .await
            .unwrap();
        let library = &self.app.state.library;
        match name {
            "fetch_price" | "test_price_provider" | "cancel_price_run" => {
                let call = PriceRunCall {
                    library,
                    handle: &resolved.handle,
                    owner: "in-process",
                    slot: "in-process",
                };
                price_run_call(&call, name, request)
            }
            _ => library
                .with_session(&resolved.handle, |s| {
                    kuducash_api::call_book(s, Origin::Web, name, request)
                })
                .map_err(kuducash_api::ApiError::from)?,
        }
    }
}

#[tokio::test]
async fn feat_price_providers_ac13_parity() {
    let w = web(env(returning_eur("98.41")), SOURCE).await;
    let cases: Vec<(&str, Value)> = vec![
        ("list_price_providers", json!({})),
        ("get_price_provider", json!({"id": w.provider})),
        (
            "get_price_provider",
            json!({"id": "00000000-0000-4000-8000-0000000000ff"}),
        ),
        (
            "fetch_price",
            w.fetch_body("00000000-0000-4000-8000-0000000000a1"),
        ),
        (
            "test_price_provider",
            w.test_body("00000000-0000-4000-8000-0000000000a2"),
        ),
        (
            "cancel_price_run",
            json!({"run_id": "00000000-0000-4000-8000-0000000000a3"}),
        ),
        // Not valid requests: the same error either way.
        ("fetch_price", json!({"run_id": "nope"})),
    ];
    for (name, body) in cases {
        let over_http = w.app.call(&w.cookie, name, body.clone()).await;
        let local = w.in_process(name, body).await;
        match local {
            Ok(v) => {
                assert_eq!(over_http.status, 200, "{name}: {}", over_http.text());
                assert_eq!(over_http.json(), v, "{name}");
            }
            Err(e) => {
                assert_ne!(over_http.status, 200, "{name}");
                assert_eq!(
                    over_http.json(),
                    serde_json::to_value(&e).unwrap(),
                    "{name}"
                );
            }
        }
    }
}

#[tokio::test]
async fn feat_price_providers_ac13_every_operation_is_routed() {
    let w = web(env(returning_eur("98.41")), SOURCE).await;
    let call = |name: &'static str, body: Value| {
        let (app, cookie) = (w.app.clone(), w.cookie.clone());
        async move { app.call(&cookie, name, body).await }
    };
    let r = call(
        "update_price_provider",
        json!({"id": w.provider, "draft": {"name": "Bank", "source": SOURCE, "allowed_hosts": ["api.example.com"]}}),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let r = call("approve_price_provider", json!({"id": w.provider})).await;
    assert_eq!(r.status, 200, "{}", r.text());
    let r = call(
        "save_fetched_prices",
        json!({"results": [{"commodity_id": w.vwce, "price": "98.41", "currency": "EUR",
                            "date": DAY, "request_date": DAY}]}),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["saved"], 1);
    let r = call(
        "set_price_lookup",
        json!({"commodity_id": w.vwce, "provider_id": null, "isin": null, "params": []}),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let r = call("delete_price_provider", json!({"id": w.provider})).await;
    assert_eq!(r.status, 200, "{}", r.text());
}

/// Starts `fetch_price` on its own task, and returns once the script is running.
async fn start_blocked_fetch(
    w: &Web,
    started: &Notify,
    run: &str,
) -> tokio::task::JoinHandle<common::Reply> {
    let (app, cookie, body) = (w.app.clone(), w.cookie.clone(), w.fetch_body(run));
    let handle = tokio::spawn(async move { app.call(&cookie, "fetch_price", body).await });
    started.notified().await;
    handle
}

/// A script engine that records the run's `RunCancel`, tells the test it has started and
/// blocks until cancelled.
fn blocking_scripts(started: Arc<Notify>, seen: Arc<Mutex<Vec<RunCancel>>>) -> FakeScripts {
    FakeScripts::new(move |job| {
        seen.lock().unwrap().push(job.cancel.clone());
        started.notify_one();
        while !job.cancel.wait(Duration::from_secs(3600)) {}
        ScriptRun::ended(ScriptEnd::Cancelled)
    })
}

#[tokio::test(start_paused = true)]
async fn dom_price_provider_ac13_run_timeout_45s() {
    let (started, seen) = (Arc::new(Notify::new()), Arc::new(Mutex::new(Vec::new())));
    let w = web(env(blocking_scripts(started.clone(), seen.clone())), SOURCE).await;
    let run = start_blocked_fetch(&w, &started, RUN).await;

    tokio::time::advance(Duration::from_secs(44)).await;
    tokio::task::yield_now().await;
    assert!(!run.is_finished(), "not before 45 s");
    assert!(!seen.lock().unwrap()[0].is_cancelled());

    tokio::time::advance(Duration::from_secs(1)).await;
    let reply = run.await.unwrap();
    assert_eq!(reply.status, 503, "{}", reply.text());
    assert_eq!(reply.code(), "api.timeout");
    assert!(
        seen.lock().unwrap()[0].is_cancelled(),
        "the run is cancelled"
    );
}

#[tokio::test]
async fn dom_price_provider_ac13_session_end_cancels_runs() {
    let (started, seen) = (Arc::new(Notify::new()), Arc::new(Mutex::new(Vec::new())));
    let w = web(env(blocking_scripts(started.clone(), seen.clone())), SOURCE).await;
    let run = start_blocked_fetch(&w, &started, RUN).await;

    let locked = w.app.call(&w.cookie, "lock", json!({})).await;
    assert_eq!(locked.status, 200, "{}", locked.text());
    let reply = run.await.unwrap();
    assert_eq!(reply.status, 409, "{}", reply.text());
    assert_eq!(reply.code(), "price_run.cancelled");
    assert!(seen.lock().unwrap()[0].is_cancelled());
}

#[tokio::test]
async fn dom_price_provider_ac13_runs_are_background() {
    let w = web(env(returning_eur("98.41")), SOURCE).await;
    let left = |app: &TestApp, cookie: String| {
        let app = app.router();
        async move {
            let r = common::api_request("session_status")
                .header("cookie", format!("kuducash_session={cookie}"));
            let resp =
                tower::ServiceExt::oneshot(app, r.body(axum::body::Body::from("{}")).unwrap())
                    .await
                    .unwrap();
            let bytes = http_body_util::BodyExt::collect(resp.into_body())
                .await
                .unwrap()
                .to_bytes();
            serde_json::from_slice::<Value>(&bytes).unwrap()["idle_seconds_left"]
                .as_u64()
                .unwrap()
        }
    };
    w.app.clock.advance(jiff::SignedDuration::from_mins(10));
    let before = left(&w.app, w.cookie.clone()).await;
    assert_eq!(before, 300);
    let fetched = w
        .app
        .api_with(
            "fetch_price",
            w.fetch_body(RUN),
            &[
                ("cookie", &format!("kuducash_session={}", w.cookie)),
                ("x-kuducash-background", "1"),
            ],
        )
        .await;
    assert_eq!(fetched.status, 200, "{}", fetched.text());
    assert_eq!(fetched.json()["kind"], "fetched");
    assert_eq!(left(&w.app, w.cookie.clone()).await, before);
}

/// An engine whose syntax errors quote the script, as the real one's can.
struct QuotingSyntaxErrors(FakeScripts);

impl PriceScripts for QuotingSyntaxErrors {
    fn check_syntax(&self, source: &str) -> Result<(), SyntaxError> {
        if source.contains("-- BAD") {
            return Err(SyntaxError {
                line: 2,
                message: "unexpected symbol near SOURCE_MARKER_7f3a".to_owned(),
            });
        }
        Ok(())
    }

    fn run(&self, job: ScriptJob<'_>) -> ScriptRun {
        self.0.run(job)
    }
}

#[tokio::test]
async fn dom_price_provider_ac13_log_scan() {
    let capture = common::capture();
    let source = "-- SOURCE_MARKER_7f3a\nfunction fetch() return 98.41 end";
    let scripts = FakeScripts::new(|job| {
        let request = HttpRequest {
            method: HttpMethod::Get,
            url: "https://api.example.com/q?token=abc".to_owned(),
            host: "api.example.com".to_owned(),
            headers: Vec::new(),
            body: None,
        };
        let _ = job.http.send(&request, Duration::from_secs(10), job.cancel);
        ScriptRun {
            end: ScriptEnd::Returned(RawResult {
                price: RawPrice::Text("98.41".to_owned()),
                currency: Some("EUR".to_owned()),
                ..Default::default()
            }),
            log: "secret".to_owned(),
            requests: Vec::new(),
        }
    });
    let env = Arc::new(PriceEnv {
        scripts: Arc::new(QuotingSyntaxErrors(scripts)),
        http: Arc::new(FakeHttp::new()),
        approvals: Arc::new(MemoryApprovals::default()),
        runs: PriceRuns::new(4),
        monotonic: Arc::new(FakeMonotonic::new()),
    });
    let w = web(env, source).await;
    // The syntax error quotes the script; it is an answer, not a log line.
    let bad = w
        .app
        .call(
            &w.cookie,
            "create_price_provider",
            json!({"name": "Bad", "source": format!("{source}\n-- BAD"), "allowed_hosts": ["api.example.com"]}),
        )
        .await;
    assert_eq!(bad.code(), "price_provider.syntax", "{}", bad.text());
    assert!(bad.text().contains("SOURCE_MARKER_7f3a"));
    let fetched = w
        .app
        .call(&w.cookie, "fetch_price", w.fetch_body(RUN))
        .await;
    assert_eq!(fetched.json()["kind"], "fetched", "{}", fetched.text());
    let tested = w
        .app
        .call(
            &w.cookie,
            "test_price_provider",
            w.test_body("00000000-0000-4000-8000-000000000002"),
        )
        .await;
    assert_eq!(tested.status, 200, "{}", tested.text());

    let logs = without_timestamps(&capture.logs());
    assert!(logs.contains("\"op\":\"fetch_price\""), "capture works");
    for secret in [
        "SOURCE_MARKER_7f3a",
        "secret",
        "token=abc",
        "api.example.com",
        "98.41",
    ] {
        assert!(!logs.contains(secret), "the logs contain {secret:?}");
    }
}

#[tokio::test]
async fn dom_price_provider_ac13_a_panicking_engine_ends_only_its_run() {
    let w = web(env(FakeScripts::new(|_| panic!("engine bug"))), SOURCE).await;
    let r = w
        .app
        .call(&w.cookie, "fetch_price", w.fetch_body(RUN))
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["kind"], "script_error", "{}", r.text());
    // The session and the server carry on.
    let again = w
        .app
        .call(&w.cookie, "list_price_providers", json!({}))
        .await;
    assert_eq!(again.status, 200, "{}", again.text());
}
