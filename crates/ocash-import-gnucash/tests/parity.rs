//! Both formats read identically (FEAT-IMPORT-GNUCASH 3.4, AC2 core) and the "may still
//! be open" flags (AC23).

mod support;

use ocash_app::import::{ForeignFormat, ImportJob};
use ocash_import_gnucash::raw::GncBook;
use ocash_import_gnucash::read_book;
use ocash_import_gnucash::source::Limits;
use support::GncFixture;

/// A book with every field the readers know.
fn everything() -> GncFixture {
    let mut f = GncFixture::new();
    f.currency("EUR").currency("USD");
    f.security("NASDAQ", "ACME", "Acme Inc", 10000);
    f.security("FUND", "abc", "Fund abc", 1000);
    f.commodities[2].get_quotes = true;
    f.commodities[2].quote_source = "yahoo".into();
    let assets = f.account("Assets", "ASSET", "EUR");
    f.acct(assets).placeholder = true;
    f.acct(assets).hidden = true;
    let checking = f.account("Assets:Checking", "BANK", "EUR");
    f.acct(checking).code = "1001".into();
    f.acct(checking).description = "Main".into();
    f.acct(checking).notes = Some("Notes\nwith lines".into());
    f.acct(checking)
        .slots
        .push(("color".into(), "#ff0000".into()));
    f.acct(checking)
        .slots
        .push(("online_id".into(), "123".into()));
    f.acct(checking).lots = 2;
    let broker = f.account("Assets:Broker", "STOCK", "NASDAQ:ACME");
    let equity = f.account("Equity", "EQUITY", "EUR");
    let ob = f.account("Equity:Opening Balances", "EQUITY", "EUR");
    f.acct(ob).opening_balance = true;
    let _ = equity;
    let food = f.account("Food", "EXPENSE", "EUR");
    f.acct(food)
        .slots
        .push(("assoc_uri".into(), "file:///r.pdf".into()));
    let t = f.txn(
        "2010-03-01",
        "Groceries & more",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (food, "4250/100", "4250/100"),
        ],
    );
    f.tx(t).num = "17".into();
    f.tx(t).notes = Some("Weekly".into());
    f.tx(t).splits[0].memo = "card".into();
    f.tx(t).splits[0].action = "ATM".into();
    f.tx(t).splits[0].reconcile = 'y';
    f.tx(t).splits[0].reconcile_date = Some("2010-03-31".into());
    f.tx(t).splits[1].reconcile = 'c';
    f.tx(t)
        .slots
        .push(("assoc_uri".into(), "https://example.invalid/x".into()));
    f.tx(t).splits[1]
        .slots
        .push(("online_id".into(), "s1".into()));
    let buy = f.txn(
        "2011-05-02 00:00:00 +0200",
        "Buy",
        "EUR",
        &[
            (broker, "100000/100", "50000/10000"),
            (checking, "-100000/100", "-100000/100"),
        ],
    );
    f.tx(buy).entered = None;
    let v = f.txn(
        "2012-01-01",
        "Duplicate",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (food, "4250/100", "4250/100"),
        ],
    );
    f.void(v, "Duplicate");
    f.price("NASDAQ:ACME", "EUR", "2024-01-05 09:00:00 +0000", "200/1");
    f.price("NASDAQ:ACME", "EUR", "2024-01-05 17:00:00 +0000", "201/1");
    f.price("USD", "EUR", "2024-01-06", "9/10");
    f.book_slot("options/Accounts/Use Split Action Field for Number", "t");
    f.book_slot("saved-reports/r1", "x");
    f.scheduled(2).budget(1).customer(1).invoice(3);
    f.vendors = 1;
    f
}

fn read(path: &std::path::Path) -> (GncBook, ForeignFormat) {
    read_book(path, Limits::DEFAULT, &ImportJob::new()).unwrap()
}

#[test]
fn feat_import_gnucash_ac2_formats_read_identically() {
    let f = everything();
    let dir = tempfile::tempdir().unwrap();
    let gz = dir.path().join("book.gnucash");
    let xml = dir.path().join("book.xml");
    let db = dir.path().join("book.sqlite");
    f.write_xml(&gz, true);
    f.write_xml(&xml, false);
    f.write_sqlite(&db);

    let (from_gz, fmt_gz) = read(&gz);
    let (from_xml, fmt_xml) = read(&xml);
    let (from_db, fmt_db) = read(&db);
    assert_eq!(fmt_gz, ForeignFormat::GnucashXml { compressed: true });
    assert_eq!(fmt_xml, ForeignFormat::GnucashXml { compressed: false });
    assert_eq!(fmt_db, ForeignFormat::GnucashSqlite);

    assert_eq!(from_gz, from_xml);
    assert_eq!(from_xml.commodities, from_db.commodities);
    assert_eq!(from_xml.accounts, from_db.accounts);
    assert_eq!(from_xml.root, from_db.root);
    assert_eq!(from_xml.template_root, from_db.template_root);
    for (a, b) in from_xml.transactions.iter().zip(&from_db.transactions) {
        assert_eq!(a, b);
    }
    assert_eq!(from_xml.transactions.len(), from_db.transactions.len());
    assert_eq!(from_xml.prices, from_db.prices);
    assert_eq!(from_xml.not_imported, from_db.not_imported);
    assert_eq!(from_xml, from_db);

    // Spot checks that the fields really arrived.
    let n = from_db.not_imported;
    assert_eq!(
        (
            n.scheduled,
            n.budgets,
            n.business,
            n.lots,
            n.book_options,
            n.report_settings
        ),
        (2, 1, 5, 2, 1, 1)
    );
    assert!(from_db.split_action_as_number);
    assert_eq!(from_db.transactions.len(), 3);
    let checking = from_db
        .accounts
        .iter()
        .find(|a| a.name == "Checking")
        .unwrap();
    assert!(checking.slots.has_options && checking.slots.has_online);
    let assets = from_db
        .accounts
        .iter()
        .find(|a| a.name == "Assets")
        .unwrap();
    assert!(assets.slots.placeholder && assets.slots.hidden);
    let voided = from_db
        .transactions
        .iter()
        .find(|t| t.description == "Duplicate")
        .unwrap();
    assert_eq!(voided.void_reason.as_deref(), Some("Duplicate"));
    assert!(voided.splits[0].void_former_value.is_some());
    let buy = from_db
        .transactions
        .iter()
        .find(|t| t.description == "Buy")
        .unwrap();
    assert_eq!(buy.entered, None);
    assert!(from_db.commodities.iter().any(|c| c.quote_settings));
}

#[test]
fn feat_import_gnucash_ac23_lock_flags() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = everything();
    let xml = dir.path().join("open.gnucash");
    f.write_xml(&xml, true);
    assert!(!read(&xml).0.locked);
    f.lock = true;
    f.write_xml(&xml, true);
    assert!(read(&xml).0.locked);

    let db = dir.path().join("open.sqlite");
    f.write_sqlite(&db);
    assert!(!read(&db).0.locked);
    let db2 = dir.path().join("open2.sqlite");
    f.gnclock_row = true;
    f.write_sqlite(&db2);
    assert!(read(&db2).0.locked);
}
