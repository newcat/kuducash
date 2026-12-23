//! Price-run fixtures shared by the desktop tests: a book with an approved provider and a
//! lookup, and a script engine that holds its runs until released or cancelled.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use kuducash_app::price_run::fake::{FakeHttp, FakeMonotonic, FakeScripts};
use kuducash_app::price_run::ports::{ScriptEnd, ScriptRun};
use kuducash_app::price_run::{MemoryApprovals, PriceEnv, PriceRuns};
use kuducash_domain::price_provider::{RawPrice, RawResult};
use serde_json::{Value, json};
use tauri::WebviewWindow;
use tauri::test::MockRuntime;

use super::{Harness, call, ok};

pub const DAY: &str = "2026-03-01";
pub const SOURCE: &str = "function fetch() end";

pub fn env(scripts: FakeScripts) -> Arc<PriceEnv> {
    Arc::new(PriceEnv {
        scripts: Arc::new(scripts),
        http: Arc::new(FakeHttp::new()),
        approvals: Arc::new(MemoryApprovals::default()),
        runs: PriceRuns::new(4),
        monotonic: Arc::new(FakeMonotonic::new()),
    })
}

pub fn returned(price: &str) -> ScriptEnd {
    ScriptEnd::Returned(RawResult {
        price: RawPrice::Text(price.to_owned()),
        currency: Some("EUR".to_owned()),
        ..Default::default()
    })
}

pub fn run_id(n: u32) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

/// What a window needs to fetch: a security with an approved provider and a lookup.
pub struct Setup {
    pub h: Harness,
    pub path: String,
    pub vwce: String,
    pub eur: String,
}

pub fn setup(env: Arc<PriceEnv>) -> (Setup, WebviewWindow<MockRuntime>) {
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
    )["value"]["security"]["id"]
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
pub fn fetch_with(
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
    pub fn ids(&self) -> (String, String) {
        (self.vwce.clone(), self.eur.clone())
    }

    pub fn fetch(&self, w: &WebviewWindow<MockRuntime>, run: u32) -> Result<Value, Value> {
        fetch_with(w, (&self.vwce, &self.eur), run)
    }

    /// The slot the book's runs are counted under.
    pub fn slot(&self) -> String {
        self.h
            .desktop()
            .handle_of("main")
            .unwrap()
            .path
            .to_string_lossy()
            .into_owned()
    }
}

/// A script engine that records each run's start and blocks it until it is released or
/// cancelled, counting the runs alive at once.
pub struct Gate {
    pub live: AtomicUsize,
    pub max: AtomicUsize,
    pub open: Mutex<bool>,
    pub changed: Condvar,
}

impl Gate {
    pub fn new() -> Arc<Gate> {
        Arc::new(Gate {
            live: AtomicUsize::new(0),
            max: AtomicUsize::new(0),
            open: Mutex::new(false),
            changed: Condvar::new(),
        })
    }

    pub fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.changed.notify_all();
    }

    pub fn scripts(self: &Arc<Gate>, started: mpsc::Sender<()>) -> FakeScripts {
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
