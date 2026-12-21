//! Fakes of the run ports, for tests here and in other crates (feature `test-support`).
//! Their timing goes through `FakeMonotonic` or a `RunCancel`, never the real clock.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::civil::Date;

use crate::price_run::ports::{
    HttpFailure, HttpMethod, HttpRequest, HttpResponse, Monotonic, PriceHttp, PriceScripts,
    RunCancel, ScriptCommodity, ScriptEnd, ScriptJob, ScriptRun, SyntaxError,
};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits until `cancel` is set, however long that takes.
fn wait_until_cancelled(cancel: &RunCancel) {
    while !cancel.wait(Duration::from_secs(3600)) {}
}

/// A monotonic clock that moves only when read (by `tick`, 1 ms by default) or advanced.
pub struct FakeMonotonic {
    now: Mutex<Duration>,
    tick: Duration,
}

impl Default for FakeMonotonic {
    fn default() -> Self {
        FakeMonotonic::new()
    }
}

impl FakeMonotonic {
    /// Starts at zero and advances 1 ms on every read.
    #[must_use]
    pub fn new() -> FakeMonotonic {
        FakeMonotonic::with_tick(Duration::from_millis(1))
    }

    #[must_use]
    pub fn with_tick(tick: Duration) -> FakeMonotonic {
        FakeMonotonic {
            now: Mutex::new(Duration::ZERO),
            tick,
        }
    }

    pub fn advance(&self, by: Duration) {
        *lock(&self.now) += by;
    }

    /// The time now, without advancing it.
    #[must_use]
    pub fn peek(&self) -> Duration {
        *lock(&self.now)
    }
}

impl Monotonic for FakeMonotonic {
    fn now(&self) -> Duration {
        let mut now = lock(&self.now);
        let t = *now;
        *now += self.tick;
        t
    }
}

/// What `FakeHttp` answers to one request.
#[derive(Debug, Clone)]
pub enum FakeReply {
    Respond(HttpResponse),
    Fail(HttpFailure),
    /// Never answers; ends with `HttpFailure::Cancelled` once the run is cancelled.
    BlockUntilCancelled,
}

impl FakeReply {
    /// A response with this status and body, and no headers.
    #[must_use]
    pub fn status(status: u16, body: &str) -> FakeReply {
        FakeReply::Respond(HttpResponse {
            status,
            headers: Vec::new(),
            body: body.as_bytes().to_vec(),
        })
    }

    /// A response with lowercase header names.
    #[must_use]
    pub fn with_headers(status: u16, headers: &[(&str, &str)], body: &str) -> FakeReply {
        FakeReply::Respond(HttpResponse {
            status,
            headers: headers
                .iter()
                .map(|(k, v)| (k.to_ascii_lowercase(), (*v).to_owned()))
                .collect(),
            body: body.as_bytes().to_vec(),
        })
    }
}

/// A request `FakeHttp` received, with the timeout it was given.
#[derive(Debug, Clone)]
pub struct SentRequest {
    pub request: HttpRequest,
    pub timeout: Duration,
}

/// A network with canned replies: queued ones in order, then the fallback (404 unless
/// set). With a delay, each request advances a `FakeMonotonic` by the lesser of the delay
/// and its timeout, and fails with `TimedOut` when the delay is longer.
pub struct FakeHttp {
    queue: Mutex<VecDeque<FakeReply>>,
    fallback: FakeReply,
    delay: Option<(Arc<FakeMonotonic>, Duration)>,
    sent: Mutex<Vec<SentRequest>>,
}

impl Default for FakeHttp {
    fn default() -> Self {
        FakeHttp::new()
    }
}

impl FakeHttp {
    /// Answers every request with 404 and an empty body.
    #[must_use]
    pub fn new() -> FakeHttp {
        FakeHttp::always(FakeReply::status(404, ""))
    }

    /// Answers every request with `reply`.
    #[must_use]
    pub fn always(reply: FakeReply) -> FakeHttp {
        FakeHttp {
            queue: Mutex::new(VecDeque::new()),
            fallback: reply,
            delay: None,
            sent: Mutex::new(Vec::new()),
        }
    }

    /// Answers the next request not yet answered by a queued reply with `reply`.
    #[must_use]
    pub fn then(self, reply: FakeReply) -> FakeHttp {
        self.push(reply);
        self
    }

    pub fn push(&self, reply: FakeReply) {
        lock(&self.queue).push_back(reply);
    }

    /// Every request takes `delay` on `clock`.
    #[must_use]
    pub fn with_delay(mut self, clock: Arc<FakeMonotonic>, delay: Duration) -> FakeHttp {
        self.delay = Some((clock, delay));
        self
    }

    /// The requests received so far, in order.
    #[must_use]
    pub fn sent(&self) -> Vec<SentRequest> {
        lock(&self.sent).clone()
    }
}

impl PriceHttp for FakeHttp {
    fn send(
        &self,
        req: &HttpRequest,
        timeout: Duration,
        cancel: &RunCancel,
    ) -> Result<HttpResponse, HttpFailure> {
        lock(&self.sent).push(SentRequest {
            request: req.clone(),
            timeout,
        });
        let reply = lock(&self.queue)
            .pop_front()
            .unwrap_or_else(|| self.fallback.clone());
        if cancel.is_cancelled() {
            return Err(HttpFailure::Cancelled);
        }
        if let Some((clock, delay)) = &self.delay {
            clock.advance((*delay).min(timeout));
            if *delay > timeout {
                return Err(HttpFailure::TimedOut);
            }
        }
        match reply {
            FakeReply::Respond(response) => Ok(response),
            FakeReply::Fail(failure) => Err(failure),
            FakeReply::BlockUntilCancelled => {
                wait_until_cancelled(cancel);
                Err(HttpFailure::Cancelled)
            }
        }
    }
}

/// One call of `FakeScripts::run`, as the script would have seen it.
#[derive(Debug, Clone)]
pub struct ScriptCall {
    pub source: String,
    pub allowed_hosts: Vec<String>,
    pub commodity: ScriptCommodity,
    pub currency: String,
    pub date: Date,
}

type Behaviour = dyn Fn(&ScriptJob<'_>) -> ScriptRun + Send + Sync;

/// A script engine that records its calls and ends each run as its behaviour says. Syntax
/// checks pass unless an error is set.
pub struct FakeScripts {
    behaviour: Box<Behaviour>,
    syntax_error: Option<SyntaxError>,
    calls: Mutex<Vec<ScriptCall>>,
}

impl FakeScripts {
    pub fn new(behaviour: impl Fn(&ScriptJob<'_>) -> ScriptRun + Send + Sync + 'static) -> Self {
        FakeScripts {
            behaviour: Box::new(behaviour),
            syntax_error: None,
            calls: Mutex::new(Vec::new()),
        }
    }

    /// Every run ends with `end`, logs nothing and makes no request.
    #[must_use]
    pub fn returning(end: ScriptEnd) -> FakeScripts {
        FakeScripts::new(move |_| ScriptRun::ended(end.clone()))
    }

    /// Every run waits until it is cancelled, then ends `Cancelled`.
    #[must_use]
    pub fn blocking() -> FakeScripts {
        FakeScripts::new(|job| {
            wait_until_cancelled(job.cancel);
            ScriptRun::ended(ScriptEnd::Cancelled)
        })
    }

    /// Every run sends one GET to `url` (`https://host/path`) through the job's network,
    /// then ends with `end`; a cancelled request ends `Cancelled`, and any other failure
    /// a `NetworkError`.
    #[must_use]
    pub fn requesting(url: &str, end: ScriptEnd) -> FakeScripts {
        let url = url.to_owned();
        FakeScripts::new(move |job| {
            let host = url
                .trim_start_matches("https://")
                .split('/')
                .next()
                .unwrap_or_default()
                .to_owned();
            let req = HttpRequest {
                method: HttpMethod::Get,
                url: url.clone(),
                host: host.clone(),
                headers: Vec::new(),
                body: None,
            };
            let end = match job.http.send(&req, Duration::from_secs(10), job.cancel) {
                Ok(_) => end.clone(),
                Err(HttpFailure::Cancelled) => ScriptEnd::Cancelled,
                Err(failure) => ScriptEnd::NetworkError {
                    host,
                    reason: format!("{failure:?}"),
                },
            };
            ScriptRun::ended(end)
        })
    }

    /// `check_syntax` fails with `error`.
    #[must_use]
    pub fn with_syntax_error(mut self, error: SyntaxError) -> FakeScripts {
        self.syntax_error = Some(error);
        self
    }

    /// The runs so far, in order.
    #[must_use]
    pub fn calls(&self) -> Vec<ScriptCall> {
        lock(&self.calls).clone()
    }

    #[must_use]
    pub fn call_count(&self) -> usize {
        lock(&self.calls).len()
    }
}

impl PriceScripts for FakeScripts {
    fn check_syntax(&self, _source: &str) -> Result<(), SyntaxError> {
        match &self.syntax_error {
            Some(e) => Err(e.clone()),
            None => Ok(()),
        }
    }

    fn run(&self, job: ScriptJob<'_>) -> ScriptRun {
        lock(&self.calls).push(ScriptCall {
            source: job.source.to_owned(),
            allowed_hosts: job
                .allowed_hosts
                .as_slice()
                .iter()
                .map(|h| h.as_str().to_owned())
                .collect(),
            commodity: job.commodity.clone(),
            currency: job.currency.clone(),
            date: job.date,
        });
        (self.behaviour)(&job)
    }
}
