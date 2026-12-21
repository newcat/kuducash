//! The one Tauri command, `api` (ADR 0003 decision 2). It routes by the operation's scope
//! and holds no logic of its own.

use std::path::Path;
use std::sync::Arc;

use kuducash_api::dto::import::{ChooseImportFileRequest, OpenImportWindowRequest};
use kuducash_api::dto::lifecycle::{
    ChooseBookFileRequest, ChooseFolderRequest, ChosenPathDto, CreateDefaultsDto, EmptyResponse,
    PathRequest,
};
use kuducash_api::dto::protection::{CopySecretRequest, SaveRecoveryKeyRequest, SavedDto};
use kuducash_api::dto::requests::EmptyRequest;
use kuducash_api::dto::statement::ChooseStatementFileRequest;
use kuducash_api::{ApiError, OPERATIONS, Scope, parse_request, to_response};
use kuducash_app::Origin;
use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime, State, Window};

use crate::clipboard::{SecretClipboard, TauriClipboard, ThreadSleeper};
use crate::windows::{Desktop, locked};

/// Runs operation `name` for window `label`.
pub fn dispatch<R: Runtime>(
    app: &AppHandle<R>,
    desktop: &Desktop,
    label: &str,
    name: &str,
    request: Value,
) -> Result<Value, ApiError> {
    let Some(op) = OPERATIONS.iter().find(|o| o.name == name) else {
        return Err(ApiError::unknown_operation());
    };
    match op.scope {
        Scope::Book => {
            let handle = desktop
                .handle_of(label)
                .ok_or_else(|| ApiError::new("session.missing"))?;
            desktop
                .library
                .with_session(&handle, |session| {
                    kuducash_api::call_book(session, Origin::Desktop, op.name, request)
                })
                .map_err(locked)?
        }
        Scope::Library => desktop.library_call(label, op.name, request),
        Scope::Any => kuducash_api::call_any(op.name, request),
        Scope::Lifecycle => desktop.lifecycle(label, op.name, request),
        Scope::Desktop => with_app(app, desktop, label, op.name, request),
        Scope::Statement => desktop.statement(label, op.name, request),
        // Wired with the transports (price providers plan, Task 17).
        Scope::PriceRun => Err(ApiError::unknown_operation()),
        Scope::Web => Err(ApiError::unknown_operation()),
    }
}

/// Desktop operations that need the app: windows, dialogs and OS folders.
fn with_app<R: Runtime>(
    app: &AppHandle<R>,
    desktop: &Desktop,
    label: &str,
    name: &str,
    request: Value,
) -> Result<Value, ApiError> {
    match name {
        "request_open" => {
            let req: PathRequest = parse_request(request)?;
            to_response(&crate::os_open::request_open(
                app,
                label,
                Path::new(&req.path),
            )?)
        }
        "create_defaults" => {
            parse_request::<EmptyRequest>(request)?;
            let folder = app
                .path()
                .document_dir()
                .or_else(|_| app.path().home_dir())
                .map_err(|_| ApiError::new("storage.folder_not_writable"))?;
            to_response(&CreateDefaultsDto {
                folder: folder.to_string_lossy().into_owned(),
            })
        }
        "choose_folder" => {
            let req: ChooseFolderRequest = parse_request(request)?;
            let path = crate::dialogs::choose_folder(app, label, &req.current)?;
            to_response(&ChosenPathDto { path })
        }
        "choose_book_file" => {
            let req: ChooseBookFileRequest = parse_request(request)?;
            let path =
                crate::dialogs::choose_book_file(app, label, &req.book_files, &req.all_files)?;
            to_response(&ChosenPathDto { path })
        }
        "choose_import_file" => {
            let req: ChooseImportFileRequest = parse_request(request)?;
            let path =
                crate::dialogs::choose_import_file(app, label, &req.gnucash_files, &req.all_files)?;
            to_response(&ChosenPathDto { path })
        }
        "choose_statement_file" => {
            let req: ChooseStatementFileRequest = parse_request(request)?;
            let path = crate::dialogs::choose_statement_file(
                app,
                label,
                &req.statement_files,
                &req.all_files,
            )?;
            to_response(&ChosenPathDto { path })
        }
        "open_import_window" => {
            let req: OpenImportWindowRequest = parse_request(request)?;
            crate::os_open::open_import_window(app, req.path.map(std::path::PathBuf::from))?;
            to_response(&EmptyResponse {})
        }
        "copy_secret" => {
            let req: CopySecretRequest = parse_request(request)?;
            let text = req.text.into_zeroizing();
            let clipboard = SecretClipboard::new(
                Arc::new(TauriClipboard(app.clone())),
                Arc::new(ThreadSleeper),
            );
            // The timer thread runs on its own; nobody waits for it.
            drop(clipboard.copy(&text)?);
            to_response(&EmptyResponse {})
        }
        "save_recovery_key" => {
            let req: SaveRecoveryKeyRequest = parse_request(request)?;
            let contents = req.contents.into_zeroizing();
            let mut failed = None;
            let saved = crate::dialogs::save_secret_with(
                |name| match crate::dialogs::choose_save_path(app, label, name) {
                    Ok(path) => path,
                    Err(e) => {
                        failed = Some(e);
                        None
                    }
                },
                &req.default_name,
                &contents,
            )?;
            if let Some(e) = failed {
                return Err(e);
            }
            to_response(&SavedDto { saved })
        }
        "print_window" => {
            parse_request::<EmptyRequest>(request)?;
            app.get_webview_window(label)
                .ok_or_else(|| ApiError::new("window.print_failed"))?
                .print()
                .map_err(|_| ApiError::new("window.print_failed"))?;
            to_response(&EmptyResponse {})
        }
        "show_in_folder" => {
            let req: PathRequest = parse_request(request)?;
            tauri_plugin_opener::reveal_item_in_dir(&req.path)
                .map_err(|_| ApiError::new("window.show_in_folder_failed"))?;
            to_response(&EmptyResponse {})
        }
        _ => desktop.call(label, name, request),
    }
}

/// Runs off the main thread, so key derivation doesn't freeze the window.
#[tauri::command(async)]
pub fn api<R: Runtime>(
    app: AppHandle<R>,
    window: Window<R>,
    state: State<'_, Desktop>,
    name: String,
    request: Value,
) -> Result<Value, ApiError> {
    dispatch(&app, state.inner(), window.label(), &name, request)
}
