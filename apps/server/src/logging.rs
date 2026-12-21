//! Logging (NFR-SECURITY 9): structured JSON lines on stdout, with an allowlist of
//! fields. Request and response bodies are never logged.

use std::time::Instant;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use kuducash_api::OPERATIONS;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

/// Logs to stdout at `info`, unless `RUST_LOG` says otherwise.
pub fn init() {
    init_with_writer(std::io::stdout, "info");
}

/// Logs to `writer` at `level` unless `RUST_LOG` says otherwise; tests capture the output
/// with it.
pub fn init_with_writer<W>(writer: W, level: &str)
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    // The HTTP client's crates log hosts and addresses at debug; price runs reach
    // arbitrary hosts, so those stay off unless `RUST_LOG` asks for them.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(format!(
            "{level},reqwest=warn,hyper=warn,hyper_util=warn,rustls=warn"
        ))
    });
    let _ = tracing_subscriber::fmt()
        .json()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_current_span(false)
        .try_init();
}

/// A panic is logged with its location and a code, nothing else (NFR-SECURITY 9.5).
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        tracing::error!(code = "panic", location = %location, "panic");
    }));
}

/// The operation's name for the log: a known API operation, `api` for anything else
/// under `/api/`, or `static`.
fn op_of(path: &str) -> &'static str {
    match path.strip_prefix("/api/v1/") {
        Some(name) => OPERATIONS
            .iter()
            .find(|o| o.name == name)
            .map_or("api", |o| o.name),
        None if path.starts_with("/api/") => "api",
        None => "static",
    }
}

/// One line per request: operation, status and duration.
pub async fn requests(req: Request, next: Next) -> Response {
    let op = op_of(req.uri().path());
    let start = Instant::now();
    let resp = next.run(req).await;
    let duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    tracing::info!(op, status = resp.status().as_u16(), duration_ms, "request");
    resp
}
