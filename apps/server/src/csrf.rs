//! CSRF protection for the API (NFR-SECURITY 5.5): every request must be a JSON `POST`
//! with `X-KuduCash-Request: 1` from the server's own origin. Rejected requests run nothing.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::{CONTENT_TYPE, HOST, ORIGIN};
use axum::http::{HeaderMap, Method};
use axum::middleware::Next;
use axum::response::Response;
use kuducash_api::ApiError;

use crate::AppState;
use crate::api::error_response;
use crate::client::Client;

fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
}

/// Whether `host` (with an optional port) is an IP literal or `localhost`.
fn is_address_or_localhost(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix('[') {
        rest.split_once(']').map_or("", |(inside, _)| inside)
    } else {
        host.rsplit_once(':').map_or(host, |(name, _)| name)
    };
    name.eq_ignore_ascii_case("localhost") || name.parse::<std::net::IpAddr>().is_ok()
}

/// The origin browsers send for this server: `public_origin`, or the scheme and `Host`.
fn expected_origin(state: &AppState, client: Client, headers: &HeaderMap) -> Option<String> {
    if let Some(o) = &state.config.public_origin {
        return Some(o.trim_end_matches('/').to_owned());
    }
    let host = headers.get(HOST)?.to_str().ok()?;
    // Without a configured origin, only an address or `localhost` is accepted as the
    // host: a DNS name could be rebound to this server by a hostile site, which would
    // then pass as same-origin.
    if !is_address_or_localhost(host) {
        return None;
    }
    let scheme = if client.https { "https" } else { "http" };
    Some(format!("{scheme}://{host}"))
}

fn is_octet_stream(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/octet-stream"))
}

pub async fn check(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    run(&state, peer, req, next, is_json).await
}

/// The same rules for `POST /api/v1/upload`, whose body is the raw file
/// (`application/octet-stream`, ADR 0012 decision 4).
pub async fn check_upload(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    run(&state, peer, req, next, is_octet_stream).await
}

async fn run(
    state: &AppState,
    peer: SocketAddr,
    req: Request,
    next: Next,
    content_type_ok: fn(&HeaderMap) -> bool,
) -> Response {
    let headers = req.headers();
    let client = Client::resolve(&state.config, peer, headers);
    let origin_ok = match (
        headers.get(ORIGIN).and_then(|v| v.to_str().ok()),
        expected_origin(state, client, headers),
    ) {
        (Some(sent), Some(expected)) => sent == expected,
        _ => false,
    };
    let ok = req.method() == Method::POST
        && content_type_ok(headers)
        && headers.get("x-kuducash-request").is_some_and(|v| v == "1")
        && origin_ok;
    if !ok {
        return error_response(&ApiError::new("api.csrf"));
    }
    next.run(req).await
}
