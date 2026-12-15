//! Reproducible ids and time, so that generated books come out the same every time
//! (NFR-PERFORMANCE 1.2).

use std::sync::{Mutex, PoisonError};

use jiff::{SignedDuration, Timestamp};
use kuducash_app::{AppError, Clock, IdSource};
use uuid::Uuid;

/// SplitMix64: a small, well-known generator; plenty for test data.
fn split_mix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// UUIDv7 from the given time and a seeded random sequence.
pub struct SeededIds(Mutex<u64>);

impl SeededIds {
    #[must_use]
    pub fn new(seed: u64) -> SeededIds {
        SeededIds(Mutex::new(seed))
    }

    /// The next number of the seeded sequence (for choices besides ids).
    pub fn next_u64(&self) -> u64 {
        split_mix(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl IdSource for SeededIds {
    fn new_uuid(&self, now: Timestamp) -> Result<Uuid, AppError> {
        let millis = u64::try_from(now.as_millisecond()).map_err(|_| AppError::RandomSource)?;
        let (a, b) = (self.next_u64(), self.next_u64());
        let mut random = [0_u8; 10];
        random[..8].copy_from_slice(&a.to_le_bytes());
        random[8..].copy_from_slice(&b.to_le_bytes()[..2]);
        Ok(uuid::Builder::from_unix_timestamp_millis(millis, &random).into_uuid())
    }
}

/// A clock that starts at a given time and advances one second per reading.
pub struct StepClock(Mutex<Timestamp>);

impl StepClock {
    #[must_use]
    pub fn new(start: Timestamp) -> StepClock {
        StepClock(Mutex::new(start))
    }

    pub fn set(&self, t: Timestamp) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = t;
    }
}

impl Clock for StepClock {
    fn now(&self) -> Timestamp {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let t = *now;
        *now = t.saturating_add(SignedDuration::from_secs(1)).unwrap_or(t);
        t
    }
}
