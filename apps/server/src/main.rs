//! Starts `kuducash-server`:
//! `kuducash-server [--config <file>] [--books-folder <dir>]` (or `KUDUCASH_CONFIG`).

use std::process::ExitCode;
use std::sync::Arc;

use kuducash_app::SystemClock;
use kuducash_server::config::{CliArgs, Config};
use kuducash_server::shutdown::{GRACE, StopSignals, Stopped};
use kuducash_server::{AppState, hardening, logging, serve_until};

#[tokio::main]
async fn main() -> ExitCode {
    logging::init();
    logging::install_panic_hook();
    hardening::harden_process();
    let cli = match CliArgs::parse(std::env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("kuducash-server: {e}");
            return ExitCode::FAILURE;
        }
    };
    let config_file = cli
        .config
        .or_else(|| std::env::var_os("KUDUCASH_CONFIG").map(Into::into));
    let mut config = match Config::load(config_file.as_deref(), &|k| std::env::var(k).ok()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("kuducash-server: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(folder) = cli.books_folder {
        config.books_folder = folder;
    }
    if !config.listen.ip().is_loopback() {
        tracing::warn!(
            "listening on a non-loopback address: serve KuduCash behind an HTTPS reverse proxy, \
             and set trusted_proxies and public_origin (NFR-SECURITY 5)"
        );
    }
    // Listen for stop signals before anything can open a book (DOM-BOOK rule 23).
    let mut signals = match StopSignals::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("kuducash-server: can't listen for stop signals: {e}");
            return ExitCode::FAILURE;
        }
    };
    let listener = match tokio::net::TcpListener::bind(config.listen).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("kuducash-server: can't listen on {}: {e}", config.listen);
            return ExitCode::FAILURE;
        }
    };
    let listening = listener.local_addr().unwrap_or(config.listen);
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        listen = %listening,
        "kuducash-server started"
    );
    let state = AppState::new(config, Arc::new(SystemClock));
    // Imports and uploads a crash interrupted leave files listed in the journal.
    if state.clean_up_imports().is_err() {
        tracing::warn!(code = "import.cleanup_failed", "cleaning up imports failed");
    }
    let stop = async move {
        signals.next().await;
        // A second signal doesn't wait for anything.
        tokio::spawn(async move {
            signals.next().await;
            tracing::warn!("second stop signal: exiting without closing the books");
            std::process::exit(1);
        });
    };
    let code = match serve_until(listener, state, stop, GRACE).await {
        Ok(Stopped::Clean) => 0,
        Ok(Stopped::Unclean) => 1,
        Err(e) => {
            eprintln!("kuducash-server: {e}");
            1
        }
    };
    // Exit now: commands still running after the grace period must not keep the process
    // alive, which returning from main would (the runtime waits for blocking tasks).
    std::process::exit(code)
}
