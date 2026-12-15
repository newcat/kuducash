//! Starts `kuducash-server`:
//! `kuducash-server [--config <file>] [--books-folder <dir>]` (or `KUDUCASH_CONFIG`).

use std::process::ExitCode;
use std::sync::Arc;

use kuducash_app::SystemClock;
use kuducash_server::config::{CliArgs, Config};
use kuducash_server::{AppState, hardening, logging, serve};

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
    let listener = match tokio::net::TcpListener::bind(config.listen).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("kuducash-server: can't listen on {}: {e}", config.listen);
            return ExitCode::FAILURE;
        }
    };
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "kuducash-server started"
    );
    let state = AppState::new(config, Arc::new(SystemClock));
    // Imports and uploads a crash interrupted leave files listed in the journal.
    if state.clean_up_imports().is_err() {
        tracing::warn!(code = "import.cleanup_failed", "cleaning up imports failed");
    }
    match serve(listener, state).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("kuducash-server: {e}");
            ExitCode::FAILURE
        }
    }
}
