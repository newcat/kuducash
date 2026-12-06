//! Drives the server's router without a socket.
#![allow(dead_code)]

use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{HeaderMap, Request, Response, StatusCode};
use http_body_util::BodyExt;
use jiff::{SignedDuration, Timestamp};
use ocash_app::Clock;
use ocash_server::config::Config;
use ocash_server::{AppState, router};
use serde_json::Value;
use tower::ServiceExt;

pub const ORIGIN: &str = "http://127.0.0.1:7342";
pub const HOST: &str = "127.0.0.1:7342";

/// A clock the test moves by hand.
pub struct ManualClock(Mutex<Timestamp>);

impl ManualClock {
    pub fn new() -> Arc<ManualClock> {
        Arc::new(ManualClock(Mutex::new(
            "2026-03-01T08:00:00Z".parse().unwrap(),
        )))
    }

    pub fn advance(&self, d: SignedDuration) {
        let mut t = self.0.lock().unwrap();
        *t += d;
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

/// The default config with the books folder `books`.
pub fn config(books: &Path) -> Config {
    let mut c = Config::load(None, &|_| None).unwrap();
    c.books_folder = books.to_owned();
    c
}

pub struct TestApp {
    pub state: AppState,
    pub clock: Arc<ManualClock>,
    pub peer: SocketAddr,
}

impl TestApp {
    pub fn new(config: Config) -> TestApp {
        let clock = ManualClock::new();
        TestApp {
            state: AppState::new(config, clock.clone()),
            clock,
            peer: "127.0.0.1:50000".parse().unwrap(),
        }
    }

    pub fn from(mut self, peer: &str) -> TestApp {
        self.peer = peer.parse().unwrap();
        self
    }

    pub fn router(&self) -> Router {
        router(self.state.clone()).layer(MockConnectInfo(self.peer))
    }

    pub async fn send(&self, req: Request<Body>) -> Reply {
        let resp = self.router().oneshot(req).await.unwrap();
        Reply::read(resp).await
    }

    /// A valid API call: POST, JSON, `X-Ocash-Request: 1`, our own origin.
    pub async fn api(&self, name: &str, body: Value) -> Reply {
        self.api_with(name, body, &[]).await
    }

    pub async fn api_with(&self, name: &str, body: Value, extra: &[(&str, &str)]) -> Reply {
        let mut b = api_request(name);
        for (k, v) in extra {
            b = b.header(*k, *v);
        }
        self.send(b.body(Body::from(body.to_string())).unwrap())
            .await
    }
}

pub fn api_request(name: &str) -> axum::http::request::Builder {
    Request::builder()
        .method("POST")
        .uri(format!("/api/v1/{name}"))
        .header("host", HOST)
        .header("content-type", "application/json")
        .header("x-ocash-request", "1")
        .header("origin", ORIGIN)
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    async fn read(resp: Response<Body>) -> Reply {
        let status = resp.status();
        let headers = resp.headers().clone();
        let body = resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec();
        Reply {
            status,
            headers,
            body,
        }
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    pub fn code(&self) -> String {
        self.json()["code"].as_str().unwrap_or_default().to_owned()
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .map(|v| v.to_str().unwrap())
            .unwrap_or_default()
    }
}
