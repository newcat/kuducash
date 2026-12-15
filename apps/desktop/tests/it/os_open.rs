//! Opening books from the OS: file association, double-click, later launches
//! (FEAT-BOOK-CREATE 4.4–4.5).

use crate::common;

use std::path::PathBuf;

use common::{Harness, ok};
use kuducash_desktop::os_open::{
    OsOpen, exit_when_last_window_closes, open_from_os, paths_from_args,
};
use serde_json::json;
use tauri::Manager;

#[test]
fn feat_book_create_ac13_paths_from_args_takes_kuducash_files_only() {
    let args: Vec<String> = [
        "/usr/bin/kuducash-desktop",
        "/b/Home.kuducash",
        "--flag",
        "/b/notes.txt",
        "C:\\b\\Work.KUDUCASH",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    assert_eq!(
        paths_from_args(&args),
        vec![
            PathBuf::from("/b/Home.kuducash"),
            PathBuf::from("C:\\b\\Work.KUDUCASH")
        ]
    );
}

#[test]
fn feat_book_create_ac13_os_open_of_open_book_focuses_it() {
    let h = Harness::new();
    let main = h.window("main");
    let path = h.create_plain(&main, "Home");
    assert_eq!(
        open_from_os(h.app.handle(), path.clone().into()),
        OsOpen::Focused("main".into())
    );
    assert_eq!(h.app.webview_windows().len(), 1);
    // Another book while every window has one: a new window.
    let start = h.window("start");
    let other = h.create_plain(&start, "Other");
    ok(&start, "close_book", json!({}));
    // `start` shows the start screen now: it gets the book.
    assert_eq!(
        open_from_os(h.app.handle(), other.clone().into()),
        OsOpen::Pending("start".into())
    );
    let third = h.dir.join("Third.kuducash");
    std::fs::copy(&other, &third).unwrap();
    ok(
        &start,
        "open_book",
        json!({"path": other, "key": null, "remember": false}),
    );
    match open_from_os(h.app.handle(), third.clone()) {
        OsOpen::NewWindow(label) => {
            let w = h.app.get_webview_window(&label).unwrap();
            assert_eq!(
                ok(&w, "window_start", json!({}))["pending_path"],
                json!(third.to_str().unwrap())
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn feat_book_create_ac20_last_window_close_quits_except_on_macos() {
    assert!(!exit_when_last_window_closes("macos"));
    assert!(exit_when_last_window_closes("windows"));
    assert!(exit_when_last_window_closes("linux"));
}
