//! The run limits, and that a script can't catch them (DOM-PRICE-PROVIDER 4.3, 4.4).
//! All timing runs on `FakeMonotonic`, which advances 1 ms on every reading.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use kuducash_app::price_run::fake::{FakeHttp, FakeMonotonic, FakeReply};
use kuducash_app::price_run::ports::{
    HttpFailure, Limit, Monotonic, RunCancel, ScriptEnd, ScriptRun,
};

use crate::{run_job, run_with};

const HOSTS: &[&str] = &["api.example.com"];
const URL: &str = "https://api.example.com/";

fn run_on(source: &str, http: &FakeHttp) -> ScriptRun {
    run_with(source, HOSTS, http)
}

/// A script whose `fetch` runs `body`, then returns a valid price.
fn then_price(body: &str) -> String {
    format!(
        "function fetch()\n  {body}\n  return {{ price = decimal('1'), currency = 'EUR' }}\nend"
    )
}

#[test]
fn dom_price_provider_ac8_endless_loop_times_out() {
    let clock = Arc::new(FakeMonotonic::new());
    let run = run_job(
        "function fetch() while true do end end",
        HOSTS,
        &FakeHttp::new(),
        clock.clone(),
        &RunCancel::new(),
    );
    assert_eq!(run.end, ScriptEnd::TimedOut);
    // It stops at the first check at or past 30 s.
    assert!(clock.peek() <= Duration::from_secs(30) + Duration::from_millis(2));
}

#[test]
fn dom_price_provider_ac8_memory() {
    let run = run_on(
        "function fetch() local s = string.rep('x', 32 * 1024 * 1024) return { price = '1' } end",
        &FakeHttp::new(),
    );
    assert_eq!(run.end, ScriptEnd::LimitExceeded(Limit::Memory));
}

#[test]
fn dom_price_provider_ac8_eleventh_request() {
    let http = FakeHttp::new();
    let run = run_on(
        &then_price(&format!("for i = 1, 11 do http.get('{URL}') end")),
        &http,
    );
    assert_eq!(run.end, ScriptEnd::LimitExceeded(Limit::Requests));
    assert_eq!(http.sent().len(), 10);
    assert_eq!(run.requests.len(), 10);
}

#[test]
fn dom_price_provider_ac8_redirects_count() {
    let http = FakeHttp::new();
    for _ in 0..6 {
        http.push(FakeReply::with_headers(302, &[("Location", "/b")], ""));
        http.push(FakeReply::status(200, "ok"));
    }
    let run = run_on(
        &then_price(&format!("for i = 1, 6 do http.get('{URL}') end")),
        &http,
    );
    assert_eq!(run.end, ScriptEnd::LimitExceeded(Limit::Requests));
    // The 11th request, the redirect of the 6th call, was never sent.
    assert_eq!(http.sent().len(), 10);
}

#[test]
fn dom_price_provider_ac8_slow_requests_end_at_30s() {
    let clock = Arc::new(FakeMonotonic::new());
    let http = FakeHttp::new().with_delay(clock.clone(), Duration::from_secs(10));
    let run = run_job(
        &then_price(&format!("for i = 1, 10 do http.get('{URL}') end")),
        HOSTS,
        &http,
        clock.clone(),
        &RunCancel::new(),
    );
    assert_eq!(run.end, ScriptEnd::TimedOut);
    let timeouts: Vec<Duration> = http.sent().iter().map(|s| s.timeout).collect();
    assert_eq!(timeouts.len(), 3, "{timeouts:?}");
    assert_eq!(timeouts[0], Duration::from_secs(10));
    assert_eq!(timeouts[1], Duration::from_secs(10));
    assert!(timeouts[2] <= Duration::from_secs(10));
    // The last reading is 30 s plus one tick; `peek` is one tick past it.
    assert!(
        clock.peek() <= Duration::from_secs(30) + Duration::from_millis(2),
        "{:?}",
        clock.peek()
    );
}

#[test]
fn dom_price_provider_ac8_response_size() {
    let http = FakeHttp::always(FakeReply::Fail(HttpFailure::TooLarge));
    let run = run_on(&then_price(&format!("http.get('{URL}')")), &http);
    assert_eq!(run.end, ScriptEnd::LimitExceeded(Limit::ResponseSize));
}

#[test]
fn dom_price_provider_ac16_limits_not_catchable() {
    let cases = [
        (
            "pcall(function() while true do end end)",
            ScriptEnd::TimedOut,
        ),
        (
            "xpcall(function() while true do end end, function(e) return e end)",
            ScriptEnd::TimedOut,
        ),
        (
            "pcall(string.rep, 'x', 32 * 1024 * 1024)",
            ScriptEnd::LimitExceeded(Limit::Memory),
        ),
        (
            "pcall(function() return string.rep('x', 32 * 1024 * 1024) end)",
            ScriptEnd::LimitExceeded(Limit::Memory),
        ),
        (
            "xpcall(string.rep, function(e) return e end, 'x', 32 * 1024 * 1024)",
            ScriptEnd::LimitExceeded(Limit::Memory),
        ),
        (
            &format!("for i = 1, 11 do pcall(http.get, '{URL}') end"),
            ScriptEnd::LimitExceeded(Limit::Requests),
        ),
    ];
    for (body, end) in cases {
        let run = run_on(&then_price(body), &FakeHttp::new());
        assert_eq!(run.end, end, "{body}");
    }

    // Host calls after a caught limit raise again: none of these reaches the network.
    let http = FakeHttp::new();
    let run = run_on(
        &then_price(&format!(
            "for i = 1, 10 do http.get('{URL}') end\n  \
             pcall(http.get, '{URL}')\n  \
             for i = 1, 5 do pcall(http.get, '{URL}') end"
        )),
        &http,
    );
    assert_eq!(run.end, ScriptEnd::LimitExceeded(Limit::Requests));
    assert_eq!(http.sent().len(), 10);
}

#[test]
fn dom_price_provider_ac16_refused_host_catchable() {
    let http = FakeHttp::always(FakeReply::status(200, "12.5"));
    let run = run_on(
        "function fetch()\n  \
         local ok = pcall(http.get, 'https://other.example.com/')\n  \
         local r = http.get('https://api.example.com/')\n  \
         return { price = decimal(r.body), currency = tostring(ok) }\nend",
        &http,
    );
    match run.end {
        ScriptEnd::Returned(raw) => assert_eq!(raw.currency.as_deref(), Some("false")),
        other => panic!("expected a result, got {other:?}"),
    }
    assert_eq!(http.sent().len(), 1);
}

#[test]
fn dom_price_provider_ac16_uncaught_network_failure() {
    let http = FakeHttp::always(FakeReply::Fail(HttpFailure::TimedOut));
    let run = run_on(&then_price(&format!("http.get('{URL}')")), &http);
    assert!(
        matches!(&run.end, ScriptEnd::NetworkError { host, .. } if host == "api.example.com"),
        "{:?}",
        run.end
    );
}

/// A fake clock that cancels the run on its `n`th reading.
struct CancelAt {
    clock: FakeMonotonic,
    readings: AtomicU32,
    n: u32,
    cancel: RunCancel,
}

impl Monotonic for CancelAt {
    fn now(&self) -> Duration {
        if self.readings.fetch_add(1, Ordering::SeqCst) + 1 == self.n {
            self.cancel.cancel();
        }
        self.clock.now()
    }
}

#[test]
fn cancel_ends_run() {
    let cancel = RunCancel::new();
    let clock = Arc::new(CancelAt {
        clock: FakeMonotonic::new(),
        readings: AtomicU32::new(0),
        n: 100,
        cancel: cancel.clone(),
    });
    let run = run_job(
        &then_price("pcall(function() while true do end end)"),
        HOSTS,
        &FakeHttp::new(),
        clock,
        &cancel,
    );
    assert_eq!(run.end, ScriptEnd::Cancelled);
}

#[test]
fn cancel_ends_a_waiting_request() {
    let cancel = RunCancel::new();
    let http = FakeHttp::always(FakeReply::BlockUntilCancelled);
    let canceller = {
        let cancel = cancel.clone();
        std::thread::spawn(move || cancel.cancel())
    };
    let run = run_job(
        &then_price(&format!("pcall(http.get, '{URL}')")),
        HOSTS,
        &http,
        Arc::new(FakeMonotonic::new()),
        &cancel,
    );
    canceller.join().unwrap();
    assert_eq!(run.end, ScriptEnd::Cancelled);
}
