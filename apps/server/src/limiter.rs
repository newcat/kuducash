//! Unlock rate limits by client address (NFR-SECURITY 5.1), and the failed attempts each
//! book reports at its next successful unlock (FEAT-UNLOCK 6.6).
//!
//! Failures less than 15 minutes apart form a streak. With `n ≥ 5` failures in the
//! streak, the next attempt is allowed `2^(n-5)` seconds after the last failure, at most
//! 900. A rejected attempt is not a failure. There is never a permanent lockout.

use std::collections::{BTreeSet, HashMap};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::{SignedDuration, Timestamp};

/// Failures within this window of each other form a streak.
pub const STREAK_WINDOW: SignedDuration = SignedDuration::from_mins(15);
/// Failures allowed in a streak before delays start.
pub const FREE_FAILURES: u32 = 5;
/// The longest delay, in seconds.
pub const MAX_DELAY_SECONDS: i64 = 900;
/// Addresses tracked at most.
pub const MAX_ADDRESSES: usize = 10_000;

/// An attempt that came too early: seconds until the next one is allowed (rounded up).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryAfter(pub u64);

/// Failed unlocks of a book since its last successful one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedAttempts {
    pub count: u32,
    pub latest_at: Timestamp,
    pub latest_address: IpAddr,
}

#[derive(Clone, Copy)]
struct Streak {
    failures: u32,
    last: Timestamp,
}

#[derive(Default)]
struct State {
    streaks: HashMap<IpAddr, Streak>,
    /// The same entries ordered by last failure, for pruning and eviction.
    by_last: BTreeSet<(Timestamp, IpAddr)>,
    books: HashMap<PathBuf, FailedAttempts>,
}

#[derive(Default)]
pub struct Limiter {
    state: Mutex<State>,
}

fn delay(failures: u32) -> SignedDuration {
    let exponent = failures.saturating_sub(FREE_FAILURES).min(10);
    SignedDuration::from_secs((1i64 << exponent).min(MAX_DELAY_SECONDS))
}

impl Limiter {
    #[must_use]
    pub fn new() -> Limiter {
        Limiter::default()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `addr` may attempt an unlock now.
    pub fn check(&self, addr: IpAddr, now: Timestamp) -> Result<(), RetryAfter> {
        let state = self.lock();
        let Some(s) = state.streaks.get(&addr) else {
            return Ok(());
        };
        if s.failures < FREE_FAILURES || now >= s.last + STREAK_WINDOW {
            return Ok(());
        }
        let allowed = s.last + delay(s.failures);
        if now >= allowed {
            return Ok(());
        }
        let millis = allowed.duration_since(now).as_millis();
        let millis = u64::try_from(millis).unwrap_or(1);
        let seconds = millis.div_ceil(1000).max(1);
        Err(RetryAfter(seconds))
    }

    /// Records a failed unlock of `book` from `addr`.
    pub fn failure(&self, addr: IpAddr, now: Timestamp, book: &Path) {
        let mut state = self.lock();
        let state = &mut *state;
        // Entries whose streak has ended are forgotten.
        while let Some(&(last, a)) = state.by_last.first() {
            if now < last + STREAK_WINDOW {
                break;
            }
            state.by_last.pop_first();
            state.streaks.remove(&a);
        }
        let failures = match state.streaks.get(&addr) {
            Some(s) => {
                state.by_last.remove(&(s.last, addr));
                s.failures.saturating_add(1)
            }
            None => {
                if state.streaks.len() >= MAX_ADDRESSES
                    && let Some((_, oldest)) = state.by_last.pop_first()
                {
                    state.streaks.remove(&oldest);
                }
                1
            }
        };
        state.streaks.insert(
            addr,
            Streak {
                failures,
                last: now,
            },
        );
        state.by_last.insert((now, addr));

        let entry = state
            .books
            .entry(book.to_owned())
            .or_insert(FailedAttempts {
                count: 0,
                latest_at: now,
                latest_address: addr,
            });
        entry.count = entry.count.saturating_add(1);
        entry.latest_at = now;
        entry.latest_address = addr;
    }

    /// Takes the failed attempts on `book` since its last successful unlock.
    pub fn success(&self, book: &Path) -> Option<FailedAttempts> {
        self.lock().books.remove(book)
    }

    /// Addresses tracked.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().streaks.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
