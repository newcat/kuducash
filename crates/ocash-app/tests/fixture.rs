mod common;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use common::d;
use ocash_app::history::{HistoryKind, HistoryQuery};
use ocash_app::session::BookSession;
use ocash_app::{Origin, RandomIds, SystemClock};
use ocash_domain::ids::TransactionId;
use ocash_domain::price::PriceSource;
use ocash_storage_sqlite::{DumpScope, OpenOutcome, migrate_book};
use rust_decimal_macros::dec;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/books/v1.ocash")
}

#[test]
fn dom_data_model_ac11_the_v1_fixture_opens_migrates_and_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v1.ocash");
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
            from: None,
            to: None,
            origin: None,
            command: None,
        })
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(kinds.len(), 4);

    // The fixture's most recent command is a User price of 215 on 2026-02-03.
    let latest = |r: &ocash_storage_sqlite::BookReader<'_>| -> Result<_, ocash_storage_sqlite::StorageError> {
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
