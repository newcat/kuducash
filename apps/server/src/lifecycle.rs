//! Creating and migrating books in web mode (FEAT-BOOK-CREATE 6, DOM-BOOK rule 17).

use axum::http::HeaderMap;
use axum::http::header::SET_COOKIE;
use axum::response::Response;
use kuducash_api::dto::lifecycle::{
    CreateBookDto, CreateBookRequest, EmptyResponse, MigrateResultDto, OpenResultDto, ProtectionDto,
};
use kuducash_api::dto::requests::EmptyRequest;
use kuducash_api::import::{ImportCall, ImportOutcome, import_lifecycle_call, imported_response};
use kuducash_api::wire::RecoveryKeyText;
use kuducash_api::{ApiError, parse_request, to_response};
use kuducash_app::Origin;
use kuducash_app::library::MigrateOutcome;
use kuducash_app::open::OpenOutcome;
use kuducash_app::secret::NewEncryption;
use kuducash_domain::book::BookName;
use serde_json::Value;

use crate::AppState;
use crate::api::{blocking, error_response, respond, too_many};
use crate::client::Client;
use crate::gate::Busy;
use crate::sessions::{EndReason, Rejected};
use crate::web_ops::{book_info, release_all, session_cookie, start_session};

pub async fn handle(
    state: &AppState,
    client: Client,
    headers: &HeaderMap,
    name: &str,
    request: Value,
) -> Response {
    match name {
        "create_book" => match create_book(state, client, headers, request).await {
            Ok((body, cookie)) => {
                let mut resp = respond(to_response(&body));
                resp.headers_mut().insert(SET_COOKIE, cookie);
                resp
            }
            Err(e) => error_response(&e),
        },
        "migrate_book" => respond(migrate_book(state, headers, request).await),
        "cancel_migration" => respond(cancel_migration(state, headers, request).await),
        "import_check"
        | "import_items"
        | "import_progress"
        | "cancel_import"
        | "discard_import_source"
        | "import_gnucash" => respond(import(state, client, headers, name, request).await),
        _ => error_response(&ApiError::unknown_operation()),
    }
}

/// Creates a protected book in the books folder and starts a session on it, as an unlock
/// does. Every attempt counts against the address (FEAT-BOOK-CREATE 6).
async fn create_book(
    state: &AppState,
    client: Client,
    headers: &HeaderMap,
    request: Value,
) -> Result<(CreateBookDto, axum::http::HeaderValue), ApiError> {
    let req: CreateBookRequest = parse_request(request)?;
    if !client.unlock_allowed(&state.config) {
        return Err(ApiError::new("unlock.insecure_http"));
    }
    let attempt = state
        .limiter
        .begin(client.addr, state.clock.now())
        .map_err(too_many)?;
    attempt.counted(state.clock.now());
    if req.folder.is_some() {
        return Err(ApiError::bad_field("folder"));
    }
    let ProtectionDto::Passphrase { passphrase } = req.protection else {
        // Web mode serves encrypted books only (ADR 0007).
        return Err(ApiError::new("book.protection_required"));
    };
    let passphrase = passphrase.into_passphrase()?;
    let name = BookName::parse(&req.name).map_err(|e| ApiError::new(e.code()))?;
    let s = state.clone();
    let currency = req.default_currency;
    let created = blocking(move || {
        let _permit = s
            .gate
            .enter()
            .map_err(|Busy| ApiError::new("unlock.busy"))?;
        Ok(s.library.create(
            &s.config.books_folder,
            name,
            &currency,
            NewEncryption::Passphrase(passphrase),
            Origin::Web,
        )?)
    })
    .await?;
    drop(attempt);
    let handle = created.handle;
    let s = state.clone();
    let h = handle.clone();
    let raw = blocking(move || Ok(s.library.raw_key_of(&h)?)).await;
    let info = book_info(state, &handle).await;
    let (raw, info) = match (raw, info) {
        (Ok(Some(raw)), Ok(info)) => (raw, info),
        (Err(e), _) | (_, Err(e)) => {
            release_all(state, vec![handle]).await;
            return Err(e);
        }
        (Ok(None), _) => {
            release_all(state, vec![handle]).await;
            return Err(ApiError::new("app.not_protected"));
        }
    };
    let cookie = start_session(state, client, headers, handle).await;
    Ok((
        CreateBookDto {
            book: info,
            file_name: created.file_name,
            recovery_key: Some(RecoveryKeyText::from_raw(&raw)),
        },
        cookie,
    ))
}

/// An import operation on the caller's session's uploads (ADR 0012). `import_gnucash`
/// passes the gate of `create_book`; the new book replaces what the session showed.
async fn import(
    state: &AppState,
    client: Client,
    headers: &HeaderMap,
    name: &str,
    request: Value,
) -> Result<Value, ApiError> {
    let name = name.to_owned();
    let Some(cookie) = session_cookie(headers) else {
        return Err(ApiError::new("session.missing"));
    };
    let background = crate::web_ops::is_background(headers);
    let owner = match state
        .sessions
        .import_owner(&cookie, state.clock.now(), background)
    {
        Ok(o) => o,
        Err(Rejected { error, release }) => {
            release_all(state, release.into_iter().collect()).await;
            return Err(error);
        }
    };
    let secret = name == "import_gnucash";
    let discard = name == "discard_import_source";
    let attempt = if secret {
        if !client.unlock_allowed(&state.config) {
            return Err(ApiError::new("unlock.insecure_http"));
        }
        let a = state
            .limiter
            .begin(client.addr, state.clock.now())
            .map_err(too_many)?;
        a.counted(state.clock.now());
        Some(a)
    } else {
        None
    };
    let s = state.clone();
    let o = owner.clone();
    let outcome = blocking(move || {
        // Deriving the new book's key is gated like an unlock.
        let _permit = if secret {
            Some(
                s.gate
                    .enter()
                    .map_err(|Busy| ApiError::new("unlock.busy"))?,
            )
        } else {
            None
        };
        let call = ImportCall {
            sources: &s.imports,
            library: &s.library,
            pending: Some(&s.pending),
            owner: &o,
            books_folder: Some(&s.config.books_folder),
            protection_required: true,
        };
        import_lifecycle_call(&call, &name, request)
    })
    .await?;
    drop(attempt);
    let (created, report) = match outcome {
        ImportOutcome::Response(v) => {
            // Leaving the flow: a pending import session has nothing left to do.
            if discard {
                state.sessions.end_import(&cookie, state.clock.now());
            }
            return Ok(v);
        }
        ImportOutcome::Imported {
            created, report, ..
        } => (created, report),
    };
    let handle = created.handle;
    let s = state.clone();
    let h = handle.clone();
    let raw = blocking(move || Ok(s.library.raw_key_of(&h)?)).await;
    let info = book_info(state, &handle).await;
    let (raw, info) = match (raw, info) {
        (Ok(Some(raw)), Ok(info)) => (raw, info),
        (Err(e), _) | (_, Err(e)) => {
            release_all(state, vec![handle]).await;
            return Err(e);
        }
        (Ok(None), _) => {
            release_all(state, vec![handle]).await;
            return Err(ApiError::new("app.not_protected"));
        }
    };
    match state.sessions.show_imported(&cookie, handle) {
        Ok(previous) => release_all(state, previous.into_iter().collect()).await,
        Err(handle) => {
            release_all(state, vec![handle]).await;
            return Err(ApiError::new("session.locked"));
        }
    }
    // The upload has done its work.
    state.imports.discard_owner(&owner);
    imported_response(
        info,
        created.file_name,
        Some(RecoveryKeyText::from_raw(&raw)),
        &report,
    )
}

/// Migrates the book of the caller's pending session with the key kept for it, and turns
/// the session into a normal one. Any other outcome ends the session.
async fn migrate_book(
    state: &AppState,
    headers: &HeaderMap,
    request: Value,
) -> Result<Value, ApiError> {
    parse_request::<EmptyRequest>(request)?;
    let Some(cookie) = session_cookie(headers) else {
        return Err(ApiError::new("session.missing"));
    };
    let migration = match state.sessions.begin_migration(&cookie, state.clock.now()) {
        Ok(m) => m,
        Err(Rejected { error, release }) => {
            release_all(state, release.into_iter().collect()).await;
            return Err(error);
        }
    };
    let s = state.clone();
    let path = migration.path.clone();
    let outcome = blocking(move || {
        let _permit = s
            .gate
            .enter()
            .map_err(|Busy| ApiError::new("unlock.busy"))?;
        Ok(s.library.migrate(
            &migration.path,
            Some(migration.key),
            Origin::Web,
            migration.planned_at,
        )?)
    })
    .await;
    let end = |state: &AppState| {
        state
            .sessions
            .end(&cookie, EndReason::Locked, state.clock.now())
    };
    let result = match outcome {
        Ok(MigrateOutcome::Done(OpenOutcome::Opened(handle))) => {
            let info = match book_info(state, &handle).await {
                Ok(info) => info,
                Err(e) => {
                    end(state);
                    release_all(state, vec![handle]).await;
                    return Err(e);
                }
            };
            if let Err(handle) = state.sessions.promote(&cookie, handle) {
                release_all(state, vec![handle]).await;
                return Err(ApiError::new("session.locked"));
            }
            MigrateResultDto::Opened { book: info }
        }
        Ok(MigrateOutcome::Failed { backup }) => {
            end(state);
            MigrateResultDto::Failed {
                // A file name only: it's next to the book in the books folder.
                backup: backup
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            }
        }
        Ok(MigrateOutcome::Done(other)) => {
            end(state);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            MigrateResultDto::Other {
                result: OpenResultDto::from_outcome(
                    other,
                    move || name,
                    |h| {
                        // Unreachable: `Opened` is handled above.
                        Err(ApiError::new("api.internal")).inspect_err(|_| drop(h))
                    },
                )?,
            }
        }
        Err(e) => {
            end(state);
            return Err(e);
        }
    };
    to_response(&result)
}

/// The user declined the migration: the pending session ends and the key leaves memory.
async fn cancel_migration(
    state: &AppState,
    headers: &HeaderMap,
    request: Value,
) -> Result<Value, ApiError> {
    parse_request::<EmptyRequest>(request)?;
    let Some(cookie) = session_cookie(headers) else {
        return Err(ApiError::new("session.missing"));
    };
    state
        .sessions
        .end_pending(&cookie, state.clock.now())
        .map_err(|r| r.error)?;
    to_response(&EmptyResponse {})
}
