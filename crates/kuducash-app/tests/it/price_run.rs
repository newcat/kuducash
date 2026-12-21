//! Running providers through the session: the order of checks, approvals, cancellation
//! and that a run never writes (DOM-PRICE-PROVIDER 3, 4, 6; FEAT-PRICE-PROVIDERS 7.4).

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::common::*;
use kuducash_app::AppError;
use kuducash_app::Origin;
use kuducash_app::history::{HistoryFilter, HistoryQuery};
use kuducash_app::ports::BookStore;
use kuducash_app::price_run::fake::{FakeHttp, FakeReply, FakeScripts};
use kuducash_app::price_run::{PriceEnv, PriceOutcome, RunId, RunScope, ScriptEnd, TestDraft};
use kuducash_app::session::{LookupDraft, ProviderDraft};
use kuducash_domain::ids::PriceProviderId;
use kuducash_domain::price_provider::{FetchedPrice, RawPrice, RawResult};
use rust_decimal_macros::dec;
use uuid::Uuid;

const SOURCE: &str = "function fetch(c, r) return { price = '98.41', currency = 'USD' } end";

fn scope(n: u128) -> RunScope<'static> {
    RunScope {
        owner: "tab",
        slot: "tab",
        run_id: RunId(Uuid::from_u128(n)),
    }
}

fn returned_usd(price: &str) -> ScriptEnd {
    ScriptEnd::Returned(RawResult {
        price: RawPrice::Text(price.to_owned()),
        currency: Some("USD".to_owned()),
        ..Default::default()
    })
}

/// A fixture whose ACME shares use a provider created on this device, with `env`.
fn with_provider(env: Arc<PriceEnv>) -> (Fixture, PriceProviderId) {
    let f = Fixture::new().with_price_env(env);
    f.clock.set("2026-12-21T23:30:00Z");
    let p = f
        .session
        .create_price_provider(ProviderDraft {
            name: "My bank".into(),
            source: SOURCE.into(),
            allowed_hosts: vec!["api.example.com".into()],
        })
        .unwrap();
    f.session
        .set_price_lookup(
            Origin::Desktop,
            f.acme,
            LookupDraft {
                provider: Some(p.id),
                isin: None,
                params: vec![("fund_id".into(), "12345".into())],
            },
        )
        .unwrap();
    (f, p.id)
}

fn test_draft(f: &Fixture, provider: Option<PriceProviderId>) -> TestDraft {
    TestDraft {
        provider,
        source: SOURCE.into(),
        allowed_hosts: vec!["api.example.com".into()],
        commodity: f.acme,
        isin: None,
        params: Vec::new(),
        currency: f.eur,
        date: d(2026, 12, 21),
    }
}

fn history_len(f: &Fixture) -> usize {
    BookStore::read(f.book(), |r| {
        r.history_rows(&HistoryQuery {
            before_seq: None,
            limit: 500,
            filter: HistoryFilter::default(),
        })
    })
    .unwrap()
    .len()
}

#[test]
fn dom_price_provider_ac6_request_date_checked_before_running() {
    let scripts = Arc::new(FakeScripts::returning(returned_usd("98.41")));
    let (f, _) = with_provider(fake_price_env(scripts.clone(), Arc::new(FakeHttp::new())));

    let late = f
        .session
        .fetch_price(scope(1), f.acme, f.eur, d(2026, 12, 23))
        .unwrap();
    assert_eq!(
        late,
        PriceOutcome::InvalidRequest {
            date: d(2026, 12, 23)
        }
    );
    assert_eq!(scripts.call_count(), 0);

    let next_day = f
        .session
        .fetch_price(scope(2), f.acme, f.eur, d(2026, 12, 22))
        .unwrap();
    assert_eq!(
        next_day,
        PriceOutcome::Fetched(FetchedPrice {
            value: dec!(98.41),
            currency: "USD".into(),
            date: d(2026, 12, 22),
            warnings: Vec::new(),
        })
    );
    let calls = scripts.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].source, SOURCE);
    assert_eq!(calls[0].currency, "EUR");
    assert_eq!(calls[0].date, d(2026, 12, 22));
    assert_eq!(calls[0].allowed_hosts, vec!["api.example.com".to_owned()]);
    assert_eq!(calls[0].commodity.symbol, "ACME");
    assert_eq!(
        calls[0].commodity.params,
        vec![("fund_id".to_owned(), "12345".to_owned())]
    );
}

#[test]
fn dom_price_provider_ac3_dangling_reference_reports_no_provider() {
    let scripts = Arc::new(FakeScripts::returning(returned_usd("98.41")));
    let (f, p) = with_provider(fake_price_env(scripts.clone(), Arc::new(FakeHttp::new())));
    f.session.delete_price_provider(p).unwrap();

    let outcome = f
        .session
        .fetch_price(scope(1), f.acme, f.eur, d(2026, 12, 21))
        .unwrap();
    assert_eq!(outcome, PriceOutcome::NoProvider);
    assert_eq!(scripts.call_count(), 0);
}

#[test]
fn fetch_without_a_lookup_is_a_bad_request() {
    let f = Fixture::new();
    let err = f
        .session
        .fetch_price(scope(1), f.acme, f.eur, d(2026, 3, 1))
        .unwrap_err();
    assert!(matches!(err, AppError::NoPriceLookup));
}

#[test]
fn fetch_unapproved_needs_approval() {
    let scripts = Arc::new(FakeScripts::returning(returned_usd("98.41")));
    let http = Arc::new(FakeHttp::new());
    let (f, _) = with_provider(fake_price_env(scripts.clone(), http.clone()));
    // Another device: the same book, no approvals.
    let f = f.with_price_env(fake_price_env(scripts.clone(), http));
    let outcome = f
        .session
        .fetch_price(scope(1), f.acme, f.eur, d(2026, 12, 21))
        .unwrap();
    assert_eq!(outcome, PriceOutcome::NeedsApproval);
    assert_eq!(scripts.call_count(), 0);
}

#[test]
fn fetch_maps_script_ends() {
    let cases = [
        (
            returned_usd("0"),
            PriceOutcome::InvalidResult {
                field: kuducash_domain::price_provider::ResultField::Price,
                reason: kuducash_domain::price_provider::ResultReason::NotPositive,
            },
        ),
        (ScriptEnd::TimedOut, PriceOutcome::TimedOut),
        (
            ScriptEnd::LimitExceeded(kuducash_app::price_run::Limit::Requests),
            PriceOutcome::LimitExceeded(kuducash_app::price_run::Limit::Requests),
        ),
        (
            ScriptEnd::ScriptError {
                message: "boom".into(),
                line: Some(3),
            },
            PriceOutcome::ScriptError {
                message: "boom".into(),
                line: Some(3),
            },
        ),
        (
            ScriptEnd::NetworkError {
                host: "api.example.com".into(),
                reason: "refused".into(),
            },
            PriceOutcome::NetworkError {
                host: "api.example.com".into(),
                reason: "refused".into(),
            },
        ),
    ];
    for (end, expected) in cases {
        let scripts = Arc::new(FakeScripts::returning(end));
        let (f, _) = with_provider(fake_price_env(scripts, Arc::new(FakeHttp::new())));
        let outcome = f
            .session
            .fetch_price(scope(1), f.acme, f.eur, d(2026, 12, 21))
            .unwrap();
        assert_eq!(outcome, expected);
    }
    let scripts = Arc::new(FakeScripts::returning(ScriptEnd::Cancelled));
    let (f, _) = with_provider(fake_price_env(scripts, Arc::new(FakeHttp::new())));
    let err = f
        .session
        .fetch_price(scope(1), f.acme, f.eur, d(2026, 12, 21))
        .unwrap_err();
    assert!(matches!(err, AppError::RunCancelled));
}

#[test]
fn feat_price_providers_ac18_test_refused_without_approval() {
    let scripts = Arc::new(FakeScripts::returning(returned_usd("98.41")));
    let http = Arc::new(FakeHttp::new());
    let (f, p) = with_provider(fake_price_env(scripts.clone(), http.clone()));
    let f = f.with_price_env(fake_price_env(scripts.clone(), http.clone()));

    let refused = f
        .session
        .test_price_provider(scope(1), test_draft(&f, Some(p)))
        .unwrap();
    assert_eq!(refused.outcome, PriceOutcome::NeedsApproval);
    assert!(refused.log.is_empty());
    assert!(refused.requests.is_empty());
    assert_eq!(scripts.call_count(), 0);
    assert!(http.sent().is_empty());

    let new_script = f
        .session
        .test_price_provider(scope(2), test_draft(&f, None))
        .unwrap();
    assert!(matches!(new_script.outcome, PriceOutcome::Fetched(_)));
    assert_eq!(scripts.call_count(), 1);
}

#[test]
fn test_uses_the_draft_and_validates_it() {
    let scripts = Arc::new(FakeScripts::returning(returned_usd("98.41")));
    let (f, p) = with_provider(fake_price_env(scripts.clone(), Arc::new(FakeHttp::new())));
    let mut draft = test_draft(&f, Some(p));
    draft.source = "function fetch() end".into();
    draft.allowed_hosts = vec!["API.Example.com".into(), "b.example".into()];
    draft.isin = Some("ie00bk5bqt80".into());
    draft.params = vec![("k".into(), "v".into())];
    f.session.test_price_provider(scope(1), draft).unwrap();
    let call = &scripts.calls()[0];
    assert_eq!(call.source, "function fetch() end");
    assert_eq!(call.allowed_hosts, vec!["api.example.com", "b.example"]);
    assert_eq!(call.commodity.isin.as_deref(), Some("IE00BK5BQT80"));
    assert_eq!(
        call.commodity.params,
        vec![("k".to_owned(), "v".to_owned())]
    );

    let mut bad_host = test_draft(&f, None);
    bad_host.allowed_hosts = vec!["https://api.example.com".into()];
    assert!(matches!(
        f.session.test_price_provider(scope(2), bad_host),
        Err(AppError::Provider(_))
    ));
    let mut bad_isin = test_draft(&f, None);
    bad_isin.isin = Some("IE00BK5BQT81".into());
    assert!(matches!(
        f.session.test_price_provider(scope(3), bad_isin),
        Err(AppError::Provider(_))
    ));
    assert_eq!(scripts.call_count(), 1);
}

#[test]
fn feat_price_providers_ac18_cancel_ends_within_a_second() {
    let scripts = Arc::new(FakeScripts::requesting(
        "https://api.example.com/q",
        returned_usd("98.41"),
    ));
    let http = Arc::new(FakeHttp::always(FakeReply::BlockUntilCancelled));
    let env = fake_price_env(scripts, http.clone());
    let f = Fixture::new().with_price_env(env.clone());
    f.clock.set("2026-12-21T12:00:00Z");

    let result = thread::scope(|s| {
        s.spawn(|| {
            // Cancel once the request is out, so the cancel can't arrive before the run.
            while http.sent().is_empty() {
                thread::sleep(Duration::from_millis(1));
            }
            thread::sleep(Duration::from_millis(50));
            env.runs.cancel("tab", RunId(Uuid::from_u128(7)));
        });
        let started = Instant::now();
        let result = f
            .session
            .test_price_provider(scope(7), test_draft(&f, None));
        (result, started.elapsed())
    });
    assert!(matches!(result.0, Err(AppError::RunCancelled)));
    assert!(result.1 < Duration::from_secs(1), "took {:?}", result.1);
}

#[test]
fn fetch_never_writes() {
    let scripts = Arc::new(FakeScripts::returning(returned_usd("98.41")));
    let (f, _) = with_provider(fake_price_env(scripts, Arc::new(FakeHttp::new())));
    let prices = || BookStore::read(f.book(), |r| r.prices()).unwrap().len();
    let (before_prices, before_history) = (prices(), history_len(&f));

    let outcome = f
        .session
        .fetch_price(scope(1), f.acme, f.eur, d(2026, 12, 21))
        .unwrap();
    assert!(matches!(outcome, PriceOutcome::Fetched(_)));
    f.session
        .test_price_provider(scope(2), test_draft(&f, None))
        .unwrap();

    assert_eq!(prices(), before_prices);
    assert_eq!(history_len(&f), before_history);
}

/// Review Focus 5: closing the book ends its runs, running or waiting, with no result,
/// and no waiting run starts its script.
mod closing {
    use super::*;
    use kuducash_app::library::Library;
    use kuducash_app::{RandomIds, SystemClock};
    use kuducash_storage_sqlite::{Encryption, NewBook, OpenOutcome, SqliteBookFiles, create_book};

    #[test]
    fn closing_the_book_cancels_running_and_waiting_runs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Test.kuducash");
        create_book(
            NewBook {
                path: &path,
                name: None,
                default_currency: "EUR",
                encryption: Encryption::None,
                origin: Origin::Desktop,
            },
            &SystemClock,
        )
        .unwrap()
        .close()
        .unwrap();
        let scripts = Arc::new(FakeScripts::blocking());
        let env = fake_price_env(scripts.clone(), Arc::new(FakeHttp::new()));
        let lib = Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds))
            .with_price_env(env.clone());
        let OpenOutcome::Opened(h) = lib.open(&path, None).unwrap() else {
            panic!("expected Opened")
        };
        let eur = lib
            .with_session(&h, |s| s.store().read(|r| r.commodities()).unwrap()[0].id())
            .unwrap();

        let results = thread::scope(|s| {
            let runs: Vec<_> = (0..5_u128)
                .map(|n| {
                    let (lib, h) = (&lib, &h);
                    s.spawn(move || {
                        lib.with_session(h, |session| {
                            let draft = TestDraft {
                                provider: None,
                                source: SOURCE.into(),
                                allowed_hosts: vec!["api.example.com".into()],
                                commodity: eur,
                                isin: None,
                                params: Vec::new(),
                                currency: eur,
                                date: d(2026, 1, 1),
                            };
                            session.test_price_provider(scope(n), draft).map(|_| ())
                        })
                        .and_then(|r| r)
                    })
                })
                .collect();
            // Four runs hold the slots and the fifth waits for one before the book closes.
            while scripts.call_count() < 4 || env.runs.counts("tab") != (4, 1) {
                thread::sleep(Duration::from_millis(1));
            }
            lib.release(h.clone()).unwrap();
            runs.into_iter()
                .map(|t| t.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert_eq!(scripts.call_count(), 4, "the fifth run never started");
        assert!(
            results
                .iter()
                .all(|r| matches!(r, Err(AppError::RunCancelled)))
        );
        assert_eq!(env.runs.counts("tab"), (0, 0));
        assert!(!lib.is_open(&path));
    }
}
