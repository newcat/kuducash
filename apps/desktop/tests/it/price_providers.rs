//! Price providers on the desktop (FEAT-PRICE-PROVIDERS 7; DOM-PRICE-PROVIDER 4.4): runs
//! belong to their window, and the four slots belong to the open book.

use crate::common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use common::{Harness, call, ok};
use kuducash_app::price_run::fake::{FakeHttp, FakeMonotonic, FakeScripts};
use kuducash_app::price_run::ports::{HttpMethod, HttpRequest, ScriptEnd, ScriptRun};
use kuducash_app::price_run::{MemoryApprovals, PriceEnv, PriceRuns};
use kuducash_domain::price_provider::{RawPrice, RawResult};
use serde_json::{Value, json};
use tauri::WebviewWindow;
use tauri::test::MockRuntime;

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

fn returned(price: &str) -> ScriptEnd {
    ScriptEnd::Returned(RawResult {
        price: RawPrice::Text(price.to_owned()),
        currency: Some("EUR".to_owned()),
        ..Default::default()
    })
}

fn run_id(n: u32) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

/// What a window needs to fetch: a security with an approved provider and a lookup.
struct Setup {
    h: Harness,
    path: String,
    vwce: String,
    eur: String,
}

fn setup(env: Arc<PriceEnv>) -> (Setup, WebviewWindow<MockRuntime>) {
    let h = Harness::with_price_env(env);
    let w = h.window("main");
    let path = h.create_plain(&w, "Household");
    let eur = ok(
        &w,
        "create_account",
        json!({"draft": {
            "name": "Checking", "class": "asset", "kind": "bank",
            "commodity": {"kind": "currency", "code": "EUR"},
            "parent": null, "placeholder": false, "hidden": false,
            "code": null, "description": null, "notes": null
        }}),
    )["value"]["commodity"]
        .as_str()
        .unwrap()
        .to_owned();
    let vwce = ok(
        &w,
        "create_security",
        json!({"draft": {"namespace": "XETRA", "symbol": "VWCE", "name": "Vanguard", "scale": 3}}),
    )["value"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let provider = ok(
        &w,
        "create_price_provider",
        json!({"name": "My bank", "source": SOURCE, "allowed_hosts": ["api.example.com"]}),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &w,
        "set_price_lookup",
        json!({"commodity_id": vwce, "provider_id": provider, "isin": null,
               "params": [{"key": "fund_id", "value": "12345"}]}),
    );
    (Setup { h, path, vwce, eur }, w)
}

/// A `fetch_price` call on window `w`; the harness itself can't move between threads, so
/// the ids are passed on.
fn fetch_with(
    w: &WebviewWindow<MockRuntime>,
    (vwce, eur): (&str, &str),
    run: u32,
) -> Result<Value, Value> {
    call(
        w,
        "fetch_price",
        json!({"run_id": run_id(run), "commodity_id": vwce, "currency_id": eur, "date": DAY}),
    )
}

impl Setup {
    fn ids(&self) -> (String, String) {
        (self.vwce.clone(), self.eur.clone())
    }

    fn fetch(&self, w: &WebviewWindow<MockRuntime>, run: u32) -> Result<Value, Value> {
        fetch_with(w, (&self.vwce, &self.eur), run)
    }

    /// The slot the book's runs are counted under.
    fn slot(&self) -> String {
        self.h
            .desktop()
            .handle_of("main")
            .unwrap()
            .path
            .to_string_lossy()
            .into_owned()
    }
}

#[test]
fn feat_price_providers_ac13_fetch_price_through_ipc() {
    let (s, w) = setup(env(FakeScripts::returning(returned("98.412"))));
    let out = s.fetch(&w, 1).unwrap();
    assert_eq!(out["kind"], "fetched", "{out}");
    assert_eq!(out["price"], "98.412");
    // A cancel for a run that is over is harmless.
    ok(&w, "cancel_price_run", json!({"run_id": run_id(1)}));
    // A window without a book has no runs.
    let bare = s.h.window("bare");
    assert_eq!(
        call(&bare, "list_price_providers", json!({})).unwrap_err()["code"],
        "session.missing"
    );
    assert_eq!(s.fetch(&bare, 2).unwrap_err()["code"], "session.missing");
}

/// A script engine that records each run's start and blocks it until it is released or
/// cancelled, counting the runs alive at once.
struct Gate {
    live: AtomicUsize,
    max: AtomicUsize,
    open: Mutex<bool>,
    changed: Condvar,
}

impl Gate {
    fn new() -> Arc<Gate> {
        Arc::new(Gate {
            live: AtomicUsize::new(0),
            max: AtomicUsize::new(0),
            open: Mutex::new(false),
            changed: Condvar::new(),
        })
    }

    fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.changed.notify_all();
    }

    fn scripts(self: &Arc<Gate>, started: mpsc::Sender<()>) -> FakeScripts {
        let gate = self.clone();
        let started = Mutex::new(started);
        FakeScripts::new(move |job| {
            let now = gate.live.fetch_add(1, Ordering::SeqCst) + 1;
            gate.max.fetch_max(now, Ordering::SeqCst);
            let _ = started.lock().unwrap().send(());
            let mut open = gate.open.lock().unwrap();
            while !*open && !job.cancel.is_cancelled() {
                open = gate
                    .changed
                    .wait_timeout(open, Duration::from_millis(5))
                    .unwrap()
                    .0;
            }
            drop(open);
            gate.live.fetch_sub(1, Ordering::SeqCst);
            if job.cancel.is_cancelled() {
                return ScriptRun::ended(ScriptEnd::Cancelled);
            }
            ScriptRun::ended(returned("1"))
        })
    }
}

#[test]
fn dom_price_provider_ac13_closing_window_cancels_its_runs() {
    let gate = Gate::new();
    let (started, running) = mpsc::channel();
    let (s, w) = setup(env(gate.scripts(started)));
    std::thread::scope(|scope| {
        let (ids, w2) = (s.ids(), w.clone());
        let run = scope.spawn(move || fetch_with(&w2, (&ids.0, &ids.1), 1));
        running.recv().unwrap();
        s.h.desktop().window_closed("main");
        let err = run.join().unwrap().unwrap_err();
        assert_eq!(err["code"], "price_run.cancelled");
    });
    assert_eq!(gate.live.load(Ordering::SeqCst), 0);
}

#[test]
fn dom_price_provider_ac13_closing_the_book_in_one_window_cancels_only_its_runs() {
    let gate = Gate::new();
    let (started, running) = mpsc::channel();
    let (s, w1) = setup(env(gate.scripts(started)));
    let w2 = s.h.window("second");
    ok(
        &w2,
        "open_book",
        json!({"path": s.path, "key": null, "remember": false}),
    );
    std::thread::scope(|scope| {
        let (ids, a, b) = (s.ids(), w1.clone(), w2.clone());
        let ids2 = ids.clone();
        let first = scope.spawn(move || fetch_with(&a, (&ids.0, &ids.1), 1));
        let second = scope.spawn(move || fetch_with(&b, (&ids2.0, &ids2.1), 2));
        running.recv().unwrap();
        running.recv().unwrap();
        ok(&w1, "close_book", json!({}));
        assert_eq!(
            first.join().unwrap().unwrap_err()["code"],
            "price_run.cancelled"
        );
        // The other window's run is still going.
        assert!(s.h.desktop().library.is_open(std::path::Path::new(&s.path)));
        gate.release();
        assert_eq!(second.join().unwrap().unwrap()["kind"], "fetched");
    });
}

#[test]
fn dom_price_provider_ac13_two_windows_share_four_slots_per_book() {
    let gate = Gate::new();
    let (started, running) = mpsc::channel();
    let environment = env(gate.scripts(started));
    let (s, w1) = setup(environment.clone());
    let w2 = s.h.window("second");
    ok(
        &w2,
        "open_book",
        json!({"path": s.path, "key": null, "remember": false}),
    );
    let slot = s.slot();
    std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6_u32)
            .map(|n| {
                let w = if n % 2 == 0 { w1.clone() } else { w2.clone() };
                let ids = s.ids();
                scope.spawn(move || fetch_with(&w, (&ids.0, &ids.1), n + 1))
            })
            .collect();
        for _ in 0..4 {
            running.recv().unwrap();
        }
        // Two wait their turn; no fifth script starts.
        while environment.runs.counts(&slot) != (4, 2) {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(running.try_recv().is_err());
        gate.release();
        for run in runs {
            assert_eq!(run.join().unwrap().unwrap()["kind"], "fetched");
        }
    });
    assert_eq!(gate.max.load(Ordering::SeqCst), 4);
    assert_eq!(environment.runs.counts(&slot), (0, 0));
}

#[test]
fn dom_price_provider_ac13_desktop_log() {
    let logs = tempfile::tempdir().unwrap();
    kuducash_desktop::logging::init(logs.path());
    tracing::info!(code = "test.marker", "the capture works");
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
            end: returned("98.41"),
            log: "secret".to_owned(),
            requests: Vec::new(),
        }
    });
    let (s, w) = setup(env(scripts));
    ok(
        &w,
        "update_price_provider",
        json!({"id": ok(&w, "list_price_providers", json!({}))[0]["id"],
               "draft": {"name": "My bank", "source": source, "allowed_hosts": ["api.example.com"]}}),
    );
    assert_eq!(s.fetch(&w, 1).unwrap()["kind"], "fetched");
    ok(
        &w,
        "test_price_provider",
        json!({"run_id": run_id(2), "provider_id": null, "source": source,
               "allowed_hosts": ["api.example.com"], "commodity_id": s.vwce,
               "isin": null, "params": [], "currency_id": s.eur, "date": DAY}),
    );
    // A syntax error quotes the script in its answer, never in the log.
    drop(call(
        &w,
        "create_price_provider",
        json!({"name": "Bad", "source": "function (", "allowed_hosts": []}),
    ));

    let log = std::fs::read_to_string(logs.path().join("kuducash.log")).unwrap();
    assert!(log.contains("test.marker"), "the capture works: {log}");
    for secret in [
        "SOURCE_MARKER_7f3a",
        "secret",
        "token=abc",
        "api.example.com",
        "98.41",
        "function (",
    ] {
        assert!(!log.contains(secret), "the log contains {secret:?}");
    }
}

#[test]
fn dom_price_provider_ac13_a_panicking_engine_ends_only_its_run() {
    let (s, w) = setup(env(FakeScripts::new(|_| panic!("engine bug"))));
    let out = s.fetch(&w, 1).unwrap();
    assert_eq!(out["kind"], "script_error", "{out}");
    // The window carries on.
    ok(&w, "list_price_providers", json!({}));
}
