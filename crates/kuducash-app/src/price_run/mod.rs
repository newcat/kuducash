//! Running price providers (DOM-PRICE-PROVIDER): the environment a session needs, and the
//! parts the run is built from. Later tasks add the script runner, HTTP and run slots.

pub mod approvals;

use std::sync::Arc;

pub use approvals::{Approvals, FileApprovals, MemoryApprovals};

/// What price commands need from outside the book: per-device state and, later, the
/// script runner and network. One per process, shared by every session.
pub struct PriceEnv {
    pub approvals: Arc<dyn Approvals>,
}
