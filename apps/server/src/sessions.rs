//! Web sessions (NFR-SECURITY 4): a 256-bit random id per unlock, kept server-side by its
//! SHA-256 only, with the book's handle, creation time and last activity. Sessions end on
//! idle, on maximum age, on lock, or when a sixth one evicts the oldest; ended sessions are
//! remembered by hash so a later request learns why (decision 6 of the M4 plan).

use std::collections::VecDeque;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::{SignedDuration, Timestamp};
use kuducash_api::ApiError;
use kuducash_app::library::BookHandle;
use kuducash_app::secret::BookKey;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// At most this many sessions at a time (NFR-SECURITY 4.3).
pub const MAX_SESSIONS: usize = 5;
/// At most this many ended sessions are remembered (decision 6).
pub const MAX_ENDED: usize = 1000;

/// A session id as sent in the cookie: 64 lowercase hex characters. Never logged.
pub struct SessionId(Zeroizing<String>);

impl SessionId {
    fn generate() -> SessionId {
        let mut bytes = Zeroizing::new([0u8; 32]);
        getrandom::fill(bytes.as_mut()).expect("the OS random source is available");
        let mut text = Zeroizing::new(String::with_capacity(64));
        for b in bytes.iter() {
            text.push(char::from(HEX[usize::from(b >> 4)]));
            text.push(char::from(HEX[usize::from(b & 0xf)]));
        }
        SessionId(text)
    }

    /// The id a cookie carries.
    #[must_use]
    pub fn from_cookie(value: &str) -> SessionId {
        SessionId(Zeroizing::new(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.0.as_bytes()).into()
    }
}

impl fmt::Debug for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SessionId({})", prefix(self))
    }
}

const HEX: &[u8; 16] = b"0123456789abcdef";

/// The first 8 hex characters of the id's SHA-256: how logs refer to a session (4.6).
#[must_use]
pub fn prefix(id: &SessionId) -> String {
    hash_prefix(&id.hash())
}

fn hash_prefix(hash: &[u8; 32]) -> String {
    hash[..4]
        .iter()
        .flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 0xf)]])
        .map(char::from)
        .collect()
}

/// Why a session ended; each is the code of the error its cookie gets afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    Idle,
    MaxAge,
    LockedElsewhere,
    Locked,
}

impl EndReason {
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            EndReason::Idle => "session.idle",
            EndReason::MaxAge => "session.max_age",
            EndReason::LockedElsewhere => "session.locked_elsewhere",
            EndReason::Locked => "session.locked",
        }
    }
}

/// A live session found for a cookie.
#[derive(Debug, Clone)]
pub struct Resolved {
    pub handle: BookHandle,
    pub idle_seconds_left: u64,
    pub max_seconds_left: u64,
}

/// A cookie that doesn't lead to a live session: the error to answer, and the handle of a
/// session that ended just now, which the caller releases.
#[derive(Debug)]
pub struct Rejected {
    pub error: ApiError,
    pub release: Option<BookHandle>,
}

/// A book that needs migrating before it opens, and the key that will open it. The key
/// stays here until the user agrees or cancels (M6a plan, decision 9).
struct Pending {
    path: PathBuf,
    /// Taken while the migration runs.
    key: Option<BookKey>,
    planned_at: Timestamp,
}

/// What a session is on.
enum Target {
    Book(BookHandle),
    Pending(Pending),
    /// A pending import session: an upload waiting for its import, no book yet
    /// (ADR 0012 decision 5).
    Import,
}

impl Target {
    fn path(&self) -> &Path {
        match self {
            Target::Book(h) => &h.path,
            Target::Pending(p) => &p.path,
            Target::Import => Path::new(""),
        }
    }

    fn into_handle(self) -> Option<BookHandle> {
        match self {
            Target::Book(h) => Some(h),
            Target::Pending(_) | Target::Import => None,
        }
    }
}

struct Live {
    hash: [u8; 32],
    target: Target,
    created: Timestamp,
    last_activity: Timestamp,
}

/// A pending migration handed to the caller that runs it.
#[derive(Debug)]
pub struct Migration {
    pub path: PathBuf,
    pub key: BookKey,
    pub planned_at: Timestamp,
}

struct Ended {
    hash: [u8; 32],
    reason: EndReason,
    at: Timestamp,
}

#[derive(Default)]
struct State {
    live: Vec<Live>,
    ended: VecDeque<Ended>,
}

/// At most this many pending import sessions at a time (ADR 0012 decision 5).
pub const MAX_IMPORT_SESSIONS: usize = 2;

/// Called with the owner of a session that ended, to drop what it owned.
pub type OnEnd = Box<dyn Fn(&str) + Send + Sync>;

/// Every web session of the server.
pub struct Sessions {
    state: Mutex<State>,
    idle: SignedDuration,
    max_age: SignedDuration,
    on_end: Option<OnEnd>,
}

/// The name a session's import sources are kept under: the hex SHA-256 of its id, so
/// the id itself is never stored. Never logged.
#[must_use]
pub fn owner_of(id: &SessionId) -> String {
    hex(&id.hash())
}

fn hex(hash: &[u8; 32]) -> String {
    hash.iter()
        .flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 0xf)]])
        .map(char::from)
        .collect()
}

/// The live time a session has left.
#[derive(Debug, Clone, Copy)]
pub struct TimeLeft {
    pub idle_seconds_left: u64,
    pub max_seconds_left: u64,
}

/// Equality that takes the same time wherever the first difference is (4.6).
fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn seconds_left(until: Timestamp, now: Timestamp) -> u64 {
    u64::try_from(until.duration_since(now).as_secs()).unwrap_or(0)
}

impl Sessions {
    #[must_use]
    pub fn new(idle_timeout_minutes: u32, session_max_hours: u32) -> Sessions {
        Sessions {
            state: Mutex::new(State::default()),
            idle: SignedDuration::from_mins(i64::from(idle_timeout_minutes)),
            max_age: SignedDuration::from_hours(i64::from(session_max_hours)),
            on_end: None,
        }
    }

    /// Calls `f` with the owner of every session that ends (its uploads are deleted).
    #[must_use]
    pub fn on_end(mut self, f: OnEnd) -> Sessions {
        self.on_end = Some(f);
        self
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn remember(&self, state: &mut State, hash: [u8; 32], reason: EndReason, now: Timestamp) {
        let horizon = now - self.max_age;
        state.ended.retain(|e| e.at > horizon);
        while state.ended.len() >= MAX_ENDED {
            state.ended.pop_front();
        }
        state.ended.push_back(Ended {
            hash,
            reason,
            at: now,
        });
        if let Some(f) = &self.on_end {
            f(&hex(&hash));
        }
        tracing::info!(session = %hash_prefix(&hash), reason = reason.code(), "session ended");
    }

    /// Starts a session on `handle`. A sixth session evicts the oldest; the evicted
    /// sessions' handles are returned for the caller to release.
    pub fn create(&self, handle: BookHandle, now: Timestamp) -> (SessionId, Vec<BookHandle>) {
        self.start(Target::Book(handle), now)
    }

    /// Starts a session that waits for the user to agree to migrate the book at `path`
    /// (DOM-BOOK rule 17). It allows only `migrate_book`, `cancel_migration` and `lock`.
    pub fn create_pending(
        &self,
        path: PathBuf,
        key: BookKey,
        planned_at: Timestamp,
        now: Timestamp,
    ) -> (SessionId, Vec<BookHandle>) {
        self.start(
            Target::Pending(Pending {
                path,
                key: Some(key),
                planned_at,
            }),
            now,
        )
    }

    /// Starts a pending import session for an upload (ADR 0012 decision 5). It allows
    /// only the import operations, `lock` and `session_status`. Refused with
    /// `import.busy` while `MAX_IMPORT_SESSIONS` are live.
    pub fn create_import(&self, now: Timestamp) -> Result<(SessionId, Vec<BookHandle>), ApiError> {
        {
            let state = self.lock();
            let imports = state
                .live
                .iter()
                .filter(|s| matches!(s.target, Target::Import))
                .count();
            if imports >= MAX_IMPORT_SESSIONS {
                return Err(ApiError::new("import.busy"));
            }
        }
        Ok(self.start(Target::Import, now))
    }

    /// The owner of the import sources of the live session `cookie`, a book session or a
    /// pending import session. Unless `background`, the request counts as activity.
    pub fn import_owner(
        &self,
        cookie: &SessionId,
        now: Timestamp,
        background: bool,
    ) -> Result<String, Rejected> {
        let hash = cookie.hash();
        let mut state = self.lock();
        let i = self.live_index(&mut state, &hash, now)?;
        let s = &mut state.live[i];
        if matches!(s.target, Target::Pending(_)) {
            return Err(Rejected {
                error: ApiError::new("session.migration_pending"),
                release: None,
            });
        }
        if !background {
            s.last_activity = now;
        }
        Ok(hex(&hash))
    }

    /// The time the pending import session `cookie` has left; for `session_status`.
    pub fn import_time_left(
        &self,
        cookie: &SessionId,
        now: Timestamp,
    ) -> Result<TimeLeft, Rejected> {
        let hash = cookie.hash();
        let mut state = self.lock();
        let i = self.live_index(&mut state, &hash, now)?;
        let s = &state.live[i];
        if !matches!(s.target, Target::Import) {
            return Err(Rejected {
                error: ApiError::new("session.missing"),
                release: None,
            });
        }
        let max_end = s.created + self.max_age;
        Ok(TimeLeft {
            idle_seconds_left: seconds_left(s.last_activity + self.idle, now)
                .min(seconds_left(max_end, now)),
            max_seconds_left: seconds_left(max_end, now),
        })
    }

    /// Puts the imported book `handle` in the session `cookie`, a pending import session
    /// or a book session (whose old handle comes back for the caller to release). If the
    /// session ended meanwhile, `handle` comes back instead.
    pub fn show_imported(
        &self,
        cookie: &SessionId,
        handle: BookHandle,
    ) -> Result<Option<BookHandle>, BookHandle> {
        let hash = cookie.hash();
        let mut state = self.lock();
        match state
            .live
            .iter_mut()
            .find(|s| same(&s.hash, &hash) && matches!(s.target, Target::Import | Target::Book(_)))
        {
            Some(s) => Ok(std::mem::replace(&mut s.target, Target::Book(handle)).into_handle()),
            None => Err(handle),
        }
    }

    fn start(&self, target: Target, now: Timestamp) -> (SessionId, Vec<BookHandle>) {
        let id = SessionId::generate();
        let mut state = self.lock();
        let mut evicted = Vec::new();
        while state.live.len() >= MAX_SESSIONS {
            let oldest = state
                .live
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| s.created)
                .map(|(i, _)| i)
                .unwrap_or(0);
            let gone = state.live.remove(oldest);
            self.remember(&mut state, gone.hash, EndReason::LockedElsewhere, now);
            evicted.extend(gone.target.into_handle());
        }
        tracing::info!(session = %prefix(&id), "session started");
        state.live.push(Live {
            hash: id.hash(),
            target,
            created: now,
            last_activity: now,
        });
        (id, evicted)
    }

    /// The live session for `cookie`. Unless `background`, the request counts as activity.
    /// An expired session ends here.
    pub fn resolve(
        &self,
        cookie: &SessionId,
        now: Timestamp,
        background: bool,
    ) -> Result<Resolved, Rejected> {
        let hash = cookie.hash();
        let mut state = self.lock();
        let i = self.live_index(&mut state, &hash, now)?;
        let max_end = state.live[i].created + self.max_age;
        let s = &mut state.live[i];
        let handle = match &s.target {
            Target::Book(handle) => handle,
            Target::Pending(_) => {
                return Err(Rejected {
                    error: ApiError::new("session.migration_pending"),
                    release: None,
                });
            }
            Target::Import => {
                return Err(Rejected {
                    error: ApiError::new("session.import_pending"),
                    release: None,
                });
            }
        };
        if !background {
            s.last_activity = now;
        }
        Ok(Resolved {
            handle: handle.clone(),
            idle_seconds_left: seconds_left(s.last_activity + self.idle, now)
                .min(seconds_left(max_end, now)),
            max_seconds_left: seconds_left(max_end, now),
        })
    }

    /// Takes the key of the pending session `cookie` for its migration. A live session
    /// that isn't pending gives `session.missing`.
    pub fn begin_migration(
        &self,
        cookie: &SessionId,
        now: Timestamp,
    ) -> Result<Migration, Rejected> {
        let hash = cookie.hash();
        let mut state = self.lock();
        let i = self.live_index(&mut state, &hash, now)?;
        let s = &mut state.live[i];
        s.last_activity = now;
        match &mut s.target {
            Target::Pending(p) => match p.key.take() {
                Some(key) => Ok(Migration {
                    path: p.path.clone(),
                    key,
                    planned_at: p.planned_at,
                }),
                // Another request is migrating already.
                None => Err(Rejected {
                    error: ApiError::new("session.migration_pending"),
                    release: None,
                }),
            },
            Target::Book(_) | Target::Import => Err(Rejected {
                error: ApiError::new("session.missing"),
                release: None,
            }),
        }
    }

    /// Turns the pending session `cookie` into a session on `handle`. If it ended
    /// meanwhile, the handle comes back for the caller to release.
    pub fn promote(&self, cookie: &SessionId, handle: BookHandle) -> Result<(), BookHandle> {
        let hash = cookie.hash();
        let mut state = self.lock();
        match state
            .live
            .iter_mut()
            .find(|s| same(&s.hash, &hash) && matches!(s.target, Target::Pending(_)))
        {
            Some(s) => {
                s.target = Target::Book(handle);
                Ok(())
            }
            None => Err(handle),
        }
    }

    /// Ends the pending session `cookie` (`cancel_migration`); other sessions are refused.
    pub fn end_pending(&self, cookie: &SessionId, now: Timestamp) -> Result<(), Rejected> {
        let hash = cookie.hash();
        let mut state = self.lock();
        let i = self.live_index(&mut state, &hash, now)?;
        if !matches!(state.live[i].target, Target::Pending(_)) {
            return Err(Rejected {
                error: ApiError::new("session.missing"),
                release: None,
            });
        }
        state.live.remove(i);
        self.remember(&mut state, hash, EndReason::Locked, now);
        Ok(())
    }

    /// Ends `cookie` if it is a pending import session: its upload was discarded, so it
    /// has nothing left to do (ADR 0012 decision 5). A book session is left alone.
    pub fn end_import(&self, cookie: &SessionId, now: Timestamp) {
        let hash = cookie.hash();
        let mut state = self.lock();
        let Ok(i) = self.live_index(&mut state, &hash, now) else {
            return;
        };
        if matches!(state.live[i].target, Target::Import) {
            state.live.remove(i);
            self.remember(&mut state, hash, EndReason::Locked, now);
        }
    }

    /// The index of the live session with `hash`; an expired one ends here.
    fn live_index(
        &self,
        state: &mut State,
        hash: &[u8; 32],
        now: Timestamp,
    ) -> Result<usize, Rejected> {
        let hash = *hash;
        let mut found = None;
        for (i, s) in state.live.iter().enumerate() {
            if same(&s.hash, &hash) {
                found = Some(i);
            }
        }
        let Some(i) = found else {
            let reason = state
                .ended
                .iter()
                .rev()
                .find(|e| same(&e.hash, &hash))
                .map(|e| e.reason);
            return Err(Rejected {
                error: ApiError::new(reason.map_or("session.unknown", EndReason::code)),
                release: None,
            });
        };
        let s = &state.live[i];
        let max_end = s.created + self.max_age;
        let idle_end = s.last_activity + self.idle;
        let expired = if now >= max_end {
            Some(EndReason::MaxAge)
        } else if now >= idle_end {
            Some(EndReason::Idle)
        } else {
            None
        };
        if let Some(reason) = expired {
            let gone = state.live.remove(i);
            self.remember(state, hash, reason, now);
            return Err(Rejected {
                error: ApiError::new(reason.code()),
                release: gone.target.into_handle(),
            });
        }
        Ok(i)
    }

    /// Ends the session `id`, returning its handle; `None` if it wasn't live.
    pub fn end(&self, id: &SessionId, reason: EndReason, now: Timestamp) -> Option<BookHandle> {
        let hash = id.hash();
        let mut state = self.lock();
        let i = state.live.iter().position(|s| same(&s.hash, &hash))?;
        let gone = state.live.remove(i);
        self.remember(&mut state, hash, reason, now);
        gone.target.into_handle()
    }

    /// Ends every session on the book at `path` but `keep`, returning their handles
    /// (FEAT-BOOK-ENCRYPTION 4: a new passphrase ends the other sessions).
    pub fn end_others_for(
        &self,
        path: &Path,
        keep: &SessionId,
        reason: EndReason,
        now: Timestamp,
    ) -> Vec<BookHandle> {
        let keep = keep.hash();
        let mut state = self.lock();
        let (gone, kept): (Vec<Live>, Vec<Live>) = std::mem::take(&mut state.live)
            .into_iter()
            .partition(|s| s.target.path() == path && !same(&s.hash, &keep));
        state.live = kept;
        gone.into_iter()
            .filter_map(|s| {
                self.remember(&mut state, s.hash, reason, now);
                s.target.into_handle()
            })
            .collect()
    }

    /// Ends every session on the book at `path`, returning their handles.
    pub fn end_all_for(&self, path: &Path, reason: EndReason, now: Timestamp) -> Vec<BookHandle> {
        let mut state = self.lock();
        let (gone, kept): (Vec<Live>, Vec<Live>) = std::mem::take(&mut state.live)
            .into_iter()
            .partition(|s| s.target.path() == path);
        state.live = kept;
        gone.into_iter()
            .filter_map(|s| {
                self.remember(&mut state, s.hash, reason, now);
                s.target.into_handle()
            })
            .collect()
    }

    /// Ends every expired session, returning their handles.
    pub fn sweep(&self, now: Timestamp) -> Vec<BookHandle> {
        let mut state = self.lock();
        let mut released = Vec::new();
        let mut i = 0;
        while i < state.live.len() {
            let s = &state.live[i];
            let reason = if now >= s.created + self.max_age {
                Some(EndReason::MaxAge)
            } else if now >= s.last_activity + self.idle {
                Some(EndReason::Idle)
            } else {
                None
            };
            match reason {
                Some(reason) => {
                    let gone = state.live.remove(i);
                    self.remember(&mut state, gone.hash, reason, now);
                    released.extend(gone.target.into_handle());
                }
                None => i += 1,
            }
        }
        released
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_64_hex_and_debug_redacts() {
        let id = SessionId::generate();
        assert_eq!(id.as_str().len(), 64);
        assert!(id.as_str().bytes().all(|b| b.is_ascii_hexdigit()));
        let debug = format!("{id:?}");
        assert!(!debug.contains(id.as_str()));
        assert_eq!(prefix(&id).len(), 8);
        assert!(debug.contains(&prefix(&id)));
    }

    #[test]
    fn ended_sessions_are_bounded() {
        let s = Sessions::new(15, 1);
        let now: Timestamp = "2026-03-01T08:00:00Z".parse().unwrap();
        let mut state = State::default();
        for n in 0..(MAX_ENDED + 10) {
            let mut h = [0u8; 32];
            h[..8].copy_from_slice(&(n as u64).to_be_bytes());
            s.remember(&mut state, h, EndReason::Idle, now);
        }
        assert_eq!(state.ended.len(), MAX_ENDED);
        s.remember(
            &mut state,
            [9; 32],
            EndReason::Idle,
            now + SignedDuration::from_hours(2),
        );
        assert_eq!(
            state.ended.len(),
            1,
            "entries older than session_max_hours are dropped"
        );
    }
}
