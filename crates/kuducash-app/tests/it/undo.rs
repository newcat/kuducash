use crate::common;

use std::sync::Arc;

use common::*;
use kuducash_app::history::HistoryKind;
use kuducash_app::session::TransactionDraft;
use kuducash_app::{AppError, Origin};
use kuducash_domain::transaction::Transaction;
use rust_decimal_macros::dec;

fn payment(f: &Fixture, description: &str, amount: rust_decimal::Decimal) -> TransactionDraft {
    draft(
        f.eur,
        d(2026, 3, 1),
        description,
        &[
            (f.groceries, amount, amount),
            (f.checking, -amount, -amount),
        ],
    )
}

fn create(f: &Fixture, description: &str) -> Transaction {
    f.session
        .create_transaction(Origin::Desktop, payment(f, description, dec!(1.00)))
        .unwrap()
        .value
}

fn undone_description(f: &Fixture) -> String {
    f.session.undo(Origin::Desktop).unwrap().value.params["description"].clone()
}

fn exists(f: &Fixture, t: &Transaction) -> Option<Transaction> {
    f.book().read(|r| r.transaction(t.id)).unwrap()
}

#[test]
fn dom_history_ac1_undo_removes_and_redo_restores_with_the_same_ids() {
    let f = Fixture::new();
    let t = create(&f, "A");
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(exists(&f, &t), None);
    f.session.redo(Origin::Desktop).unwrap();
    assert_eq!(exists(&f, &t), Some(t));
}

#[test]
fn dom_history_ac2_undoing_an_edit_restores_the_transaction_and_its_price() {
    let f = Fixture::new();
    let transfer = |eur: rust_decimal::Decimal| {
        draft(
            f.eur,
            d(2026, 3, 1),
            "Transfer",
            &[(f.checking, -eur, -eur), (f.savings_us, eur, dec!(1000.00))],
        )
    };
    let t = f
        .session
        .create_transaction(Origin::Desktop, transfer(dec!(920.00)))
        .unwrap()
        .value;
    let price = f.prices_for(t.id).remove(0);
    let mut edit = transfer(dec!(930.00));
    for (s, old) in edit.splits.iter_mut().zip(&t.splits) {
        s.id = Some(old.id);
    }
    f.session
        .update_transaction(Origin::Desktop, t.id, edit)
        .unwrap();
    assert_eq!(f.prices_for(t.id)[0].value, dec!(0.93));
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(exists(&f, &t), Some(t.clone()));
    assert_eq!(exists(&f, &t).unwrap().splits[0].value, dec!(-920.00));
    assert_eq!(f.prices_for(t.id), vec![price.clone()]);
    assert_eq!(price.value, dec!(0.92));
}

#[test]
fn dom_history_ac3_undo_works_after_reopening() {
    let f = Fixture::new();
    let t = create(&f, "A");
    f.session.delete_transaction(Origin::Desktop, t.id).unwrap();
    let f = f.reopen();
    assert_eq!(exists(&f, &t), None);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(exists(&f, &t), Some(t));
}

#[test]
fn dom_history_ac4_a_new_command_clears_redo() {
    let f = Fixture::new();
    create(&f, "A");
    create(&f, "B");
    create(&f, "C");
    assert_eq!(undone_description(&f), "C");
    assert_eq!(undone_description(&f), "B");
    create(&f, "D");
    let err = f.session.redo(Origin::Desktop).unwrap_err();
    assert_eq!(err.code(), "app.nothing_to_redo");
    assert_eq!(undone_description(&f), "D");
    assert_eq!(undone_description(&f), "A");
    assert_eq!(
        f.session.undo(Origin::Desktop).unwrap_err().code(),
        "app.nothing_to_undo"
    );
}

#[test]
fn dom_history_ac6_the_undo_entry_targets_the_command() {
    let f = Fixture::new();
    let n = f.history_count();
    let c = f
        .session
        .create_transaction(Origin::Desktop, payment(&f, "A", dec!(1.00)))
        .unwrap();
    let u = f.session.undo(Origin::Web).unwrap();
    assert_eq!(f.history_count(), n + 2);
    let e = f.entry(u.seq);
    assert_eq!(e.kind, HistoryKind::Undo);
    assert_eq!(e.command, "undo");
    assert_eq!(e.origin, Origin::Web);
    assert_eq!(e.target, Some(c.seq));
    assert_eq!(e.summary.key, "history.undo");
    assert_eq!(e.summary.params["target_key"], "history.create_transaction");
    let r = f.session.redo(Origin::Desktop).unwrap();
    let e = f.entry(r.seq);
    assert_eq!((e.kind, e.target), (HistoryKind::Redo, Some(c.seq)));
}

#[test]
fn dom_history_ac8_peek_undo_shows_the_summary_and_changes_nothing() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(Origin::Desktop, payment(&f, "REWE", dec!(42.50)))
        .unwrap()
        .value;
    let del = f.session.delete_transaction(Origin::Desktop, t.id).unwrap();
    let n = f.history_count();
    let p = f.session.peek_undo().unwrap().unwrap();
    assert_eq!(p.seq, del.seq);
    assert_eq!(p.command, "delete_transaction");
    assert_eq!(p.summary.key, "history.delete_transaction");
    assert_eq!(p.summary.params["description"], "REWE");
    assert_eq!(p.summary.params["amount"], "42.50");
    assert_eq!(p.summary.params["commodity"], f.eur.to_string());
    assert_eq!(p.summary.params["date"], "2026-03-01");
    assert_eq!(f.history_count(), n);
    assert_eq!(exists(&f, &t), None);
    assert_eq!(f.session.peek_redo().unwrap(), None);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(f.session.peek_redo().unwrap().unwrap().seq, del.seq);
}

fn bulk(f: &Fixture, n: usize) -> Vec<TransactionDraft> {
    (0..n).map(|_| payment(f, "Import", dec!(1.00))).collect()
}

fn files(f: &Fixture) -> Vec<String> {
    std::fs::read_dir(f.dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn dom_history_ac9_bulk_undo_writes_a_backup_first() {
    let f = Fixture::new();
    let created = f
        .session
        .create_transactions(Origin::Import("csv".into()), bulk(&f, 2000))
        .unwrap()
        .value;
    assert!(!files(&f).iter().any(|n| n.ends_with("-bulk-undo.kuducash")));
    f.session.undo(Origin::Desktop).unwrap();
    assert!(files(&f).iter().any(|n| n.ends_with("-bulk-undo.kuducash")));
    assert!(created.iter().all(|t| exists(&f, t).is_none()));
}

#[test]
fn a_small_undo_writes_no_backup() {
    let f = Fixture::new();
    f.session
        .create_transactions(Origin::Import("csv".into()), bulk(&f, 1000))
        .unwrap();
    f.session.undo(Origin::Desktop).unwrap();
    assert!(!files(&f).iter().any(|n| n.contains(".backup-")));
}

#[cfg(unix)]
#[test]
fn a_failed_bulk_undo_backup_leaves_everything_unchanged() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let created = f
        .session
        .create_transactions(Origin::Import("csv".into()), bulk(&f, 1001))
        .unwrap()
        .value;
    let n = f.history_count();
    let folder = f.dir.path().to_owned();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o500)).unwrap();
    let result = f.session.undo(Origin::Desktop);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(result.is_err());
    assert_eq!(f.history_count(), n);
    assert!(created.iter().all(|t| exists(&f, t).is_some()));
}

#[test]
fn dom_history_ac12_seq_order_survives_a_clock_going_backwards() {
    let f = Fixture::new();
    f.clock.set("2026-03-01T10:00:00Z");
    create(&f, "A");
    f.clock.set("2026-03-01T09:00:00Z");
    create(&f, "B");
    assert_eq!(undone_description(&f), "B");
}

#[test]
fn dom_history_ac15_two_handles_share_one_history() {
    let f = Fixture::new();
    let shared = Arc::new(f);
    let tab1 = shared.clone();
    let tab2 = shared.clone();
    let t = create(&tab1, "From tab 1");
    tab2.session.undo(Origin::Web).unwrap();
    assert_eq!(exists(&shared, &t), None);
}

#[test]
fn dom_transaction_ac14_undoing_a_delete_restores_ids_and_entered_at() {
    let f = Fixture::new();
    let t = create(&f, "A");
    f.session.delete_transaction(Origin::Desktop, t.id).unwrap();
    f.session.undo(Origin::Desktop).unwrap();
    let back = exists(&f, &t).unwrap();
    assert_eq!(back.entered_at, t.entered_at);
    assert_eq!(
        back.splits.iter().map(|s| s.id).collect::<Vec<_>>(),
        t.splits.iter().map(|s| s.id).collect::<Vec<_>>()
    );
    assert_eq!(back, t);
}

#[test]
fn dom_price_ac1_undoing_a_delete_restores_the_price() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 1),
                "Transfer",
                &[
                    (f.checking, dec!(-920.00), dec!(-920.00)),
                    (f.savings_us, dec!(920.00), dec!(1000.00)),
                ],
            ),
        )
        .unwrap()
        .value;
    let price = f.prices_for(t.id);
    f.session.delete_transaction(Origin::Desktop, t.id).unwrap();
    assert!(f.prices_for(t.id).is_empty());
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(f.prices_for(t.id), price);
    assert_eq!(price[0].value, dec!(0.92));
}

#[test]
fn undo_is_refused_when_the_book_differs_from_the_history() {
    let f = Fixture::new();
    let t = create(&f, "A");
    f.book()
        .execute_for_tests("UPDATE txn SET description = 'x'")
        .unwrap();
    let n = f.history_count();
    let err = f.session.undo(Origin::Desktop).unwrap_err();
    assert!(matches!(err, AppError::HistoryMismatch));
    assert_eq!(err.code(), "app.history_mismatch");
    assert_eq!(exists(&f, &t).unwrap().description, "x");
    assert_eq!(f.history_count(), n);
}

#[test]
fn a_new_book_has_nothing_to_undo() {
    let f = Fixture::new();
    assert_eq!(f.session.peek_undo().unwrap(), None);
    assert_eq!(
        f.session.undo(Origin::Desktop).unwrap_err().code(),
        "app.nothing_to_undo"
    );
}
