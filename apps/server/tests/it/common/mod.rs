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
use kuducash_app::Clock;
use kuducash_server::config::Config;
use kuducash_server::{AppState, router};
use serde_json::Value;
use tower::ServiceExt;

pub const ORIGIN: &str = "http://127.0.0.1:7342";
pub const HOST: &str = "127.0.0.1:7342";

/// Server log lines written while tests run, as a sink for the global subscriber.
#[derive(Clone, Default)]
pub struct Capture(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Capture {
    /// Everything logged so far, by every test of this process, without timestamps.
    pub fn logs(&self) -> String {
        without_timestamps(&String::from_utf8(self.0.lock().unwrap().clone()).unwrap())
    }
}

/// The logs without their timestamps: a time such as `22:30:47.113` would otherwise
/// "contain" the amount 47.11, failing the scan at random (NFR-PERFORMANCE 4.1 item 5).
pub fn without_timestamps(logs: &str) -> String {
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

/// The log capture of this test process. The tracing subscriber is global, so it is
/// installed once and every test that scans the logs shares it.
pub fn capture() -> &'static Capture {
    static CAPTURE: std::sync::OnceLock<Capture> = std::sync::OnceLock::new();
    CAPTURE.get_or_init(|| {
        let capture = Capture::default();
        let sink = capture.clone();
        kuducash_server::logging::init_with_writer(move || sink.clone(), "debug");
        capture
    })
}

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

    /// A server whose price providers run on `env` (fakes of the engine and the network).
    pub fn with_price_env(config: Config, env: Arc<kuducash_app::price_run::PriceEnv>) -> TestApp {
        let clock = ManualClock::new();
        TestApp {
            state: AppState::with_price_env_for_tests(config, clock.clone(), env),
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

    /// A valid API call: POST, JSON, `X-KuduCash-Request: 1`, our own origin.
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
        .header("x-kuducash-request", "1")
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

/// Creates an encrypted book `file` named `name` in `dir` and returns its recovery key.
pub fn encrypted_book(dir: &Path, file: &str, name: &str) -> String {
    use kuducash_storage_sqlite::{Encryption, NewBook, Passphrase, create_book};
    let book = create_book(
        NewBook {
            path: &dir.join(file),
            name: Some(kuducash_domain::book::BookName::parse(name).unwrap()),
            default_currency: "EUR",
            encryption: Encryption::Passphrase(
                Passphrase::new("glacier tulip mortar violin").unwrap(),
            ),
            origin: kuducash_app::Origin::Desktop,
        },
        &kuducash_app::SystemClock,
    )
    .unwrap();
    let key = kuducash_app::recovery_key::encode(book.raw_key().unwrap()).to_string();
    book.close().unwrap();
    key
}

/// Creates an unencrypted book.
pub fn plain_book(dir: &Path, file: &str) {
    use kuducash_storage_sqlite::{Encryption, NewBook, create_book};
    create_book(
        NewBook {
            path: &dir.join(file),
            name: None,
            default_currency: "EUR",
            encryption: Encryption::None,
            origin: kuducash_app::Origin::Desktop,
        },
        &kuducash_app::SystemClock,
    )
    .unwrap()
    .close()
    .unwrap();
}

pub fn recovery(file: &str, key: &str) -> Value {
    serde_json::json!({"file_name": file, "key": {"kind": "recovery_key", "recovery_key": key}})
}

impl Reply {
    /// The session cookie's value from `Set-Cookie`.
    pub fn session_cookie(&self) -> String {
        let set = self.header("set-cookie");
        set.strip_prefix("kuducash_session=")
            .and_then(|s| s.split(';').next())
            .unwrap_or_default()
            .to_owned()
    }
}

impl TestApp {
    /// Unlocks with a recovery key and returns the session cookie.
    pub async fn unlock(&self, file: &str, key: &str) -> String {
        let r = self.api("unlock", recovery(file, key)).await;
        assert_eq!(r.status, 200, "{}", r.text());
        assert_eq!(r.json()["kind"], "unlocked", "{}", r.text());
        r.session_cookie()
    }

    /// An API call with a session cookie.
    pub async fn call(&self, cookie: &str, name: &str, body: Value) -> Reply {
        self.api_with(
            name,
            body,
            &[("cookie", &format!("kuducash_session={cookie}"))],
        )
        .await
    }

    /// Creates two EUR accounts and returns (from, to, eur).
    pub async fn accounts(&self, cookie: &str) -> (String, String, String) {
        let mut ids = Vec::new();
        let mut eur = String::new();
        for (name, class) in [("Checking", "asset"), ("Food", "expense")] {
            let r = self
                .call(
                    cookie,
                    "create_account",
                    serde_json::json!({"draft": {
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
        (ids[0].clone(), ids[1].clone(), eur)
    }
}

pub fn transaction(from: &str, to: &str, eur: &str, description: &str, amount: &str) -> Value {
    let neg = format!("-{amount}");
    serde_json::json!({
        "currency": eur, "post_date": "2026-03-01", "number": null,
        "description": description, "notes": null,
        "splits": [
            {"id": null, "account": from, "value": neg, "amount": neg, "memo": "",
             "action": null, "reconcile": {"kind": "not_reconciled"}},
            {"id": null, "account": to, "value": amount, "amount": amount, "memo": "",
             "action": null, "reconcile": {"kind": "not_reconciled"}}
        ]
    })
}

pub fn page(account: &str) -> Value {
    serde_json::json!({"query": {"scope": {"account": account, "include_subaccounts": false}, "order": "newest_first", "sign": "plain", "filter": null}, "offset": 0, "limit": 500})
}
