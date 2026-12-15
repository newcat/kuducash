//! Opening books from the OS and window lifetimes (FEAT-BOOK-CREATE 4.4–4.5, 8;
//! UX-APP-SHELL 7). A book already open in a window is focused there (DOM-BOOK rule 13).

use std::path::{Path, PathBuf};

use kuducash_api::ApiError;
use kuducash_api::dto::lifecycle::RequestOpenDto;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::windows::Desktop;

/// The event a start-screen window gets when the OS hands it a book to open.
pub const OPEN_PENDING_EVENT: &str = "KuduCash://open-pending";

/// Where a book opened from the OS went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OsOpen {
    /// The window already showing it was focused.
    Focused(String),
    /// A window showing the start screen opens it.
    Pending(String),
    /// A new window opens it.
    NewWindow(String),
    /// No window could be made.
    Failed,
}

/// The `.kuducash` files among a launch's arguments; the first argument is the program.
#[must_use]
pub fn paths_from_args(args: &[String]) -> Vec<PathBuf> {
    args.iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .filter(|a| {
            let lower = a.to_ascii_lowercase();
            lower.len() > ".kuducash".len() && lower.ends_with(".kuducash")
        })
        .map(PathBuf::from)
        .collect()
}

/// Whether closing the last window quits the app: everywhere but macOS, where the app
/// stays in the Dock (FEAT-BOOK-CREATE 8).
#[must_use]
pub fn exit_when_last_window_closes(os: &str) -> bool {
    os != "macos"
}

/// Builds an app window with the shell's settings: title and navigation lock.
pub fn build_window<R: Runtime, M: Manager<R>>(
    manager: &M,
    label: &str,
) -> tauri::Result<tauri::WebviewWindow<R>> {
    tauri::WebviewWindowBuilder::new(manager, label, tauri::WebviewUrl::App("index.html".into()))
        .title("KuduCash")
        .on_navigation(crate::navigation::is_app_url)
        .build()
}

fn focus<R: Runtime>(app: &AppHandle<R>, label: &str) {
    if let Some(w) = app.get_webview_window(label)
        && w.set_focus().is_err()
    {
        tracing::warn!(code = "window.focus_failed", "focusing a window failed");
    }
}

/// A new window that starts the GnuCash import, with `path` at step 2 when given
/// (FEAT-IMPORT-GNUCASH 1).
pub fn open_import_window<R: Runtime>(
    app: &AppHandle<R>,
    path: Option<PathBuf>,
) -> Result<(), kuducash_api::ApiError> {
    let desktop = app.state::<Desktop>();
    let label = desktop.next_window_label();
    desktop.set_pending_import(&label, path);
    if build_window(app, &label).is_err() {
        desktop.window_closed(&label);
        return Err(kuducash_api::ApiError::new("window.open_failed"));
    }
    Ok(())
}

/// A new window that opens `path` when its UI starts.
fn new_window<R: Runtime>(app: &AppHandle<R>, path: PathBuf) -> Option<String> {
    let desktop = app.state::<Desktop>();
    let label = desktop.next_window_label();
    desktop.set_pending_path(&label, path);
    match build_window(app, &label) {
        Ok(_) => Some(label),
        Err(_) => {
            desktop.window_closed(&label);
            tracing::warn!(code = "window.build_failed", "opening a window failed");
            None
        }
    }
}

/// `request_open` from window `label`: focus the window showing the book, open it here if
/// this window has no book, or else in a new window (UX-APP-SHELL 7).
pub fn request_open<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    path: &Path,
) -> Result<RequestOpenDto, ApiError> {
    let desktop = app.state::<Desktop>();
    if let Some(other) = desktop.window_with(path, None) {
        focus(app, &other);
        return Ok(RequestOpenDto::Focused { label: other });
    }
    if desktop.handle_of(label).is_none() {
        return Ok(RequestOpenDto::Here);
    }
    new_window(app, path.to_owned())
        .map(|label| RequestOpenDto::NewWindow { label })
        .ok_or_else(|| ApiError::new("window.open_failed"))
}

/// A book opened from the OS (double-click, file association, a later launch): focus the
/// window showing it, else give it to a window on the start screen, else a new window.
pub fn open_from_os<R: Runtime>(app: &AppHandle<R>, path: PathBuf) -> OsOpen {
    let desktop = app.state::<Desktop>();
    if let Some(label) = desktop.window_with(&path, None) {
        focus(app, &label);
        return OsOpen::Focused(label);
    }
    let mut labels: Vec<String> = app.webview_windows().into_keys().collect();
    labels.sort();
    if let Some(label) = labels.into_iter().find(|l| desktop.shows_start(l)) {
        desktop.set_pending_path(&label, path);
        if app.emit_to(label.as_str(), OPEN_PENDING_EVENT, ()).is_err() {
            tracing::warn!(code = "window.emit_failed", "notifying a window failed");
        }
        focus(app, &label);
        return OsOpen::Pending(label);
    }
    new_window(app, path).map_or(OsOpen::Failed, OsOpen::NewWindow)
}

/// `path` from a later launch's arguments, made absolute against that launch's folder.
#[must_use]
pub fn absolute(path: PathBuf, cwd: &Path) -> PathBuf {
    if path.is_absolute() {
        path
    } else {
        cwd.join(path)
    }
}
