//! NFR-SECURITY 6.1: security headers on every response.

use crate::common;

use axum::body::Body;
use axum::http::Request;
use common::{TestApp, api_request, config};
use kuducash_api::security::CONTENT_SECURITY_POLICY;

#[tokio::test]
async fn nfr_security_ac16_headers_on_every_response() {
    let books = tempfile::tempdir().unwrap();
    let ui = tempfile::tempdir().unwrap();
    std::fs::write(
        ui.path().join("index.html"),
        "<!doctype html><title>KuduCash</title>",
    )
    .unwrap();
    std::fs::write(ui.path().join("app.js"), "console.log(1)").unwrap();
    let mut c = config(books.path());
    c.ui_folder = Some(ui.path().to_owned());
    let app = TestApp::new(c);

    let get = |path: &str| {
        Request::builder()
            .uri(path)
            .header("host", common::HOST)
            .body(Body::empty())
            .unwrap()
    };
    let replies = vec![
        ("/", app.send(get("/")).await),
        ("/app.js", app.send(get("/app.js")).await),
        ("/some/route", app.send(get("/some/route")).await),
        (
            "server_info",
            app.send(api_request("server_info").body(Body::from("{}")).unwrap())
                .await,
        ),
        (
            "nope",
            app.send(api_request("nope").body(Body::from("{}")).unwrap())
                .await,
        ),
    ];
    for (what, r) in &replies {
        assert_eq!(
            r.header("content-security-policy"),
            CONTENT_SECURITY_POLICY,
            "{what}"
        );
        assert_eq!(r.header("x-content-type-options"), "nosniff", "{what}");
        assert_eq!(r.header("referrer-policy"), "no-referrer", "{what}");
        assert_eq!(
            r.header("cross-origin-opener-policy"),
            "same-origin",
            "{what}"
        );
        let pp = r.header("permissions-policy");
        for f in [
            "camera=()",
            "microphone=()",
            "geolocation=()",
            "payment=()",
            "usb=()",
        ] {
            assert!(pp.contains(f), "{what}: {pp}");
        }
    }
    assert_eq!(replies[0].1.status, 200);
    assert_eq!(
        replies[0].1.header("cache-control"),
        "no-store",
        "index.html"
    );
    assert_eq!(
        replies[2].1.header("cache-control"),
        "no-store",
        "SPA fallback"
    );
    assert_eq!(replies[2].1.status, 200, "unknown routes get index.html");
    assert_eq!(replies[3].1.header("cache-control"), "no-store", "API");
    assert_eq!(replies[4].1.status, 404);
    assert_eq!(replies[4].1.code(), "api.unknown_operation");
}

#[tokio::test]
async fn without_a_ui_folder_static_paths_are_404() {
    let books = tempfile::tempdir().unwrap();
    let app = TestApp::new(config(books.path()));
    let r = app
        .send(
            Request::builder()
                .uri("/")
                .header("host", common::HOST)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(r.header("content-security-policy"), CONTENT_SECURITY_POLICY);
}
