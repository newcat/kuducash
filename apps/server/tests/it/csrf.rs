//! NFR-SECURITY 5.5: cross-site requests are rejected before anything runs.

use crate::common;

use axum::body::Body;
use axum::http::Request;
use common::{HOST, ORIGIN, TestApp, config};
use serde_json::json;

fn estimate() -> String {
    json!({"passphrase": "glacier tulip", "book_name": "b", "file_name": "b.kuducash"}).to_string()
}

fn req(method: &str, headers: &[(&str, &str)]) -> Request<Body> {
    let mut b = Request::builder()
        .method(method)
        .uri("/api/v1/estimate_passphrase");
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    b.body(Body::from(estimate())).unwrap()
}

#[tokio::test]
async fn nfr_security_ac15_rejects_missing_header_foreign_origin_and_form_type() {
    let books = tempfile::tempdir().unwrap();
    let app = TestApp::new(config(books.path()));
    let full = [
        ("host", HOST),
        ("content-type", "application/json"),
        ("x-kuducash-request", "1"),
        ("origin", ORIGIN),
    ];
    let ok = app.send(req("POST", &full)).await;
    assert_eq!(ok.status, 200, "{}", ok.text());

    let without = |skip: &str| -> Vec<(&str, &str)> {
        full.iter().copied().filter(|(k, _)| *k != skip).collect()
    };
    let replace = |key: &str, value: &'static str| -> Vec<(&'static str, &'static str)> {
        full.iter()
            .map(|(k, v)| if *k == key { (*k, value) } else { (*k, *v) })
            .collect()
    };
    let cases: Vec<(&str, Request<Body>)> = vec![
        (
            "no X-KuduCash-Request",
            req("POST", &without("x-kuducash-request")),
        ),
        (
            "X-KuduCash-Request 0",
            req("POST", &replace("x-kuducash-request", "0")),
        ),
        (
            "foreign origin",
            req("POST", &replace("origin", "https://evil.example")),
        ),
        ("no origin", req("POST", &without("origin"))),
        (
            "form type",
            req(
                "POST",
                &replace("content-type", "application/x-www-form-urlencoded"),
            ),
        ),
        (
            "text type",
            req("POST", &replace("content-type", "text/plain")),
        ),
        ("GET", req("GET", &full)),
    ];
    for (what, r) in cases {
        let reply = app.send(r).await;
        assert_eq!(reply.status, 403, "{what}");
        assert_eq!(reply.code(), "api.csrf", "{what}");
    }
    // A charset parameter is still JSON.
    let charset = app
        .send(req(
            "POST",
            &replace("content-type", "application/json; charset=utf-8"),
        ))
        .await;
    assert_eq!(charset.status, 200);
}

#[tokio::test]
async fn public_origin_is_honoured() {
    let books = tempfile::tempdir().unwrap();
    let mut c = config(books.path());
    c.public_origin = Some("https://books.example".into());
    let app = TestApp::new(c);
    let base = [
        ("host", HOST),
        ("content-type", "application/json"),
        ("x-kuducash-request", "1"),
    ];
    let mut good = base.to_vec();
    good.push(("origin", "https://books.example"));
    assert_eq!(app.send(req("POST", &good)).await.status, 200);
    let mut host_derived = base.to_vec();
    host_derived.push(("origin", ORIGIN));
    assert_eq!(app.send(req("POST", &host_derived)).await.status, 403);
}

#[tokio::test]
async fn oversized_body_is_rejected_without_panic() {
    let books = tempfile::tempdir().unwrap();
    let app = TestApp::new(config(books.path()));
    let big = "x".repeat(2 * 1024 * 1024);
    let r = app
        .send(
            common::api_request("estimate_passphrase")
                .body(Body::from(
                    json!({"passphrase": big, "book_name": "b", "file_name": "b"}).to_string(),
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(r.status, 413);
    let bad = app
        .send(
            common::api_request("estimate_passphrase")
                .body(Body::from("{not json"))
                .unwrap(),
        )
        .await;
    assert_eq!(bad.status, 400);
    assert_eq!(bad.code(), "api.bad_request");
    let empty = app
        .send(
            common::api_request("estimate_passphrase")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(empty.status, 400);
}

#[tokio::test]
async fn book_operations_need_a_session() {
    let books = tempfile::tempdir().unwrap();
    let app = TestApp::new(config(books.path()));
    let r = app.api("undo", json!({})).await;
    assert_eq!(r.status, 401);
    assert_eq!(r.code(), "session.missing");
}

#[tokio::test]
async fn dns_rebinding_host_is_rejected() {
    let books = tempfile::tempdir().unwrap();
    let app = TestApp::new(config(books.path()));
    let r = app
        .send(req(
            "POST",
            &[
                ("host", "evil.example:7342"),
                ("origin", "http://evil.example:7342"),
                ("content-type", "application/json"),
                ("x-kuducash-request", "1"),
            ],
        ))
        .await;
    assert_eq!(r.status, 403);
    assert_eq!(r.code(), "api.csrf");
    for host in ["localhost:7342", "192.168.1.5:7342", "[::1]:7342"] {
        let origin = format!("http://{host}");
        let r = app
            .send(req(
                "POST",
                &[
                    ("host", host),
                    ("origin", &origin),
                    ("content-type", "application/json"),
                    ("x-kuducash-request", "1"),
                ],
            ))
            .await;
        assert_eq!(r.status, 200, "{host}");
    }
}
