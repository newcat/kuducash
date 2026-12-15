//! The web-mode operations: the start screen, unlocking and sessions (NFR-SECURITY 4–5,
//! FEAT-UNLOCK §6, DOM-BOOK rule 22).

use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use kuducash_api::dto::lifecycle::{
    BookFileDto, BookInfoDto, BookListDto, EmptyResponse, FailedAttemptsDto, ServerInfoDto,
    SessionStatusDto, UnlockRequest, UnlockResultDto,
};
use kuducash_api::{ApiError, parse_request, to_response};
use kuducash_app::library::{BookHandle, resolve_in_folder};
use kuducash_app::open::OpenOutcome;
use kuducash_app::ports::{BookFiles, FileKind};
use kuducash_storage_sqlite::SqliteBookFiles;
use serde_json::Value;

use crate::AppState;
use crate::api::{blocking, error_response, respond};
use crate::client::Client;
use crate::gate::Busy;
use crate::limiter::RetryAfter;
use crate::sessions::{EndReason, Rejected, Resolved, SessionId};

pub const COOKIE_NAME: &str = "kuducash_session";

/// The session cookie's value, if the request has one.
#[must_use]
pub fn session_cookie(headers: &HeaderMap) -> Option<SessionId> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE_NAME)
        .map(|(_, value)| SessionId::from_cookie(value))
}

/// Whether the request says it isn't user activity (decision 5).
#[must_use]
pub fn is_background(headers: &HeaderMap) -> bool {
    headers
        .get("x-kuducash-background")
        .is_some_and(|v| v == "1")
}

/// The caller's live session. A session that ended just now gives its handle back to the
/// library, which closes the book when it was the last.
pub async fn session(
    state: &AppState,
    headers: &HeaderMap,
    background: bool,
) -> Result<Resolved, ApiError> {
    let Some(cookie) = session_cookie(headers) else {
        return Err(ApiError::new("session.missing"));
    };
    match state
        .sessions
        .resolve(&cookie, state.clock.now(), background)
    {
        Ok(r) => Ok(r),
        Err(Rejected { error, release }) => {
            release_all(state, release.into_iter().collect()).await;
            Err(error)
        }
    }
}

/// Gives handles back to the library off the async threads.
pub async fn release_all(state: &AppState, handles: Vec<BookHandle>) {
    if handles.is_empty() {
        return;
    }
    let state = state.clone();
    let _ = blocking(move || {
        for h in handles {
            if state.library.release(h).is_err() {
                tracing::error!(code = "web.release_failed", "closing a book failed");
            }
        }
        Ok(())
    })
    .await;
}

pub async fn handle(
    state: &AppState,
    client: Client,
    headers: &HeaderMap,
    name: &str,
    request: Value,
) -> Response {
    let result = match name {
        "server_info" => server_info(state, client, request),
        "list_books" => list_books(state, request).await,
        "unlock" => return unlock(state, client, headers, request).await,
        "lock" => return lock(state, headers, request).await,
        "lock_everywhere" => lock_everywhere(state, headers, request).await,
        "session_touch" => {
            match parse_request::<kuducash_api::dto::requests::EmptyRequest>(request) {
                Ok(_) => session(state, headers, false)
                    .await
                    .and_then(|_| to_response(&EmptyResponse {})),
                Err(e) => Err(e),
            }
        }
        "session_status" => session_status(state, headers, request).await,
        _ => Err(ApiError::unknown_operation()),
    };
    respond(result)
}

fn server_info(state: &AppState, client: Client, request: Value) -> Result<Value, ApiError> {
    parse_request::<kuducash_api::dto::requests::EmptyRequest>(request)?;
    to_response(&ServerInfoDto {
        show_book_list: state.config.show_book_list,
        unlock_allowed: client.unlock_allowed(&state.config),
        idle_timeout_minutes: state.config.idle_timeout_minutes,
        session_max_hours: state.config.session_max_hours,
    })
}

async fn list_books(state: &AppState, request: Value) -> Result<Value, ApiError> {
    parse_request::<kuducash_api::dto::requests::EmptyRequest>(request)?;
    if !state.config.show_book_list {
        return Err(ApiError::new("web.book_list_hidden"));
    }
    let s = state.clone();
    let entries = blocking(move || Ok(s.library.list_folder(&s.config.books_folder)?)).await?;
    to_response(&BookListDto {
        books: entries
            .into_iter()
            .map(|e| BookFileDto {
                file_name: e.file_name,
                status: e.kind.into(),
            })
            .collect(),
    })
}

pub(crate) fn cookie_header(value: &str, client: Client) -> HeaderValue {
    let secure = if client.https { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{COOKIE_NAME}={value}; HttpOnly; SameSite=Strict; Path=/{secure}"
    ))
    .expect("a hex cookie is a valid header value")
}

async fn unlock(state: &AppState, client: Client, headers: &HeaderMap, request: Value) -> Response {
    match unlock_inner(state, client, headers, request).await {
        Ok((body, cookie)) => {
            let mut resp = respond(to_response(&body));
            if let Some(c) = cookie {
                resp.headers_mut().insert(SET_COOKIE, c);
            }
            resp
        }
        Err(e) => error_response(&e),
    }
}

async fn unlock_inner(
    state: &AppState,
    client: Client,
    headers: &HeaderMap,
    request: Value,
) -> Result<(UnlockResultDto, Option<HeaderValue>), ApiError> {
    let req: UnlockRequest = parse_request(request)?;
    if !client.unlock_allowed(&state.config) {
        return Err(ApiError::new("unlock.insecure_http"));
    }
    let attempt = match state.limiter.begin(client.addr, state.clock.now()) {
        Ok(a) => a,
        Err(RetryAfter(seconds)) => {
            return Err(ApiError::new("unlock.too_many_attempts")
                .with("retry_after_seconds", seconds.to_string()));
        }
    };
    let path = resolve_in_folder(&state.config.books_folder, &req.file_name)?;
    let probe_path = path.clone();
    match blocking(move || Ok(SqliteBookFiles.probe(&probe_path)?)).await? {
        None => return Ok((UnlockResultDto::NotFound, None)),
        Some(FileKind::Plain) => return Ok((UnlockResultDto::Unencrypted, None)),
        Some(FileKind::NotAKuduCashBook | FileKind::Encrypted) => {}
    }
    let key = req.key.into_book_key()?;
    // Kept for a migration the user still has to agree to (plan decision 9).
    let retained = key.duplicate();
    let s = state.clone();
    let open_path = path.clone();
    let outcome = blocking(move || {
        let _permit = s
            .gate
            .enter()
            .map_err(|Busy| ApiError::new("unlock.busy"))?;
        Ok(s.library.open(&open_path, Some(key))?)
    })
    .await?;
    if let OpenOutcome::WrongKey = outcome {
        tracing::warn!(code = "unlock.wrong_key", client = %client.addr, "failed unlock");
        attempt.failed(state.clock.now(), &path);
    } else {
        drop(attempt);
    }
    if let OpenOutcome::NeedsMigration { format_version } = outcome {
        let planned_at = state.clock.now();
        let backup_file_name = kuducash_app::files::backup_file_name(
            &path,
            planned_at,
            kuducash_app::BackupReason::Migration,
        );
        end_previous(state, headers).await;
        let (id, evicted) = state
            .sessions
            .create_pending(path, retained, planned_at, planned_at);
        release_all(state, evicted).await;
        return Ok((
            UnlockResultDto::NeedsMigration {
                format_version,
                backup_file_name,
            },
            Some(cookie_header(id.as_str(), client)),
        ));
    }
    drop(retained);
    if let Some(failure) = UnlockResultDto::from_failure(&outcome, String::new) {
        return Ok((failure, None));
    }
    let OpenOutcome::Opened(handle) = outcome else {
        unreachable!("every other outcome is a failure");
    };
    let info = match book_info(state, &handle).await {
        Ok(i) => i,
        Err(e) => {
            release_all(state, vec![handle]).await;
            return Err(e);
        }
    };
    let failed_attempts = state.limiter.success(&path).map(|f| FailedAttemptsDto {
        count: f.count,
        latest_at: f.latest_at.into(),
        latest_address: f.latest_address.to_string(),
    });
    let cookie = start_session(state, client, headers, handle).await;
    Ok((
        UnlockResultDto::Unlocked {
            book: info,
            failed_attempts,
        },
        Some(cookie),
    ))
}

/// The open book's id, name, protection and format version.
pub(crate) async fn book_info(
    state: &AppState,
    handle: &BookHandle,
) -> Result<BookInfoDto, ApiError> {
    let s = state.clone();
    let h = handle.clone();
    blocking(move || {
        s.library.with_session(&h, |session| {
            let book = session.store();
            let meta = book
                .read(|r| r.meta())
                .map_err(|e| ApiError::from(kuducash_app::AppError::from(e)))?;
            Ok::<_, ApiError>(BookInfoDto {
                book_id: meta.book_id.as_uuid().into(),
                name: meta.name.as_str().to_owned(),
                encrypted: book.raw_key().is_some(),
                format_version: meta.format_version,
            })
        })?
    })
    .await
}

/// This browser's previous session ends: its cookie is about to be replaced, and nobody
/// could lock it afterwards.
async fn end_previous(state: &AppState, headers: &HeaderMap) {
    if let Some(previous) = session_cookie(headers) {
        let ended = state
            .sessions
            .end(&previous, EndReason::Locked, state.clock.now());
        release_all(state, ended.into_iter().collect()).await;
    }
}

/// Starts a session on `handle` for this browser and returns its `Set-Cookie`.
pub(crate) async fn start_session(
    state: &AppState,
    client: Client,
    headers: &HeaderMap,
    handle: BookHandle,
) -> HeaderValue {
    end_previous(state, headers).await;
    let (id, evicted) = state.sessions.create(handle, state.clock.now());
    release_all(state, evicted).await;
    cookie_header(id.as_str(), client)
}

async fn lock(state: &AppState, headers: &HeaderMap, request: Value) -> Response {
    if let Err(e) = parse_request::<kuducash_api::dto::requests::EmptyRequest>(request) {
        return error_response(&e);
    }
    // A session waiting for a migration or an import can be locked too.
    if let Err(e) = session(state, headers, false).await
        && e.code != "session.migration_pending"
        && e.code != "session.import_pending"
    {
        return error_response(&e);
    }
    let Some(cookie) = session_cookie(headers) else {
        return error_response(&ApiError::new("session.missing"));
    };
    let released = state
        .sessions
        .end(&cookie, EndReason::Locked, state.clock.now());
    release_all(state, released.into_iter().collect()).await;
    let mut resp = respond(to_response(&EmptyResponse {}));
    resp.headers_mut().insert(
        SET_COOKIE,
        HeaderValue::from_static("kuducash_session=; Max-Age=0; HttpOnly; SameSite=Strict; Path=/"),
    );
    resp.into_response()
}

async fn lock_everywhere(
    state: &AppState,
    headers: &HeaderMap,
    request: Value,
) -> Result<Value, ApiError> {
    parse_request::<kuducash_api::dto::requests::EmptyRequest>(request)?;
    let own = session(state, headers, false).await?;
    let now = state.clock.now();
    if let Some(cookie) = session_cookie(headers) {
        state.sessions.end(&cookie, EndReason::Locked, now);
    }
    state
        .sessions
        .end_all_for(&own.handle.path, EndReason::LockedElsewhere, now);
    // Waits for calls in flight, then closes the book: the key leaves memory.
    let s = state.clone();
    let path = own.handle.path.clone();
    blocking(move || Ok(s.library.close_all(&path)?)).await?;
    to_response(&EmptyResponse {})
}

async fn session_status(
    state: &AppState,
    headers: &HeaderMap,
    request: Value,
) -> Result<Value, ApiError> {
    parse_request::<kuducash_api::dto::requests::EmptyRequest>(request)?;
    let r = match session(state, headers, true).await {
        Err(e) if e.code == "session.import_pending" => {
            // A pending import session has no book yet (ADR 0012 decision 5).
            let cookie = session_cookie(headers).ok_or_else(|| ApiError::new("session.missing"))?;
            let left = state
                .sessions
                .import_time_left(&cookie, state.clock.now())
                .map_err(|r| r.error)?;
            return to_response(&SessionStatusDto {
                idle_seconds_left: left.idle_seconds_left,
                max_seconds_left: left.max_seconds_left,
                file_name: String::new(),
            });
        }
        other => other?,
    };
    let file_name = r
        .handle
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    to_response(&SessionStatusDto {
        idle_seconds_left: r.idle_seconds_left,
        max_seconds_left: r.max_seconds_left,
        file_name,
    })
}
