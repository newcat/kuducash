//! Importing a bank statement on desktop (FEAT-IMPORT-BANK; sources owned by the window).

use crate::common;

use std::path::PathBuf;

use common::{Harness, call, code, ok};
use serde_json::{Value, json};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/import/statements/twelve/camt053-08.xml")
}

fn texts() -> Value {
    json!({
        "payments": "{n} payments",
        "in_statement": "{field} in the statement: {text}",
        "labels": ["Description", "Number"],
    })
}

/// A window with a plain book that has a bank account; returns the account id.
fn window_with_bank(
    h: &Harness,
    label: &str,
) -> (tauri::WebviewWindow<tauri::test::MockRuntime>, String) {
    let w = h.window(label);
    h.create_plain(&w, "Household");
    let r = ok(
        &w,
        "create_account",
        json!({"draft": {
            "name": "Checking", "class": "asset", "kind": "bank",
            "commodity": {"kind": "currency", "code": "EUR"},
            "parent": null, "placeholder": false, "hidden": false,
            "code": null, "description": null, "notes": null
        }}),
    );
    let id = r["value"]["id"].as_str().unwrap().to_owned();
    (w, id)
}

fn open_request(source: &Value, account: &str) -> Value {
    json!({"source": source["source"], "account": account, "statement": null, "keep_account": false, "texts": texts()})
}

#[test]
fn feat_import_bank_ac1_a_statement_from_a_path_opens_for_review() {
    let h = Harness::new();
    let (w, account) = window_with_bank(&h, "main");
    let src = ok(
        &w,
        "statement_source_from_path",
        json!({"path": fixture().to_str().unwrap()}),
    );
    assert_eq!(src["format"], "camt053");
    let r = ok(&w, "statement_open", open_request(&src, &account));
    assert_eq!(r["kind"], "review");
    assert_eq!(r["summary"]["lines"], 12);
    assert!(fixture().exists(), "the user's file is never touched");
}

#[test]
fn a_statement_source_needs_an_open_book() {
    let h = Harness::new();
    let w = h.window("main");
    assert_eq!(
        code(
            &w,
            "statement_source_from_path",
            json!({"path": fixture().to_str().unwrap()})
        ),
        "session.missing"
    );
}

#[test]
fn feat_import_bank_ac26_closing_the_window_forgets_its_sources() {
    let h = Harness::new();
    let (w, account) = window_with_bank(&h, "main");
    let src = ok(
        &w,
        "statement_source_from_path",
        json!({"path": fixture().to_str().unwrap()}),
    );
    h.desktop().window_closed("main");
    let (w, account2) = window_with_bank(&h, "again");
    let _ = account;
    assert_eq!(
        code(&w, "statement_open", open_request(&src, &account2)),
        "import.source_gone"
    );
    assert!(fixture().exists());
}

#[test]
fn feat_import_bank_ac26_closing_or_locking_the_book_forgets_its_sources() {
    let h = Harness::new();
    let (w, account) = window_with_bank(&h, "main");
    let src = ok(
        &w,
        "statement_source_from_path",
        json!({"path": fixture().to_str().unwrap()}),
    );
    ok(&w, "close_book", json!({}));
    assert!(call(&w, "statement_summary", json!({"source": src["source"]})).is_err());
    // The book comes back; the source does not.
    let path = h.dir.join("Household.kuducash");
    ok(
        &w,
        "open_book",
        json!({"path": path.to_str().unwrap(), "key": null, "remember": false}),
    );
    assert_eq!(
        code(&w, "statement_open", open_request(&src, &account)),
        "import.source_gone"
    );
}
