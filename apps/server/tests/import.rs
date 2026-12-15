//! Importing a GnuCash book in web mode (FEAT-IMPORT-GNUCASH; ADR 0012 decisions 4, 5).

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::body::{Body, Bytes};
use axum::http::Request;
use common::{HOST, ORIGIN, Reply, TestApp, config};
use jiff::SignedDuration;
use serde_json::{Value, json};

const PASSPHRASE: &str = "glacier tulip mortar violin";

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/import/gnucash")
            .join(name),
    )
    .unwrap()
}

fn texts() -> Value {
    json!({
        "unnamed_account": "Unnamed account",
        "voided_in_gnucash": "Voided in GnuCash",
        "in_gnucash": "{field} in GnuCash: {text}",
        "labels": ["Name", "Code", "Description", "Number", "Description", "Memo ({account})", "Action ({account})"],
    })
}

struct Web {
    app: TestApp,
    _books: tempfile::TempDir,
    books: PathBuf,
    _uploads: tempfile::TempDir,
    uploads: PathBuf,
}

fn web_with(limit: Option<u64>) -> Web {
    let books = tempfile::tempdir().unwrap();
    let uploads = tempfile::tempdir().unwrap();
    let mut c = config(books.path());
    c.upload_folder = uploads.path().to_owned();
    if let Some(l) = limit {
        c.max_upload_bytes = l;
    }
    Web {
        app: TestApp::new(c),
        books: books.path().to_owned(),
        _books: books,
        uploads: uploads.path().to_owned(),
        _uploads: uploads,
    }
}

fn web() -> Web {
    web_with(None)
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// The book files in `dir` (the journal and SQLite sidecars aside).
fn book_files(dir: &Path) -> Vec<String> {
    files(dir)
        .into_iter()
        .filter(|n| n.ends_with(".kuducash"))
        .collect()
}

fn upload_request() -> axum::http::request::Builder {
    Request::builder()
        .method("POST")
        .uri("/api/v1/upload")
        .header("host", HOST)
        .header("content-type", "application/octet-stream")
        .header("x-kuducash-request", "1")
        .header("origin", ORIGIN)
        .header("x-kuducash-file-name", "Haushalt%202024.gnucash")
}

impl Web {
    async fn upload(&self, cookie: Option<&str>, bytes: Vec<u8>) -> Reply {
        let mut b = upload_request();
        if let Some(c) = cookie {
            b = b.header("cookie", format!("kuducash_session={c}"));
        }
        self.app.send(b.body(Body::from(bytes)).unwrap()).await
    }

    /// Uploads the household fixture without a session: the source and the new cookie.
    async fn upload_new(&self) -> (String, String) {
        let r = self.upload(None, fixture("household.gnucash")).await;
        assert_eq!(r.status, 200, "{}", r.text());
        assert_eq!(r.json()["file_name"], "Haushalt 2024.gnucash");
        let cookie = r.session_cookie();
        assert!(!cookie.is_empty());
        (r.json()["source"].as_str().unwrap().to_owned(), cookie)
    }

    fn import_request(&self, source: &str, protection: Value) -> Value {
        json!({
            "source": source, "folder": null, "name": "Household",
            "default_currency": "EUR", "protection": protection,
            "remember": false, "texts": texts(),
        })
    }
}

#[tokio::test]
async fn feat_import_gnucash_ac28_upload_removed_on_cancel_and_expiry() {
    let w = web();
    let (source, cookie) = w.upload_new().await;
    assert_eq!(files(&w.uploads).len(), 1);
    let r = w
        .app
        .call(&cookie, "discard_import_source", json!({"source": source}))
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert!(files(&w.uploads).is_empty());

    let (_source, _cookie) = w.upload_new().await;
    assert_eq!(files(&w.uploads).len(), 1);
    w.app.clock.advance(SignedDuration::from_mins(16));
    w.app.state.sweep().await;
    assert!(files(&w.uploads).is_empty());
    assert!(book_files(&w.books).is_empty());
}

#[tokio::test]
async fn feat_import_gnucash_ac25_web_requires_protection() {
    let w = web();
    let (source, cookie) = w.upload_new().await;
    let check = w
        .app
        .call(
            &cookie,
            "import_check",
            json!({"source": source, "texts": texts()}),
        )
        .await;
    assert_eq!(check.json()["ready"], true, "{}", check.text());
    let r = w
        .app
        .call(
            &cookie,
            "import_gnucash",
            w.import_request(&source, json!({"kind": "none"})),
        )
        .await;
    assert_eq!(r.code(), "book.protection_required", "{}", r.text());
    // The pending session can't reach a book.
    assert_eq!(
        w.app.call(&cookie, "book_overview", json!({})).await.code(),
        "session.import_pending"
    );
    let r = w
        .app
        .call(
            &cookie,
            "import_gnucash",
            w.import_request(
                &source,
                json!({"kind": "passphrase", "passphrase": PASSPHRASE}),
            ),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["kind"], "done");
    assert_eq!(r.json()["book"]["encrypted"], true);
    assert!(r.json()["recovery_key"].is_string());
    // The session now shows the new book, and the upload is gone.
    let o = w.app.call(&cookie, "book_overview", json!({})).await;
    assert_eq!(o.json()["book"]["name"], "Household", "{}", o.text());
    assert!(files(&w.uploads).is_empty());
    assert_eq!(book_files(&w.books), vec!["Household.kuducash".to_owned()]);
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

#[tokio::test]
async fn feat_import_gnucash_ac27_logs_hold_no_content() {
    let capture = Capture::default();
    let sink = capture.clone();
    kuducash_server::logging::init_with_writer(move || sink.clone(), "debug");
    let w = web();
    let b = Request::builder()
        .method("POST")
        .uri("/api/v1/upload")
        .header("host", HOST)
        .header("content-type", "application/octet-stream")
        .header("x-kuducash-request", "1")
        .header("origin", ORIGIN)
        .header("x-kuducash-file-name", "Markerdatei%20Okapi.gnucash");
    let r = w
        .app
        .send(b.body(Body::from(fixture("markers.gnucash"))).unwrap())
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let cookie = r.session_cookie();
    let source = r.json()["source"].as_str().unwrap().to_owned();
    let check = w
        .app
        .call(
            &cookie,
            "import_check",
            json!({"source": source, "texts": texts()}),
        )
        .await;
    assert_eq!(check.json()["ready"], true, "{}", check.text());
    let r = w
        .app
        .call(
            &cookie,
            "import_gnucash",
            w.import_request(
                &source,
                json!({"kind": "passphrase", "passphrase": PASSPHRASE}),
            ),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("upload"), "the capture works: {logs}");
    for content in [
        "Markerkonto Zebra",
        "Markerausgabe Quokka",
        "Markerbeleg Narwhal",
        "Markerdatei",
        "31.37",
        "3137",
        PASSPHRASE,
        source.as_str(),
        cookie.as_str(),
    ] {
        assert!(!logs.contains(content), "the logs contain {content:?}");
    }
}

#[tokio::test]
async fn upload_too_large_refused() {
    let w = web_with(Some(1000));
    let r = w.upload(None, vec![b'<'; 1001]).await;
    assert_eq!(r.status, 413, "{}", r.text());
    assert_eq!(r.code(), "import.too_large");
    assert!(r.session_cookie().is_empty());
    // Declared too large: refused before reading.
    let r = w
        .app
        .send(
            upload_request()
                .header("content-length", "5000")
                .body(Body::from(vec![b'<'; 5000]))
                .unwrap(),
        )
        .await;
    assert_eq!(r.status, 413);
    assert!(files(&w.uploads).is_empty());
}

#[tokio::test]
async fn upload_interrupted_leaves_nothing() {
    let w = web();
    let chunks: Vec<Result<Bytes, std::io::Error>> = vec![
        Ok(Bytes::from_static(b"<?xml version=\"1.0\"?>")),
        Err(std::io::Error::other("connection reset")),
    ];
    let body = Body::from_stream(futures_util::stream::iter(chunks));
    let r = w.app.send(upload_request().body(body).unwrap()).await;
    assert_ne!(r.status, 200);
    assert!(r.session_cookie().is_empty());
    assert!(files(&w.uploads).is_empty());
    // A file that isn't a GnuCash book is refused and removed too.
    let r = w.upload(None, b"just some text".to_vec()).await;
    assert_eq!(r.code(), "import.not_a_gnucash_book", "{}", r.text());
    assert!(r.session_cookie().is_empty());
    assert!(files(&w.uploads).is_empty());
}

#[tokio::test]
async fn upload_needs_csrf_and_respects_remote_http_refusal() {
    let w = web();
    let r = w
        .app
        .send(
            Request::builder()
                .method("POST")
                .uri("/api/v1/upload")
                .header("host", HOST)
                .header("content-type", "application/octet-stream")
                .header("x-kuducash-request", "1")
                .header("origin", "http://evil.example")
                .body(Body::from(fixture("household.gnucash")))
                .unwrap(),
        )
        .await;
    assert_eq!(r.code(), "api.csrf");
    let no_header = Request::builder()
        .method("POST")
        .uri("/api/v1/upload")
        .header("host", HOST)
        .header("content-type", "application/octet-stream")
        .header("origin", ORIGIN)
        .body(Body::from(fixture("household.gnucash")))
        .unwrap();
    assert_eq!(w.app.send(no_header).await.code(), "api.csrf");
    assert!(files(&w.uploads).is_empty());

    let books = tempfile::tempdir().unwrap();
    let uploads = tempfile::tempdir().unwrap();
    let mut c = config(books.path());
    c.upload_folder = uploads.path().to_owned();
    c.listen = "0.0.0.0:7342".parse().unwrap();
    let remote = TestApp::new(c).from("192.0.2.7:50000");
    let r = remote
        .send(
            upload_request()
                .body(Body::from(fixture("household.gnucash")))
                .unwrap(),
        )
        .await;
    assert_eq!(r.code(), "unlock.insecure_http", "{}", r.text());
    assert!(files(uploads.path()).is_empty());
}

#[tokio::test]
async fn third_pending_upload_is_busy() {
    let w = web();
    let (_a, cookie_a) = w.upload_new().await;
    // One upload per session.
    let r = w
        .upload(Some(&cookie_a), fixture("household.gnucash"))
        .await;
    assert_eq!(r.code(), "import.busy", "{}", r.text());
    assert_eq!(r.status, 503);
    let (_b, _cookie_b) = w.upload_new().await;
    // Two pending uploads per server.
    let r = w.upload(None, fixture("household.gnucash")).await;
    assert_eq!(r.code(), "import.busy");
    assert_eq!(files(&w.uploads).len(), 2);
}

/// Leaving the flow discards the upload; its pending import session ends with it, so
/// abandoned flows don't hold the server's two slots until the idle timeout.
#[tokio::test]
async fn discarding_an_upload_ends_its_import_session_and_frees_the_slot() {
    let w = web();
    let (a, cookie_a) = w.upload_new().await;
    let (_b, _cookie_b) = w.upload_new().await;
    let r = w
        .app
        .call(&cookie_a, "discard_import_source", json!({"source": a}))
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    let s = w.app.call(&cookie_a, "session_status", json!({})).await;
    assert_eq!(s.status, 401, "{}", s.text());
    // The same tab chooses another file: a fresh import session.
    let r = w
        .upload(Some(&cookie_a), fixture("household.gnucash"))
        .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(files(&w.uploads).len(), 2);
}

#[tokio::test]
async fn import_session_can_lock_and_report_status() {
    let w = web();
    let (source, cookie) = w.upload_new().await;
    let s = w.app.call(&cookie, "session_status", json!({})).await;
    assert_eq!(s.status, 200, "{}", s.text());
    assert_eq!(s.json()["file_name"], "");
    let r = w.app.call(&cookie, "lock", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert!(files(&w.uploads).is_empty());
    let r = w
        .app
        .call(
            &cookie,
            "import_check",
            json!({"source": source, "texts": texts()}),
        )
        .await;
    assert_eq!(r.code(), "session.locked");
}
