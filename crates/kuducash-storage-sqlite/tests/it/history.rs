use crate::common;

use common::*;
use kuducash_app::history::{
    Change, EntityRef, EntityState, HistoryEntry, HistoryKind, NewEntry, Seq, Summary,
};
use kuducash_app::ports::{StoreRead, StoreWrite};
use kuducash_app::{AppError, IdSource, Origin, RandomIds};
use kuducash_domain::account::{Account, AccountClass, AccountName};
use kuducash_domain::ids::AccountId;
use kuducash_storage_sqlite::Book;
use uuid::Uuid;

fn entry(kind: HistoryKind, target: Option<Seq>) -> NewEntry {
    let now = clock().0;
    NewEntry {
        id: RandomIds.new_uuid(now).unwrap(),
        recorded_at: now,
        kind,
        command: "test".into(),
        origin: Origin::Desktop,
        summary: Summary::new("history.test").with("n", "1"),
        target,
        details: None,
    }
}

fn checking_state(book: &Book) -> EntityState {
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    EntityState::Account(
        Account::new(
            AccountId::from_uuid(Uuid::from_u128(1)),
            AccountName::parse("Checking").unwrap(),
            AccountClass::Asset,
            None,
            &eur,
            None,
        )
        .unwrap(),
    )
}

fn record(book: &Book, kind: HistoryKind, target: Option<Seq>) -> Seq {
    book.write_with(|w| w.record(&entry(kind, target), &[]))
        .unwrap()
}

fn targets(book: &Book) -> (Option<Seq>, Option<Seq>) {
    book.read_with(|r| -> Result<_, AppError> { Ok((r.undo_target()?, r.redo_target()?)) })
        .unwrap()
}

#[test]
fn record_applies_the_changes_and_appends_one_entry() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let state = checking_state(&book);
    let seq = book
        .write_with(|w| {
            w.record(
                &entry(HistoryKind::Command, None),
                &[Change::create(state.clone())],
            )
        })
        .unwrap();
    assert!(
        book.read(|r| r.accounts())
            .unwrap()
            .iter()
            .any(|a| a.name.as_str() == "Checking")
    );
    let e: HistoryEntry = book
        .read_with(|r| StoreRead::history_entry(r, seq))
        .unwrap()
        .unwrap();
    assert_eq!(e.kind, HistoryKind::Command);
    assert_eq!(e.summary, Summary::new("history.test").with("n", "1"));
    assert_eq!(e.changes, vec![Change::create(state.clone())]);
    let found = book
        .read_with(|r| r.entity_state(&state.entity_ref()))
        .unwrap();
    assert_eq!(found, Some(state));
}

#[test]
fn a_failed_write_keeps_neither_the_change_nor_the_entry() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let state = checking_state(&book);
    let before = book.history_count_for_tests().unwrap();
    let r: Result<(), AppError> = book.write_with(|w| {
        w.record(&entry(HistoryKind::Command, None), &[Change::create(state)])?;
        Err(AppError::RandomSource)
    });
    assert!(r.is_err());
    assert_eq!(book.history_count_for_tests().unwrap(), before);
    assert!(book.read(|r| r.accounts()).unwrap().is_empty());
}

#[test]
fn undo_and_redo_targets_follow_dom_history_rule_6() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    assert_eq!(targets(&book), (None, None));
    let a = record(&book, HistoryKind::Command, None);
    let b = record(&book, HistoryKind::Command, None);
    let c = record(&book, HistoryKind::Command, None);
    assert_eq!(targets(&book), (Some(c), None));
    record(&book, HistoryKind::Undo, Some(c));
    record(&book, HistoryKind::Audit, None);
    record(&book, HistoryKind::Undo, Some(b));
    assert_eq!(targets(&book), (Some(a), Some(b)));
    record(&book, HistoryKind::Redo, Some(b));
    assert_eq!(targets(&book), (Some(b), Some(c)));
    let d = record(&book, HistoryKind::Command, None);
    assert_eq!(targets(&book), (Some(d), None));
}

#[test]
fn an_entry_undone_again_after_a_redo_can_be_redone() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let a = record(&book, HistoryKind::Command, None);
    record(&book, HistoryKind::Undo, Some(a));
    record(&book, HistoryKind::Redo, Some(a));
    record(&book, HistoryKind::Undo, Some(a));
    assert_eq!(targets(&book), (None, Some(a)));
}

#[test]
fn a_new_book_has_one_audit_entry_for_its_creation() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    assert_eq!(book.history_count_for_tests().unwrap(), 1);
    let e = book
        .read_with(|r| StoreRead::history_entry(r, 1))
        .unwrap()
        .unwrap();
    assert_eq!(e.kind, HistoryKind::Audit);
    assert_eq!(e.command, "create_book");
    assert_eq!(e.origin, Origin::Desktop);
    assert_eq!(
        e.summary,
        Summary::new("history.create_book").with("name", "B")
    );
    assert!(e.changes.is_empty());
    assert_eq!(targets(&book), (None, None));
}

#[test]
fn the_raw_states_are_canonical_json() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let state = checking_state(&book);
    let seq = book
        .write_with(|w| w.record(&entry(HistoryKind::Command, None), &[Change::create(state)]))
        .unwrap();
    let rows = book.history_change_json_for_tests(seq).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, None);
    assert!(rows[0].1.as_deref().unwrap().starts_with(
        r#"{"id":"00000000-0000-0000-0000-000000000001","parent_id":null,"name":"Checking""#
    ));
    let _ = EntityRef::BookMeta;
}
