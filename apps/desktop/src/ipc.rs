//! The one Tauri command, `api` (ADR 0003 decision 2). It routes by the operation's scope
//! and holds no logic of its own.

use ocash_api::{ApiError, OPERATIONS, Scope};
use ocash_app::Origin;
use serde_json::Value;
use tauri::{Runtime, State, Window};

use crate::windows::{Desktop, locked};

/// Runs operation `name` for window `label`.
pub fn dispatch(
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
        Scope::Any => ocash_api::call_any(op.name, request),
        Scope::Desktop => desktop.call(label, op.name, request),
        // Library and lifecycle operations are wired in by M6a Task 7.
        Scope::Web | Scope::Library | Scope::Lifecycle => Err(ApiError::unknown_operation()),
    }
}

/// Runs off the main thread, so key derivation doesn't freeze the window.
#[tauri::command(async)]
pub fn api<R: Runtime>(
    window: Window<R>,
    state: State<'_, Desktop>,
    name: String,
    request: Value,
) -> Result<Value, ApiError> {
    dispatch(state.inner(), window.label(), &name, request)
}
