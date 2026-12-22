//! Price providers on the desktop (FEAT-PRICE-PROVIDERS 7; DOM-PRICE-PROVIDER 4.4): runs
//! belong to their window, and the four slots belong to the open book.

use crate::common;

use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use common::price::{DAY, Gate, env, fetch_with, returned, run_id, setup};
use common::{call, ok};
use kuducash_app::price_run::fake::FakeScripts;
use kuducash_app::price_run::ports::{HttpMethod, HttpRequest, ScriptRun};
use serde_json::json;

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
