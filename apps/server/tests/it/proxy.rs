//! Client addresses behind proxies and the plain-HTTP rule (NFR-SECURITY 5.3, 5.4).

use crate::common;

use common::{TestApp, config, encrypted_book, recovery};
use serde_json::json;

struct Setup {
    _dir: tempfile::TempDir,
    right: String,
    wrong: String,
}

fn books() -> (Setup, kuducash_server::config::Config) {
    let dir = tempfile::tempdir().unwrap();
    let right = encrypted_book(dir.path(), "enc.kuducash", "A");
    let wrong = encrypted_book(dir.path(), "other.kuducash", "B");
    let mut c = config(dir.path());
    c.listen = "0.0.0.0:7342".parse().unwrap();
    (
        Setup {
            _dir: dir,
            right,
            wrong,
        },
        c,
    )
}

#[tokio::test]
async fn nfr_security_ac13_untrusted_forwarded_for_is_ignored() {
    let (s, mut c) = books();
    c.allow_insecure_http = true;
    let app = TestApp::new(c).from("10.0.0.5:4000");
    // A different X-Forwarded-For each time doesn't spread the failures.
    for n in 0..5 {
        let r = app
            .api_with(
                "unlock",
                recovery("enc.kuducash", &s.wrong),
                &[("x-forwarded-for", &format!("1.2.3.{n}"))],
            )
            .await;
        assert_eq!(r.json()["kind"], "wrong_key");
    }
    let r = app
        .api_with(
            "unlock",
            recovery("enc.kuducash", &s.wrong),
            &[("x-forwarded-for", "9.9.9.9")],
        )
        .await;
    assert_eq!(r.status, 429);
    // X-Forwarded-Proto from an untrusted peer doesn't make the cookie Secure.
    app.clock.advance(jiff::SignedDuration::from_mins(15));
    let r = app
        .api_with(
            "unlock",
            recovery("enc.kuducash", &s.right),
            &[("x-forwarded-proto", "https")],
        )
        .await;
    assert_eq!(r.json()["kind"], "unlocked");
    assert!(!r.header("set-cookie").contains("Secure"));

    let (s2, c2) = books();
    let strict = TestApp::new(c2).from("10.0.0.5:4000");
    let r = strict
        .api_with(
            "unlock",
            recovery("enc.kuducash", &s2.right),
            &[("x-forwarded-proto", "https")],
        )
        .await;
    assert_eq!(r.status, 403);
    assert_eq!(r.code(), "unlock.insecure_http");
}

#[tokio::test]
async fn trusted_proxy_headers_are_used() {
    let (s, mut c) = books();
    c.trusted_proxies = vec!["10.0.0.5".parse().unwrap()];
    c.public_origin = Some(common::ORIGIN.to_owned());
    let app = TestApp::new(c).from("10.0.0.5:4000");
    let https = [
        ("x-forwarded-for", "1.2.3.4"),
        ("x-forwarded-proto", "https"),
    ];
    for _ in 0..5 {
        let r = app
            .api_with("unlock", recovery("enc.kuducash", &s.wrong), &https)
            .await;
        assert_eq!(r.json()["kind"], "wrong_key", "{}", r.text());
    }
    let r = app
        .api_with("unlock", recovery("enc.kuducash", &s.wrong), &https)
        .await;
    assert_eq!(r.status, 429, "keyed on 1.2.3.4");
    // Another client behind the same proxy isn't limited; the proxy's own entry is skipped.
    let other = [
        ("x-forwarded-for", "5.6.7.8, 10.0.0.5"),
        ("x-forwarded-proto", "https"),
    ];
    let r = app
        .api_with("unlock", recovery("enc.kuducash", &s.right), &other)
        .await;
    assert_eq!(r.json()["kind"], "unlocked", "{}", r.text());
    assert!(
        r.header("set-cookie").contains("; Secure"),
        "{}",
        r.header("set-cookie")
    );
}

#[tokio::test]
async fn nfr_security_ac14_plain_http_from_another_machine_is_refused() {
    let (s, c) = books();
    let app = TestApp::new(c.clone()).from("192.168.1.20:4000");
    let before = app.state.gate.entered();
    let r = app.api("unlock", recovery("enc.kuducash", &s.right)).await;
    assert_eq!(r.status, 403);
    assert_eq!(r.code(), "unlock.insecure_http");
    let r = app
        .api(
            "estimate_passphrase",
            json!({"passphrase": "x y z", "book_name": "b", "file_name": "b.kuducash"}),
        )
        .await;
    assert_eq!(r.code(), "unlock.insecure_http");
    assert_eq!(app.state.gate.entered(), before, "no derivation ran");
    assert_eq!(
        app.api("server_info", json!({})).await.json()["unlock_allowed"],
        false
    );

    let local = TestApp::new(c.clone());
    assert_eq!(
        local.api("server_info", json!({})).await.json()["unlock_allowed"],
        true
    );
    local.unlock("enc.kuducash", &s.right).await;

    // A second server needs its own book: the first one holds the file.
    let (s3, mut open) = books();
    open.allow_insecure_http = true;
    let allowed = TestApp::new(open).from("192.168.1.20:4000");
    allowed.unlock("enc.kuducash", &s3.right).await;
}

#[tokio::test]
async fn a_local_proxy_without_forwarded_headers_gets_no_loopback_exemption() {
    let (s, mut c) = books();
    c.trusted_proxies = vec!["127.0.0.1".parse().unwrap()];
    let app = TestApp::new(c);
    let r = app.api("unlock", recovery("enc.kuducash", &s.right)).await;
    assert_eq!(r.status, 403, "{}", r.text());
    assert_eq!(r.code(), "unlock.insecure_http");
    let r = app
        .api_with(
            "unlock",
            recovery("enc.kuducash", &s.right),
            &[("x-forwarded-for", "127.0.0.1")],
        )
        .await;
    assert_eq!(
        r.code(),
        "unlock.insecure_http",
        "a forwarded client is never local"
    );
}
