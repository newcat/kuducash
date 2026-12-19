//! Stopping the app (DOM-BOOK rule 23): when the operating system asks the app to stop, or
//! the app exits for any other reason, every open book is closed before the process ends.
//! On Windows, ending the session reaches the app as its exit event; on Linux and macOS,
//! `SIGTERM` and `SIGINT` ask it to exit.

use std::sync::mpsc;
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};

use crate::windows::Desktop;

/// How long the commands running when the app stops get to finish.
pub const GRACE: Duration = Duration::from_secs(10);

/// Closes every open book, waiting at most `grace` for the commands still running. Returns
/// whether every book was closed cleanly; a book a command still holds stays open, and its
/// next open checks it (DOM-BOOK rule 20).
pub fn close_books<R: Runtime>(app: &AppHandle<R>, grace: Duration) -> bool {
    let (done, closed) = mpsc::channel();
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = done.send(app.state::<Desktop>().library.close_every());
    });
    match closed.recv_timeout(grace) {
        Ok(Ok(())) => true,
        Ok(Err(e)) => {
            tracing::warn!(code = e.code(), "closing a book failed");
            false
        }
        Err(_) => {
            tracing::warn!(
                code = "shutdown.commands_running",
                "a command still ran after the grace period; its book stays open"
            );
            false
        }
    }
}

/// Asks the app to exit on `SIGTERM` or `SIGINT`; a second signal exits at once.
#[cfg(unix)]
pub fn exit_on_stop_signals<R: Runtime>(app: AppHandle<R>) {
    use tokio::signal::unix::{SignalKind, signal};
    tauri::async_runtime::spawn(async move {
        let (Ok(mut term), Ok(mut int)) = (
            signal(SignalKind::terminate()),
            signal(SignalKind::interrupt()),
        ) else {
            tracing::warn!(
                code = "shutdown.no_signals",
                "can't listen for stop signals"
            );
            return;
        };
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
        }
        tracing::info!("stop signal received: closing books");
        app.exit(0);
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
        }
        tracing::warn!("second stop signal: exiting without closing the books");
        std::process::exit(1);
    });
}

/// Windows has no stop signals for an app without a console: ending the session reaches
/// it as the exit event.
#[cfg(not(unix))]
pub fn exit_on_stop_signals<R: Runtime>(_app: AppHandle<R>) {}
