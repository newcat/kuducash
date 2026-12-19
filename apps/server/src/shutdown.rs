//! Stopping on a signal (DOM-BOOK rule 23): stop taking requests, give the commands
//! already running a grace period, then close every open book.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::time::{Instant, timeout_at};

use crate::{AppState, router};

/// How long the commands running when the stop signal came get to finish.
pub const GRACE: Duration = Duration::from_secs(10);

/// How the server stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// Every open book was closed cleanly.
    Clean,
    /// A command still ran when the grace period ended, or a book failed to close: the
    /// books concerned stay as they are, and their next open checks them (rule 20).
    Unclean,
}

/// Serves until `stop` completes, then stops as DOM-BOOK rule 23 says, within `grace`.
pub async fn serve_until(
    listener: tokio::net::TcpListener,
    state: AppState,
    stop: impl Future<Output = ()> + Send + 'static,
    grace: Duration,
) -> io::Result<Stopped> {
    let (stopping, stop_received) = oneshot::channel::<()>();
    let app = router(state.clone()).into_make_service_with_connect_info::<SocketAddr>();
    let mut server = tokio::spawn(
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                stop.await;
                let _ = stopping.send(());
            })
            .into_future(),
    );
    // A graceful server ends without an error only after the stop signal, and it can end
    // in the same instant the signal is seen: either way, the books are closed next.
    let drained = tokio::select! {
        _ = stop_received => false,
        served = &mut server => {
            served.map_err(io::Error::other)??;
            true
        }
    };
    tracing::info!("stop signal received: finishing running requests, then closing books");
    let deadline = Instant::now() + grace;
    if !drained && timeout_at(deadline, &mut server).await.is_err() {
        tracing::warn!(
            code = "shutdown.requests_running",
            "requests still running after the grace period"
        );
        server.abort();
        return Ok(Stopped::Unclean);
    }
    let closing = tokio::task::spawn_blocking(move || state.library.close_every());
    match timeout_at(deadline, closing).await {
        Ok(Ok(Ok(()))) => {
            tracing::info!("every book closed; stopped");
            Ok(Stopped::Clean)
        }
        Ok(Ok(Err(e))) => {
            tracing::warn!(code = e.code(), "closing a book failed");
            Ok(Stopped::Unclean)
        }
        Ok(Err(_)) | Err(_) => {
            tracing::warn!(
                code = "shutdown.commands_running",
                "a command still ran after the grace period; its book stays open"
            );
            Ok(Stopped::Unclean)
        }
    }
}

/// The signals that ask the server to stop: `SIGTERM` and `SIGINT`, or on Windows the
/// console's Ctrl+C, Ctrl+Break, close and shutdown events.
pub struct StopSignals {
    #[cfg(unix)]
    term: tokio::signal::unix::Signal,
    #[cfg(unix)]
    int: tokio::signal::unix::Signal,
    #[cfg(windows)]
    c: tokio::signal::windows::CtrlC,
    #[cfg(windows)]
    brk: tokio::signal::windows::CtrlBreak,
    #[cfg(windows)]
    close: tokio::signal::windows::CtrlClose,
    #[cfg(windows)]
    shutdown: tokio::signal::windows::CtrlShutdown,
}

impl StopSignals {
    /// Starts listening. Must run inside the Tokio runtime.
    pub fn new() -> io::Result<StopSignals> {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            Ok(StopSignals {
                term: signal(SignalKind::terminate())?,
                int: signal(SignalKind::interrupt())?,
            })
        }
        #[cfg(windows)]
        {
            use tokio::signal::windows;
            Ok(StopSignals {
                c: windows::ctrl_c()?,
                brk: windows::ctrl_break()?,
                close: windows::ctrl_close()?,
                shutdown: windows::ctrl_shutdown()?,
            })
        }
    }

    /// Waits for the next stop signal.
    pub async fn next(&mut self) {
        #[cfg(unix)]
        tokio::select! {
            _ = self.term.recv() => {}
            _ = self.int.recv() => {}
        }
        #[cfg(windows)]
        tokio::select! {
            _ = self.c.recv() => {}
            _ = self.brk.recv() => {}
            _ = self.close.recv() => {}
            _ = self.shutdown.recv() => {}
        }
    }
}
