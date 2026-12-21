//! Running price providers (DOM-PRICE-PROVIDER): the environment a session needs, and the
//! parts a run is built from.

pub mod approvals;
#[cfg(any(test, feature = "test-support"))]
pub mod fake;
pub mod ports;
mod run;
pub mod runs;
mod save;

use std::sync::Arc;

pub use approvals::{Approvals, FileApprovals, MemoryApprovals};
pub use ports::{
    HttpFailure, HttpMethod, HttpRequest, HttpResponse, Limit, Monotonic, PriceHttp, PriceScripts,
    RequestRecord, RunCancel, ScriptCommodity, ScriptEnd, ScriptJob, ScriptRun, SyntaxError,
    SystemMonotonic,
};
pub use run::{PriceOutcome, RunScope, TestDraft, TestRun};
pub use runs::{PriceRuns, RunGuard, RunId};
pub use save::{FetchedResult, SavedFetch, SkipReason};

/// What price commands need from outside the book: per-device approvals, the script
/// engine, the network, the run slots and a monotonic clock. One per process, shared by
/// every session.
pub struct PriceEnv {
    pub scripts: Arc<dyn PriceScripts>,
    pub http: Arc<dyn PriceHttp>,
    pub approvals: Arc<dyn Approvals>,
    pub runs: PriceRuns,
    pub monotonic: Arc<dyn Monotonic>,
}
