//! At most 2 key derivations at a time, with at most 10 callers waiting; anyone else is
//! turned away at once (NFR-SECURITY 5.2).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

pub const MAX_RUNNING: usize = 2;
pub const MAX_WAITING: usize = 10;

/// The queue is full: answer 503 `unlock.busy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy;

#[derive(Default)]
struct State {
    running: usize,
    waiting: usize,
}

#[derive(Default)]
pub struct DerivationGate {
    state: Mutex<State>,
    freed: Condvar,
    entered: AtomicU64,
}

/// Held while deriving; dropping it lets the next caller in.
pub struct GatePermit<'a> {
    gate: &'a DerivationGate,
}

impl Drop for GatePermit<'_> {
    fn drop(&mut self) {
        self.gate.lock().running -= 1;
        self.gate.freed.notify_one();
    }
}

impl DerivationGate {
    #[must_use]
    pub fn new() -> DerivationGate {
        DerivationGate::default()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for a permit (blocking), or `Busy` when the queue is full.
    pub fn enter(&self) -> Result<GatePermit<'_>, Busy> {
        let mut state = self.lock();
        if state.running >= MAX_RUNNING {
            if state.waiting >= MAX_WAITING {
                return Err(Busy);
            }
            state.waiting += 1;
            while state.running >= MAX_RUNNING {
                state = self
                    .freed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            state.waiting -= 1;
        }
        state.running += 1;
        self.entered.fetch_add(1, Ordering::Relaxed);
        Ok(GatePermit { gate: self })
    }

    /// Permits handed out so far (tests check that no derivation ran).
    #[must_use]
    pub fn entered(&self) -> u64 {
        self.entered.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use std::time::Duration;

    use super::*;

    #[test]
    fn nfr_security_ac12_two_run_ten_wait_rest_busy() {
        let gate = Arc::new(DerivationGate::new());
        let held = Arc::new(AtomicUsize::new(0));
        let max_held = Arc::new(AtomicUsize::new(0));
        let busy = Arc::new(AtomicUsize::new(0));
        let ran = Arc::new(AtomicUsize::new(0));
        let release = Arc::new(AtomicBool::new(false));
        let threads: Vec<_> = (0..20)
            .map(|_| {
                let (gate, held, max_held, busy, ran, release) = (
                    gate.clone(),
                    held.clone(),
                    max_held.clone(),
                    busy.clone(),
                    ran.clone(),
                    release.clone(),
                );
                std::thread::spawn(move || {
                    let Ok(permit) = gate.enter() else {
                        busy.fetch_add(1, Ordering::SeqCst);
                        return;
                    };
                    let now = held.fetch_add(1, Ordering::SeqCst) + 1;
                    max_held.fetch_max(now, Ordering::SeqCst);
                    while !release.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    held.fetch_sub(1, Ordering::SeqCst);
                    ran.fetch_add(1, Ordering::SeqCst);
                    drop(permit);
                })
            })
            .collect();
        // Busy callers return at once; 8 of them means all 20 have arrived.
        while busy.load(Ordering::SeqCst) < 8 {
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(busy.load(Ordering::SeqCst), 8);
        release.store(true, Ordering::SeqCst);
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(max_held.load(Ordering::SeqCst), 2);
        assert_eq!(ran.load(Ordering::SeqCst), 12);
        assert_eq!(gate.entered(), 12);
    }
}
