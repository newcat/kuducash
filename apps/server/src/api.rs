//! `POST /api/v1/<name>`: one route for every operation (ADR 0003). The transport only
//! finds the caller's session and forwards the call; it holds no logic of its own.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::header::RETRY_AFTER;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use kuducash_api::price_run::{PriceRunCall, price_run_call, run_id_of};
use kuducash_api::statement::{StatementCall, statement_call};
use kuducash_api::{ApiError, ErrorKind, OPERATIONS, Operation, Scope};
use kuducash_app::Origin;
use serde_json::Value;

use crate::AppState;
use crate::client::Client;
use crate::limiter::RetryAfter;
use crate::sessions::EndReason;
use crate::{lifecycle, web_ops};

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
                kuducash_api::call_book(session, Origin::Web, name, request)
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

/// A bank statement operation on the caller's session's book (FEAT-IMPORT-BANK). The
/// session's sources are its own: they are named by the owner of its cookie.
async fn call_statement(
    state: &AppState,
    headers: &HeaderMap,
    name: &'static str,
    request: Value,
) -> Result<Value, ApiError> {
    let background = web_ops::is_background(headers);
    let resolved = web_ops::session(state, headers, background).await?;
    let cookie =
        web_ops::session_cookie(headers).ok_or_else(|| ApiError::new("session.missing"))?;
    let owner = crate::sessions::owner_of(&cookie);
    let s = state.clone();
    let result = blocking(move || {
        let call = StatementCall {
            sources: &s.statements,
            library: &s.library,
            handle: &resolved.handle,
            owner: &owner,
        };
        statement_call(&call, name, request)
    })
    .await;
    match result {
        Err(e) if e.code == "app.book_closed" => Err(web_ops::session(state, headers, true)
            .await
            .err()
            .unwrap_or_else(|| ApiError::new("session.locked_elsewhere"))),
        other => other,
    }
}

/// How long a run may take before the server gives up on it (FEAT-PRICE-PROVIDERS 7.4).
/// The script's own limit is 30 s; this covers waiting for a slot.
const PRICE_RUN_TIMEOUT: Duration = Duration::from_secs(45);

/// A price run operation on the caller's session's book. The run's owner and its slot
/// are both the session, so a session has 4 runs at a time and ending it cancels them.
async fn call_price_run(
    state: &AppState,
    headers: &HeaderMap,
    name: &'static str,
    request: Value,
) -> Result<Value, ApiError> {
    let background = web_ops::is_background(headers);
    let resolved = web_ops::session(state, headers, background).await?;
    let cookie =
        web_ops::session_cookie(headers).ok_or_else(|| ApiError::new("session.missing"))?;
    let owner = crate::sessions::owner_of(&cookie);
    let run_id = run_id_of(&request);
    let (s, o) = (state.clone(), owner.clone());
    let work = blocking(move || {
        let call = PriceRunCall {
            library: &s.library,
            handle: &resolved.handle,
            owner: &o,
            slot: &o,
        };
        price_run_call(&call, name, request)
    });
    let result = match tokio::time::timeout(PRICE_RUN_TIMEOUT, work).await {
        Ok(result) => result,
        Err(_) => {
            // The blocking thread ends once the run sees its cancellation.
            if let Some(id) = run_id {
                state.price_env.runs.cancel(&owner, id);
            }
            Err(ApiError::new("api.timeout"))
        }
    };
    match result {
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
        ErrorKind::Cancelled => StatusCode::CONFLICT,
        ErrorKind::Internal => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// An error as an HTTP response with the `ApiError` body; a rate limit also gets
/// `Retry-After` (NFR-SECURITY 5.1).
#[must_use]
pub fn error_response(e: &ApiError) -> Response {
    let mut resp = (status_of(e), Json(e)).into_response();
    if let Some(value) = e
        .params
        .get("retry_after_seconds")
        .and_then(|s| HeaderValue::from_str(s).ok())
    {
        resp.headers_mut().insert(RETRY_AFTER, value);
    }
    resp
}

/// Runs work that sees a passphrase or key under the unlock rules (NFR-SECURITY 5), in
/// the order of `unlock`: refused over plain HTTP from another machine, then the
/// limiter, then the derivation gate. A wrong key counts against the address and, with
/// `book`, is listed for that book's next unlock.
pub async fn guarded<T: Send + 'static>(
    state: &AppState,
    client: Client,
    book: Option<PathBuf>,
    work: impl FnOnce() -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    if !client.unlock_allowed(&state.config) {
        return Err(ApiError::new("unlock.insecure_http"));
    }
    let attempt = state
        .limiter
        .begin(client.addr, state.clock.now())
        .map_err(too_many)?;
    let s = state.clone();
    let result = blocking(move || {
        let _permit = s.gate.enter().map_err(|_| ApiError::new("unlock.busy"))?;
        work()
    })
    .await;
    if let (Err(e), Some(book)) = (&result, book)
        && e.code == "app.wrong_key"
    {
        tracing::warn!(code = "unlock.wrong_key", client = %client.addr, "wrong key");
        attempt.failed(state.clock.now(), &book);
    }
    result
}

/// The limiter's refusal as an error with `Retry-After`.
#[must_use]
pub fn too_many(RetryAfter(seconds): RetryAfter) -> ApiError {
    ApiError::new("unlock.too_many_attempts").with("retry_after_seconds", seconds.to_string())
}

/// An operation on the file of the caller's session's book (FEAT-BOOK-ENCRYPTION).
async fn call_library(
    state: &AppState,
    client: Client,
    headers: &HeaderMap,
    op: &'static Operation,
    request: Value,
) -> Result<Value, ApiError> {
    let resolved = web_ops::session(state, headers, false).await?;
    let path = resolved.handle.path.clone();
    let s = state.clone();
    let h = resolved.handle.clone();
    let name = op.name;
    let work = move || kuducash_api::call_library(&s.library, &h, Origin::Web, name, request);
    let result = if op.secret {
        guarded(state, client, Some(path.clone()), work).await
    } else {
        blocking(work).await
    };
    // The other sessions knew the old passphrase; they end (FEAT-BOOK-ENCRYPTION 4).
    if result.is_ok()
        && name == "change_passphrase"
        && let Some(cookie) = web_ops::session_cookie(headers)
    {
        let ended = state.sessions.end_others_for(
            &path,
            &cookie,
            EndReason::LockedElsewhere,
            state.clock.now(),
        );
        web_ops::release_all(state, ended).await;
    }
    result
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
    if !op.web {
        return error_response(&ApiError::unknown_operation());
    }
    let client = Client::resolve(&state.config, peer, &headers);
    let result = match op.scope {
        Scope::Any if op.secret => {
            guarded(&state, client, None, move || {
                kuducash_api::call_any(op.name, request)
            })
            .await
        }
        Scope::Any => blocking(move || kuducash_api::call_any(op.name, request)).await,
        Scope::Book => call_book(&state, &headers, op.name, request).await,
        Scope::Library => call_library(&state, client, &headers, op, request).await,
        Scope::Lifecycle => {
            return lifecycle::handle(&state, client, &headers, op.name, request).await;
        }
        Scope::Web => return web_ops::handle(&state, client, &headers, op.name, request).await,
        Scope::Statement => call_statement(&state, &headers, op.name, request).await,
        Scope::PriceRun => call_price_run(&state, &headers, op.name, request).await,
        Scope::Desktop => Err(ApiError::unknown_operation()),
    };
    respond(result)
}

/// Any other path under `/api/`.
pub async fn not_found() -> Response {
    error_response(&ApiError::unknown_operation())
}
