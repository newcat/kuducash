//! Prices, the not-imported list and the defaults of step 3 (FEAT-IMPORT-GNUCASH 2.4,
//! 7, 10).

use crate::support;

use jiff::civil::date;
use kuducash_app::import::{
    AdjustmentKind as K, CheckOutcome, ForeignBookReader, ImportJob, NotImportedKind as N,
    ProblemKind,
};
use kuducash_domain::price::PriceSource;
use kuducash_import_gnucash::GnucashReader;
use rust_decimal_macros::dec;
use support::*;

fn base() -> (GncFixture, AccountRef, AccountRef) {
    let mut f = GncFixture::new();
    f.currency("EUR").currency("USD");
    f.security("NASDAQ", "ACME", "Acme", 100);
    let checking = f.account("Checking", "BANK", "EUR");
    let groceries = f.account("Groceries", "EXPENSE", "EUR");
    (f, checking, groceries)
}

#[test]
fn feat_import_gnucash_ac16_prices() {
    let (mut f, _, _) = base();
    // Section 7.1 dates prices as in 6.3 (UTC date of the timestamp plus 12 hours), so
    // both times are before noon UTC, as in AC16.
    f.price("NASDAQ:ACME", "EUR", "2024-01-05 09:00:00 +0000", "200/1");
    f.prices.last_mut().unwrap().source = "Finance::Quote".into();
    f.price("NASDAQ:ACME", "EUR", "2024-01-05 11:00:00 +0000", "201/1");
    f.price("USD", "EUR", "2024-01-06", "1/3");
    f.price("NASDAQ:ACME", "EUR", "2024-01-07", "0/1");
    let book = ready(&f);
    let acme = book
        .commodities
        .iter()
        .find(|c| c.symbol() == "ACME")
        .unwrap()
        .id();
    let usd = book
        .commodities
        .iter()
        .find(|c| c.symbol() == "USD")
        .unwrap()
        .id();
    let on_5th: Vec<_> = book
        .prices
        .iter()
        .filter(|p| p.commodity == acme && p.date == date(2024, 1, 5))
        .collect();
    assert_eq!(on_5th.len(), 1);
    assert_eq!(on_5th[0].value, dec!(201));
    assert_eq!(on_5th[0].source, PriceSource::Import);
    assert_eq!(on_5th[0].transaction, None);
    assert_eq!(
        on_5th[0].entered_at,
        "2024-01-05T11:00:00Z".parse().unwrap()
    );
    let third = book.prices.iter().find(|p| p.commodity == usd).unwrap();
    assert_eq!(third.value, dec!(0.3333333333333333));
    assert!(book.prices.iter().all(|p| p.date != date(2024, 1, 7)));
    assert_eq!(book.prices.len(), 2);
    assert_eq!(adjustments(&book.report, K::PricesMerged).len(), 1);
    assert_eq!(adjustments(&book.report, K::PriceRounded).len(), 1);
    assert_eq!(adjustments(&book.report, K::PriceSkipped).len(), 1);
    assert_eq!(book.report.counts.prices, 2);
}

#[test]
fn price_of_commodity_equal_to_currency_skipped() {
    let (mut f, _, _) = base();
    f.price("EUR", "EUR", "2024-01-05", "1/1");
    let book = ready(&f);
    assert!(book.prices.is_empty());
    assert_eq!(adjustments(&book.report, K::PriceSkipped).len(), 1);
}

#[test]
fn price_in_a_security_skipped() {
    let (mut f, _, _) = base();
    f.security("FUND", "X", "X", 100);
    f.price("NASDAQ:ACME", "FUND:X", "2024-01-05", "2/1");
    let book = ready(&f);
    assert!(book.prices.is_empty());
    assert_eq!(adjustments(&book.report, K::PriceSkipped).len(), 1);
}

#[test]
fn template_price_skipped_silently() {
    let (mut f, _, _) = base();
    f.price("template:template", "EUR", "2024-01-05", "1/1");
    let book = ready(&f);
    assert!(book.prices.is_empty());
    assert!(book.report.adjustments.is_empty());
}

#[test]
fn unsupported_currency_price_blocks() {
    let (mut f, _, _) = base();
    f.currency("DEM");
    f.price("DEM", "EUR", "1998-01-05", "51/100");
    let (problems, _) = blocked(&f);
    assert_eq!(problems.len(), 1);
    assert!(matches!(
        &problems[0].kind,
        ProblemKind::UnsupportedCurrencies { codes } if *codes == vec!["DEM".to_owned()]
    ));
}

#[test]
fn feat_import_gnucash_ac20_not_imported_list() {
    let (mut f, checking, _) = base();
    let income = f.account("Sales", "INCOME", "EUR");
    f.acct(checking).lots = 4;
    f.scheduled(2).budget(1).customer(1).invoice(3);
    for i in 0..3 {
        f.txn(
            &format!("2024-02-0{}", i + 1),
            &format!("Invoice {i}"),
            "EUR",
            &[(checking, "100/1", "100/1"), (income, "-100/1", "-100/1")],
        );
    }
    let book = ready(&f);
    assert_eq!(
        book.report.not_imported,
        vec![
            (N::Scheduled, 2),
            (N::Budgets, 1),
            (N::Business, 4),
            (N::Lots, 4)
        ]
    );
    assert_eq!(book.transactions.len(), 3);
}

#[test]
fn not_imported_derived_kinds() {
    let (mut f, checking, groceries) = base();
    f.acct(checking)
        .slots
        .push(("assoc_uri".into(), "file:///a".into()));
    f.acct(checking).slots.push(("color".into(), "red".into()));
    f.acct(groceries)
        .slots
        .push(("import-map-bayes/x".into(), "y".into()));
    let t = f.txn(
        "2024-01-01",
        "T",
        "EUR",
        &[(checking, "1/1", "1/1"), (groceries, "-1/1", "-1/1")],
    );
    f.tx(t).slots.push(("assoc_uri".into(), "file:///b".into()));
    f.tx(t).splits[0]
        .slots
        .push(("online_id".into(), "7".into()));
    f.commodities[2].get_quotes = true;
    f.book_slot("options/Budgeting/x", "y");
    f.book_slot("saved-reports/1", "z");
    let book = ready(&f);
    assert_eq!(
        book.report.not_imported,
        vec![
            (N::Links, 2),
            // Online ids are imported as bank references; only the account's import
            // matching data is left behind.
            (N::Online, 1),
            (N::AccountOptions, 1),
            (N::QuoteSettings, 1),
            (N::BookOptions, 1),
            (N::ReportSettings, 1),
        ]
    );
}

#[test]
fn feat_import_gnucash_ac24_defaults() {
    let (mut f, checking, groceries) = base();
    let usd = f.account("Dollars", "BANK", "USD");
    let usd2 = f.account("Dollar cash", "CASH", "USD");
    for i in 0..9000 {
        let _ = i;
        f.txn(
            "2024-01-01",
            "E",
            "EUR",
            &[(checking, "1/1", "1/1"), (groceries, "-1/1", "-1/1")],
        );
    }
    for _ in 0..400 {
        f.txn(
            "2024-01-01",
            "U",
            "USD",
            &[(usd, "1/1", "1/1"), (usd2, "-1/1", "-1/1")],
        );
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Household.xml.gz");
    f.write_xml(&path, true);
    let outcome = GnucashReader
        .check(&path, "Household.xml.gz", &env(), &ImportJob::new())
        .unwrap();
    let CheckOutcome::Ready(book) = outcome else {
        panic!("expected ready")
    };
    assert_eq!(book.report.suggested_name, "Household");
    assert_eq!(book.report.suggested_currency.as_deref(), Some("EUR"));
}

#[test]
fn currency_default_tie_and_without_transactions() {
    let mut f = GncFixture::new();
    f.currency("USD").currency("EUR");
    let a = f.account("A", "BANK", "USD");
    let b = f.account("B", "BANK", "USD");
    let c = f.account("C", "BANK", "EUR");
    let d = f.account("D", "BANK", "EUR");
    f.txn(
        "2024-01-01",
        "U",
        "USD",
        &[(a, "1/1", "1/1"), (b, "-1/1", "-1/1")],
    );
    f.txn(
        "2024-01-01",
        "E",
        "EUR",
        &[(c, "1/1", "1/1"), (d, "-1/1", "-1/1")],
    );
    assert_eq!(ready(&f).report.suggested_currency.as_deref(), Some("EUR"));

    let mut g = GncFixture::new();
    g.currency("EUR").currency("USD");
    g.account("A", "BANK", "USD");
    g.account("B", "BANK", "USD");
    g.account("C", "BANK", "EUR");
    assert_eq!(ready(&g).report.suggested_currency.as_deref(), Some("USD"));

    let empty = GncFixture::new();
    assert_eq!(ready(&empty).report.suggested_currency, None);
}

#[test]
fn suggested_name_strips_every_extension() {
    use kuducash_import_gnucash::map::defaults::suggested_name;
    assert_eq!(suggested_name("Household.gnucash"), "Household");
    assert_eq!(suggested_name("Household.xml.gz"), "Household");
    assert_eq!(suggested_name("Household.SQLITE3"), "Household");
    assert_eq!(suggested_name("My.Books.2024.gnucash"), "My.Books.2024");
    assert_eq!(suggested_name(".gnucash"), ".gnucash");
}

#[test]
fn feat_import_gnucash_ac4_counts_and_dates() {
    // The book of AC4, built rather than saved by GnuCash (no committed fixtures):
    // 87 accounts (50 accounts, 37 categories), 12,412 transactions from 1998-03-01 to
    // 2026-11-30, 3,210 prices and 4 securities.
    let mut f = GncFixture::new();
    f.currency("EUR");
    let securities = ["AAA", "BBB", "CCC", "DDD"];
    for s in securities {
        f.security("NASDAQ", s, s, 100);
    }
    let mut accounts = Vec::new();
    for s in securities {
        accounts.push(f.account(&format!("Depot {s}"), "STOCK", &format!("NASDAQ:{s}")));
    }
    for i in accounts.len()..50 {
        accounts.push(f.account(&format!("Account {i}"), "BANK", "EUR"));
    }
    let categories: Vec<_> = (0..37)
        .map(|i| f.account(&format!("Category {i}"), "EXPENSE", "EUR"))
        .collect();

    let first = date(1998, 3, 1);
    let last = date(2026, 11, 30);
    let span = i64::from((last - first).get_days());
    let n: i64 = 12_412;
    for i in 0..n {
        let day = first + jiff::Span::new().days(i * span / (n - 1));
        let bank = accounts[4 + usize::try_from(i).unwrap() % 46];
        let category = categories[usize::try_from(i).unwrap() % 37];
        f.txn(
            &day.to_string(),
            "Payment",
            "EUR",
            &[
                (bank, "-1250/100", "-1250/100"),
                (category, "1250/100", "1250/100"),
            ],
        );
    }
    for i in 0..3_210_usize {
        let day = first + jiff::Span::new().days(i64::try_from(i / 4).unwrap());
        f.price(
            &format!("NASDAQ:{}", securities[i % 4]),
            "EUR",
            &day.to_string(),
            "101/1",
        );
    }

    let c = ready(&f).report.counts;
    assert_eq!(c.accounts + c.categories, 87);
    assert_eq!((c.accounts, c.categories), (50, 37));
    assert_eq!((c.transactions, c.prices, c.securities), (12_412, 3_210, 4));
    assert_eq!(c.first_date, Some(first));
    assert_eq!(c.last_date, Some(last));
}
