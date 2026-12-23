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

/// A script engine that panics ends that one run with an error and frees its slot, so
/// neither a server worker nor the desktop app goes down with it.
#[test]
fn a_panicking_script_ends_only_its_run() {
    let scripts = Arc::new(FakeScripts::new(|_| {
        panic!("engine bug: secret source text")
    }));
    let env = fake_price_env(scripts, Arc::new(FakeHttp::new()));
    let (f, _) = with_provider(env.clone());
    let outcome = f
        .session
        .fetch_price(scope(1), f.acme, f.eur, d(2026, 12, 21))
        .unwrap();
    // A fixed message: the panic's own text is never passed on.
    assert_eq!(
        outcome,
        PriceOutcome::ScriptError {
            message: "The price provider stopped unexpectedly.".into(),
            line: None
        }
    );
    // The slot is free and the id can be used again.
    assert_eq!(env.runs.counts("tab"), (0, 0));
    assert!(
        f.session
            .fetch_price(scope(1), f.acme, f.eur, d(2026, 12, 21))
            .is_ok()
    );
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

mod save {
    use super::*;
    use kuducash_app::price_run::{FetchedResult, SkipReason};
    use kuducash_app::session::PriceDraft;
    use kuducash_domain::ids::CommodityId;
    use kuducash_domain::price::{Price, PriceSource};
    use kuducash_domain::price_provider::{ResultField, ResultReason};
    use kuducash_storage_sqlite::DumpScope;
    use proptest::prelude::*;

    fn result(commodity: CommodityId, value: &str, currency: &str) -> FetchedResult {
        FetchedResult {
            commodity,
            value: value.to_owned(),
            currency: currency.to_owned(),
            date: d(2026, 12, 21),
            request_date: d(2026, 12, 21),
        }
    }

    fn prices(f: &Fixture) -> Vec<Price> {
        BookStore::read(f.book(), |r| r.prices()).unwrap()
    }

    fn online(f: &Fixture) -> Vec<Price> {
        prices(f)
            .into_iter()
            .filter(|p| p.source == PriceSource::Online)
            .collect()
    }

    fn fixture() -> Fixture {
        let f = Fixture::new();
        f.clock.set("2026-12-21T12:00:00Z");
        f
    }

    #[test]
    fn feat_price_providers_ac7_one_entry_for_all() {
        let f = fixture();
        let before = f.history_count();
        let saved = f
            .session
            .save_fetched_prices(
                Origin::Desktop,
                vec![result(f.acme, "98.41", "EUR"), result(f.usd, "0.92", "EUR")],
            )
            .unwrap();
        let (seq, saved) = (saved.0.expect("something was saved"), saved.1);
        assert_eq!(saved.saved, 2);
        assert!(saved.skipped.is_empty());
        assert_eq!(f.history_count(), before + 1);
        let entry = f.entry(seq);
        assert_eq!(entry.summary.key, "prices.fetched");
        let got = online(&f);
        assert_eq!(got.len(), 2);
        let acme = got.iter().find(|p| p.commodity == f.acme).unwrap();
        assert_eq!((acme.value, acme.currency), (dec!(98.41), f.eur));

        f.session.undo(Origin::Desktop).unwrap();
        assert!(online(&f).is_empty());
    }

    #[test]
    fn feat_price_providers_ac7_same_key_replaces_online_price_keeping_its_id() {
        let f = fixture();
        f.session
            .save_fetched_prices(Origin::Desktop, vec![result(f.acme, "98.41", "EUR")])
            .unwrap();
        let first = online(&f).remove(0);
        f.session
            .save_fetched_prices(Origin::Desktop, vec![result(f.acme, "99.5", "EUR")])
            .unwrap();
        let again = online(&f);
        assert_eq!(again.len(), 1);
        assert_eq!((again[0].id, again[0].value), (first.id, dec!(99.5)));
    }

    #[test]
    fn feat_price_providers_ac16_nothing_valid_writes_nothing() {
        let f = fixture();
        let (history, count) = (f.history_count(), prices(&f).len());
        let out = f
            .session
            .save_fetched_prices(Origin::Desktop, vec![result(f.acme, "-1", "EUR")])
            .unwrap();
        assert_eq!(out.0, None);
        assert_eq!(out.1.saved, 0);
        assert_eq!(
            out.1.skipped,
            vec![(
                f.acme,
                SkipReason::Invalid(ResultField::Price, ResultReason::NotPositive)
            )]
        );
        assert_eq!((f.history_count(), prices(&f).len()), (history, count));
    }

    #[test]
    fn dom_price_provider_ac6_request_date_checked_again_when_saving() {
        // Final review M2: the request date comes from the client, so it is checked
        // against the clock again. Today is 2026-12-21; the 23rd is more than a day ahead.
        let f = fixture();
        let late = FetchedResult {
            date: d(2026, 12, 23),
            request_date: d(2026, 12, 23),
            ..result(f.acme, "98.41", "EUR")
        };
        let next_day = FetchedResult {
            date: d(2026, 12, 22),
            request_date: d(2026, 12, 22),
            ..result(f.usd, "0.92", "EUR")
        };
        let saved = f
            .session
            .save_fetched_prices(Origin::Desktop, vec![late, next_day])
            .unwrap()
            .1;
        assert_eq!(saved.saved, 1);
        assert_eq!(
            saved.skipped,
            vec![(
                f.acme,
                SkipReason::Invalid(ResultField::Date, ResultReason::AfterRequest)
            )]
        );
        assert_eq!(online(&f).len(), 1);
    }

    #[test]
    fn feat_price_providers_ac16_invalid_result_is_skipped_with_its_reason() {
        let f = fixture();
        let saved = f
            .session
            .save_fetched_prices(
                Origin::Desktop,
                vec![result(f.acme, "-1", "EUR"), result(f.usd, "0.92", "EUR")],
            )
            .unwrap()
            .1;
        assert_eq!(saved.saved, 1);
        assert_eq!(
            saved.skipped,
            vec![(
                f.acme,
                SkipReason::Invalid(ResultField::Price, ResultReason::NotPositive)
            )]
        );
    }

    #[test]
    fn feat_price_providers_ac17_deleted_commodity_skipped() {
        let f = fixture();
        // ARKK stands in for any security deleted while the run was going.
        let arkk = f
            .session
            .create_security(
                Origin::Desktop,
                kuducash_app::session::SecurityDraft {
                    namespace: "NASDAQ".into(),
                    symbol: "ARKK".into(),
                    name: "Ark".into(),
                    scale: 4,
                },
            )
            .unwrap()
            .value
            .id();
        f.session
            .delete_commodity(Origin::Desktop, arkk, 0)
            .unwrap();
        let saved = f
            .session
            .save_fetched_prices(
                Origin::Desktop,
                vec![result(f.acme, "98.41", "EUR"), result(arkk, "10", "EUR")],
            )
            .unwrap()
            .1;
        assert_eq!(saved.saved, 1);
        assert_eq!(saved.skipped, vec![(arkk, SkipReason::CommodityGone)]);
    }

    #[test]
    fn feat_price_providers_ac12_user_price_wins() {
        let f = fixture();
        f.session
            .set_price(
                Origin::Desktop,
                PriceDraft {
                    commodity: f.acme,
                    currency: f.eur,
                    date: d(2026, 12, 21),
                    value: dec!(99.00),
                    source: PriceSource::User,
                },
                None,
            )
            .unwrap();
        f.session
            .save_fetched_prices(Origin::Desktop, vec![result(f.acme, "98.41", "EUR")])
            .unwrap();
        assert_eq!(prices(&f).len(), 2);
        let page = f
            .session
            .price_list(
                &kuducash_app::queries::prices::PriceListQuery {
                    commodity: f.acme,
                    user_only: false,
                },
                0,
                10,
            )
            .unwrap();
        let used: Vec<_> = page.rows.iter().filter(|r| r.used).collect();
        assert_eq!(used.len(), 1);
        assert_eq!(used[0].price.value, dec!(99.00));
        assert_eq!(used[0].price.source, PriceSource::User);
    }

    #[test]
    fn feat_price_providers_ac22_saving_adds_missing_currency() {
        let f = fixture();
        let commodities = || BookStore::read(f.book(), |r| r.commodities()).unwrap();
        let has_gbp =
            |c: &[kuducash_domain::money::Commodity]| c.iter().any(|c| c.symbol() == "GBP");
        assert!(!has_gbp(&commodities()));
        let before = f.history_count();
        f.session
            .save_fetched_prices(
                Origin::Desktop,
                vec![result(f.acme, "84.10", "GBP"), result(f.usd, "0.78", "GBP")],
            )
            .unwrap();
        assert!(has_gbp(&commodities()));
        assert_eq!(f.history_count(), before + 1);
        assert_eq!(online(&f).len(), 2);
        let gbps: Vec<_> = commodities()
            .into_iter()
            .filter(|c| c.symbol() == "GBP")
            .collect();
        assert_eq!(gbps.len(), 1, "one GBP for both prices");

        f.session.undo(Origin::Desktop).unwrap();
        assert!(!has_gbp(&commodities()));
        assert!(online(&f).is_empty());
    }

    #[derive(Debug, Clone)]
    enum Op {
        Create,
        Update,
        Delete,
        Approve,
        Fetch,
        Test,
    }

    fn end(kind: u8) -> ScriptEnd {
        match kind % 6 {
            0 => returned_usd("98.41"),
            1 => returned_usd("-3"),
            2 => ScriptEnd::ScriptError {
                message: "boom".into(),
                line: Some(1),
            },
            3 => ScriptEnd::TimedOut,
            4 => ScriptEnd::NetworkError {
                host: "api.example.com".into(),
                reason: "down".into(),
            },
            _ => ScriptEnd::LimitExceeded(kuducash_app::price_run::Limit::Requests),
        }
    }

    fn op() -> impl Strategy<Value = Op> {
        prop_oneof![
            Just(Op::Create),
            Just(Op::Update),
            Just(Op::Delete),
            Just(Op::Approve),
            Just(Op::Fetch),
            Just(Op::Test),
        ]
    }

    /// Everything but the providers themselves: configuration is not book data history
    /// (DOM-PRICE-PROVIDER 1), but runs must change nothing at all.
    fn snapshot(f: &Fixture) -> String {
        f.book()
            .logical_dump_for_tests(DumpScope::All)
            .unwrap()
            .lines()
            .filter(|l| !l.starts_with("price_provider|"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(32))]

        #[test]
        fn dom_price_provider_ac15_unsaved_runs_change_nothing(
            ops in proptest::collection::vec((op(), any::<u8>()), 1..14)
        ) {
            let kind = std::sync::atomic::AtomicU8::new(0);
            let kind = Arc::new(kind);
            let k = kind.clone();
            let scripts = Arc::new(FakeScripts::new(move |_| {
                let e = end(k.load(std::sync::atomic::Ordering::SeqCst));
                kuducash_app::price_run::ScriptRun::ended(e)
            }));
            let (f, _) = with_provider(fake_price_env(scripts, Arc::new(FakeHttp::new())));
            let before = snapshot(&f);
            let mut run_id = 0u128;
            for (op, n) in ops {
                kind.store(n, std::sync::atomic::Ordering::SeqCst);
                let providers = f.session.price_providers().unwrap();
                let pick = (!providers.is_empty()).then(|| providers[usize::from(n) % providers.len()].id);
                let draft = ProviderDraft {
                    name: format!("P{n}"),
                    source: SOURCE.into(),
                    allowed_hosts: vec!["api.example.com".into()],
                };
                run_id += 1;
                match op {
                    Op::Create => { let _ = f.session.create_price_provider(draft); }
                    Op::Update => if let Some(id) = pick { let _ = f.session.update_price_provider(id, draft); },
                    Op::Delete => if let Some(id) = pick { let _ = f.session.delete_price_provider(id); },
                    Op::Approve => if let Some(id) = pick { let _ = f.session.approve_price_provider(id); },
                    Op::Fetch => { let _ = f.session.fetch_price(scope(run_id), f.acme, f.eur, d(2026, 12, 21)); }
                    Op::Test => { let _ = f.session.test_price_provider(scope(run_id), test_draft(&f, pick)); }
                }
            }
            prop_assert_eq!(snapshot(&f), before);
        }
    }
}
