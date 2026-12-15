//! Importing a bank statement in web mode (FEAT-IMPORT-BANK; ADR 0012 decisions 4, 5).

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::Request;
use common::{HOST, ORIGIN, Reply, TestApp, config, encrypted_book};
use serde_json::{Value, json};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/import/statements")
            .join(name),
    )
    .unwrap()
}

fn texts() -> Value {
    json!({
        "payments": "{n} payments",
        "in_statement": "{field} in the statement: {text}",
        "labels": ["Description", "Number"],
    })
}

struct Web {
    app: TestApp,
    _books: tempfile::TempDir,
    _uploads: tempfile::TempDir,
    uploads: PathBuf,
}

fn web_with(limit: Option<u64>) -> Web {
    let books = tempfile::tempdir().unwrap();
    let uploads = tempfile::tempdir().unwrap();
    encrypted_book(books.path(), "h.kuducash", "Household");
    let mut c = config(books.path());
    c.upload_folder = uploads.path().to_owned();
    if let Some(l) = limit {
        c.max_statement_upload_bytes = l;
    }
    Web {
        app: TestApp::new(c),
        uploads: uploads.path().to_owned(),
        _books: books,
        _uploads: uploads,
    }
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn upload_request(kind: &str) -> axum::http::request::Builder {
    Request::builder()
        .method("POST")
        .uri("/api/v1/upload")
        .header("host", HOST)
        .header("content-type", "application/octet-stream")
        .header("x-kuducash-request", "1")
        .header("origin", ORIGIN)
        .header("x-kuducash-upload-kind", kind)
        .header("x-kuducash-file-name", "Kontoauszug%20November.xml")
}

impl Web {
    /// Unlocks the household book and returns the session cookie.
    async fn session(&self) -> String {
        let r = self
            .app
            .api(
                "unlock",
                json!({"file_name": "h.kuducash", "key": {"kind": "passphrase", "passphrase": "glacier tulip mortar violin"}}),
            )
            .await;
        assert_eq!(r.json()["kind"], "unlocked", "{}", r.text());
        r.session_cookie()
    }

    async fn upload(&self, cookie: Option<&str>, bytes: Vec<u8>) -> Reply {
        let mut b = upload_request("statement");
        if let Some(c) = cookie {
            b = b.header("cookie", format!("kuducash_session={c}"));
        }
        self.app.send(b.body(Body::from(bytes)).unwrap()).await
    }

    async fn upload_statement(&self, cookie: &str) -> String {
        let r = self
            .upload(Some(cookie), fixture("twelve/camt053-08.xml"))
            .await;
        assert_eq!(r.status, 200, "{}", r.text());
        assert_eq!(r.json()["file_name"], "Kontoauszug November.xml");
        assert_eq!(r.json()["format"], "camt053");
        r.json()["source"].as_str().unwrap().to_owned()
    }

    /// A bank account and an expense category, both EUR: (bank, category, eur).
    async fn accounts(&self, cookie: &str) -> (String, String, String) {
        let mut ids = Vec::new();
        let mut eur = String::new();
        for (name, class, kind) in [
            ("Checking", "asset", json!("bank")),
            ("Food", "expense", Value::Null),
        ] {
            let r = self
                .app
                .call(
                    cookie,
                    "create_account",
                    json!({"draft": {
                        "name": name, "class": class, "kind": kind,
                        "commodity": {"kind": "currency", "code": "EUR"},
                        "parent": null, "placeholder": false, "hidden": false,
                        "code": null, "description": null, "notes": null
                    }}),
                )
                .await;
            assert_eq!(r.status, 200, "{}", r.text());
            ids.push(r.json()["value"]["id"].as_str().unwrap().to_owned());
            eur = r.json()["value"]["commodity"].as_str().unwrap().to_owned();
        }
        (ids[0].clone(), ids[1].clone(), eur)
    }

    fn open_request(source: &str, account: &str) -> Value {
        json!({"source": source, "account": account, "statement": null, "keep_account": false, "texts": texts()})
    }
}

#[tokio::test]
async fn feat_import_bank_ac1_upload_a_statement_in_web_mode() {
    let w = web_with(None);
    let cookie = w.session().await;
    let (checking, groceries, _eur) = w.accounts(&cookie).await;
    let source = w.upload_statement(&cookie).await;
    assert_eq!(files(&w.uploads).len(), 1);
    let r = w
        .app
        .call(
            &cookie,
            "statement_open",
            Web::open_request(&source, &checking),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["kind"], "review");
    assert_eq!(r.json()["summary"]["lines"], 12);
    let lines = w
        .app
        .call(
            &cookie,
            "statement_lines",
            json!({"source": source, "filter": "all", "text": "", "offset": 0, "limit": 500}),
        )
        .await;
    let ids: Vec<u64> = lines.json()["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_u64().unwrap())
        .collect();
    let set = w
        .app
        .call(
            &cookie,
            "statement_set_category",
            json!({"source": source, "lines": ids, "category": groceries}),
        )
        .await;
    assert_eq!(set.json()["ready"], 12, "{}", set.text());
    let done = w
        .app
        .call(&cookie, "import_bank_file", json!({"source": source}))
        .await;
    assert_eq!(done.json()["kind"], "done", "{}", done.text());
    assert_eq!(done.json()["added"], 12);
    // A statement operation never reaches another session's source.
    let other = w.session().await;
    let r = w
        .app
        .call(&other, "statement_summary", json!({"source": source}))
        .await;
    assert_eq!(r.code(), "import.source_gone");
}

#[tokio::test]
async fn statement_upload_needs_a_session() {
    let w = web_with(None);
    let r = w.upload(None, fixture("twelve/camt053-08.xml")).await;
    assert_eq!(r.status, 401, "{}", r.text());
    assert_eq!(r.code(), "session.missing");
    assert!(
        r.session_cookie().is_empty(),
        "no pending session is started"
    );
    assert!(files(&w.uploads).is_empty());
    let r = w.app.api("statement_summary", json!({"source": "x"})).await;
    assert_eq!(r.code(), "session.missing");
}

#[tokio::test]
async fn statement_upload_over_the_limit_is_too_large() {
    let w = web_with(Some(1000));
    let cookie = w.session().await;
    let r = w.upload(Some(&cookie), vec![b'<'; 1001]).await;
    assert_eq!(r.status, 413, "{}", r.text());
    assert_eq!(r.code(), "import.too_large");
    // Declared too large: refused before reading.
    let r = w
        .app
        .send(
            upload_request("statement")
                .header("cookie", format!("kuducash_session={cookie}"))
                .header("content-length", "5000")
                .body(Body::from(vec![b'<'; 5000]))
                .unwrap(),
        )
        .await;
    assert_eq!(r.status, 413);
    assert!(files(&w.uploads).is_empty());
    // The real limit is 64 MiB.
    assert_eq!(
        kuducash_server::config::MAX_STATEMENT_UPLOAD_BYTES,
        64 * 1024 * 1024
    );
}

#[tokio::test]
async fn statement_upload_of_something_else_is_refused_and_removed() {
    let w = web_with(None);
    let cookie = w.session().await;
    let r = w
        .upload(Some(&cookie), b"%PDF-1.4\n\0\x01\x02".to_vec())
        .await;
    assert_eq!(r.code(), "import.not_a_statement", "{}", r.text());
    assert!(files(&w.uploads).is_empty());
}

#[tokio::test]
async fn a_third_statement_is_busy() {
    let w = web_with(None);
    let cookie = w.session().await;
    w.upload_statement(&cookie).await;
    w.upload_statement(&cookie).await;
    let r = w
        .upload(Some(&cookie), fixture("twelve/camt053-08.xml"))
        .await;
    assert_eq!(r.code(), "import.busy", "{}", r.text());
    assert_eq!(files(&w.uploads).len(), 2);
}

#[tokio::test]
async fn feat_import_bank_ac26_discard_and_lock_delete_the_upload() {
    let w = web_with(None);
    let cookie = w.session().await;
    let source = w.upload_statement(&cookie).await;
    assert_eq!(files(&w.uploads).len(), 1);
    let r = w
        .app
        .call(
            &cookie,
            "discard_statement_source",
            json!({"source": source}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert!(files(&w.uploads).is_empty());

    let _ = w.upload_statement(&cookie).await;
    assert_eq!(files(&w.uploads).len(), 1);
    assert_eq!(w.app.call(&cookie, "lock", json!({})).await.status, 200);
    assert!(files(&w.uploads).is_empty());
}

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The log capture of this test process: the subscriber is global, so every test that
/// scans the logs shares it.
fn capture() -> &'static Capture {
    static CAPTURE: std::sync::OnceLock<Capture> = std::sync::OnceLock::new();
    CAPTURE.get_or_init(|| {
        let capture = Capture::default();
        let sink = capture.clone();
        kuducash_server::logging::init_with_writer(move || sink.clone(), "debug");
        capture
    })
}

#[tokio::test]
async fn feat_import_bank_ac28_logs_carry_no_statement_content() {
    let capture = capture();
    let w = web_with(None);
    let cookie = w.session().await;
    let (checking, groceries, _) = w.accounts(&cookie).await;
    let source = w.upload_statement(&cookie).await;
    let r = w
        .app
        .call(
            &cookie,
            "statement_open",
            Web::open_request(&source, &checking),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let ids: Vec<u64> = (0..12).collect();
    w.app
        .call(
            &cookie,
            "statement_set_category",
            json!({"source": source, "lines": ids, "category": groceries}),
        )
        .await;
    let done = w
        .app
        .call(&cookie, "import_bank_file", json!({"source": source}))
        .await;
    assert_eq!(done.status, 200, "{}", done.text());
    w.app.call(&cookie, "lock", json!({})).await;

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("upload"), "the capture works: {logs}");
    let fixture_text = String::from_utf8(fixture("twelve/camt053-08.xml")).unwrap();
    assert!(fixture_text.contains("REWE Markt GmbH"));
    for content in [
        "REWE Markt GmbH",
        "REWE SAGT DANKE 4711",
        "Müller",
        "DE89370400440532013000",
        "Kontoauszug",
        "Kontoauszug November",
        "42.50",
        "1234.56",
        source.as_str(),
        cookie.as_str(),
    ] {
        assert!(!logs.contains(content), "the logs contain {content:?}");
    }
}

#[tokio::test]
async fn feat_import_csv_ac19_logs_carry_no_csv_content() {
    let capture = capture();
    let w = web_with(None);
    let cookie = w.session().await;
    let (checking, groceries, _) = w.accounts(&cookie).await;
    let csv = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/import/statements/csv/sparkasse-1252.csv"),
    )
    .unwrap();
    let r = w.upload(Some(&cookie), csv).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["format"], "csv");
    let source = r.json()["source"].as_str().unwrap().to_owned();
    let layout = json!({
        "encoding": "windows1252", "separator": "semicolon", "skip_top": 4, "skip_bottom": 0,
        "header": true,
        "roles": ["date", "description", "payment_text", "amount", "balance"],
        "header_texts": ["Buchungstag", "Empf\u{e4}nger", "Verwendungszweck", "Betrag", "Saldo"],
        "reverse_signs": false, "direction_in": "", "direction_out": "",
        "date_format": "dmy_dot", "decimal": "comma"
    });
    let hints = |layout: Value| json!({"layout": layout, "hints": {"today": "2026-12-10", "date_format": null, "decimal": "comma"}});
    let mut open = Web::open_request(&source, &checking);
    open["csv"] = hints(Value::Null);
    let r = w.app.call(&cookie, "statement_open", open).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["kind"], "csv_columns");
    let r = w
        .app
        .call(
            &cookie,
            "statement_csv_preview",
            json!({"source": source, "layout": layout, "today": "2026-12-10"}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let mut open = Web::open_request(&source, &checking);
    open["csv"] = hints(layout);
    let r = w.app.call(&cookie, "statement_open", open).await;
    assert_eq!(r.json()["kind"], "review", "{}", r.text());
    let ids: Vec<u64> = (0..8).collect();
    w.app
        .call(
            &cookie,
            "statement_set_category",
            json!({"source": source, "lines": ids, "category": groceries}),
        )
        .await;
    let done = w
        .app
        .call(&cookie, "import_bank_file", json!({"source": source}))
        .await;
    assert_eq!(done.status, 200, "{}", done.text());
    w.app.call(&cookie, "lock", json!({})).await;

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("upload"), "the capture works: {logs}");
    for content in [
        "REWE",
        "Empf\u{e4}nger",
        "Verwendungszweck",
        "42,50",
        "1.234,56",
        "Kontoauszug",
        source.as_str(),
        cookie.as_str(),
    ] {
        assert!(!logs.contains(content), "the logs contain {content:?}");
    }
}
