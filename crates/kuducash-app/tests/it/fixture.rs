use crate::common;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use common::d;
use kuducash_app::history::{HistoryFilter, HistoryKind, HistoryQuery};
use kuducash_app::ports::BookStore;
use kuducash_app::session::BookSession;
use kuducash_app::{Origin, RandomIds, SystemClock};
use kuducash_domain::ids::TransactionId;
use kuducash_domain::price::PriceSource;
use kuducash_domain::price_provider::PriceLookup;
use kuducash_storage_sqlite::{DumpScope, OpenOutcome, migrate_book, open_book};
use rust_decimal_macros::dec;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/books/v1.kuducash")
}

#[test]
fn dom_data_model_ac11_the_v1_fixture_opens_migrates_and_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v1.kuducash");
    std::fs::copy(fixture_path(), &path).unwrap();
    let book = match migrate_book(&path, None, &SystemClock, Origin::System).unwrap() {
        OpenOutcome::Opened(b) => b,
        _ => panic!("expected the fixture to open"),
    };
    let session = BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));
    let report = session.check_book(Origin::System).unwrap().value;
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert!(report.repairs.is_empty(), "{:?}", report.repairs);

    let book = session.store();
    assert_eq!(book.read(|r| r.meta()).unwrap().name.as_str(), "Fixture v1");
    assert_eq!(book.read(|r| r.accounts()).unwrap().len(), 7);
    let ids: Vec<TransactionId> = book
        .logical_dump_for_tests(DumpScope::Data)
        .unwrap()
        .lines()
        .filter_map(|l| l.strip_prefix("txn|"))
        .map(|rest| TransactionId::parse(rest.split('|').next().unwrap()).unwrap())
        .collect();
    assert_eq!(ids.len(), 7);
    let voided = ids
        .iter()
        .filter(|id| {
            book.read(|r| r.transaction(**id))
                .unwrap()
                .unwrap()
                .void
                .is_some()
        })
        .count();
    assert_eq!(voided, 1);
    let sources: HashSet<PriceSource> = book
        .read(|r| r.prices())
        .unwrap()
        .into_iter()
        .map(|p| p.source)
        .collect();
    assert_eq!(sources.len(), 4);
    let kinds: HashSet<HistoryKind> = session
        .history(&HistoryQuery {
            before_seq: None,
            limit: 500,
            filter: HistoryFilter::default(),
        })
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(kinds.len(), 4);

    // The fixture's most recent command is a User price of 215 on 2026-02-03.
    let latest = |r: &kuducash_storage_sqlite::BookReader<'_>| -> Result<_, kuducash_storage_sqlite::StorageError> {
        Ok(r.prices()?
            .into_iter()
            .filter(|p| p.source == PriceSource::User)
            .map(|p| (p.date, p.value))
            .collect::<Vec<_>>())
    };
    assert!(
        book.read(latest)
            .unwrap()
            .contains(&(d(2026, 2, 3), dec!(215)))
    );
    session.undo(Origin::System).unwrap();
    let after = session.store().read(latest).unwrap();
    assert!(!after.contains(&(d(2026, 2, 3), dec!(215))));
    assert!(after.contains(&(d(2026, 2, 1), dec!(205))));
}

#[test]
fn dom_price_provider_ac14_v1_fixture_migrates() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v1.kuducash");
    std::fs::copy(fixture_path(), &path).unwrap();
    let book = match migrate_book(&path, None, &SystemClock, Origin::System).unwrap() {
        OpenOutcome::Opened(b) => b,
        _ => panic!("expected the fixture to open"),
    };
    assert_eq!(book.scalar_for_tests("PRAGMA user_version").unwrap(), 2);
    let commodities = book.read(|r| r.commodities()).unwrap();
    assert!(!commodities.is_empty());
    assert!(
        commodities
            .iter()
            .all(|c| c.lookup() == &PriceLookup::default())
    );
    assert_eq!(
        book.scalar_for_tests("SELECT count(*) FROM price_provider")
            .unwrap(),
        0
    );

    // The v1 entries still undo: their stored commodity states gained the new fields.
    // Entry 5 (`create_security`) is the newest commodity entry of the fixture; undo
    // everything newer first, then it.
    let session = BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));
    let mut undone_commodity = false;
    while let Some(seq) = BookStore::read(session.store(), |r| r.undo_target()).unwrap() {
        if seq < 5 {
            break;
        }
        session.undo(Origin::System).unwrap();
        undone_commodity |= seq == 5;
    }
    assert!(undone_commodity);
    let acme = BookStore::read(session.store(), |r| r.commodities()).unwrap();
    assert!(acme.iter().all(|c| c.is_currency()));
}

fn v2_fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/books/v2.kuducash")
}

#[test]
fn dom_price_provider_ac14_v2_fixture_opens_without_migration() {
    // Open a copy: opening may touch the file (WAL, clean-close flag).
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v2.kuducash");
    std::fs::copy(v2_fixture_path(), &path).unwrap();
    let book = match open_book(&path, None).unwrap() {
        OpenOutcome::Opened(b) => b,
        OpenOutcome::NeedsMigration { .. } => panic!("the v2 fixture needs no migration"),
        _ => panic!("expected the fixture to open"),
    };
    assert_eq!(book.read(|r| r.price_providers()).unwrap().len(), 2);
    let providers = book.read(|r| r.price_providers()).unwrap();
    let commodities = book.read(|r| r.commodities()).unwrap();
    let dangling: Vec<_> = commodities
        .iter()
        .filter_map(|c| c.lookup().provider)
        .filter(|id| !providers.iter().any(|p| p.id == *id))
        .collect();
    assert_eq!(dangling.len(), 1, "one commodity names a missing provider");
    let with_isin = commodities.iter().filter(|c| c.lookup().isin.is_some());
    assert_eq!(with_isin.count(), 1);
    assert_eq!(
        book.read(|r| r.prices())
            .unwrap()
            .iter()
            .filter(|p| p.source == PriceSource::Online)
            .count(),
        2
    );
    let session = BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));
    let report = session.check_book(Origin::System).unwrap().value;
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert!(report.repairs.is_empty(), "{:?}", report.repairs);
}
