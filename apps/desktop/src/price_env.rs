//! The price providers' environment on the desktop (DOM-PRICE-PROVIDER 4): the script
//! engine, the HTTPS client, this device's approvals and the run slots.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use kuducash_app::AppError;
use kuducash_app::price_run::{
    Approvals, FileApprovals, MemoryApprovals, PriceEnv, PriceRuns, SystemMonotonic,
};
use kuducash_domain::ids::{BookId, PriceProviderId};
use kuducash_domain::price_provider::VersionHash;
use kuducash_net::NetClient;
use kuducash_price_script::LuauScripts;

/// Runs at a time per open book (DOM-PRICE-PROVIDER 4.4).
const RUNS_PER_BOOK: usize = 4;

/// The file in the app data folder that keeps this device's approvals.
pub const APPROVALS_FILE: &str = "price-provider-approvals.json";

/// Approvals that live in memory until the app data folder is known (it is, once Tauri's
/// setup runs, which is after the state is built), and in a file after.
#[derive(Default)]
pub struct DeferredApprovals {
    file: OnceLock<FileApprovals>,
    memory: MemoryApprovals,
}

impl DeferredApprovals {
    /// Keeps approvals in `path` from now on. Only the first call counts.
    pub fn use_file(&self, path: PathBuf) {
        let _ = self.file.set(FileApprovals::open(path));
    }
}

impl Approvals for DeferredApprovals {
    fn is_approved(&self, book: BookId, provider: PriceProviderId, hash: &VersionHash) -> bool {
        match self.file.get() {
            Some(file) => file.is_approved(book, provider, hash),
            None => self.memory.is_approved(book, provider, hash),
        }
    }

    fn approve(
        &self,
        book: BookId,
        provider: PriceProviderId,
        hash: &VersionHash,
    ) -> Result<(), AppError> {
        match self.file.get() {
            Some(file) => file.approve(book, provider, hash),
            None => self.memory.approve(book, provider, hash),
        }
    }
}

/// The real environment, with `approvals`.
#[must_use]
pub fn real(approvals: Arc<DeferredApprovals>) -> Arc<PriceEnv> {
    Arc::new(PriceEnv {
        scripts: Arc::new(LuauScripts::new()),
        http: Arc::new(NetClient::new(env!("CARGO_PKG_VERSION"))),
        approvals,
        runs: PriceRuns::new(RUNS_PER_BOOK),
        monotonic: Arc::new(SystemMonotonic),
    })
}
