//! The example script of DOM-PRICE-PROVIDER 3.7, run through the session with this engine.

use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use kuducash_app::price_run::fake::{FakeHttp, FakeMonotonic, FakeReply};
use kuducash_app::price_run::ports::HttpMethod;
use kuducash_app::price_run::{
    MemoryApprovals, PriceEnv, PriceOutcome, PriceRuns, RunId, RunScope,
};
use kuducash_app::session::{BookSession, LookupDraft, ProviderDraft};
use kuducash_app::{Clock, Origin, RandomIds};
use kuducash_domain::ids::CommodityId;
use kuducash_domain::money::Commodity;
use kuducash_domain::price_provider::FetchedPrice;
use kuducash_price_script::LuauScripts;
use kuducash_storage_sqlite::{Encryption, NewBook, create_book};
use rust_decimal_macros::dec;
use uuid::Uuid;

const EXAMPLE: &str = r#"function fetch(commodity, request)
  local r = http.get("https://api.mybank.example/funds/" .. commodity.params.fund_id,
    { headers = { Authorization = "Bearer sk-live-123" } })
  if r.status ~= 200 then error("The bank answered " .. r.status) end
  local q = json.decode(r.body)      -- {"cents_per_10": 98412, "ccy": "EUR"}
  local price = q.cents_per_10:div(1000, 4)  -- 984.12 EUR per 10 → 98.4120 per share
  return { price = price, currency = q.ccy, date = request.date }
end
"#;

/// A clock that advances 1 ms on every reading, so times are distinct.
struct TestClock(Mutex<Timestamp>);

impl Clock for TestClock {
    fn now(&self) -> Timestamp {
        let mut now = self.0.lock().unwrap();
        let t = *now;
        *now = t + jiff::SignedDuration::from_millis(1);
        t
    }
}

#[test]
fn dom_price_provider_ac5_example_script() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(TestClock(Mutex::new(
        "2026-12-21T12:00:00Z".parse().unwrap(),
    )));
    let book = create_book(
        NewBook {
            path: &dir.path().join("Example.kuducash"),
            name: None,
            default_currency: "EUR",
            encryption: Encryption::None,
            origin: Origin::Desktop,
        },
        clock.as_ref(),
    )
    .unwrap();
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    let vwce = Commodity::security(
        CommodityId::from_uuid(Uuid::from_u128(301)),
        "FUND",
        "VWCE",
        "Vanguard FTSE All-World",
        4,
    )
    .unwrap();
    book.write(|w| w.insert_commodity(&vwce)).unwrap();

    let http = Arc::new(FakeHttp::always(FakeReply::status(
        200,
        r#"{"cents_per_10": 98412, "ccy": "EUR"}"#,
    )));
    let env = Arc::new(PriceEnv {
        scripts: Arc::new(LuauScripts::new()),
        http: http.clone(),
        approvals: Arc::new(MemoryApprovals::default()),
        runs: PriceRuns::new(4),
        monotonic: Arc::new(FakeMonotonic::new()),
    });
    let session = BookSession::new(book, clock, Arc::new(RandomIds)).with_price_env(env);
    let provider = session
        .create_price_provider(ProviderDraft {
            name: "My bank".into(),
            source: EXAMPLE.into(),
            allowed_hosts: vec!["api.mybank.example".into()],
        })
        .unwrap();
    session
        .set_price_lookup(
            Origin::Desktop,
            vwce.id(),
            LookupDraft {
                provider: Some(provider.id),
                isin: None,
                params: vec![("fund_id".into(), "12345".into())],
            },
        )
        .unwrap();

    let date = jiff::civil::date(2026, 12, 21);
    let scope = RunScope {
        owner: "tab",
        slot: "tab",
        run_id: RunId(Uuid::from_u128(1)),
    };
    let outcome = session
        .fetch_price(scope, vwce.id(), eur.id(), date)
        .unwrap();
    assert_eq!(
        outcome,
        PriceOutcome::Fetched(FetchedPrice {
            value: dec!(98.412),
            currency: "EUR".into(),
            date,
            warnings: Vec::new(),
        })
    );

    let sent = http.sent();
    assert_eq!(sent.len(), 1);
    let request = &sent[0].request;
    assert_eq!(request.method, HttpMethod::Get);
    assert_eq!(request.url, "https://api.mybank.example/funds/12345");
    assert!(
        request
            .headers
            .contains(&("authorization".into(), "Bearer sk-live-123".into())),
        "{:?}",
        request.headers
    );
}
