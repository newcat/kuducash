//! `POST /api/v1/upload` (ADR 0012 decision 4): a GnuCash file for the import, streamed
//! to a temporary file outside the books folder. It answers with an import source token
//! and, without a session, starts a pending import session (decision 5). The file's name
//! and contents are never logged.

use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::extract::{ConnectInfo, State};
use axum::http::header::{CONTENT_LENGTH, SET_COOKIE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use kuducash_api::{ApiError, to_response};
use kuducash_app::statement::StatementSources;
use serde_json::Value;

use crate::AppState;
use crate::api::{blocking, error_response, respond, too_many};
use crate::client::Client;
use crate::sessions::{EndReason, MAX_IMPORT_SESSIONS, SessionId, owner_of};
use crate::web_ops::{cookie_header, session_cookie};

/// The header naming what is uploaded: `book` (a GnuCash file, the default) or
/// `statement` (a bank statement, FEAT-IMPORT-BANK).
pub const UPLOAD_KIND_HEADER: &str = "x-kuducash-upload-kind";

/// The header carrying the file's name, percent-encoded.
pub const FILE_NAME_HEADER: &str = "x-kuducash-file-name";

pub async fn handle(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let client = Client::resolve(&state.config, peer, &headers);
    match upload(&state, client, &headers, body).await {
        Ok((value, cookie)) => {
            let mut resp = respond(Ok(value));
            if let Some(c) = cookie {
                resp.headers_mut().insert(SET_COOKIE, c);
            }
            resp
        }
        Err(e) if e.code == "import.too_large" => {
            (StatusCode::PAYLOAD_TOO_LARGE, axum::Json(e)).into_response()
        }
        Err(e) => error_response(&e),
    }
}

/// The caller's session, if it can own an upload: `Some(owner)` for a live book or
/// pending import session, `None` without one (a new pending import session is started).
fn caller(state: &AppState, headers: &HeaderMap) -> Result<Option<String>, ApiError> {
    let Some(cookie) = session_cookie(headers) else {
        return Ok(None);
    };
    match state
        .sessions
        .import_owner(&cookie, state.clock.now(), false)
    {
        Ok(owner) => Ok(Some(owner)),
        // A session waiting for its migration can't import meanwhile.
        Err(r) if r.error.code == "session.migration_pending" => Err(r.error),
        // An ended session's cookie: start afresh. (An expired session's handle was
        // released by the sweep; `import_owner` never returns one to release here.)
        Err(_) => Ok(None),
    }
}

async fn upload(
    state: &AppState,
    client: Client,
    headers: &HeaderMap,
    body: Body,
) -> Result<(Value, Option<axum::http::HeaderValue>), ApiError> {
    // The same gate as `create_book`: CSRF (the route layer), no plain HTTP from other
    // machines, and the limiter's delays (an upload isn't a key attempt, so it doesn't
    // count as one).
    if !client.unlock_allowed(&state.config) {
        return Err(ApiError::new("unlock.insecure_http"));
    }
    state
        .limiter
        .check(client.addr, state.clock.now())
        .map_err(too_many)?;
    let file_name = file_name(headers).ok_or_else(ApiError::bad_request)?;
    let statement = match headers.get(UPLOAD_KIND_HEADER).map(|v| v.to_str()) {
        None => false,
        Some(Ok("book")) => false,
        Some(Ok("statement")) => true,
        Some(_) => return Err(ApiError::bad_request()),
    };
    if statement {
        return upload_statement(state, headers, body, file_name).await;
    }
    let declared = headers
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > state.config.max_upload_bytes) {
        return Err(ApiError::new("import.too_large"));
    }
    let owner = caller(state, headers)?;
    busy(state, owner.as_deref())?;
    let temp = receive(state, body, state.config.max_upload_bytes).await?;
    // Checked again: another upload may have finished meanwhile.
    busy(state, owner.as_deref())?;
    let (owner, new_session) = match owner {
        Some(o) => (o, None),
        None => {
            let (id, evicted) = state.sessions.create_import(state.clock.now())?;
            crate::web_ops::release_all(state, evicted).await;
            (owner_of(&id), Some(id))
        }
    };
    let path = temp.keep()?;
    let s = state.clone();
    let o = owner.clone();
    let p = path.clone();
    let added =
        blocking(move || kuducash_api::import::source_response(&s.imports, &o, p, file_name, true))
            .await;
    match added {
        Ok(dto) => {
            tracing::info!(code = "import.uploaded", "upload received");
            Ok((
                to_response(&dto)?,
                new_session.map(|id| cookie_header(id.as_str(), client)),
            ))
        }
        Err(e) => {
            // The refused file is deleted by `add`; a session started for it ends.
            let _ = state.pending.end(&path);
            if let Some(id) = new_session {
                end_new(state, &id);
            }
            Err(e)
        }
    }
}

/// A bank statement: needs a normal session with an open book, which owns the upload
/// (FEAT-IMPORT-BANK 3.4). It never starts a session.
async fn upload_statement(
    state: &AppState,
    headers: &HeaderMap,
    body: Body,
    file_name: String,
) -> Result<(Value, Option<axum::http::HeaderValue>), ApiError> {
    let limit = state.config.max_statement_upload_bytes;
    let declared = headers
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > limit) {
        return Err(ApiError::new("import.too_large"));
    }
    let resolved = crate::web_ops::session(state, headers, false).await?;
    let cookie = session_cookie(headers).ok_or_else(|| ApiError::new("session.missing"))?;
    let owner = owner_of(&cookie);
    statement_busy(state, &owner)?;
    let temp = receive(state, body, limit).await?;
    // Checked again: another upload may have finished meanwhile.
    statement_busy(state, &owner)?;
    let path = temp.keep()?;
    let s = state.clone();
    let p = path.clone();
    let added = blocking(move || {
        let book = s.library.book_id_of(&resolved.handle)?;
        kuducash_api::statement::statement_source_response(
            &s.statements,
            &owner,
            book,
            p,
            file_name,
            true,
        )
    })
    .await;
    match added {
        Ok(dto) => {
            tracing::info!(code = "import.uploaded", "upload received");
            Ok((to_response(&dto)?, None))
        }
        Err(e) => {
            // The refused file is deleted by `add`.
            let _ = state.pending.end(&path);
            Err(e)
        }
    }
}

fn statement_busy(state: &AppState, owner: &str) -> Result<(), ApiError> {
    if state.statements.count(owner).0 >= StatementSources::MAX_PER_OWNER {
        return Err(ApiError::new("import.busy"));
    }
    Ok(())
}

fn end_new(state: &AppState, id: &SessionId) {
    let _ = state.sessions.end(id, EndReason::Locked, state.clock.now());
}

/// One upload per session and `MAX_IMPORT_SESSIONS` on the server (decision 5).
fn busy(state: &AppState, owner: Option<&str>) -> Result<(), ApiError> {
    let (own, all) = state.imports.count(owner.unwrap_or(""));
    if (owner.is_some() && own >= 1) || all >= MAX_IMPORT_SESSIONS {
        return Err(ApiError::new("import.busy"));
    }
    Ok(())
}

/// The file name from the header: percent-decoded, its final path component only.
fn file_name(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(FILE_NAME_HEADER)?.to_str().ok()?;
    let decoded = percent_decode(raw)?;
    let last = decoded
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned();
    if last.is_empty() || last == "." || last == ".." || last.chars().any(char::is_control) {
        return None;
    }
    Some(last)
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A file being received: deleted and unlisted unless kept.
struct Temp<'a> {
    state: &'a AppState,
    path: PathBuf,
    kept: bool,
}

impl Temp<'_> {
    fn keep(mut self) -> Result<PathBuf, ApiError> {
        self.kept = true;
        Ok(std::mem::take(&mut self.path))
    }
}

impl Drop for Temp<'_> {
    fn drop(&mut self) {
        if !self.kept {
            let _ = std::fs::remove_file(&self.path);
            let _ = self.state.pending.end(&self.path);
        }
    }
}

/// Streams the body to a new file (mode 0600) in the upload folder, listed in the
/// journal first so a crash leaves nothing behind after the next start.
async fn receive(state: &AppState, body: Body, limit: u64) -> Result<Temp<'_>, ApiError> {
    let path = upload_path(&state.config.upload_folder)?;
    state
        .pending
        .begin(&path)
        .map_err(|_| ApiError::new("storage.io"))?;
    let temp = Temp {
        state,
        path,
        kept: false,
    };
    let mut file = create_private(&temp.path).map_err(|_| ApiError::new("storage.io"))?;
    let mut body = body;
    let mut received: u64 = 0;
    while let Some(frame) = body.frame().await {
        // An interrupted upload ends here; `temp` deletes the partial file.
        let frame = frame.map_err(|_| ApiError::bad_request())?;
        let Ok(data) = frame.into_data() else {
            continue;
        };
        received = received.saturating_add(data.len() as u64);
        if received > limit {
            return Err(ApiError::new("import.too_large"));
        }
        file.write_all(&data)
            .map_err(|_| ApiError::new("storage.io"))?;
    }
    file.sync_all().map_err(|_| ApiError::new("storage.io"))?;
    Ok(temp)
}

fn upload_path(folder: &Path) -> Result<PathBuf, ApiError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| ApiError::new("app.random_source"))?;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(folder.join(format!(".kuducash-upload-{hex}.tmp")))
}

fn create_private(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(v: &str) -> Option<String> {
        let mut h = HeaderMap::new();
        h.insert(FILE_NAME_HEADER, v.parse().unwrap());
        file_name(&h)
    }

    #[test]
    fn file_names_keep_their_last_component() {
        assert_eq!(
            named("Haushalt%202024.gnucash").as_deref(),
            Some("Haushalt 2024.gnucash")
        );
        assert_eq!(named("..%2F..%2Fetc%2Fpasswd").as_deref(), Some("passwd"));
        assert_eq!(
            named("C:%5Cdata%5Cbook.gnucash").as_deref(),
            Some("book.gnucash")
        );
        assert_eq!(named("B%C3%BCcher.xml").as_deref(), Some("Bücher.xml"));
        assert_eq!(named("dir%2F"), None);
        assert_eq!(named(".."), None);
        assert_eq!(named("bad%zz"), None);
        assert_eq!(named("nul%00.gnucash"), None);
    }
}
