use crate::common;
use std::fs;

use common::*;
use kuducash_domain::book::{FiscalYearStart, PricePolicy, StaleThresholds};
use kuducash_storage_sqlite::{
    Encryption, IntegrityProblem, NewBook, OpenOutcome, create_book, open_book,
};

#[test]
fn dom_book_ac1_and_dom_data_model_ac1_create_unencrypted_book() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "Household");
    let book = create_book(
        NewBook {
            path: &path,
            name: None,
            default_currency: "EUR",
            encryption: Encryption::None,
            origin: kuducash_app::Origin::Desktop,
        },
        &clock(),
    )
    .unwrap();
    let meta = book.read(|r| r.meta()).unwrap();
    assert_eq!((meta.name.as_str(), meta.format_version), ("Household", 1));
    assert_eq!(meta.created_at, clock().0);
    assert_eq!(meta.created_with, env!("CARGO_PKG_VERSION"));
    assert_eq!(meta.history_floor_seq, 0);
    let s = book.read(|r| r.settings()).unwrap();
    assert_eq!(s.fiscal_year_start.to_string(), "01-01");
    assert_eq!(s.price_policy, PricePolicy::NearestInTime);
    assert_eq!(
        (s.stale.securities_days(), s.stale.currencies_days()),
        (7, 3)
    );
    book.close().unwrap();
    assert_eq!(files_in(dir.path()), vec!["Household.kuducash"]);
    let c = raw(&path);
    assert_eq!(
        c.pragma_query_value(None, "application_id", |r| r.get::<_, i64>(0))
            .unwrap(),
        0x4B55_4455
    );
    assert_eq!(
        c.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(count(&c, "book_meta"), 1);
    assert_eq!(count(&c, "book_settings"), 1);
    let symbol: String = c
        .query_row(
            "SELECT c.symbol FROM book_settings s JOIN commodity c ON c.id = s.default_currency_id",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(symbol, "EUR");
    let book_id: String = c
        .query_row("SELECT book_id FROM book_meta", [], |r| r.get(0))
        .unwrap();
    assert_eq!(book_id, meta.book_id.to_string());
    assert_eq!(meta.book_id.as_uuid().get_version_num(), 7);
}

#[test]
fn explicit_name_is_used() {
    let dir = tempfile::tempdir().unwrap();
    let book = create_book(
        NewBook {
            path: &book_path(dir.path(), "file"),
            name: Some(kuducash_domain::book::BookName::parse("Family budget").unwrap()),
            default_currency: "USD",
            encryption: Encryption::None,
            origin: kuducash_app::Origin::Desktop,
        },
        &clock(),
    )
    .unwrap();
    assert_eq!(
        book.read(|r| r.meta()).unwrap().name.as_str(),
        "Family budget"
    );
}

#[test]
fn unknown_default_currency_is_rejected_and_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let err = create_book(
        NewBook {
            path: &book_path(dir.path(), "B"),
            name: None,
            default_currency: "XXY",
            encryption: Encryption::None,
            origin: kuducash_app::Origin::Desktop,
        },
        &clock(),
    )
    .unwrap_err();
    assert_eq!(err.code(), "storage.invalid_input");
    assert!(files_in(dir.path()).is_empty());
}

#[test]
fn two_books_get_different_book_ids() {
    let dir = tempfile::tempdir().unwrap();
    let a = new_book(dir.path(), "A")
        .read(|r| r.meta())
        .unwrap()
        .book_id;
    let b = new_book(dir.path(), "B")
        .read(|r| r.meta())
        .unwrap()
        .book_id;
    assert_ne!(a, b);
}

#[test]
fn dom_book_ac2_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "Household");
    fs::write(&path, b"precious").unwrap();
    let err = create_book(
        NewBook {
            path: &path,
            name: None,
            default_currency: "EUR",
            encryption: Encryption::None,
            origin: kuducash_app::Origin::Desktop,
        },
        &clock(),
    )
    .unwrap_err();
    assert_eq!(err.code(), "storage.already_exists");
    assert_eq!(fs::read(&path).unwrap(), b"precious");
    assert_eq!(files_in(dir.path()), vec!["Household.kuducash"]);
}

#[test]
fn dom_data_model_ac2_connection_settings() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let p = book.read(|r| r.pragmas()).unwrap();
    assert_eq!(p.foreign_keys, 1);
    assert_eq!(p.journal_mode, "wal");
    assert_eq!(p.synchronous, 2);
    assert_eq!(p.locking_mode, "exclusive");
    assert_eq!(p.temp_store, 2);
    assert_eq!(p.secure_delete, 1);
}

#[test]
fn dom_book_ac5_other_sqlite_file_is_not_a_kuducash_book_and_stays_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("other.db");
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch("CREATE TABLE notes (body TEXT); INSERT INTO notes VALUES ('hi');")
            .unwrap();
    }
    let before = fs::read(&path).unwrap();
    let outcome = open_book(&path, None).unwrap();
    assert_eq!(outcome_name(&outcome), "NotAKuduCashBook");
    drop(outcome);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(files_in(dir.path()), vec!["other.db"]);
}

#[test]
fn dom_book_ac7_and_dom_data_model_ac12_too_new_is_refused_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    new_book(dir.path(), "B").close().unwrap();
    raw(&path).pragma_update(None, "user_version", 2).unwrap();
    let before = fs::read(&path).unwrap();
    let outcome = open_book(&path, None).unwrap();
    assert_eq!(outcome_name(&outcome), "TooNew(2)");
    drop(outcome);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(files_in(dir.path()), vec!["B.kuducash"]);
}

#[test]
fn format_version_zero_is_damaged_and_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    new_book(dir.path(), "B").close().unwrap();
    raw(&path).pragma_update(None, "user_version", 0).unwrap();
    let before = fs::read(&path).unwrap();
    let outcome = open_book(&path, None).unwrap();
    assert_eq!(outcome_name(&outcome), "Damaged");
    drop(outcome);
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn not_found_and_directory() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        outcome_name(&open_book(&dir.path().join("missing.kuducash"), None).unwrap()),
        "NotFound"
    );
    assert_eq!(
        outcome_name(&open_book(dir.path(), None).unwrap()),
        "NotAKuduCashBook"
    );
    assert!(files_in(dir.path()).is_empty());
}

#[test]
fn dom_book_ac15_only_book_and_sqlite_files_while_open_and_only_book_after_close() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    book.write(|w| {
        let mut s = w.settings()?;
        s.fiscal_year_start = FiscalYearStart::parse("04-01").unwrap();
        w.update_settings(&s)
    })
    .unwrap();
    for name in files_in(dir.path()) {
        assert!(
            ["B.kuducash", "B.kuducash-wal", "B.kuducash-shm"].contains(&name.as_str()),
            "{name}"
        );
    }
    book.close().unwrap();
    assert_eq!(files_in(dir.path()), vec!["B.kuducash"]);
}

#[test]
fn settings_round_trip_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    let book = new_book(dir.path(), "B");
    let mut s = book.read(|r| r.settings()).unwrap();
    s.fiscal_year_start = FiscalYearStart::parse("07-01").unwrap();
    s.price_policy = PricePolicy::LatestOnOrBefore;
    s.stale = StaleThresholds::new(30, 0).unwrap();
    book.write(|w| w.update_settings(&s)).unwrap();
    book.close().unwrap();
    let book = opened(open_book(&path, None).unwrap());
    assert_eq!(book.read(|r| r.settings()).unwrap(), s);
}

#[test]
fn a_failed_write_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let before = book.read(|r| r.settings()).unwrap();
    let result: Result<(), _> = book.write(|w| {
        let mut s = before.clone();
        s.price_policy = PricePolicy::LatestOnOrBefore;
        w.update_settings(&s)?;
        Err(kuducash_storage_sqlite::StorageError::NotFound)
    });
    assert!(result.is_err());
    assert_eq!(book.read(|r| r.settings()).unwrap(), before);
}

fn make_unclean(path: &std::path::Path, corrupt: bool) {
    let c = rusqlite::Connection::open(path).unwrap();
    c.execute("UPDATE book_meta SET clean_close = 0", [])
        .unwrap();
    if corrupt {
        c.pragma_update(None, "foreign_keys", false).unwrap();
        c.execute(
            "INSERT INTO split (id, txn_id, position, account_id, value, amount, memo, reconcile_state,
                                ord_post_date, ord_entered_at)
             VALUES ('s1', 'no-such-txn', 0, 'no-such-account', '1.00', '1.00', '', 'not_reconciled',
                     '2026-03-01', '2026-03-01T00:00:00.000Z')",
            [],
        )
        .unwrap();
    }
}

#[test]
fn dom_book_ac10_unclean_close_runs_the_check_and_reports_damage() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    new_book(dir.path(), "B").close().unwrap();
    make_unclean(&path, true);
    match open_book(&path, None).unwrap() {
        OpenOutcome::Damaged(report) => {
            assert!(report.problems.iter().any(
                |p| matches!(p, IntegrityProblem::ForeignKey { table, .. } if table == "split")
            ));
            assert_eq!(report.latest_backup, None);
        }
        other => panic!("expected Damaged, got {}", outcome_name(&other)),
    }
}

#[test]
fn unclean_close_without_damage_opens() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    new_book(dir.path(), "B").close().unwrap();
    make_unclean(&path, false);
    opened(open_book(&path, None).unwrap()).close().unwrap();
}

#[test]
fn opening_marks_the_book_as_not_cleanly_closed_until_close() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    let book = new_book(dir.path(), "B");
    book.close().unwrap();
    let clean: i64 = raw(&path)
        .query_row("SELECT clean_close FROM book_meta", [], |r| r.get(0))
        .unwrap();
    assert_eq!(clean, 1);
}

#[test]
fn a_closed_book_drops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    drop(new_book(dir.path(), "B")); // Drop closes cleanly too
    let clean: i64 = raw(&path)
        .query_row("SELECT clean_close FROM book_meta", [], |r| r.get(0))
        .unwrap();
    assert_eq!(clean, 1);
    assert_eq!(files_in(dir.path()), vec!["B.kuducash"]);
}

#[cfg(unix)]
#[test]
fn nfr_security_ac22_new_book_is_0600() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    new_book(dir.path(), "B").close().unwrap();
    let mode = fs::metadata(book_path(dir.path(), "B"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// A copy of a book taken while a writer had it open: the main file plus its `-wal`,
/// with `user_version = 2` committed only in the WAL (a newer KuduCash that crashed).
fn crash_snapshot_with_wal(dir: &std::path::Path) -> std::path::PathBuf {
    let source_dir = tempfile::tempdir().unwrap();
    let source = book_path(source_dir.path(), "B");
    new_book(source_dir.path(), "B").close().unwrap();
    let writer = rusqlite::Connection::open(&source).unwrap();
    writer.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    writer.pragma_update(None, "user_version", 2).unwrap();
    let target = book_path(dir, "B");
    fs::copy(&source, &target).unwrap();
    let wal = |p: &std::path::Path| std::path::PathBuf::from(format!("{}-wal", p.display()));
    fs::copy(wal(&source), wal(&target)).unwrap();
    drop(writer);
    target
}

#[test]
fn a_refused_book_with_a_leftover_wal_stays_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = crash_snapshot_with_wal(dir.path());
    let wal = std::path::PathBuf::from(format!("{}-wal", path.display()));
    let (book_before, wal_before) = (fs::read(&path).unwrap(), fs::read(&wal).unwrap());
    let outcome = open_book(&path, None).unwrap();
    assert_eq!(outcome_name(&outcome), "TooNew(2)");
    drop(outcome);
    assert!(fs::read(&path).unwrap() == book_before, "main file changed");
    assert!(wal.exists(), "WAL removed");
    assert!(fs::read(&wal).unwrap() == wal_before, "WAL changed");
}

/// Hands out `Uuid::from_u128(1)`, `(2)`, …
#[derive(Default)]
struct CountingIds(std::sync::atomic::AtomicU64);

impl kuducash_app::IdSource for CountingIds {
    fn new_uuid(&self, _now: jiff::Timestamp) -> Result<uuid::Uuid, kuducash_app::AppError> {
        let n = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        Ok(uuid::Uuid::from_u128(u128::from(n)))
    }
}

#[test]
fn create_book_with_ids_takes_every_id_from_the_source() {
    let dir = tempfile::tempdir().unwrap();
    let book = kuducash_storage_sqlite::create_book_with_ids(
        NewBook {
            path: &book_path(dir.path(), "B"),
            name: None,
            default_currency: "EUR",
            encryption: Encryption::None,
            origin: kuducash_app::Origin::Desktop,
        },
        &clock(),
        &CountingIds::default(),
    )
    .unwrap();
    let meta = book.read(|r| r.meta()).unwrap();
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    assert!(meta.book_id.as_uuid().as_u128() <= 3);
    assert!(eur.id().as_uuid().as_u128() <= 3);
    assert_ne!(meta.book_id.as_uuid(), eur.id().as_uuid());
}

#[test]
fn dom_book_ac10_an_unbalanced_transaction_makes_the_book_damaged() {
    use kuducash_domain::account::{Account, AccountClass, AccountName};
    use kuducash_domain::ids::{AccountId, SplitId, TransactionId};
    use kuducash_domain::transaction::{ReconcileState, Split, Transaction};
    use rust_decimal_macros::dec;
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    let book = new_book(dir.path(), "B");
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    let acct = |n: u128, name: &str| {
        Account::new(
            AccountId::from_uuid(uuid::Uuid::from_u128(n)),
            AccountName::parse(name).unwrap(),
            AccountClass::Asset,
            None,
            &eur,
            None,
        )
        .unwrap()
    };
    let split = |n: u128, account: u128, v| Split {
        id: SplitId::from_uuid(uuid::Uuid::from_u128(n)),
        account: AccountId::from_uuid(uuid::Uuid::from_u128(account)),
        value: v,
        amount: v,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
        bank_ref: None,
    };
    let id = TransactionId::from_uuid(uuid::Uuid::from_u128(7));
    book.write(|w| {
        w.insert_account(&acct(1, "A"))?;
        w.insert_account(&acct(2, "B"))?;
        w.insert_transaction(&Transaction {
            id,
            currency: eur.id(),
            post_date: jiff::civil::date(2026, 3, 1),
            entered_at: clock().0,
            number: None,
            description: "x".into(),
            notes: None,
            splits: vec![split(11, 1, dec!(5.00)), split(12, 2, dec!(-5.00))],
            void: None,
        })
    })
    .unwrap();
    book.close().unwrap();
    {
        let c = raw(&path);
        c.execute_batch(
            "UPDATE split SET value = '4.00', amount = '4.00' WHERE position = 0;
             UPDATE book_meta SET clean_close = 0;",
        )
        .unwrap();
    }
    match open_book(&path, None).unwrap() {
        OpenOutcome::Damaged(report) => assert!(
            report.problems.iter().any(|p| matches!(
                p,
                IntegrityProblem::Invariant { entity: kuducash_app::history::EntityType::Transaction, id: found, code: "transaction.unbalanced" }
                    if *found == id.to_string()
            )),
            "{:?}",
            report.problems
        ),
        other => panic!("expected Damaged, got {}", outcome_name(&other)),
    }
}
