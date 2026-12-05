//! The clock, injected so that tests control time (creation times, backup names).

use std::time::{SystemTime, UNIX_EPOCH};

use jiff::Timestamp;

/// A source of the current time, in whole milliseconds (the stored precision).
pub trait Clock: Send + Sync {
    fn now(&self) -> Timestamp;
}

/// The system's clock, truncated to milliseconds.
#[derive(Debug, Default, Copy, Clone)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        Timestamp::from_millisecond(millis).unwrap_or(Timestamp::UNIX_EPOCH)
    }
}
