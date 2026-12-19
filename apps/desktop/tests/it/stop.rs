//! Stopping the app closes every open book (DOM-BOOK rule 23). The grace period is either
//! never reached or zero, so nothing here depends on time (NFR-PERFORMANCE 4.1).

use std::sync::{Arc, Barrier};

use crate::common;

use common::Harness;
use kuducash_desktop::stop::{GRACE, close_books};
use kuducash_desktop::windows::Desktop;
use tauri::Manager;

#[test]
fn dom_book_rule_23_exit_closes_every_open_book() {
    let h = Harness::new();
    let first = h.create_plain(&h.window("main"), "First");
    let second = h.create_plain(&h.window("second"), "Second");
    assert!(h.desktop().library.is_open(first.as_ref()));

    assert!(close_books(h.app.handle(), GRACE));
    for path in [&first, &second] {
        assert!(!h.desktop().library.is_open(path.as_ref()));
        assert!(
            !std::path::Path::new(&format!("{path}-wal")).exists(),
            "{path}"
        );
    }
}

#[test]
fn a_command_running_past_the_grace_period_keeps_its_book_open() {
    let h = Harness::new();
    let path = h.create_plain(&h.window("main"), "First");
    let handle = match h.desktop().library.open(path.as_ref(), None).unwrap() {
        kuducash_app::open::OpenOutcome::Opened(handle) => handle,
        other => panic!("expected the open book, got {other:?}"),
    };
    let (started, finish) = (Arc::new(Barrier::new(2)), Arc::new(Barrier::new(2)));
    let command = {
        let (app, started, finish) = (h.app.handle().clone(), started.clone(), finish.clone());
        std::thread::spawn(move || {
            app.state::<Desktop>().library.with_session(&handle, |_| {
                started.wait();
                finish.wait();
            })
        })
    };
    started.wait();
    assert!(!close_books(h.app.handle(), std::time::Duration::ZERO));
    assert!(
        std::path::Path::new(&format!("{path}-wal")).exists(),
        "not closed"
    );
    finish.wait();
    command.join().unwrap().unwrap();
}
