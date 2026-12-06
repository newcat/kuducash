//! Starts `ocash-server`: `ocash-server [--config <file>]` (or `OCASH_CONFIG`).

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use ocash_app::SystemClock;
use ocash_server::config::Config;
use ocash_server::{AppState, hardening, logging, serve};

fn config_path() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" {
            return args.next().map(PathBuf::from);
        }
    }
    std::env::var_os("OCASH_CONFIG").map(PathBuf::from)
}

#[tokio::main]
async fn main() -> ExitCode {
    logging::init();
    logging::install_panic_hook();
    hardening::harden_process();
    let config = match Config::load(config_path().as_deref(), &|k| std::env::var(k).ok()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ocash-server: {e}");
            return ExitCode::FAILURE;
        }
    };
    if !config.listen.ip().is_loopback() {
        tracing::warn!(
            "listening on a non-loopback address: serve ocash behind an HTTPS reverse proxy, \
             and set trusted_proxies and public_origin (NFR-SECURITY 5)"
        );
    }
    let listener = match tokio::net::TcpListener::bind(config.listen).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("ocash-server: can't listen on {}: {e}", config.listen);
            return ExitCode::FAILURE;
        }
    };
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "ocash-server started");
    match serve(listener, AppState::new(config, Arc::new(SystemClock))).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ocash-server: {e}");
            ExitCode::FAILURE
        }
    }
}
