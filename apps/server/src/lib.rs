//! `kuducash-server`: the web mode of KuduCash (ADR 0007). A single-user server for encrypted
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
pub mod shutdown;
pub mod upload;
pub mod web_ops;

use std::ops::Deref;
use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::{any, post};
use kuducash_app::import::{ImportSources, PendingImports};
use kuducash_app::library::Library;
use kuducash_app::price_run::{FileApprovals, PriceEnv, PriceRuns, SystemMonotonic};
use kuducash_app::statement::StatementSources;
use kuducash_app::{Clock, RandomIds};
use kuducash_import_bank::BankStatementReader;
use kuducash_import_gnucash::GnucashReader;
use kuducash_net::NetClient;
use kuducash_price_script::LuauScripts;
use kuducash_storage_sqlite::SqliteBookFiles;
use tower_http::services::{ServeDir, ServeFile};

use crate::config::Config;
use crate::sessions::Sessions;

/// The largest request body (NFR-SECURITY: bounded input).
pub const MAX_BODY: usize = 1024 * 1024;

/// The journal of imports being written, in the books folder.
pub const PENDING_IMPORTS: &str = ".kuducash-pending-imports";

/// Where the books folder keeps which providers this server's user approved
/// (DOM-PRICE-PROVIDER 4.2).
pub const PRICE_PROVIDER_APPROVALS: &str = ".price-provider-approvals.json";

/// Runs at a time per web session (DOM-PRICE-PROVIDER 4.4).
const RUNS_PER_SESSION: usize = 4;

/// What every request handler shares.
pub struct Inner {
    pub config: Config,
    pub library: Library<SqliteBookFiles>,
    pub clock: Arc<dyn Clock>,
    pub sessions: Sessions,
    pub gate: gate::DerivationGate,
    pub limiter: limiter::Limiter,
    /// Every session's import sources, owned by `sessions::owner_of` (ADR 0012).
    pub imports: Arc<ImportSources>,
    /// Every session's bank statement sources, owned the same way (FEAT-IMPORT-BANK).
    pub statements: Arc<StatementSources>,
    /// The journal of imports being written and of uploads, in the books folder.
    pub pending: PendingImports,
    /// The script engine, network, approvals and run slots of the price providers.
    pub price_env: Arc<PriceEnv>,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl AppState {
    #[must_use]
    pub fn new(config: Config, clock: Arc<dyn Clock>) -> AppState {
        let env = Arc::new(PriceEnv {
            scripts: Arc::new(LuauScripts::new()),
            http: Arc::new(NetClient::new(env!("CARGO_PKG_VERSION"))),
            approvals: Arc::new(FileApprovals::open(
                config.books_folder.join(PRICE_PROVIDER_APPROVALS),
            )),
            runs: PriceRuns::new(RUNS_PER_SESSION),
            monotonic: Arc::new(SystemMonotonic),
        });
        AppState::with_price_env_for_tests(config, clock, env)
    }

    /// Like `new`, with the price providers' environment given: tests inject fakes of
    /// the script engine and the network.
    #[must_use]
    pub fn with_price_env_for_tests(
        config: Config,
        clock: Arc<dyn Clock>,
        price_env: Arc<PriceEnv>,
    ) -> AppState {
        let imports = Arc::new(ImportSources::new(Arc::new(GnucashReader)));
        let statements = Arc::new(StatementSources::new(Arc::new(BankStatementReader)));
        let (owned, owned_statements) = (imports.clone(), statements.clone());
        let ending = price_env.clone();
        // A session that ends takes its uploads with it (ADR 0012 decision 5).
        let sessions = Sessions::new(config.idle_timeout_minutes, config.session_max_hours).on_end(
            Box::new(move |owner| {
                owned.discard_owner(owner);
                owned_statements.discard_owner(owner);
                // A session that ends takes its price runs with it.
                ending.runs.cancel_owner(owner);
            }),
        );
        AppState(Arc::new(Inner {
            library: Library::new(SqliteBookFiles, clock.clone(), Arc::new(RandomIds))
                .with_price_env(price_env.clone()),
            gate: gate::DerivationGate::new(),
            limiter: limiter::Limiter::new(),
            sessions,
            pending: PendingImports::new(config.books_folder.join(PENDING_IMPORTS)),
            price_env,
            imports,
            statements,
            config,
            clock,
        }))
    }

    /// Removes what imports and uploads a crash interrupted left behind
    /// (FEAT-IMPORT-GNUCASH-AC22). Call once at start-up, before serving.
    pub fn clean_up_imports(&self) -> std::io::Result<u32> {
        self.pending.clean_up()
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
    // The upload streams its body with its own limit (ADR 0012 decision 4), outside the
    // 1 MiB layer above.
    let upload = Router::new()
        .route("/api/v1/upload", post(upload::handle))
        .route_layer(from_fn_with_state(state.clone(), csrf::check_upload));
    let api = upload.merge(api);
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
    serve_until(listener, state, std::future::pending(), shutdown::GRACE)
        .await
        .map(|_| ())
}

/// Serves until `stop` completes, then closes every open book (DOM-BOOK rule 23).
pub async fn serve_until(
    listener: tokio::net::TcpListener,
    state: AppState,
    stop: impl std::future::Future<Output = ()> + Send + 'static,
    grace: std::time::Duration,
) -> std::io::Result<shutdown::Stopped> {
    let sweeper = state.clone();
    let sweeping = tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(30));
        loop {
            tick.tick().await;
            sweeper.sweep().await;
        }
    });
    let stopped = shutdown::serve_until(listener, state, stop, grace).await;
    sweeping.abort();
    stopped
}
