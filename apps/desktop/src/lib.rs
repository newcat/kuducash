//! The ocash desktop app (ADR 0002): a Tauri 2 shell around the shared UI, exposing the
//! API contract as the single command `api`.
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]

pub mod hardening;
pub mod ipc;
pub mod keychain;
pub mod logging;
pub mod navigation;
pub mod windows;

use tauri::{Builder, Manager, Runtime, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::keychain::OsKeyStore;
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
    configure(
        tauri::Builder::default(),
        Desktop::new(Box::new(OsKeyStore)),
    )
    .setup(|app| {
        if let Ok(dir) = app.path().app_log_dir() {
            logging::init(&dir);
        }
        WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
            .title("ocash")
            .on_navigation(navigation::is_app_url)
            .build()?;
        Ok(())
    })
    .run(tauri::generate_context!())
    .expect("ocash failed to start");
}
