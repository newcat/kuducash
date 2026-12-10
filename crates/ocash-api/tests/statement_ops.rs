//! The statement operations over the JSON contract (FEAT-IMPORT-BANK), through the helper
//! both transports call, with the real reader and a real CAMT.053 file.

mod common;

use std::path::PathBuf;
use std::sync::Arc;

use common::Fixture;
use ocash_api::statement::{StatementCall, statement_call, statement_source_response};
use ocash_app::Origin;
use ocash_app::statement::StatementSources;
use ocash_domain::ids::BookId;
use ocash_import_bank::BankStatementReader;
use serde_json::{Value, json};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/import/statements")
        .join(name)
}

fn texts() -> Value {
    json!({
        "payments": "{n} payments",
        "in_statement": "{field} in the statement: {text}",
        "labels": ["Description", "Number", "Memo"],
    })
}

struct Env {
    f: Fixture,
    sources: StatementSources,
}

impl Env {
    fn new() -> Env {
        Env {
            f: Fixture::new(),
            sources: StatementSources::new(Arc::new(BankStatementReader)),
        }
    }

    fn book_id(&self) -> BookId {
        let overview = self.f.ok("book_overview", json!({}));
        BookId::from_uuid(
            overview["book"]["book_id"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap(),
        )
    }

    fn account(&self, name: &str, class: &str, kind: &str) -> String {
        let r = self.f.ok(
            "create_account",
            json!({"draft": {
                "name": name, "class": class, "kind": kind,
                "commodity": {"kind": "existing", "id": self.f.eur},
                "parent": null, "placeholder": false, "hidden": false,
                "code": null, "description": null, "notes": null, "statement_ref": null
            }}),
        );
        r["value"]["id"].as_str().unwrap().to_owned()
    }

    fn source(&self, file: &str) -> String {
        statement_source_response(
            &self.sources,
            "w1",
            self.book_id(),
            fixture(file),
            file.to_owned(),
            false,
        )
        .unwrap()
        .source
    }

    fn call(&self, name: &str, request: Value) -> Result<Value, ocash_api::ApiError> {
        statement_call(
            &StatementCall {
                sources: &self.sources,
                library: &self.f.library,
                handle: &self.f.handle,
                owner: "w1",
            },
            name,
            request,
        )
    }

    fn ok(&self, name: &str, request: Value) -> Value {
        self.call(name, request)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"))
    }
}

#[test]
fn statement_ops_round_trip() {
    let e = Env::new();
    let checking = e.account("Checking", "asset", "bank");
    let groceries = e.account("Groceries", "expense", "category");
    let source = e.source("twelve/camt053-08.xml");

    let opened = e.ok(
        "statement_open",
        json!({"source": source, "account": checking, "statement": null, "keep_account": false, "texts": texts()}),
    );
    assert_eq!(opened["kind"], "review");
    assert_eq!(opened["summary"]["lines"], 12);
    assert_eq!(opened["summary"]["new"], 12);
    assert_eq!(opened["summary"]["ready"], 0);

    let page = e.ok(
        "statement_lines",
        json!({"source": source, "filter": "all", "text": "", "offset": 0, "limit": 500}),
    );
    assert_eq!(page["total"], 12);
    assert_eq!(page["counts"]["needs_category"], 12);
    let rows = page["rows"].as_array().unwrap();
    assert!(rows[0]["amount"].is_string());
    let ids: Vec<u64> = rows.iter().map(|r| r["id"].as_u64().unwrap()).collect();

    let summary = e.ok(
        "statement_set_category",
        json!({"source": source, "lines": ids, "category": groceries}),
    );
    assert_eq!(summary["ready"], 12);
    let skipped = e.ok(
        "statement_set_skipped",
        json!({"source": source, "lines": [ids[0]], "skipped": true}),
    );
    assert_eq!(skipped["ready"], 11);
    let again = e.ok("statement_summary", json!({"source": source}));
    assert_eq!(again["ready"], 11);
    let progress = e.ok("statement_progress", json!({"source": source}));
    assert_eq!(progress["phase"], "checking");

    let done = e.ok("import_bank_file", json!({"source": source}));
    assert_eq!(done["kind"], "done");
    assert_eq!(
        (
            done["added"].as_u64(),
            done["matched"].as_u64(),
            done["left"].as_u64()
        ),
        (Some(11), Some(0), Some(0))
    );

    // One undo removes them all.
    let undone =
        e.f.call(Origin::Desktop, "undo", json!({}))
            .unwrap_or_else(|err| panic!("undo: {err:?}"));
    assert_eq!(
        undone["value"]["params"]["target_key"],
        "history.import_bank_file"
    );
    assert_eq!(undone["value"]["params"]["count"], "11");

    e.ok("discard_statement_source", json!({"source": source}));
    let gone = e
        .call("statement_summary", json!({"source": source}))
        .unwrap_err();
    assert_eq!(gone.code, "import.source_gone");
}

#[test]
fn statement_errors_use_stable_codes() {
    let e = Env::new();
    let checking = e.account("Checking", "asset", "bank");
    let groceries = e.account("Groceries", "expense", "category");
    let source = e.source("twelve/camt053-08.xml");
    // A category that is the target itself.
    e.ok(
        "statement_open",
        json!({"source": source, "account": checking, "statement": null, "keep_account": false, "texts": texts()}),
    );
    let err = e
        .call(
            "statement_set_category",
            json!({"source": source, "lines": [0], "category": checking}),
        )
        .unwrap_err();
    assert_eq!(err.code, "account.invalid_target");
    // Page sizes follow NFR-PERFORMANCE-AC3.
    for limit in [0, 501] {
        let err = e
            .call(
                "statement_lines",
                json!({"source": source, "filter": "all", "text": "", "offset": 0, "limit": limit}),
            )
            .unwrap_err();
        assert_eq!(err.code, "app.page_size");
    }
    // Bad texts and ids are bad requests, not panics.
    let err = e
        .call(
            "statement_open",
            json!({"source": source, "account": "nope", "statement": null, "keep_account": false, "texts": texts()}),
        )
        .unwrap_err();
    assert_eq!(err.code, "api.bad_request");
    let bad_texts =
        json!({"payments": "no placeholder", "in_statement": "x", "labels": ["a", "b"]});
    let err = e
        .call(
            "statement_open",
            json!({"source": source, "account": groceries, "statement": null, "keep_account": false, "texts": bad_texts}),
        )
        .unwrap_err();
    assert_eq!(err.code, "api.bad_request");
    // An account that can't take statements.
    let err = e
        .call(
            "statement_open",
            json!({"source": source, "account": groceries, "statement": null, "keep_account": false, "texts": texts()}),
        )
        .unwrap_err();
    assert_eq!(err.code, "import.account_not_eligible");
    // Something that isn't a statement.
    let err = statement_source_response(
        &e.sources,
        "w1",
        e.book_id(),
        fixture("not-a-statement/statement.pdf"),
        "statement.pdf".into(),
        false,
    )
    .err()
    .expect("refused");
    assert_eq!(err.code, "import.not_a_statement");
    assert!(matches!(e.call("nope", json!({})), Err(err) if err.code == "api.unknown_operation"));
}

#[test]
fn feat_import_bank_the_statement_operations_are_listed_for_both_transports() {
    let names = [
        "statement_open",
        "statement_lines",
        "statement_summary",
        "statement_match",
        "statement_set_category",
        "statement_set_skipped",
        "statement_set_choice",
        "statement_progress",
        "cancel_statement",
        "discard_statement_source",
        "import_bank_file",
    ];
    for name in names {
        let op = ocash_api::OPERATIONS
            .iter()
            .find(|o| o.name == name)
            .unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(op.scope, ocash_api::Scope::Statement, "{name}");
        assert!(op.web, "{name} is offered in web mode");
        assert_eq!(op.list, name == "statement_lines");
    }
    for name in ["statement_source_from_path", "choose_statement_file"] {
        let op = ocash_api::OPERATIONS
            .iter()
            .find(|o| o.name == name)
            .unwrap();
        assert_eq!(op.scope, ocash_api::Scope::Desktop);
        assert!(!op.web);
    }
}
