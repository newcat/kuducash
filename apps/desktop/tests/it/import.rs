//! Importing a GnuCash book on desktop (FEAT-IMPORT-GNUCASH; ADR 0012 decision 3).

use crate::common;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use common::{Harness, PASSPHRASE, call, code, ok};
use serde_json::{Value, json};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/import/gnucash")
        .join(name)
}

fn texts() -> Value {
    json!({
        "unnamed_account": "Unnamed account",
        "voided_in_gnucash": "Voided in GnuCash",
        "in_gnucash": "{field} in GnuCash: {text}",
        "labels": ["Name", "Code", "Description", "Number", "Description", "Memo ({account})", "Action ({account})"],
    })
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

struct Copied {
    _dir: tempfile::TempDir,
    folder: PathBuf,
    path: PathBuf,
}

fn copy(name: &str) -> Copied {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().canonicalize().unwrap();
    let path = folder.join(name);
    std::fs::copy(fixture(name), &path).unwrap();
    Copied {
        _dir: dir,
        folder,
        path,
    }
}

fn harness() -> (Harness, tempfile::TempDir) {
    let h = Harness::new();
    let state = tempfile::tempdir().unwrap();
    h.desktop()
        .set_import_journal(state.path().join("pending-imports"))
        .unwrap();
    (h, state)
}

fn import_request(source: &Value, folder: &Path, protection: Value, remember: bool) -> Value {
    json!({
        "source": source,
        "folder": folder.to_str().unwrap(),
        "name": "Household",
        "default_currency": "EUR",
        "protection": protection,
        "remember": remember,
        "texts": texts(),
    })
}

#[test]
fn feat_import_gnucash_ac23_source_unchanged_desktop() {
    for name in ["household.gnucash", "small-sqlite.gnucash"] {
        let (h, _state) = harness();
        let w = h.window("main");
        let file = copy(name);
        let bytes = std::fs::read(&file.path).unwrap();
        let mtime: SystemTime = std::fs::metadata(&file.path).unwrap().modified().unwrap();
        let src = ok(
            &w,
            "import_source_from_path",
            json!({"path": file.path.to_str().unwrap()}),
        );
        assert_eq!(src["file_name"], name);
        let check = ok(
            &w,
            "import_check",
            json!({"source": src["source"], "texts": texts()}),
        );
        assert_eq!(check["ready"], true, "{name}");
        let out = ok(
            &w,
            "import_gnucash",
            import_request(&src["source"], &h.dir, json!({"kind": "none"}), false),
        );
        assert_eq!(out["kind"], "done", "{name}");
        assert_eq!(std::fs::read(&file.path).unwrap(), bytes, "{name}");
        assert_eq!(
            std::fs::metadata(&file.path).unwrap().modified().unwrap(),
            mtime
        );
        assert_eq!(names(&file.folder), vec![name.to_owned()], "{name}");
        // The window shows the imported book.
        assert_eq!(
            ok(&w, "book_overview", json!({}))["book"]["name"],
            "Household"
        );
    }
}

#[test]
fn feat_import_gnucash_ac22_restart_cleans_temp() {
    // A crash leaves a temporary file listed in the journal; the next start removes it.
    let state = tempfile::tempdir().unwrap();
    let journal = state.path().join("pending-imports");
    let books = tempfile::tempdir().unwrap();
    let stray = books.path().join(".kuducash-import-crashed.tmp");
    std::fs::write(&stray, b"half a book").unwrap();
    kuducash_app::import::PendingImports::new(journal.clone())
        .begin(&stray)
        .unwrap();
    let h = Harness::new();
    assert_eq!(h.desktop().set_import_journal(journal).unwrap(), 1);
    assert!(names(books.path()).is_empty());
}

#[test]
fn feat_import_gnucash_ac25_desktop_unprotected_and_protected() {
    let (h, _state) = harness();
    let w = h.window("main");
    let file = copy("household.gnucash");
    let src = ok(
        &w,
        "import_source_from_path",
        json!({"path": file.path.to_str().unwrap()}),
    );
    let out = ok(
        &w,
        "import_gnucash",
        import_request(&src["source"], &h.dir, json!({"kind": "none"}), false),
    );
    assert_eq!(out["book"]["encrypted"], false);
    assert!(out["recovery_key"].is_null());
    assert_eq!(out["report"]["balances_checked"], 5);

    let w2 = h.window("second");
    let src = ok(
        &w2,
        "import_source_from_path",
        json!({"path": file.path.to_str().unwrap()}),
    );
    let out = ok(
        &w2,
        "import_gnucash",
        import_request(
            &src["source"],
            &h.dir,
            json!({"kind": "passphrase", "passphrase": PASSPHRASE}),
            true,
        ),
    );
    assert_eq!(out["book"]["encrypted"], true);
    assert_eq!(out["file_name"], "Household (2).kuducash");
    assert!(out["recovery_key"].is_string());
    assert_eq!(ok(&w2, "device_status", json!({}))["remembered"], true);
}

#[test]
fn a_closed_window_forgets_its_sources() {
    let (h, _state) = harness();
    let w = h.window("main");
    let file = copy("household.gnucash");
    let src = ok(
        &w,
        "import_source_from_path",
        json!({"path": file.path.to_str().unwrap()}),
    );
    h.desktop().window_closed("main");
    let w = h.window("again");
    assert_eq!(
        code(
            &w,
            "import_check",
            json!({"source": src["source"], "texts": texts()})
        ),
        "import.source_gone"
    );
    assert!(file.path.exists());
}

#[test]
fn import_window_carries_path() {
    let (h, _state) = harness();
    let w = h.window("main");
    let file = copy("household.gnucash");
    // The new window's UI asks for its start: the import flow with the dropped file.
    h.desktop()
        .set_pending_import("book-7", Some(file.path.clone()));
    let w7 = h.window("book-7");
    let start = ok(&w7, "window_start", json!({}));
    assert_eq!(start["import"], true);
    assert_eq!(start["import_path"], file.path.to_str().unwrap());
    let again = ok(&w7, "window_start", json!({}));
    assert_eq!(again["import"], false);
    let plain = ok(&w, "window_start", json!({}));
    assert_eq!(plain["import"], false);
    assert!(plain["import_path"].is_null());
    // Without dialogs (tests), choosing a file says so.
    assert_eq!(
        call(
            &w,
            "choose_import_file",
            json!({"gnucash_files": "GnuCash books", "all_files": "All files"})
        )
        .unwrap_err()["code"],
        "dialog.unavailable"
    );
}
