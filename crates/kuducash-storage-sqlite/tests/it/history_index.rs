//! The index of the accounts each history entry touched (FEAT-HISTORY 8; DOM-DATA-MODEL 3).

use crate::common;

use common::*;
use jiff::civil::date;
use kuducash_app::history::{Change, EntityState, HistoryKind, NewEntry, Seq, Summary};
use kuducash_app::ports::StoreWrite;
use kuducash_app::{IdSource, Origin, RandomIds};
use kuducash_domain::account::{Account, AccountClass, AccountName};
use kuducash_domain::ids::{AccountId, SplitId, TransactionId};
use kuducash_domain::transaction::{ReconcileState, Split, Transaction};
use kuducash_storage_sqlite::Book;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn aid(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

fn entry() -> NewEntry {
    let now = clock().0;
    NewEntry {
        id: RandomIds.new_uuid(now).unwrap(),
        recorded_at: now,
        kind: HistoryKind::Command,
        command: "test".into(),
        origin: Origin::Desktop,
        summary: Summary::new("history.test"),
        target: None,
        details: None,
    }
}

fn record(book: &Book, changes: &[Change]) -> Seq {
    book.write_with(|w| w.record(&entry(), changes)).unwrap()
}

fn account(book: &Book, n: u128, name: &str) -> Account {
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    Account::new(
        aid(n),
        AccountName::parse(name).unwrap(),
        AccountClass::Asset,
        None,
        &eur,
        None,
    )
    .unwrap()
}

fn transaction(book: &Book, from: AccountId, to: AccountId, state: ReconcileState) -> Transaction {
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    let split = |n: u128, account, value| Split {
        id: SplitId::from_uuid(Uuid::from_u128(500 + n)),
        account,
        value,
        amount: value,
        memo: String::new(),
        action: None,
        reconcile: state,
        bank_ref: None,
    };
    Transaction {
        id: TransactionId::from_uuid(Uuid::from_u128(900)),
        currency: eur.id(),
        post_date: date(2026, 11, 28),
        entered_at: clock().0,
        number: None,
        description: "REWE Markt".into(),
        notes: None,
        splits: vec![split(1, from, dec!(-42.50)), split(2, to, dec!(42.50))],
        void: None,
    }
}

fn index(book: &Book, seq: Seq) -> Vec<(AccountId, bool)> {
    book.history_accounts_for_tests(seq).unwrap()
}

#[test]
fn account_change_records_its_account() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let seq = record(
        &book,
        &[Change::create(EntityState::Account(account(
            &book, 1, "Checking",
        )))],
    );
    assert_eq!(index(&book, seq), vec![(aid(1), false)]);
}

#[test]
fn create_transaction_records_its_accounts() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    record(
        &book,
        &[
            Change::create(EntityState::Account(account(&book, 1, "Checking"))),
            Change::create(EntityState::Account(account(&book, 2, "Savings"))),
        ],
    );
    let reconciled = ReconcileState::Reconciled {
        on: date(2026, 11, 30),
    };
    let t = transaction(&book, aid(1), aid(2), reconciled);
    let seq = record(&book, &[Change::create(EntityState::Transaction(t))]);
    assert_eq!(index(&book, seq), vec![(aid(1), true), (aid(2), true)]);
}

#[test]
fn compaction_removes_index_rows() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let old = record(
        &book,
        &[Change::create(EntityState::Account(account(
            &book, 1, "Checking",
        )))],
    );
    let keep = record(&book, &[]);
    let cutoff: jiff::Timestamp = "2999-01-01T00:00:00Z".parse().unwrap();
    book.write_with(|w| w.compact_before(cutoff, keep)).unwrap();
    assert!(index(&book, old).is_empty());
}

#[test]
fn index_has_no_foreign_key_to_account() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let state = EntityState::Account(account(&book, 1, "Checking"));
    let created = record(&book, &[Change::create(state.clone())]);
    let deleted = record(&book, &[Change::delete(state)]);
    assert_eq!(index(&book, created), vec![(aid(1), false)]);
    assert_eq!(index(&book, deleted), vec![(aid(1), false)]);
}
