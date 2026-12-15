//! Shortening the history and the point of the last reconciliation (FEAT-HISTORY 6, 7,
//! 8.4 and 8.5).

use crate::common;

use std::path::PathBuf;
use std::sync::Arc;

use common::*;
use kuducash_app::history::HistoryFloor;
use kuducash_app::ports::{BookStore, StoreRead, StoreWrite};
use kuducash_app::session::BookSession;
use kuducash_app::{AppError, BackupReason, Clock, Origin, RandomIds};
use kuducash_domain::account::{AccountName, Statement};
use kuducash_storage_sqlite::Book;
use rust_decimal_macros::dec;

fn payment(f: &Fixture) {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2025, 11, 20),
                "REWE Markt",
                &[
                    (f.groceries, dec!(1), dec!(1)),
                    (f.checking, dec!(-1), dec!(-1)),
                ],
            ),
        )
        .unwrap();
}

/// The fixture's book, with three entries recorded before 2025-12-01 and two after.
fn book_across_the_cutoff() -> Fixture {
    let f = Fixture::new();
    // The creation entry and the fixture's accounts were recorded at 2026-03-01; move the
    // clock back for the "before" entries.
    f.clock.set("2025-11-20T08:00:00Z");
    payment(&f);
    payment(&f);
    f.clock.set("2025-12-05T08:00:00Z");
    payment(&f);
    payment(&f);
    f.clock.set("2026-12-09T10:00:00Z");
    f
}

#[test]
fn feat_history_ac14_count_matches_removal() {
    let f = book_across_the_cutoff();
    // The two payments recorded before the cutoff, and every older entry by sequence:
    // the creation entry, although its clock time is later (DOM-HISTORY-AC12).
    let before = f
        .session
        .history_count_before(d(2025, 12, 1), utc(d(2025, 12, 1)))
        .unwrap();
    assert_eq!(before, 3);
    let removed = f
        .session
        .compact_history(Origin::Desktop, d(2025, 12, 1), utc(d(2025, 12, 1)))
        .unwrap()
        .value
        .removed;
    assert_eq!(removed, before);
    let floor = f.session.history_floor().unwrap().unwrap();
    assert_eq!(floor.before, d(2025, 12, 1));
    assert_eq!(floor.removed_at.to_string()[..10], *"2026-12-09");
    assert_eq!(
        f.session
            .history_count_before(d(2025, 12, 1), utc(d(2025, 12, 1)))
            .unwrap(),
        0
    );
}

/// Pacific/Auckland in December is UTC+13: its midnight on 1 Dec is 30 Nov 11:00 UTC.
const AUCKLAND_MIDNIGHT: &str = "2025-11-30T11:00:00Z";

#[test]
fn feat_history_ac14_the_cutoff_is_local_midnight() {
    let f = Fixture::new();
    f.clock.set("2025-11-30T10:00:00Z"); // 23:00 on 30 Nov in Auckland
    payment(&f);
    f.clock.set("2025-11-30T12:00:00Z"); // 01:00 on 1 Dec in Auckland
    payment(&f);
    f.clock.set("2026-12-09T10:00:00Z");
    let cutoff = AUCKLAND_MIDNIGHT.parse().unwrap();
    let counted = f
        .session
        .history_count_before(d(2025, 12, 1), cutoff)
        .unwrap();
    let removed = f
        .session
        .compact_history(Origin::Desktop, d(2025, 12, 1), cutoff)
        .unwrap()
        .value
        .removed;
    assert_eq!(removed, counted);
    // The payment at 01:00 on 1 Dec, local time, stays.
    let left = f.session.store().history_count_for_tests().unwrap();
    assert_eq!(left, 2, "the 1 Dec payment and the shortening's own entry");
}

#[test]
fn feat_history_ac14_today_in_auckland_is_not_in_the_future() {
    let f = Fixture::new();
    f.clock.set("2025-11-30T11:30:00Z"); // 00:30 on 1 Dec in Auckland
    let cutoff = AUCKLAND_MIDNIGHT.parse().unwrap();
    assert!(
        f.session
            .history_count_before(d(2025, 12, 1), cutoff)
            .is_ok()
    );
    assert!(
        f.session
            .compact_history(Origin::Desktop, d(2025, 12, 1), cutoff)
            .is_ok()
    );
}

#[test]
fn a_cutoff_that_is_no_midnight_of_its_date_is_refused() {
    let f = book_across_the_cutoff();
    // 1 Dec 18:00 UTC is midnight of 2 Dec in UTC+6, not of 1 Dec anywhere.
    let cutoff = "2025-12-01T18:00:00Z".parse().unwrap();
    let refused = |e: AppError| {
        matches!(
            e,
            AppError::InvalidRequest {
                code: "app.cutoff_not_on_date"
            }
        )
    };
    assert!(refused(
        f.session
            .history_count_before(d(2025, 12, 1), cutoff)
            .unwrap_err()
    ));
    assert!(refused(
        f.session
            .compact_history(Origin::Desktop, d(2025, 12, 1), cutoff)
            .unwrap_err()
    ));
}

#[test]
fn feat_history_ac15_nothing_before() {
    let f = book_across_the_cutoff();
    assert_eq!(
        f.session
            .history_count_before(d(2020, 1, 1), utc(d(2020, 1, 1)))
            .unwrap(),
        0
    );
}

#[test]
fn floor_is_none_before_shortening() {
    let f = Fixture::new();
    assert_eq!(f.session.history_floor().unwrap(), None::<HistoryFloor>);
}

#[test]
fn last_reconciliation_finds_the_statement_entry() {
    let f = Fixture::new();
    let statement = |day, balance| Statement {
        date: d(2026, 2, day),
        ending_balance: balance,
    };
    record_statement(&f, f.checking, Some(statement(1, dec!(10))));
    let second = record_statement(&f, f.checking, Some(statement(28, dec!(20))));
    f.session
        .rename_account(
            Origin::Desktop,
            f.checking,
            AccountName::parse("Giro").unwrap(),
        )
        .unwrap();
    let point = f.session.last_reconciliation(f.checking).unwrap().unwrap();
    assert_eq!(point.since, second);
    assert_eq!(point.statement_date, d(2026, 2, 28));
    assert!(!point.shortened);
}

#[test]
fn last_reconciliation_after_shortening() {
    let f = Fixture::new();
    record_statement(
        &f,
        f.checking,
        Some(Statement {
            date: d(2026, 2, 28),
            ending_balance: dec!(20),
        }),
    );
    f.clock.set("2026-03-10T08:00:00Z");
    let audit = f
        .session
        .compact_history(Origin::Desktop, d(2026, 3, 10), utc(d(2026, 3, 10)))
        .unwrap()
        .seq;
    let point = f.session.last_reconciliation(f.checking).unwrap().unwrap();
    assert!(point.shortened);
    // The audit entry is the only one left.
    assert_eq!(point.since, audit - 1);
    assert_eq!(point.statement_date, d(2026, 2, 28));
}

#[test]
fn last_reconciliation_none_without_statement() {
    let f = Fixture::new();
    assert_eq!(f.session.last_reconciliation(f.checking).unwrap(), None);
}

/// A store whose backups always fail, as when the disk is full.
struct FailingBackup(Book);

impl BookStore for FailingBackup {
    fn read<T>(
        &self,
        f: impl FnOnce(&dyn StoreRead) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        BookStore::read(&self.0, f)
    }
    fn write<T>(
        &self,
        f: impl FnOnce(&dyn StoreWrite) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        BookStore::write(&self.0, f)
    }
    fn backup(&self, _: BackupReason, _: &dyn Clock) -> Result<PathBuf, AppError> {
        Err(AppError::Store { code: "storage.io" })
    }
    fn vacuum(&self) -> Result<(), AppError> {
        BookStore::vacuum(&self.0)
    }
    fn encrypted(&self) -> bool {
        BookStore::encrypted(&self.0)
    }
    fn format_version(&self) -> Result<u32, AppError> {
        BookStore::format_version(&self.0)
    }
}

#[test]
fn feat_history_ac15_backup_failure_removes_nothing() {
    let f = book_across_the_cutoff();
    let count = f.history_count();
    let Fixture {
        dir,
        clock,
        session,
        ..
    } = f;
    let book = session.into_store();
    let failing = BookSession::new(FailingBackup(book), clock.clone(), Arc::new(RandomIds));
    let err = failing
        .compact_history(Origin::Desktop, d(2025, 12, 1), utc(d(2025, 12, 1)))
        .unwrap_err();
    assert!(matches!(err, AppError::BackupFailed));
    assert_eq!(err.code(), "app.backup_failed");
    let book = failing.into_store().0;
    assert_eq!(book.history_count_for_tests().unwrap(), count);
    drop(dir);
}
