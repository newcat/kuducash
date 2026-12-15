//! Unlock rate limits (NFR-SECURITY 5.1) and failed-attempt reporting (FEAT-UNLOCK 6.6).

use crate::common;

use std::net::IpAddr;
use std::path::Path;

use common::{TestApp, config, encrypted_book, recovery};
use jiff::{SignedDuration, Timestamp};
use kuducash_server::limiter::Limiter;

fn ms(n: i64) -> SignedDuration {
    SignedDuration::from_millis(n)
}

fn secs(n: i64) -> SignedDuration {
    SignedDuration::from_secs(n)
}

struct Books {
    _dir: tempfile::TempDir,
    app: TestApp,
    right: String,
    wrong: String,
}

fn setup(peer: &str) -> Books {
    let dir = tempfile::tempdir().unwrap();
    let right = encrypted_book(dir.path(), "enc.kuducash", "A");
    let wrong = encrypted_book(dir.path(), "other.kuducash", "B");
    let mut c = config(dir.path());
    c.allow_insecure_http = true;
    let app = TestApp::new(c).from(peer);
    Books {
        _dir: dir,
        app,
        right,
        wrong,
    }
}

impl Books {
    async fn attempt(&self, key: &str) -> common::Reply {
        self.app.api("unlock", recovery("enc.kuducash", key)).await
    }

    async fn wrong_ok(&self) {
        let r = self.attempt(&self.wrong).await;
        assert_eq!(r.status, 200, "{}", r.text());
        assert_eq!(r.json()["kind"], "wrong_key");
    }

    async fn limited(&self) -> u64 {
        let r = self.attempt(&self.wrong).await;
        assert_eq!(r.status, 429, "{}", r.text());
        assert_eq!(r.code(), "unlock.too_many_attempts");
        let after: u64 = r.header("retry-after").parse().unwrap();
        assert_eq!(r.json()["params"]["retry_after_seconds"], after.to_string());
        after
    }
}

#[tokio::test]
async fn nfr_security_ac11_delays_double_and_never_lock_out() {
    let b = setup("10.0.0.1:4000");
    for _ in 0..5 {
        b.wrong_ok().await;
    }
    assert_eq!(b.limited().await, 1);
    let mut expected = 1;
    let mut delays = Vec::new();
    for _ in 0..10 {
        b.app.clock.advance(secs(expected));
        b.wrong_ok().await;
        expected = b.limited().await.try_into().unwrap();
        delays.push(expected);
    }
    assert_eq!(delays, [2, 4, 8, 16, 32, 64, 128, 256, 512, 900]);
    // The cap holds until the 15 quiet minutes are over; then the streak has ended.
    b.app.clock.advance(secs(899));
    assert_eq!(b.limited().await, 1);
    b.app.clock.advance(secs(1));
    let r = b.attempt(&b.right).await;
    assert_eq!(r.json()["kind"], "unlocked", "no permanent lockout");
}

#[tokio::test]
async fn fifteen_quiet_minutes_reset_the_streak() {
    let b = setup("10.0.0.1:4000");
    for _ in 0..5 {
        b.wrong_ok().await;
    }
    b.app.clock.advance(SignedDuration::from_mins(15));
    for _ in 0..5 {
        b.wrong_ok().await;
    }
    assert_eq!(b.limited().await, 1);
}

#[tokio::test]
async fn rate_limit_is_per_address() {
    let b = setup("10.0.0.1:4000");
    for _ in 0..5 {
        b.wrong_ok().await;
    }
    b.limited().await;
    let other = TestApp {
        state: b.app.state.clone(),
        clock: b.app.clock.clone(),
        peer: "10.0.0.2:4000".parse().unwrap(),
    };
    let r = other
        .api("unlock", recovery("enc.kuducash", &b.wrong))
        .await;
    assert_eq!(r.json()["kind"], "wrong_key");
}

#[tokio::test]
async fn rejected_attempts_do_not_extend_the_delay() {
    let b = setup("10.0.0.1:4000");
    for _ in 0..5 {
        b.wrong_ok().await;
    }
    b.app.clock.advance(ms(500));
    assert_eq!(b.limited().await, 1);
    b.app.clock.advance(ms(400));
    assert_eq!(b.limited().await, 1);
    b.app.clock.advance(ms(100));
    b.wrong_ok().await;
}

#[test]
fn limiter_table_stays_bounded() {
    let limiter = Limiter::new();
    let t0: Timestamp = "2026-03-01T08:00:00Z".parse().unwrap();
    let book = Path::new("/books/enc.kuducash");
    for n in 0u32..20_000 {
        let addr = IpAddr::from(std::net::Ipv4Addr::from(0x0a00_0000 + n));
        limiter.failure(addr, t0, book);
    }
    assert!(limiter.len() <= 10_000, "{}", limiter.len());
    limiter.failure(
        "10.9.9.9".parse().unwrap(),
        t0 + SignedDuration::from_mins(15),
        book,
    );
    assert_eq!(limiter.len(), 1);
}

#[tokio::test]
async fn failed_attempts_are_reported_after_unlock() {
    let b = setup("10.0.0.9:4000");
    b.wrong_ok().await;
    b.app.clock.advance(secs(30));
    b.wrong_ok().await;
    let r = b.attempt(&b.right).await;
    let failed = &r.json()["failed_attempts"];
    assert_eq!(failed["count"], 2, "{}", r.text());
    assert_eq!(failed["latest_address"], "10.0.0.9");
    assert_eq!(failed["latest_at"], "2026-03-01T08:00:30Z");
    let again = b.attempt(&b.right).await;
    assert!(
        again.json()["failed_attempts"].is_null(),
        "{}",
        again.text()
    );
}

#[test]
fn concurrent_attempts_cannot_exceed_the_allowance() {
    let limiter = Limiter::new();
    let t0: Timestamp = "2026-03-01T08:00:00Z".parse().unwrap();
    let addr: IpAddr = "10.0.0.1".parse().unwrap();
    let book = Path::new("/books/enc.kuducash");
    // Before any failure, at most 5 attempts may be in flight at once.
    let free: Vec<_> = (0..5).map(|_| limiter.begin(addr, t0).unwrap()).collect();
    assert!(limiter.begin(addr, t0).is_err());
    for attempt in free {
        attempt.failed(t0, book);
    }
    // After 5 failures, once the delay is over, exactly one attempt gets through.
    let later = t0 + secs(1);
    let first = limiter.begin(addr, later).unwrap();
    assert!(limiter.begin(addr, later).is_err());
    assert!(limiter.begin(addr, later).is_err());
    drop(first);
    assert!(
        limiter.begin(addr, later).is_ok(),
        "a finished attempt frees its place"
    );
}
