//! The `api` command on a Tauri runtime with a single worker thread (DOM-PRICE-PROVIDER
//! 4.4; final review I2). A price run blocks for up to 30 s, waiting for one of the four
//! slots or running its script, so it must not hold the runtime's workers: a cancel, or
//! any other call, has to get through while runs hold and wait for every slot.
//!
//! This is its own test binary because Tauri's runtime is set once per process.

#[path = "it/common/mod.rs"]
mod common;

use std::sync::mpsc;
use std::time::Duration;

use common::ok;
use common::price::{Gate, env, fetch_with, run_id, setup};
use serde_json::json;

#[test]
fn dom_price_provider_ac13_cancel_gets_through_while_runs_hold_and_wait_for_slots() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    tauri::async_runtime::set(runtime.handle().clone());

    let gate = Gate::new();
    let (started, running) = mpsc::channel();
    let environment = env(gate.scripts(started));
    let (s, w) = setup(environment.clone());
    let slot = s.slot();
    let (vwce, eur) = s.ids();

    // The scenario runs on its own thread: if the runs held the only worker, it would
    // never finish, and the guard below fails the test instead of hanging it.
    let (done, finished) = mpsc::channel();
    let runs_ = environment.clone();
    std::thread::spawn(move || {
        let runs: Vec<_> = (1..=6_u32)
            .map(|n| {
                let (w, vwce, eur) = (w.clone(), vwce.clone(), eur.clone());
                std::thread::spawn(move || fetch_with(&w, (&vwce, &eur), n))
            })
            .collect();
        for _ in 0..4 {
            running.recv().unwrap();
        }
        // Four run their scripts and two wait for a slot.
        while runs_.runs.counts(&slot) != (4, 2) {
            std::thread::sleep(Duration::from_millis(1));
        }
        for n in 1..=6 {
            ok(&w, "cancel_price_run", json!({"run_id": run_id(n)}));
        }
        let codes: Vec<String> = runs
            .into_iter()
            .map(|run| run.join().unwrap().unwrap_err()["code"].to_string())
            .collect();
        done.send(codes).unwrap();
    });
    let codes = finished
        .recv_timeout(Duration::from_secs(60))
        .unwrap_or_else(|_| {
            // Let the held runs end, so that the runtime can shut down after the failure.
            gate.release();
            panic!("the runs held the runtime's only worker, so the cancels never ran")
        });
    assert_eq!(codes, vec!["\"price_run.cancelled\""; 6]);
    assert_eq!(gate.max.load(std::sync::atomic::Ordering::SeqCst), 4);
    assert_eq!(environment.runs.counts(&s.slot()), (0, 0));
}
