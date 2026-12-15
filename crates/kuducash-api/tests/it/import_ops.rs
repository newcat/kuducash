//! The import operations over the JSON contract (FEAT-IMPORT-GNUCASH; ADR 0012), through
//! the helper both transports call.

use std::path::PathBuf;
use std::sync::Arc;

use kuducash_api::import::{ImportCall, ImportOutcome, import_lifecycle_call, source_response};
use kuducash_app::import::{ImportSources, PendingImports};
use kuducash_app::library::Library;
use kuducash_app::{Origin, RandomIds, SystemClock};
use kuducash_storage_sqlite::SqliteBookFiles;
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

struct Env {
    files: tempfile::TempDir,
    books: tempfile::TempDir,
    _state: tempfile::TempDir,
    sources: ImportSources,
    library: Library<SqliteBookFiles>,
    pending: PendingImports,
}

impl Env {
    fn new() -> Env {
        let state = tempfile::tempdir().unwrap();
        let pending = PendingImports::new(state.path().join("pending"));
        Env {
            files: tempfile::tempdir().unwrap(),
            books: tempfile::tempdir().unwrap(),
            _state: state,
            sources: ImportSources::new(Arc::new(kuducash_import_gnucash::GnucashReader)),
            library: Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds)),
            pending,
        }
    }

    fn call(&self, web: bool) -> ImportCall<'_, SqliteBookFiles> {
        ImportCall {
            sources: &self.sources,
            library: &self.library,
            pending: Some(&self.pending),
            owner: "w1",
            books_folder: web.then(|| self.books.path()),
            protection_required: web,
        }
    }

    /// Copies a fixture and registers it; returns the source token and the copy.
    fn source(&self, name: &str) -> (String, PathBuf) {
        let copy = self.files.path().join(name);
        std::fs::copy(fixture(name), &copy).unwrap();
        let dto =
            source_response(&self.sources, "w1", copy.clone(), name.to_owned(), false).unwrap();
        (dto.source, copy)
    }

    fn ok(&self, name: &str, request: Value) -> Value {
        match import_lifecycle_call(&self.call(false), name, request) {
            Ok(ImportOutcome::Response(v)) => v,
            Ok(ImportOutcome::Imported { .. }) => panic!("{name}: unexpected import"),
            Err(e) => panic!("{name}: {}", e.code),
        }
    }

    fn err(&self, web: bool, name: &str, request: Value) -> String {
        match import_lifecycle_call(&self.call(web), name, request) {
            Err(e) => e.code,
            Ok(_) => panic!("{name}: expected an error"),
        }
    }

    fn books_files(&self) -> Vec<String> {
        std::fs::read_dir(self.books.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn import_request(&self, source: &str) -> Value {
        json!({
            "source": source,
            "folder": self.books.path().to_str().unwrap(),
            "name": "Household",
            "default_currency": "EUR",
            "protection": {"kind": "none"},
            "remember": false,
            "texts": texts(),
        })
    }
}

#[test]
fn check_items_progress_and_import_round_trip() {
    let env = Env::new();
    let (source, _) = env.source("household.gnucash");
    let check = env.ok("import_check", json!({"source": source, "texts": texts()}));
    assert_eq!(check["ready"], true);
    assert_eq!(check["report"]["format"], "gnucash_xml_compressed");
    assert_eq!(check["report"]["counts"]["transactions"], 4);
    assert_eq!(check["report"]["counts"]["first_date"], "2024-01-25");
    assert_eq!(check["report"]["suggested_name"], "household");

    let items = env.ok(
        "import_items",
        json!({"source": source, "list": "adjustments", "offset": 0, "limit": 100}),
    );
    assert!(items["total"].is_u64());
    let progress = env.ok("import_progress", json!({"source": source}));
    assert_eq!(progress["phase"], "checking");

    let outcome = import_lifecycle_call(
        &env.call(false),
        "import_gnucash",
        env.import_request(&source),
    )
    .unwrap();
    let ImportOutcome::Imported {
        created,
        report,
        remember,
    } = outcome
    else {
        panic!("expected an import")
    };
    assert!(!remember);
    assert_eq!(created.file_name, "Household.kuducash");
    assert_eq!(report.counts.transactions, 4);
    let seq = env
        .library
        .with_session(&created.handle, |s| {
            let rows = kuducash_api::call_book(
                s,
                Origin::Desktop,
                "history",
                json!({"before_seq": null, "limit": 10, "filter": {}}),
            );
            rows.unwrap()
        })
        .unwrap();
    let import_row = &seq.as_array().unwrap()[0];
    assert_eq!(import_row["command"], "import_gnucash");
    assert_eq!(import_row["has_details"], true);
    let details = env
        .library
        .with_session(&created.handle, |s| {
            kuducash_api::call_book(
                s,
                Origin::Desktop,
                "history_entry_details",
                json!({"seq": import_row["seq"]}),
            )
            .unwrap()
        })
        .unwrap();
    assert_eq!(details["counts"]["transactions"], 4);
    assert_eq!(details["balances_checked"], 5);
    assert!(details["imported_at"].is_string());
}

#[test]
fn feat_import_gnucash_ac29_file_changed_before_import_is_blocked() {
    let env = Env::new();
    let (source, copy) = env.source("household.gnucash");
    assert_eq!(
        env.ok("import_check", json!({"source": source, "texts": texts()}))["ready"],
        true
    );
    std::fs::copy(fixture("unbalanced.gnucash"), &copy).unwrap();
    let out = env.ok("import_gnucash", env.import_request(&source));
    assert_eq!(out["kind"], "blocked");
    assert_eq!(out["check"]["ready"], false);
    assert_eq!(
        out["check"]["counts_by_kind"],
        json!([{"kind": "unbalanced", "count": 1}])
    );
    assert!(env.books_files().is_empty());
    // Decimals travel as strings.
    let items = env.ok(
        "import_items",
        json!({"source": source, "list": "problems", "offset": 0, "limit": 10}),
    );
    let problem = &items["items"][0];
    assert_eq!(problem["type"], "problem");
    assert_eq!(problem["problem"]["off"]["amount"], "0.50");
    assert_eq!(problem["problem"]["off"]["commodity"], "EUR");
}

#[test]
fn web_mode_requires_protection_and_its_own_folder() {
    let env = Env::new();
    let (source, _) = env.source("household.gnucash");
    let mut req = env.import_request(&source);
    assert_eq!(
        env.err(true, "import_gnucash", req.clone()),
        "api.bad_request"
    );
    req.as_object_mut()
        .unwrap()
        .insert("folder".into(), Value::Null);
    assert_eq!(
        env.err(true, "import_gnucash", req),
        "book.protection_required"
    );
}

#[test]
fn cancel_and_discard() {
    let env = Env::new();
    let (source, copy) = env.source("household.gnucash");
    env.ok("cancel_import", json!({"source": source}));
    env.ok("discard_import_source", json!({"source": source}));
    assert!(copy.exists(), "a chosen file is never deleted");
    assert_eq!(
        env.err(
            false,
            "import_check",
            json!({"source": source, "texts": texts()})
        ),
        "import.source_gone"
    );
    assert_eq!(
        env.err(
            false,
            "import_items",
            json!({"source": source, "list": "problems", "offset": 0, "limit": 0})
        ),
        "app.page_size"
    );
    assert_eq!(
        env.err(
            false,
            "import_items",
            json!({"source": source, "list": "problems", "offset": 0, "limit": 501})
        ),
        "app.page_size"
    );
}

#[test]
fn bad_texts_are_refused() {
    let env = Env::new();
    let (source, _) = env.source("household.gnucash");
    let mut t = texts();
    t["labels"] = json!(["only one"]);
    assert_eq!(
        env.err(false, "import_check", json!({"source": source, "texts": t})),
        "api.bad_request"
    );
}
