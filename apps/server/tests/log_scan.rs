//! NFR-SECURITY 9: the server's logs hold no secrets and no user data.

mod common;

use std::io::Write;
use std::sync::{Arc, Mutex};

use common::{TestApp, config, encrypted_book, transaction};
use kuducash_server::sessions::{SessionId, prefix};
use serde_json::json;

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

const PASSPHRASE: &str = "glacier tulip mortar violin";

/// The logs without their timestamps: a time such as `22:30:47.113` would otherwise
/// "contain" the amount 47.11, failing the scan at random (NFR-PERFORMANCE 4.1 item 5).
fn without_timestamps(logs: &str) -> String {
    const KEY: &str = "\"timestamp\":\"";
    let mut out = String::with_capacity(logs.len());
    let mut rest = logs;
    while let Some(i) = rest.find(KEY) {
        let value = i + KEY.len();
        out.push_str(&rest[..value]);
        rest = &rest[value..];
        rest = rest.find('"').map_or("", |end| &rest[end..]);
    }
    out.push_str(rest);
    out
}

#[test]
fn the_scan_ignores_timestamps() {
    let line = r#"{"timestamp":"2026-12-08T22:30:47.113456Z","level":"INFO","op":"lock"}"#;
    let scanned = without_timestamps(line);
    assert!(!scanned.contains("47.11"), "{scanned}");
    assert!(scanned.contains("\"op\":\"lock\""), "{scanned}");
}

fn passphrase(file: &str, p: &str) -> serde_json::Value {
    json!({"file_name": file, "key": {"kind": "passphrase", "passphrase": p}})
}

#[tokio::test]
async fn nfr_security_ac18_server_logs_contain_no_secrets_or_user_data() {
    let capture = Capture::default();
    let sink = capture.clone();
    kuducash_server::logging::init_with_writer(move || sink.clone(), "debug");

    let books = tempfile::tempdir().unwrap();
    let recovery = encrypted_book(books.path(), "h.kuducash", "Haushalt Geheim");
    let app = TestApp::new(config(books.path()));

    let wrong = app
        .api(
            "unlock",
            passphrase("h.kuducash", "wrong horse battery staple"),
        )
        .await;
    assert_eq!(wrong.json()["kind"], "wrong_key");
    let r = app
        .api("unlock", passphrase("h.kuducash", PASSPHRASE))
        .await;
    assert_eq!(r.json()["kind"], "unlocked", "{}", r.text());
    let cookie = r.session_cookie();

    let mut ids = Vec::new();
    let mut eur = String::new();
    for (name, class) in [
        ("Girokonto Spezial", "asset"),
        ("Lebensmittel Spezial", "expense"),
    ] {
        let r = app
            .call(
                &cookie,
                "create_account",
                json!({"draft": {
                    "name": name, "class": class, "kind": null,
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
    let ok = app
        .call(
            &cookie,
            "create_transaction",
            json!({"draft": transaction(&ids[0], &ids[1], &eur, "Bäckerei Sonnenschein", "47.11")}),
        )
        .await;
    assert_eq!(ok.status, 200, "{}", ok.text());
    let mut unbalanced = transaction(&ids[0], &ids[1], &eur, "Bäckerei Sonnenschein", "47.11");
    unbalanced["splits"][1]["value"] = json!("47.12");
    unbalanced["splits"][1]["amount"] = json!("47.12");
    let bad = app
        .call(&cookie, "create_transaction", json!({"draft": unbalanced}))
        .await;
    assert_eq!(bad.status, 422, "{}", bad.text());
    assert_eq!(app.call(&cookie, "undo", json!({})).await.status, 200);
    let est = app
        .api(
            "estimate_passphrase",
            json!({"passphrase": PASSPHRASE, "book_name": "Haushalt Geheim", "file_name": "h.kuducash"}),
        )
        .await;
    assert_eq!(est.status, 200, "{}", est.text());
    assert_eq!(app.call(&cookie, "lock", json!({})).await.status, 200);

    let logs = without_timestamps(&String::from_utf8(capture.0.lock().unwrap().clone()).unwrap());
    assert!(
        logs.contains("\"op\":\"unlock\""),
        "the capture works: {logs}"
    );
    let ungrouped = recovery.replace('-', "");
    for secret in [
        PASSPHRASE,
        "wrong horse battery staple",
        recovery.as_str(),
        ungrouped.as_str(),
        cookie.as_str(),
        "Haushalt Geheim",
        "Girokonto Spezial",
        "Lebensmittel Spezial",
        "Bäckerei Sonnenschein",
        "B\\u00e4ckerei",
        "47.11",
        "47.12",
    ] {
        assert!(!logs.contains(secret), "the logs contain {secret:?}");
    }
    let session_prefix = prefix(&SessionId::from_cookie(&cookie));
    assert!(
        logs.contains(&session_prefix),
        "sessions are logged by prefix"
    );
}
