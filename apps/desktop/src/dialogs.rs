//! Native dialogs for choosing a folder or a book file (FEAT-BOOK-CREATE 2.1, 4.1). They
//! run on the `api` command's worker thread, so the blocking calls don't freeze a window.

use std::path::PathBuf;

use ocash_api::ApiError;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

fn builder<R: Runtime>(app: &AppHandle<R>, label: &str) -> Result<FileDialogBuilder<R>, ApiError> {
    // Without the plugin (tests), `dialog()` would panic.
    if app.try_state::<tauri_plugin_dialog::Dialog<R>>().is_none() {
        return Err(ApiError::new("dialog.unavailable"));
    }
    let mut b = app.dialog().file();
    if let Some(w) = app.get_webview_window(label) {
        b = b.set_parent(&w);
    }
    Ok(b)
}

fn to_path(chosen: Option<FilePath>) -> Option<String> {
    chosen
        .and_then(|p| p.into_path().ok())
        .map(|p: PathBuf| p.to_string_lossy().into_owned())
}

/// A folder, starting in `current`; `None` when cancelled.
pub fn choose_folder<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    current: &str,
) -> Result<Option<String>, ApiError> {
    let b = builder(app, label)?.set_directory(current);
    Ok(to_path(b.blocking_pick_folder()))
}

/// A book file: `*.ocash`, or any file; `None` when cancelled.
pub fn choose_book_file<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    book_files: &str,
    all_files: &str,
) -> Result<Option<String>, ApiError> {
    let b = builder(app, label)?
        .add_filter(book_files, &["ocash"])
        .add_filter(all_files, &["*"]);
    Ok(to_path(b.blocking_pick_file()))
}
