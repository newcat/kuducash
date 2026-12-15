//! The GnuCash XML reader (FEAT-IMPORT-GNUCASH 3, 10).

use crate::support;

use std::io::Cursor;

use kuducash_app::import::{ImportError, ImportJob};
use kuducash_import_gnucash::raw::{GncBook, Rational};
use kuducash_import_gnucash::xml::read_xml;
use support::GncFixture;

fn read(xml: &str) -> Result<GncBook, ImportError> {
    read_xml(Cursor::new(xml.as_bytes().to_vec()), &ImportJob::new())
}

fn r(num: i64, denom: i64) -> Rational {
    Rational { num, denom }
}

fn sample() -> GncFixture {
    let mut f = GncFixture::new();
    f.currency("EUR").currency("USD");
    f.security("NASDAQ", "ACME", "Acme Inc", 10000);
    let assets = f.account("Assets", "ASSET", "EUR");
    f.acct(assets).placeholder = true;
    let checking = f.account("Assets:Checking", "BANK", "EUR");
    f.acct(checking).code = "1001".into();
    f.acct(checking).notes = Some("Main account".into());
    let broker = f.account("Assets:Broker", "STOCK", "NASDAQ:ACME");
    let food = f.account("Food", "EXPENSE", "EUR");
    f.acct(food).hidden = true;
    let t = f.txn(
        "2010-03-01",
        "Groceries",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (food, "4250/100", "4250/100"),
        ],
    );
    f.tx(t).num = "17".into();
    f.tx(t).notes = Some("Weekly".into());
    f.tx(t).splits[0].memo = "card".into();
    f.tx(t).splits[0].reconcile = 'y';
    f.tx(t).splits[0].reconcile_date = Some("2010-03-31".into());
    f.txn(
        "2011-05-02 00:00:00 +0200",
        "Buy",
        "EUR",
        &[
            (broker, "100000/100", "50000/10000"),
            (checking, "-100000/100", "-100000/100"),
        ],
    );
    f.price("NASDAQ:ACME", "EUR", "2024-01-05 09:00:00 +0000", "200/1");
    f
}

#[test]
fn xml_reads_commodities_accounts_transactions_prices() {
    let f = sample();
    let book = read(&f.to_xml()).unwrap();

    assert_eq!(book.commodities.len(), 3);
    let acme = book
        .commodities
        .iter()
        .find(|c| c.mnemonic == "ACME")
        .unwrap();
    assert_eq!(acme.namespace, "NASDAQ");
    assert_eq!(acme.fullname, "Acme Inc");
    assert_eq!(acme.fraction, 10000);
    let eur = book
        .commodities
        .iter()
        .find(|c| c.mnemonic == "EUR")
        .unwrap();
    assert_eq!(
        (eur.fullname.as_str(), eur.fraction, eur.quote_settings),
        ("", 0, false)
    );

    // The root plus the four accounts.
    assert_eq!(book.accounts.len(), 5);
    let root = book.root.clone().unwrap();
    let checking = book.accounts.iter().find(|a| a.name == "Checking").unwrap();
    assert_eq!(checking.kind, "BANK");
    assert_eq!(checking.code, "1001");
    assert_eq!(checking.slots.notes.as_deref(), Some("Main account"));
    assert_eq!(
        checking.commodity,
        Some(("CURRENCY".to_owned(), "EUR".to_owned()))
    );
    let assets = book.accounts.iter().find(|a| a.name == "Assets").unwrap();
    assert!(assets.slots.placeholder);
    assert_eq!(assets.parent.as_deref(), Some(root.as_str()));
    assert_eq!(
        checking.parent.as_deref(),
        Some(f.accounts[0].guid.as_str())
    );
    assert!(
        book.accounts
            .iter()
            .find(|a| a.name == "Food")
            .unwrap()
            .slots
            .hidden
    );
    assert_eq!(book.template_root, None);

    assert_eq!(book.transactions.len(), 2);
    let groceries = book
        .transactions
        .iter()
        .find(|t| t.description == "Groceries")
        .unwrap();
    assert_eq!(groceries.num, "17");
    assert_eq!(groceries.notes.as_deref(), Some("Weekly"));
    assert_eq!(
        groceries.post_date,
        Some("2010-03-01T10:59:00Z".parse().unwrap())
    );
    assert_eq!(
        groceries.entered,
        Some("2024-01-01T12:00:00Z".parse().unwrap())
    );
    assert_eq!(groceries.splits.len(), 2);
    let s = &groceries.splits[0];
    assert_eq!(s.account, f.accounts[1].guid);
    assert_eq!((s.value, s.quantity), (r(-4250, 100), r(-4250, 100)));
    assert_eq!((s.memo.as_str(), s.reconcile), ("card", 'y'));
    assert_eq!(
        s.reconcile_date,
        Some("2010-03-31T10:59:00Z".parse().unwrap())
    );
    assert_eq!(groceries.splits[1].reconcile, 'n');
    let buy = book
        .transactions
        .iter()
        .find(|t| t.description == "Buy")
        .unwrap();
    assert_eq!(buy.post_date, Some("2011-05-01T22:00:00Z".parse().unwrap()));
    assert_eq!(buy.splits[0].quantity, r(50000, 10000));

    assert_eq!(book.prices.len(), 1);
    let p = &book.prices[0];
    assert_eq!(p.commodity, ("NASDAQ".to_owned(), "ACME".to_owned()));
    assert_eq!(p.currency, ("CURRENCY".to_owned(), "EUR".to_owned()));
    assert_eq!(p.time, "2024-01-05T09:00:00Z".parse().unwrap());
    assert_eq!(p.value, r(200, 1));
    assert!(!book.locked);
    assert!(!book.split_action_as_number);
}

#[test]
fn xml_decodes_entities_and_empty_elements() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    let a = f.account("Café R&D", "BANK", "EUR");
    let b = f.account("Other", "BANK", "EUR");
    f.txn(
        "2020-01-01",
        "",
        "EUR",
        &[(a, "1/1", "1/1"), (b, "-1/1", "-1/1")],
    );
    let xml = f.to_xml().replace("Café", "Caf&#233;");
    assert!(xml.contains("Caf&#233; R&amp;D"));
    assert!(xml.contains("<trn:description/>"));
    let book = read(&xml).unwrap();
    assert!(book.accounts.iter().any(|a| a.name == "Café R&D"));
    assert_eq!(book.transactions[0].description, "");
}

#[test]
fn xml_more_than_one_book_is_unreadable() {
    let xml = GncFixture::new().to_xml();
    let start = xml.find("<gnc:book ").unwrap();
    let end = xml.find("</gnc:book>").unwrap() + "</gnc:book>\n".len();
    let book = &xml[start..end];
    let twice = xml.replace(book, &format!("{book}{book}"));
    assert_eq!(read(&twice).unwrap_err(), ImportError::Unreadable);
}

#[test]
fn feat_import_gnucash_ac20_not_imported_counts() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    let a = f.account("Checking", "BANK", "EUR");
    let b = f.account("Income", "INCOME", "EUR");
    f.acct(a).lots = 4;
    f.txn(
        "2020-01-01",
        "Pay",
        "EUR",
        &[(a, "1/1", "1/1"), (b, "-1/1", "-1/1")],
    );
    f.scheduled(2).budget(1).customer(1).invoice(3);
    let book = read(&f.to_xml()).unwrap();
    let n = book.not_imported;
    assert_eq!((n.scheduled, n.budgets, n.business, n.lots), (2, 1, 4, 4));
    assert_eq!(book.transactions.len(), 1, "templates aren't transactions");
    assert!(book.template_root.is_some());
    // Template accounts are kept for the mapping to drop.
    assert_eq!(book.accounts.len(), 3 + 1 + 2);
}

#[test]
fn xml_split_action_option_is_read() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.book_slot("options/Accounts/Use Split Action Field for Number", "t");
    let book = read(&f.to_xml()).unwrap();
    assert!(book.split_action_as_number);
    assert_eq!(book.not_imported.book_options, 1);
    assert_eq!(book.not_imported.report_settings, 0);
}

#[test]
fn xml_cancel_returns_cancelled() {
    let job = ImportJob::new();
    job.cancel();
    let err = read_xml(Cursor::new(sample().to_xml().into_bytes()), &job).unwrap_err();
    assert_eq!(err, ImportError::Cancelled);
}

#[test]
fn feat_import_gnucash_ac3_truncated_xml_is_unreadable() {
    let xml = sample().to_xml();
    let truncated = &xml.as_bytes()[..300.min(xml.len())];
    let err = read_xml(Cursor::new(truncated.to_vec()), &ImportJob::new()).unwrap_err();
    assert_eq!(err, ImportError::Unreadable);
    // Also cut in the middle of the transactions.
    let mid = xml.find("<trn:splits>").unwrap();
    let err = read_xml(
        Cursor::new(xml.as_bytes()[..mid].to_vec()),
        &ImportJob::new(),
    )
    .unwrap_err();
    assert_eq!(err, ImportError::Unreadable);
}

#[test]
fn deep_nesting_is_unreadable() {
    let mut xml = String::from("<gnc-v2><gnc:book version=\"2.0.0\">");
    for _ in 0..100 {
        xml.push_str("<x>");
    }
    for _ in 0..100 {
        xml.push_str("</x>");
    }
    xml.push_str("</gnc:book></gnc-v2>");
    assert_eq!(read(&xml).unwrap_err(), ImportError::Unreadable);
}

#[test]
fn doctype_inside_is_unreadable() {
    let xml = "<?xml version=\"1.0\"?><!DOCTYPE gnc-v2 [<!ENTITY a \"b\">]><gnc-v2><gnc:book version=\"2.0.0\"><gnc:account version=\"2.0.0\"><act:name>&a;</act:name></gnc:account></gnc:book></gnc-v2>";
    assert_eq!(read(xml).unwrap_err(), ImportError::Unreadable);
}

#[test]
fn reading_reports_progress() {
    let xml = sample().to_xml();
    let job = ImportJob::new();
    read_xml(Cursor::new(xml.clone().into_bytes()), &job).unwrap();
    assert_eq!(job.progress().1, xml.len() as u64);
}
