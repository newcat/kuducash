//! Native dialogs for choosing a folder or a book file (FEAT-BOOK-CREATE 2.1, 4.1). They
//! run on the `api` command's worker thread, so the blocking calls don't freeze a window.

use std::io::Write;
use std::path::{Path, PathBuf};

use kuducash_api::ApiError;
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

/// A book file: `*.kuducash`, or any file; `None` when cancelled.
pub fn choose_book_file<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    book_files: &str,
    all_files: &str,
) -> Result<Option<String>, ApiError> {
    let b = builder(app, label)?
        .add_filter(book_files, &["kuducash"])
        .add_filter(all_files, &["*"]);
    Ok(to_path(b.blocking_pick_file()))
}

/// A GnuCash book to import (FEAT-IMPORT-GNUCASH 2.1); `None` when cancelled.
pub fn choose_import_file<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    gnucash_files: &str,
    all_files: &str,
) -> Result<Option<String>, ApiError> {
    let b = builder(app, label)?
        .add_filter(
            gnucash_files,
            &["gnucash", "xml", "gz", "sqlite", "sqlite3"],
        )
        .add_filter(all_files, &["*"]);
    Ok(to_path(b.blocking_pick_file()))
}

/// A bank statement to import (FEAT-IMPORT-BANK 2.2); `None` when cancelled.
pub fn choose_statement_file<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    statement_files: &str,
    all_files: &str,
) -> Result<Option<String>, ApiError> {
    let b = builder(app, label)?
        .add_filter(
            statement_files,
            &["ofx", "qfx", "xml", "camt", "csv", "txt"],
        )
        .add_filter(all_files, &["*"]);
    Ok(to_path(b.blocking_pick_file()))
}

/// Asks for a file name with the save dialog, suggesting `default_name`; `None` when
/// cancelled.
pub fn choose_save_path<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    default_name: &str,
) -> Result<Option<PathBuf>, ApiError> {
    let b = builder(app, label)?.set_file_name(default_name);
    Ok(b.blocking_save_file().and_then(|p| p.into_path().ok()))
}

/// Saves `contents` to the file `choose` returns for `default_name`, readable by the user
/// only on Unix. Returns false when `choose` returns `None` (the user cancelled).
pub fn save_secret_with(
    choose: impl FnOnce(&str) -> Option<PathBuf>,
    default_name: &str,
    contents: &str,
) -> Result<bool, ApiError> {
    let Some(path) = choose(default_name) else {
        return Ok(false);
    };
    write_private(&path, contents).map_err(|_| ApiError::new("storage.folder_not_writable"))?;
    Ok(true)
}

fn write_private(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(0o600);
        let mut file = options.open(path)?;
        // An existing file keeps its mode on open; narrow it before writing.
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()
    }
    #[cfg(not(unix))]
    {
        let mut file = options.open(path)?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()
    }
}
