//! The examples of `docs/price-providers.md` run as written (FEAT-PRICE-PROVIDERS-AC14).

use kuducash_app::price_run::fake::{FakeHttp, FakeReply};
use kuducash_app::price_run::ports::{ScriptEnd, ScriptRun};
use kuducash_domain::price_provider::{RawPrice, RawResult};
use rust_decimal::Decimal;

use crate::run_with;

const GUIDE: &str = include_str!("../../../../docs/price-providers.md");

/// Every ```lua block of the guide, in order.
fn lua_blocks() -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in GUIDE.lines() {
        match (&mut current, line.trim_end()) {
            (None, "```lua") => current = Some(String::new()),
            (Some(_), "```") => blocks.push(current.take().unwrap()),
            (Some(text), _) => {
                text.push_str(line);
                text.push('\n');
            }
            (None, _) => {}
        }
    }
    assert!(current.is_none(), "unterminated lua block");
    blocks
}

fn returned(run: &ScriptRun) -> &RawResult {
    match &run.end {
        ScriptEnd::Returned(raw) => raw,
        other => panic!("expected a result, got {other:?}"),
    }
}

/// The decimal text of a returned price (a `decimal` or text, as the guide allows).
fn price(raw: &RawResult) -> String {
    match &raw.price {
        RawPrice::Decimal(d) => d.to_string(),
        RawPrice::Text(t) => t.clone(),
        other => panic!("unexpected price {other:?}"),
    }
}

fn ok(body: &str) -> FakeReply {
    FakeReply::status(200, body)
}

#[test]
fn feat_price_providers_ac14_guide_examples() {
    let blocks = lua_blocks();
    // A new example must get a test here.
    assert_eq!(blocks.len(), 7, "the guide's lua blocks changed");

    // "What a script looks like": 98.41 EUR at the request date.
    let run = run_with(&blocks[0], &["api.example.com"], &FakeHttp::new());
    let raw = returned(&run);
    assert_eq!(price(raw), "98.41");
    assert_eq!(raw.currency.as_deref(), Some("EUR"));
    assert_eq!(raw.date.as_deref(), Some("2026-12-21"));

    // "Exact numbers": the values in the snippet's comments.
    let source = format!(
        "function fetch(commodity, request)\n{}\nreturn {{ price = per_share, currency = \"EUR\" }}\nend",
        blocks[1]
    );
    let run = run_with(&source, &["api.example.com"], &FakeHttp::new());
    assert_eq!(price(returned(&run)), "98.4120");
    assert!(run.log.contains("295.2360"), "log was {:?}", run.log);

    // JSON quote API by ISIN: 98.41 EUR on 2026-12-19.
    let http = FakeHttp::always(ok(
        r#"{"isin": "IE00BK5BQT80", "last": 98.41, "currency": "EUR", "date": "2026-12-19"}"#,
    ));
    let run = run_with(&blocks[2], &["quotes.example.com"], &http);
    let raw = returned(&run);
    assert_eq!(price(raw), "98.41");
    assert_eq!(raw.currency.as_deref(), Some("EUR"));
    assert_eq!(raw.date.as_deref(), Some("2026-12-19"));
    let sent = http.sent();
    assert_eq!(sent[0].request.host, "quotes.example.com");

    // A price in pence: 7412.5 GBX is 74.1250 GBP, saved as 74.125.
    let http = FakeHttp::always(ok(r#"{"price_gbx": 7412.5}"#));
    let run = run_with(&blocks[3], &["lse.example.com"], &http);
    let raw = returned(&run);
    assert_eq!(price(raw), "74.1250");
    assert_eq!(raw.currency.as_deref(), Some("GBP"));
    assert_eq!(raw.date, None, "the request date applies");
    let RawPrice::Decimal(d) = &raw.price else {
        panic!("not a decimal")
    };
    assert_eq!(d.normalize(), "74.125".parse::<Decimal>().unwrap());

    // A USD price returned as it is (the fragment, inside a fetch), then the rate.
    let source = format!(
        "function fetch(commodity, request)\n\
         local q = json.decode(http.get(\"https://quotes.example.com/\").body)\n{}\nend",
        blocks[4]
    );
    let http = FakeHttp::always(ok(r#"{"price": 105.20}"#));
    let run = run_with(&source, &["quotes.example.com"], &http);
    let raw = returned(&run);
    assert_eq!(price(raw), "105.20");
    assert_eq!(raw.currency.as_deref(), Some("USD"));

    let http = FakeHttp::always(ok(r#"{"rates": {"EUR": 0.9215}}"#));
    let run = run_with(&blocks[5], &["rates.example.com"], &http);
    let raw = returned(&run);
    assert_eq!(price(raw), "0.9215");
    assert_eq!(raw.currency.as_deref(), Some("EUR"));
    let sent = http.sent();
    assert_eq!(sent[0].request.host, "rates.example.com");
    let worth_in_eur = "105.20".parse::<Decimal>().unwrap() * "0.9215".parse::<Decimal>().unwrap();
    assert_eq!(worth_in_eur.round_dp(2).to_string(), "96.94");

    // `pcall` fallback: the first host fails, the second answers.
    let http = FakeHttp::new()
        .then(FakeReply::status(500, "oops"))
        .then(ok(r#"{"price": 12.5, "currency": "EUR"}"#));
    let run = run_with(
        &blocks[6],
        &["primary.example.com", "backup.example.com"],
        &http,
    );
    let raw = returned(&run);
    assert_eq!(price(raw), "12.5");
    assert!(run.log.contains("primary failed, trying backup"));
    let hosts: Vec<_> = http.sent().iter().map(|s| s.request.host.clone()).collect();
    assert_eq!(hosts, ["primary.example.com", "backup.example.com"]);
}
