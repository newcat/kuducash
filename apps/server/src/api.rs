//! `POST /api/v1/<name>`: one route for every operation (ADR 0003). The transport only
//! finds the caller's session and forwards the call; it holds no logic of its own.

use std::net::SocketAddr;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use ocash_api::{ApiError, ErrorKind, OPERATIONS, Scope};
use ocash_app::Origin;
use serde_json::Value;

use crate::AppState;
use crate::client::Client;
use crate::web_ops;

/// A book operation on the caller's session's book.
async fn call_book(
    state: &AppState,
    headers: &HeaderMap,
    name: &'static str,
    request: Value,
) -> Result<Value, ApiError> {
    let background = web_ops::is_background(headers);
    let resolved = web_ops::session(state, headers, background).await?;
    let s = state.clone();
    let result = blocking(move || {
        s.library
            .with_session(&resolved.handle, |session| {
                ocash_api::call_book(session, Origin::Web, name, request)
            })
            .map_err(ApiError::from)?
    })
    .await;
    match result {
        // The book was closed under the session (lock everywhere): say why.
        Err(e) if e.code == "app.book_closed" => Err(web_ops::session(state, headers, true)
            .await
            .err()
            .unwrap_or_else(|| ApiError::new("session.locked_elsewhere"))),
        other => other,
    }
}

/// The HTTP status of an error (decision 9 of the M4 plan).
#[must_use]
pub fn status_of(e: &ApiError) -> StatusCode {
    match e.kind() {
        ErrorKind::BadRequest => StatusCode::BAD_REQUEST,
        ErrorKind::UnknownOperation => StatusCode::NOT_FOUND,
        ErrorKind::Session => StatusCode::UNAUTHORIZED,
        ErrorKind::Forbidden => StatusCode::FORBIDDEN,
        ErrorKind::App => StatusCode::UNPROCESSABLE_ENTITY,
        ErrorKind::RateLimited => StatusCode::TOO_MANY_REQUESTS,
        ErrorKind::Busy => StatusCode::SERVICE_UNAVAILABLE,
        ErrorKind::Internal => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// An error as an HTTP response with the `ApiError` body.
#[must_use]
pub fn error_response(e: &ApiError) -> Response {
    (status_of(e), Json(e)).into_response()
}

/// A call's result as an HTTP response.
#[must_use]
pub fn respond(result: Result<Value, ApiError>) -> Response {
    match result {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => error_response(&e),
    }
}

/// Runs blocking work (SQLite, key derivation) off the async threads.
pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(f)
        .await
        .unwrap_or_else(|_| Err(ApiError::new("api.internal")))
}

pub async fn handle(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(name): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(op) = OPERATIONS.iter().find(|o| o.name == name) else {
        return error_response(&ApiError::unknown_operation());
    };
    let Ok(request) = serde_json::from_slice::<Value>(&body) else {
        return error_response(&ApiError::bad_request());
    };
    let client = Client::resolve(&state.config, peer, &headers);
    let result = match op.scope {
        Scope::Any => blocking(move || ocash_api::call_any(op.name, request)).await,
        Scope::Book => call_book(&state, &headers, op.name, request).await,
        Scope::Web => return web_ops::handle(&state, client, &headers, op.name, request).await,
        Scope::Desktop => Err(ApiError::unknown_operation()),
    };
    respond(result)
}

/// Any other path under `/api/`.
pub async fn not_found() -> Response {
    error_response(&ApiError::unknown_operation())
}
