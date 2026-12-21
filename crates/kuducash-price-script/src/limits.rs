//! The run limits of DOM-PRICE-PROVIDER 4.3, and why a script can't catch them.
//!
//! Hitting a limit is final: the hit is recorded in the VM's app data, and from then on
//! every interrupt check and every host call raises again, so `pcall` can't keep the
//! script going. When the run ends, the recorded hit is the outcome, whatever `fetch`
//! returned. Cancellation (4.4) is recorded the same way.

use std::sync::Arc;
use std::time::Duration;

use kuducash_app::price_run::ports::{Limit, Monotonic, RunCancel, ScriptEnd};
use mlua::{Error, Lua, Result, VmState};

/// The limits of one `fetch` call.
pub(crate) struct Limits {
    pub(crate) wall: Duration,
    pub(crate) memory: usize,
    pub(crate) requests: u32,
    pub(crate) per_request: Duration,
    pub(crate) log: usize,
}

pub(crate) const LIMITS: Limits = Limits {
    wall: Duration::from_secs(30),
    memory: 16 * 1024 * 1024,
    requests: 10,
    per_request: Duration::from_secs(10),
    log: 64 * 1024,
};

/// Luau's message for a failed allocation (`LUA_MEMERRMSG`). Inside `pcall` it is all a
/// memory error leaves behind.
const MEMORY_MESSAGE: &str = "not enough memory";

/// Why a run has to stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hit {
    TimedOut,
    Exceeded(Limit),
    Cancelled,
}

impl Hit {
    pub(crate) fn end(self) -> ScriptEnd {
        match self {
            Hit::TimedOut => ScriptEnd::TimedOut,
            Hit::Exceeded(limit) => ScriptEnd::LimitExceeded(limit),
            Hit::Cancelled => ScriptEnd::Cancelled,
        }
    }

    /// What a script sees if it catches the error for a moment; never the outcome.
    fn error(self) -> Error {
        Error::runtime(match self {
            Hit::TimedOut => "The script took too long.",
            Hit::Exceeded(Limit::Memory) => "The script used too much memory.",
            Hit::Exceeded(Limit::Requests) => "The script made too many requests.",
            Hit::Exceeded(Limit::ResponseSize) => "An answer was too large.",
            Hit::Cancelled => "The run was cancelled.",
        })
    }
}

/// The limit state of one run, in the VM's app data.
struct LimitState {
    start: Duration,
    requests: u32,
    hit: Option<Hit>,
}

/// Starts the clock, sets the memory limit and the interrupt. Call it last before the
/// script runs: the memory limit covers everything allocated from then on.
pub(crate) fn install(lua: &Lua, clock: Arc<dyn Monotonic>, cancel: RunCancel) -> Result<()> {
    lua.set_app_data(LimitState {
        start: clock.now(),
        requests: 0,
        hit: None,
    });
    lua.set_memory_limit(LIMITS.memory)?;
    lua.set_interrupt(move |lua| {
        check(lua)?;
        if cancel.is_cancelled() {
            return Err(record(lua, Hit::Cancelled));
        }
        check_wall(lua, clock.now())?;
        Ok(VmState::Continue)
    });
    Ok(())
}

/// The recorded hit, if any.
pub(crate) fn recorded(lua: &Lua) -> Option<Hit> {
    lua.app_data_ref::<LimitState>().and_then(|state| state.hit)
}

/// Records `hit` (the first one stays) and returns the error that ends the script.
pub(crate) fn record(lua: &Lua, hit: Hit) -> Error {
    let hit = match lua.app_data_mut::<LimitState>() {
        Some(mut state) => *state.hit.get_or_insert(hit),
        None => hit,
    };
    hit.error()
}

/// Raises again if a limit was hit. Every host function calls this first.
pub(crate) fn check(lua: &Lua) -> Result<()> {
    match recorded(lua) {
        Some(hit) => Err(hit.error()),
        None => Ok(()),
    }
}

/// Records `TimedOut` when the wall time is used up at `now`.
pub(crate) fn check_wall(lua: &Lua, now: Duration) -> Result<()> {
    let elapsed = lua
        .app_data_ref::<LimitState>()
        .map_or(Duration::ZERO, |state| now.saturating_sub(state.start));
    if elapsed >= LIMITS.wall {
        return Err(record(lua, Hit::TimedOut));
    }
    Ok(())
}

/// Counts one request, redirects included; the 11th is refused.
pub(crate) fn count_request(lua: &Lua) -> Result<()> {
    let refused = lua.app_data_mut::<LimitState>().is_some_and(|mut state| {
        if state.requests >= LIMITS.requests {
            return true;
        }
        state.requests += 1;
        false
    });
    if refused {
        return Err(record(lua, Hit::Exceeded(Limit::Requests)));
    }
    Ok(())
}

/// The timeout of a request starting at `now`: the lesser of 10 s and the time left.
pub(crate) fn request_timeout(lua: &Lua, now: Duration) -> Result<Duration> {
    check_wall(lua, now)?;
    let start = lua
        .app_data_ref::<LimitState>()
        .map_or(now, |state| state.start);
    let left = LIMITS.wall.saturating_sub(now.saturating_sub(start));
    Ok(LIMITS.per_request.min(left))
}

/// Records a memory hit if `error` is one: mlua's `MemoryError` from a host function, or
/// Luau's own message from a failed allocation in the VM.
pub(crate) fn note_error(lua: &Lua, error: &Error) {
    let mut error = error;
    while let Error::CallbackError { cause, .. } = error {
        error = cause;
    }
    if matches!(error, Error::MemoryError(_)) {
        record(lua, Hit::Exceeded(Limit::Memory));
    }
}

/// Records a memory hit if `message` is Luau's message for a failed allocation.
pub(crate) fn note_message(lua: &Lua, message: &[u8]) {
    if message == MEMORY_MESSAGE.as_bytes() {
        record(lua, Hit::Exceeded(Limit::Memory));
    }
}
