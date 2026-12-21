//! The KuduCash desktop app (ADR 0002): a Tauri 2 shell around the shared UI, exposing the
//! API contract as the single command `api`.
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]

pub mod clipboard;
pub mod dialogs;
pub mod hardening;
pub mod ipc;
pub mod keychain;
pub mod logging;
pub mod navigation;
pub mod os_open;
pub mod price_env;
pub mod stop;
pub mod windows;

use tauri::{Builder, Manager, RunEvent, Runtime, WindowEvent};

use crate::keychain::OsKeyStore;
use crate::os_open::{
    absolute, build_window, exit_when_last_window_closes, open_from_os, paths_from_args,
};
use crate::windows::Desktop;

/// Adds the desktop state, the `api` command and window bookkeeping to `builder`. Tests
/// pass Tauri's mock builder.
pub fn configure<R: Runtime>(builder: Builder<R>, desktop: Desktop) -> Builder<R> {
    builder
        .manage(desktop)
        .invoke_handler(tauri::generate_handler![ipc::api])
        .on_window_event(|window, event| {
            if let WindowEvent::Destroyed = event {
                window.state::<Desktop>().window_closed(window.label());
            }
        })
}

/// Starts the app.
pub fn run() {
    hardening::harden_process();
    logging::install_panic_hook();
    // Single-instance comes first: a later launch hands its files to this process
    // (FEAT-BOOK-CREATE 4.5) and exits.
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            for path in paths_from_args(&args) {
                open_from_os(app, absolute(path, std::path::Path::new(&cwd)));
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init());
    let app = configure(builder, Desktop::new(Box::new(OsKeyStore)))
        .setup(|app| {
            if let Ok(dir) = app.path().app_log_dir() {
                logging::init(&dir);
            }
            // Imports a crash interrupted leave temporary files listed here
            // (FEAT-IMPORT-GNUCASH 12.2).
            match app.path().app_data_dir() {
                Ok(dir) => {
                    let journal = dir.join("pending-imports");
                    if app.state::<Desktop>().set_import_journal(journal).is_err() {
                        tracing::warn!(
                            code = "import.cleanup_failed",
                            "cleaning up imports failed"
                        );
                    }
                }
                Err(_) => tracing::warn!(code = "import.no_data_dir", "no app data folder"),
            }
            // Approvals of provider versions are kept per device, in the data folder.
            match app.path().app_data_dir() {
                Ok(dir) => app
                    .state::<Desktop>()
                    .use_price_approvals_file(dir.join(price_env::APPROVALS_FILE)),
                // They then last until the app closes.
                Err(_) => tracing::warn!(code = "price_provider.no_data_dir", "no app data folder"),
            }
            stop::exit_on_stop_signals(app.handle().clone());
            build_window(app, "main")?;
            let args: Vec<String> = std::env::args().collect();
            let cwd = std::env::current_dir().unwrap_or_default();
            let mut paths = paths_from_args(&args).into_iter();
            if let Some(first) = paths.next() {
                app.state::<Desktop>()
                    .set_pending_path("main", absolute(first, &cwd));
            }
            for path in paths {
                open_from_os(app.handle(), absolute(path, &cwd));
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("KuduCash failed to start");
    app.run(|app, event| match event {
        // Closing the last window leaves the app running on macOS (FEAT-BOOK-CREATE 8).
        RunEvent::ExitRequested {
            code: None, api, ..
        } if !exit_when_last_window_closes(std::env::consts::OS) => {
            api.prevent_exit();
        }
        // Every way out of the app closes the books first (DOM-BOOK rule 23).
        RunEvent::Exit => {
            stop::close_books(app, stop::GRACE);
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } => {
            let label = app.state::<Desktop>().next_window_label();
            if build_window(app, &label).is_err() {
                tracing::warn!(code = "window.build_failed", "opening a window failed");
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            for path in urls.iter().filter_map(|u| u.to_file_path().ok()) {
                open_from_os(app, path);
            }
        }
        _ => {
            let _ = app;
        }
    });
}
