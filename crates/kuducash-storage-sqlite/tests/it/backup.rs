use crate::common;
use std::fs;

use common::*;
use jiff::civil::date;
use kuducash_domain::book::BookName;
use kuducash_domain::transaction::{ReconcileState, Split, Transaction};
use kuducash_storage_sqlite::{
    BackupReason, BookKey, Encryption, NewBook, OpenOutcome, Passphrase, create_book, open_book,
};
use rust_decimal_macros::dec;
use uuid::Uuid;

fn ts(s: &str) -> jiff::Timestamp {
    s.parse().unwrap()
}

#[test]
fn backup_is_a_complete_copy_with_the_same_book_id() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    let checking = kuducash_domain::account::Account::new(
        kuducash_domain::ids::AccountId::from_uuid(Uuid::from_u128(1)),
        kuducash_domain::account::AccountName::parse("Checking").unwrap(),
        kuducash_domain::account::AccountClass::Asset,
        None,
        &eur,
        None,
    )
    .unwrap();
    let split = |n: u128, v| Split {
        id: kuducash_domain::ids::SplitId::from_uuid(Uuid::from_u128(n)),
        account: checking.id,
        value: v,
        amount: v,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
        bank_ref: None,
    };
    let t = Transaction {
        id: kuducash_domain::ids::TransactionId::from_uuid(Uuid::from_u128(7)),
        currency: eur.id(),
        post_date: date(2026, 3, 1),
        entered_at: ts("2026-03-01T08:00:00.000Z"),
        number: None,
        description: "kept in the backup".into(),
        notes: None,
        splits: vec![split(1, dec!(1.00)), split(2, dec!(-1.00))],
        void: None,
    };
    book.write(|w| {
        w.insert_account(&checking)?;
        w.insert_transaction(&t)
    })
    .unwrap();
    let backup = book.backup(BackupReason::Migration, &clock()).unwrap();
    assert_eq!(
        backup.file_name().unwrap(),
        "B.backup-20261205-101112-migration.kuducash"
    );
    let book_id = book.read(|r| r.meta()).unwrap().book_id;
    book.close().unwrap();
    let copy = opened(open_book(&backup, None).unwrap());
    assert_eq!(copy.read(|r| r.meta()).unwrap().book_id, book_id);
    assert_eq!(copy.read(|r| r.transaction(t.id)).unwrap(), Some(t));
}

#[test]
fn dom_book_ac12_encrypted_backup_uses_the_same_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "E");
    let pass = |s: &str| Passphrase::new(s).unwrap();
    let book = create_book(
        NewBook {
            path: &path,
            name: Some(BookName::parse("E").unwrap()),
            default_currency: "EUR",
            encryption: Encryption::Passphrase(pass("glacier tulip")),
            origin: kuducash_app::Origin::Desktop,
        },
        &clock(),
    )
    .unwrap();
    let book_id = book.read(|r| r.meta()).unwrap().book_id;
    let backup = book.backup(BackupReason::Migration, &clock()).unwrap();
    book.close().unwrap();
    assert!(!fs::read(&backup).unwrap().starts_with(b"SQLite format 3\0"));
    assert_eq!(outcome_name(&open_book(&backup, None).unwrap()), "NeedsKey");
    let copy =
        opened(open_book(&backup, Some(BookKey::Passphrase(pass("glacier tulip")))).unwrap());
    assert_eq!(copy.read(|r| r.meta()).unwrap().book_id, book_id);
}

#[test]
fn dom_book_ac11_keeps_two_newest_kuducash_backups_and_ignores_foreign_files() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let foreign = dir
        .path()
        .join("B.backup-20200101-000000-migration.kuducash");
    fs::write(&foreign, b"not mine").unwrap();
    let clock = SteppingClock::starting_at(ts("2026-12-05T10:00:00Z"));
    for _ in 0..4 {
        book.backup(BackupReason::Migration, &clock).unwrap();
    }
    book.close().unwrap();
    assert_eq!(
        files_in(dir.path()),
        vec![
            "B.backup-20200101-000000-migration.kuducash",
            "B.backup-20261205-100002-migration.kuducash",
            "B.backup-20261205-100003-migration.kuducash",
            "B.kuducash",
        ]
    );
    assert_eq!(fs::read(&foreign).unwrap(), b"not mine");
}

#[test]
fn another_books_backup_with_a_matching_name_is_not_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let other_dir = tempfile::tempdir().unwrap();
    new_book(other_dir.path(), "B").close().unwrap();
    let impostor = dir
        .path()
        .join("B.backup-20200101-000000-migration.kuducash");
    fs::copy(book_path(other_dir.path(), "B"), &impostor).unwrap();
    let book = new_book(dir.path(), "B");
    let clock = SteppingClock::starting_at(ts("2026-12-05T10:00:00Z"));
    for _ in 0..3 {
        book.backup(BackupReason::Migration, &clock).unwrap();
    }
    book.close().unwrap();
    assert!(impostor.exists());
    assert_eq!(files_in(dir.path()).len(), 4); // impostor, two backups, the book
}

#[test]
fn a_backup_never_overwrites_an_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    book.backup(BackupReason::Migration, &clock()).unwrap();
    let err = book.backup(BackupReason::Migration, &clock()).unwrap_err();
    assert_eq!(err.code(), "storage.already_exists");
    book.close().unwrap();
    assert_eq!(files_in(dir.path()).len(), 2);
}

#[cfg(unix)]
#[test]
fn nfr_security_ac22_backup_is_0600() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let backup = book.backup(BackupReason::Migration, &clock()).unwrap();
    assert_eq!(
        fs::metadata(backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn damaged_report_names_the_latest_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    let book = new_book(dir.path(), "B");
    let clock = SteppingClock::starting_at(ts("2026-12-05T10:00:00Z"));
    book.backup(BackupReason::Migration, &clock).unwrap();
    let latest = book.backup(BackupReason::Migration, &clock).unwrap();
    book.close().unwrap();
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute("UPDATE book_meta SET clean_close = 0", [])
            .unwrap();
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
    match open_book(&path, None).unwrap() {
        OpenOutcome::Damaged(report) => assert_eq!(report.latest_backup, Some(latest)),
        other => panic!("expected Damaged, got {}", outcome_name(&other)),
    }
}

#[test]
fn retention_never_deletes_the_backup_it_just_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    book.backup(
        BackupReason::Migration,
        &FixedClock(ts("2026-12-05T10:00:00Z")),
    )
    .unwrap();
    book.backup(
        BackupReason::Migration,
        &FixedClock(ts("2026-12-06T10:00:00Z")),
    )
    .unwrap();
    // The clock went backwards: the new backup has the oldest name.
    let newest = book
        .backup(
            BackupReason::Migration,
            &FixedClock(ts("2026-01-01T10:00:00Z")),
        )
        .unwrap();
    assert!(newest.exists(), "the backup just written was deleted");
    book.close().unwrap();
    assert_eq!(files_in(dir.path()).len(), 3); // the new backup, one older, the book
}
