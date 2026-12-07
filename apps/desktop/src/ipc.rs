//! The one Tauri command, `api` (ADR 0003 decision 2). It routes by the operation's scope
//! and holds no logic of its own.

use std::path::Path;

use ocash_api::dto::lifecycle::{
    ChooseBookFileRequest, ChooseFolderRequest, ChosenPathDto, CreateDefaultsDto, PathRequest,
};
use ocash_api::dto::requests::EmptyRequest;
use ocash_api::{ApiError, OPERATIONS, Scope, parse_request, to_response};
use ocash_app::Origin;
use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime, State, Window};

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
                    ocash_api::call_book(session, Origin::Desktop, op.name, request)
                })
                .map_err(locked)?
        }
        Scope::Library => {
            let handle = desktop
                .handle_of(label)
                .ok_or_else(|| ApiError::new("session.missing"))?;
            ocash_api::call_library(&desktop.library, &handle, Origin::Desktop, op.name, request)
        }
        Scope::Any => ocash_api::call_any(op.name, request),
        Scope::Lifecycle => desktop.lifecycle(label, op.name, request),
        Scope::Desktop => with_app(app, desktop, label, op.name, request),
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
