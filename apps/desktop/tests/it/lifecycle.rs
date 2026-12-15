//! Creating books, opening them in windows and migrating them on the desktop
//! (FEAT-BOOK-CREATE 2, 4, 5; UX-APP-SHELL 7).

use crate::common;

use common::{Harness, PASSPHRASE, call, code, ok};
use kuducash_app::secret::BookKey;
use kuducash_desktop::windows::PendingMigration;
use serde_json::json;
use tauri::Manager;

#[test]
fn ux_app_shell_ac23_request_open_from_open_window_makes_new_window() {
    let h = Harness::new();
    let main = h.window("main");
    h.create_plain(&main, "First");
    let start = h.window("start");
    let second = h.create_plain(&start, "Second");
    ok(&start, "close_book", json!({}));
    let out = ok(&main, "request_open", json!({"path": second}));
    assert_eq!(out["kind"], "new_window", "{out}");
    let label = out["label"].as_str().unwrap();
    assert!(label.starts_with("book-"));
    let w = h.app.get_webview_window(label).expect("the new window");
    let first = ok(&w, "window_start", json!({}));
    assert_eq!(first["pending_path"], json!(second));
    assert_eq!(
        ok(&w, "window_start", json!({}))["pending_path"],
        json!(null)
    );
}

#[test]
fn ux_app_shell_ac23_request_open_of_open_book_focuses_its_window() {
    let h = Harness::new();
    let main = h.window("main");
    let path = h.create_plain(&main, "Home");
    let other = h.window("other");
    let out = ok(&other, "request_open", json!({"path": path}));
    assert_eq!(out["kind"], "focused", "{out}");
    assert_eq!(out["label"], "main");
    assert_eq!(h.app.webview_windows().len(), 2, "no new window");
    // A window without a book opens it itself.
    let path2 = h.create_plain(&other, "Away");
    ok(&other, "close_book", json!({}));
    assert_eq!(
        ok(&other, "request_open", json!({"path": path2}))["kind"],
        "here"
    );
}

#[test]
fn feat_book_create_ac3_preview_does_not_create_files() {
    let h = Harness::new();
    let main = h.window("main");
    let folder = h.dir.to_str().unwrap();
    let out = ok(
        &main,
        "preview_book_file",
        json!({"folder": folder, "name": "Haus: 2026"}),
    );
    assert_eq!(out["file_name"], "Haus- 2026.kuducash");
    assert!(std::fs::read_dir(&h.dir).unwrap().next().is_none());
    std::fs::write(h.dir.join("Haus- 2026.kuducash"), b"x").unwrap();
    let out = ok(
        &main,
        "preview_book_file",
        json!({"folder": folder, "name": "Haus: 2026"}),
    );
    assert_eq!(out["file_name"], "Haus- 2026 (2).kuducash");
}

#[test]
fn create_book_registers_window_handle_and_remembers_when_asked() {
    let h = Harness::new();
    let main = h.window("main");
    let out = ok(
        &main,
        "create_book",
        json!({
            "folder": h.dir.to_str().unwrap(), "name": "Safe", "default_currency": "EUR",
            "protection": {"kind": "passphrase", "passphrase": PASSPHRASE}, "remember": true
        }),
    );
    assert_eq!(out["book"]["encrypted"], true);
    assert_eq!(out["recovery_key"].as_str().unwrap().len(), 69);
    assert_eq!(out["file_name"], "Safe.kuducash");
    assert_eq!(
        ok(&main, "book_overview", json!({}))["book"]["name"],
        "Safe",
        "{out}"
    );
    assert_eq!(h.keys.entries().len(), 2, "key and path entries");
    let r = call(
        &main,
        "create_book",
        json!({
            "folder": null, "name": "X", "default_currency": "EUR",
            "protection": {"kind": "none"}, "remember": false
        }),
    );
    assert_eq!(r.unwrap_err()["code"], "api.bad_request");
}

#[test]
fn window_start_returns_pending_path_once() {
    let h = Harness::new();
    let main = h.window("main");
    h.desktop()
        .set_pending_path("main", h.dir.join("A.kuducash"));
    let first = ok(&main, "window_start", json!({}));
    assert_eq!(
        first["pending_path"],
        json!(h.dir.join("A.kuducash").to_str().unwrap())
    );
    assert_eq!(
        ok(&main, "window_start", json!({}))["pending_path"],
        json!(null)
    );
}

#[test]
fn pending_migration_is_per_window_and_cancel_drops_it() {
    let h = Harness::new();
    let main = h.window("main");
    let path = h.create_plain(&main, "Old");
    ok(&main, "close_book", json!({}));
    let pending = |key: Option<BookKey>| PendingMigration {
        path: path.clone().into(),
        key,
        planned_at: "2026-12-05T14:30:00Z".parse().unwrap(),
        remember: false,
    };
    h.desktop().set_pending_migration("main", pending(None));
    let other = h.window("other");
    assert_eq!(code(&other, "migrate_book", json!({})), "session.missing");
    ok(&main, "cancel_migration", json!({}));
    assert_eq!(code(&main, "migrate_book", json!({})), "session.missing");
    h.desktop().set_pending_migration("main", pending(None));
    let out = ok(&main, "migrate_book", json!({}));
    assert_eq!(out["kind"], "opened", "{out}");
    ok(&main, "book_overview", json!({}));
}

#[test]
fn library_operations_use_the_window_book() {
    let h = Harness::new();
    let main = h.window("main");
    ok(
        &main,
        "create_book",
        json!({
            "folder": h.dir.to_str().unwrap(), "name": "Safe", "default_currency": "EUR",
            "protection": {"kind": "passphrase", "passphrase": PASSPHRASE}, "remember": false
        }),
    );
    let out = ok(&main, "rewrite_progress", json!({}));
    assert_eq!(out["phase"], json!(null));
    let other = h.window("other");
    assert_eq!(
        code(&other, "rewrite_progress", json!({})),
        "session.missing"
    );
}
