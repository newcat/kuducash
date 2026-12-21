//! The ports a price-provider run uses (DOM-PRICE-PROVIDER 4, 5): the script engine, HTTPS
//! and a monotonic clock. The adapters live in their own crates; tests use `fake.rs`.

use std::fmt;
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use jiff::civil::Date;
use kuducash_domain::price_provider::{AllowedHosts, RawResult};

/// A clock that only moves forward, for limits and timeouts. Never the wall clock.
pub trait Monotonic: Send + Sync {
    /// The time since an arbitrary origin.
    fn now(&self) -> Duration;
}

/// The process's monotonic clock, measured from its first reading.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemMonotonic;

impl Monotonic for SystemMonotonic {
    fn now(&self) -> Duration {
        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed()
    }
}

/// A run's cancellation flag (DOM-PRICE-PROVIDER 4.4). Clones share the flag.
#[derive(Clone, Default)]
pub struct RunCancel {
    inner: Arc<(Mutex<bool>, Condvar)>,
}

impl RunCancel {
    #[must_use]
    pub fn new() -> RunCancel {
        RunCancel::default()
    }

    /// Sets the flag and wakes everyone waiting on it.
    pub fn cancel(&self) {
        let (flag, cv) = &*self.inner;
        *flag.lock().unwrap_or_else(PoisonError::into_inner) = true;
        cv.notify_all();
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        *self.inner.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits up to `max` for the flag; `true` when the run is cancelled.
    #[must_use]
    pub fn wait(&self, max: Duration) -> bool {
        let (flag, cv) = &*self.inner;
        let guard = flag.lock().unwrap_or_else(PoisonError::into_inner);
        let (guard, _) = cv
            .wait_timeout_while(guard, max, |cancelled| !*cancelled)
            .unwrap_or_else(PoisonError::into_inner);
        *guard
    }
}

impl fmt::Debug for RunCancel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunCancel")
            .field("cancelled", &self.is_cancelled())
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
}

/// One HTTPS request. The URL is already checked (https, allowed host).
#[derive(Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub host: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

// URLs, headers and bodies are never logged (NFR-SECURITY 9).
impl fmt::Debug for HttpRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpRequest")
            .field("method", &self.method)
            .finish_non_exhaustive()
    }
}

/// A response. Header names are lowercase; the body is decompressed and at most 1 MiB.
#[derive(Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpResponse")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

/// Why a request got no response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpFailure {
    /// The host resolved to an address that isn't globally routable.
    PrivateAddress,
    /// The body was larger than 1 MiB after decompression.
    TooLarge,
    TimedOut,
    Connect(String),
    Tls(String),
    Cancelled,
}

/// HTTPS for provider scripts.
pub trait PriceHttp: Send + Sync {
    /// One request, never following redirects, to a globally routable address only.
    fn send(
        &self,
        req: &HttpRequest,
        timeout: Duration,
        cancel: &RunCancel,
    ) -> Result<HttpResponse, HttpFailure>;
}

/// The `commodity` table a script sees (DOM-PRICE-PROVIDER 3.2).
#[derive(Clone, PartialEq, Eq)]
pub struct ScriptCommodity {
    pub namespace: String,
    pub symbol: String,
    pub name: String,
    pub isin: Option<String>,
    pub params: Vec<(String, String)>,
}

impl fmt::Debug for ScriptCommodity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ScriptCommodity([redacted])")
    }
}

/// One call of a script's `fetch`.
pub struct ScriptJob<'a> {
    pub source: &'a str,
    pub allowed_hosts: &'a AllowedHosts,
    pub commodity: ScriptCommodity,
    /// The ISO code of the requested currency.
    pub currency: String,
    pub date: Date,
    /// Shared, because the engine's limit checks may outlive a borrow (they run as a
    /// callback the VM holds).
    pub monotonic: Arc<dyn Monotonic>,
    pub http: &'a dyn PriceHttp,
    pub cancel: &'a RunCancel,
}

/// A limit of DOM-PRICE-PROVIDER 4.3 other than wall time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Memory,
    Requests,
    ResponseSize,
}

impl Limit {
    /// The limit's name on the wire.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Limit::Memory => "memory",
            Limit::Requests => "requests",
            Limit::ResponseSize => "response_size",
        }
    }
}

/// How a script run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptEnd {
    Returned(RawResult),
    ScriptError { message: String, line: Option<u32> },
    NetworkError { host: String, reason: String },
    TimedOut,
    LimitExceeded(Limit),
    Cancelled,
}

/// One request a run made, for the test panel. `path` leaves out the query string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestRecord {
    pub method: HttpMethod,
    pub host: String,
    pub path: String,
    /// `None` when there was no response.
    pub status: Option<u16>,
    pub elapsed: Duration,
}

/// The end of a run, the script's `log` output and its requests.
#[derive(Clone, PartialEq, Eq)]
pub struct ScriptRun {
    pub end: ScriptEnd,
    pub log: String,
    pub requests: Vec<RequestRecord>,
}

// `log` output is never logged (NFR-SECURITY 9).
impl fmt::Debug for ScriptRun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScriptRun")
            .field("end", &self.end)
            .field("requests", &self.requests.len())
            .finish_non_exhaustive()
    }
}

impl ScriptRun {
    /// A run that ended with `end`, logged nothing and made no request.
    #[must_use]
    pub fn ended(end: ScriptEnd) -> ScriptRun {
        ScriptRun {
            end,
            log: String::new(),
            requests: Vec::new(),
        }
    }
}

/// A script that doesn't compile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError {
    pub line: u32,
    pub message: String,
}

/// The script engine.
pub trait PriceScripts: Send + Sync {
    fn check_syntax(&self, source: &str) -> Result<(), SyntaxError>;
    fn run(&self, job: ScriptJob<'_>) -> ScriptRun;
}
