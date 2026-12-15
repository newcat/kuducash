//! The statement operations over the JSON contract (FEAT-IMPORT-BANK), through the helper
//! both transports call, with the real reader and a real CAMT.053 file.

use crate::common;

use std::path::PathBuf;
use std::sync::Arc;

use common::Fixture;
use kuducash_api::statement::{StatementCall, statement_call, statement_source_response};
use kuducash_app::Origin;
use kuducash_app::statement::StatementSources;
use kuducash_domain::ids::BookId;
use kuducash_import_bank::BankStatementReader;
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
        "labels": ["Description", "Number"],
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

    fn call(&self, name: &str, request: Value) -> Result<Value, kuducash_api::ApiError> {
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

/// A past Checking-Groceries transaction that the New lines of the fixture resemble.
#[test]
fn accept_suggestions_over_both_transports() {
    let e = Env::new();
    let checking = e.account("Checking", "asset", "bank");
    let groceries = e.account("Groceries", "expense", "category");
    let source = e.source("twelve/camt053-08.xml");
    e.ok(
        "statement_open",
        json!({"source": source, "account": checking, "statement": null, "keep_account": false, "texts": texts()}),
    );
    // Nothing to learn from yet: no line carries a suggestion, and accepting changes nothing.
    let page = e.ok(
        "statement_lines",
        json!({"source": source, "filter": "suggested", "text": "", "offset": 0, "limit": 500}),
    );
    assert_eq!(page["total"], 0);
    assert_eq!(page["counts"]["suggested"], 0);
    assert_eq!(page["rows"], json!([]));
    let summary = e.ok(
        "statement_accept_suggestions",
        json!({"source": source, "lines": [0, 1]}),
    );
    assert_eq!(summary["suggested"], 0);
    assert_eq!(summary["to_check"], 0);
    assert_eq!(summary["ready"], 0);
    let _ = groceries;
    // An unknown source is refused with the usual code.
    let err = e
        .call(
            "statement_accept_suggestions",
            json!({"source": "nope", "lines": []}),
        )
        .unwrap_err();
    assert_eq!(err.code, "import.source_gone");
}

#[test]
fn review_lines_carry_suggested() {
    let e = Env::new();
    let checking = e.account("Checking", "asset", "bank");
    let source = e.source("twelve/camt053-08.xml");
    e.ok(
        "statement_open",
        json!({"source": source, "account": checking, "statement": null, "keep_account": false, "texts": texts()}),
    );
    let page = e.ok(
        "statement_lines",
        json!({"source": source, "filter": "all", "text": "", "offset": 0, "limit": 5}),
    );
    let row = &page["rows"][0];
    assert!(row.get("suggested").is_some_and(Value::is_null));
    assert!(page["counts"]["suggested"].is_u64());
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
        "statement_accept_suggestions",
        "statement_set_skipped",
        "statement_set_choice",
        "statement_progress",
        "cancel_statement",
        "discard_statement_source",
        "import_bank_file",
    ];
    for name in names {
        let op = kuducash_api::OPERATIONS
            .iter()
            .find(|o| o.name == name)
            .unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(op.scope, kuducash_api::Scope::Statement, "{name}");
        assert!(op.web, "{name} is offered in web mode");
        assert_eq!(op.list, name == "statement_lines");
    }
    for name in ["statement_source_from_path", "choose_statement_file"] {
        let op = kuducash_api::OPERATIONS
            .iter()
            .find(|o| o.name == name)
            .unwrap();
        assert_eq!(op.scope, kuducash_api::Scope::Desktop);
        assert!(!op.web);
    }
}

fn csv_fixture(name: &str) -> String {
    format!("csv/{name}")
}

/// Date, Description, Memo, Amount, Balance of `sparkasse-1252.csv`.
fn sparkasse_layout() -> Value {
    json!({
        "encoding": "windows1252", "separator": "semicolon", "skip_top": 4, "skip_bottom": 0,
        "header": true,
        "roles": ["date", "description", "payment_text", "amount", "balance"],
        "header_texts": ["Buchungstag", "Empfänger", "Verwendungszweck", "Betrag", "Saldo"],
        "reverse_signs": false, "direction_in": "", "direction_out": "",
        "date_format": "dmy_dot", "decimal": "comma"
    })
}

fn csv_hints(layout: Value) -> Value {
    json!({"layout": layout, "hints": {"today": "2026-12-10", "date_format": null, "decimal": "comma"}})
}

#[test]
fn csv_statement_ops_round_trip() {
    let e = Env::new();
    let checking = e.account("Checking", "asset", "bank");
    let groceries = e.account("Groceries", "expense", "category");
    let source = e.source(&csv_fixture("sparkasse-1252.csv"));
    let open = |csv: Value| {
        e.call(
            "statement_open",
            json!({"source": source, "account": checking, "statement": null, "keep_account": false, "texts": texts(), "csv": csv}),
        )
    };

    // Without hints the file can't be opened.
    assert_eq!(
        open(Value::Null).unwrap_err().code,
        "import.csv_hints_required"
    );

    // Without a layout: the Columns step, with every role Ignore.
    let columns = open(csv_hints(Value::Null)).unwrap();
    assert_eq!(columns["kind"], "csv_columns");
    let c = &columns["columns"];
    assert_eq!(c["layout"]["separator"], "semicolon");
    assert_eq!(c["layout"]["encoding"], "windows1252");
    assert_eq!(c["looks_different"], false);
    assert_eq!(c["preview"]["total"], 8);
    assert_eq!(c["preview"]["missing"], "date");

    // The preview with roles has no problems.
    let preview = e.ok(
        "statement_csv_preview",
        json!({"source": source, "layout": sparkasse_layout(), "today": "2026-12-10"}),
    );
    assert_eq!(preview["problems"], 0);
    assert_eq!(preview["missing"], Value::Null);
    assert_eq!(preview["results"][0]["amount"], "-42.50");
    assert_eq!(preview["results"][0]["problem"], Value::Null);

    // An invalid layout is refused with a code.
    let mut bad = sparkasse_layout();
    bad["skip_top"] = json!(51);
    let err = e
        .call(
            "statement_csv_preview",
            json!({"source": source, "layout": bad, "today": "2026-12-10"}),
        )
        .unwrap_err();
    assert_eq!(err.code, "csv.layout_invalid");

    // Open with the layout: the review.
    let opened = open(csv_hints(sparkasse_layout())).unwrap();
    assert_eq!(opened["kind"], "review");
    assert_eq!(opened["summary"]["lines"], 8);
    assert_eq!(opened["csv"]["saved"], false);
    assert_eq!(opened["csv"]["layout"]["roles"][3], "amount");

    let page = e.ok(
        "statement_lines",
        json!({"source": source, "filter": "all", "text": "", "offset": 0, "limit": 500}),
    );
    let ids: Vec<u64> = page["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_u64().unwrap())
        .collect();
    e.ok(
        "statement_set_category",
        json!({"source": source, "lines": ids, "category": groceries}),
    );
    let done = e.ok("import_bank_file", json!({"source": source}));
    assert_eq!(done["kind"], "done");
    assert_eq!(done["added"], 8);

    // The layout was saved with the import: the next open goes to the review.
    let again = e.ok(
        "statement_open",
        json!({"source": source, "account": checking, "statement": null, "keep_account": false, "texts": texts(), "csv": csv_hints(Value::Null)}),
    );
    assert_eq!(again["kind"], "review");
    assert_eq!(again["csv"]["saved"], true);

    // One undo removes the lines and the layout.
    e.f.call(Origin::Desktop, "undo", json!({})).unwrap();
    let after_undo = e.ok(
        "statement_open",
        json!({"source": source, "account": checking, "statement": null, "keep_account": false, "texts": texts(), "csv": csv_hints(Value::Null)}),
    );
    assert_eq!(after_undo["kind"], "csv_columns");
}
