//! Both formats read identically (FEAT-IMPORT-GNUCASH 3.4, AC2 core) and the "may still
//! be open" flags (AC23).

use crate::support;

use kuducash_app::import::{ForeignFormat, ImportJob};
use kuducash_import_gnucash::raw::GncBook;
use kuducash_import_gnucash::read_book;
use kuducash_import_gnucash::source::Limits;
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
        .push(("import-map-payee".into(), "123".into()));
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
    f.tx(t).slots.push(("online_id".into(), "t1".into()));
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
    let online = from_db
        .transactions
        .iter()
        .find(|t| t.description == "Groceries & more")
        .unwrap();
    assert_eq!(online.online_id.as_deref(), Some("t1"));
    assert_eq!(online.splits[1].online_id.as_deref(), Some("s1"));
    assert_eq!(online.splits[0].online_id, None);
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

/// Ids from a counter, so two checks of the same content give the same ids and the
/// imported books can be compared whole ("ids aside", AC2).
struct CountingIds(std::sync::Mutex<u64>);

impl kuducash_app::IdSource for CountingIds {
    fn new_uuid(&self, now: jiff::Timestamp) -> Result<uuid::Uuid, kuducash_app::AppError> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        let millis = u64::try_from(now.as_millisecond()).unwrap();
        let mut random = [0_u8; 10];
        random[..8].copy_from_slice(&n.to_be_bytes());
        Ok(uuid::Builder::from_unix_timestamp_millis(millis, &random).into_uuid())
    }
}

#[test]
fn feat_import_gnucash_ac2_check_results_books_and_reports_identical() {
    use kuducash_app::import::{CheckOutcome, ForeignBookReader, ImportEnv, ImportTexts};
    use kuducash_app::library::Library;
    use kuducash_app::secret::NewEncryption;
    use kuducash_app::{Origin, RandomIds, SystemClock};
    use kuducash_domain::book::BookName;
    use kuducash_import_gnucash::GnucashReader;
    use kuducash_storage_sqlite::SqliteBookFiles;
    use std::sync::Arc;

    let f = everything();
    let dir = tempfile::tempdir().unwrap();
    let mut results = Vec::new();
    for (kind, write) in [
        (
            "gz",
            &(|p: &std::path::Path| f.write_xml(p, true)) as &dyn Fn(&std::path::Path),
        ),
        ("xml", &|p: &std::path::Path| f.write_xml(p, false)),
        ("sqlite", &|p: &std::path::Path| f.write_sqlite(p)),
    ] {
        // The same file name in each case: the name feeds the suggested book name.
        let folder = dir.path().join(kind);
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("Household.gnucash");
        write(&path);
        let ids = CountingIds(std::sync::Mutex::new(0));
        let env = ImportEnv {
            clock: &support::FixedClock,
            ids: &ids,
            texts: ImportTexts::english(),
        };
        let CheckOutcome::Ready(book) = GnucashReader
            .check(&path, "Household.gnucash", &env, &ImportJob::new())
            .unwrap()
        else {
            panic!("{kind}: expected ready");
        };
        let checked = (
            book.commodities.clone(),
            book.accounts.clone(),
            book.transactions.clone(),
            book.prices.clone(),
            book.expected.clone(),
            book.report.clone(),
        );
        let library = Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds));
        let target = folder.join("books");
        std::fs::create_dir(&target).unwrap();
        let done = library
            .import_book(
                &target,
                BookName::parse("Household").unwrap(),
                "EUR",
                NewEncryption::None,
                Origin::Import("gnucash".into()),
                *book,
                &ImportJob::new(),
                &kuducash_app::import::PendingImports::new(folder.join("pending")),
            )
            .unwrap();
        results.push((kind, checked, done.report));
    }

    let (_, first_checked, first_report) = &results[0];
    for (kind, checked, report) in &results[1..] {
        // The format is the one thing that differs, by design.
        let mut c = checked.clone();
        c.5.format = first_checked.5.format;
        assert!(c.0 == first_checked.0, "{kind}: commodities differ");
        assert!(c.1 == first_checked.1, "{kind}: accounts differ");
        assert!(c.2 == first_checked.2, "{kind}: transactions differ");
        assert!(c.3 == first_checked.3, "{kind}: prices differ");
        assert!(c.4 == first_checked.4, "{kind}: expected totals differ");
        assert!(c.5 == first_checked.5, "{kind}: check reports differ");
        let mut r = report.clone();
        r.format = first_report.format;
        r.imported_at = first_report.imported_at;
        assert!(&r == first_report, "{kind}: import reports differ");
    }
    assert!(first_report.balances_checked.is_some_and(|n| n > 0));
}
