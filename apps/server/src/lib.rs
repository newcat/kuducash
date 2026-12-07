//! `ocash-server`: the web mode of ocash (ADR 0007). A single-user server for encrypted
//! books; unlocking a book is the login (ADR 0010). It serves the built UI and the API
//! under `/api/v1`.
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]
#![warn(clippy::must_use_candidate, clippy::return_self_not_must_use)]

pub mod api;
pub mod client;
pub mod config;
pub mod csrf;
pub mod gate;
pub mod hardening;
pub mod headers;
pub mod lifecycle;
pub mod limiter;
pub mod logging;
pub mod sessions;
pub mod web_ops;

use std::net::SocketAddr;
use std::ops::Deref;
use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::any;
use ocash_app::library::Library;
use ocash_app::{Clock, RandomIds};
use ocash_storage_sqlite::SqliteBookFiles;
use tower_http::services::{ServeDir, ServeFile};

use crate::config::Config;
use crate::sessions::Sessions;

/// The largest request body (NFR-SECURITY: bounded input).
pub const MAX_BODY: usize = 1024 * 1024;

/// What every request handler shares.
pub struct Inner {
    pub config: Config,
    pub library: Library<SqliteBookFiles>,
    pub clock: Arc<dyn Clock>,
    pub sessions: Sessions,
    pub gate: gate::DerivationGate,
    pub limiter: limiter::Limiter,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl AppState {
    #[must_use]
    pub fn new(config: Config, clock: Arc<dyn Clock>) -> AppState {
        AppState(Arc::new(Inner {
            library: Library::new(SqliteBookFiles, clock.clone(), Arc::new(RandomIds)),
            gate: gate::DerivationGate::new(),
            limiter: limiter::Limiter::new(),
            sessions: Sessions::new(config.idle_timeout_minutes, config.session_max_hours),
            config,
            clock,
        }))
    }

    /// Ends expired sessions; the last one on a book closes it, wiping its key.
    pub async fn sweep(&self) {
        let released = self.sessions.sweep(self.clock.now());
        web_ops::release_all(self, released).await;
    }
}

impl Deref for AppState {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}

/// The whole HTTP surface.
pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/api/v1/{name}", any(api::handle))
        .route_layer(from_fn_with_state(state.clone(), csrf::check))
        .route("/api/{*rest}", any(api::not_found))
        .layer(DefaultBodyLimit::max(MAX_BODY));
    let app = match &state.config.ui_folder {
        Some(ui) => {
            api.fallback_service(ServeDir::new(ui).fallback(ServeFile::new(ui.join("index.html"))))
        }
        None => api,
    };
    app.layer(from_fn(headers::security))
        .layer(from_fn(logging::requests))
        .with_state(state)
}

/// Serves until the process ends.
pub async fn serve(listener: tokio::net::TcpListener, state: AppState) -> std::io::Result<()> {
    let sweeper = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(30));
        loop {
            tick.tick().await;
            sweeper.sweep().await;
        }
    });
    axum::serve(
        listener,
        router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}
