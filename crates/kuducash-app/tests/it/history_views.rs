//! One entry's changes and one item's history (FEAT-HISTORY 4, 5 and 8.3).

use crate::common;

use common::*;
use kuducash_app::history::{ChangeCount, EntityRef, EntityState, EntityType};
use kuducash_app::ports::BookStore;
use kuducash_app::queries::sidebar::SignMode;
use kuducash_app::session::TransactionDraft;
use kuducash_app::{AppError, Origin};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_domain::transaction::ReconcileState;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn rewe(f: &Fixture, amount: Decimal) -> TransactionDraft {
    draft(
        f.eur,
        d(2026, 2, 28),
        "REWE Markt",
        &[
            (f.groceries, amount, amount),
            (f.checking, -amount, -amount),
        ],
    )
}

fn create(f: &Fixture, t: TransactionDraft) -> TransactionId {
    f.session
        .create_transaction(Origin::Desktop, t)
        .unwrap()
        .value
        .id
}

/// Changes the amount of `id`, keeping its split ids.
fn change_amount(f: &Fixture, id: TransactionId, amount: Decimal) {
    let old = BookStore::read(f.book(), |r| r.transaction(id))
        .unwrap()
        .unwrap();
    let mut edit = rewe(f, amount);
    for (s, o) in edit.splits.iter_mut().zip(&old.splits) {
        s.id = Some(o.id);
    }
    f.session
        .update_transaction(Origin::Desktop, id, edit)
        .unwrap();
}

/// A EUR category under no parent, inserted directly.
fn category(f: &Fixture, n: u128, name: &str) -> AccountId {
    let id = AccountId::from_uuid(Uuid::from_u128(n));
    let eur = BookStore::read(f.book(), |r| r.commodities())
        .unwrap()
        .into_iter()
        .find(|c| c.id() == f.eur)
        .unwrap();
    let account = Account::new(
        id,
        AccountName::parse(name).unwrap(),
        AccountClass::Expense,
        Some(AccountKind::Category),
        &eur,
        None,
    )
    .unwrap();
    f.book().write(|w| w.insert_account(&account)).unwrap();
    id
}

fn shown(
    lines: &[kuducash_app::history::ShownLine],
    f: &Fixture,
    account: AccountId,
    t: &EntityState,
) -> Decimal {
    let EntityState::Transaction(t) = t else {
        panic!("not a transaction")
    };
    let split = t.splits.iter().find(|s| s.account == account).unwrap().id;
    let _ = f;
    lines.iter().find(|l| l.split == split).unwrap().amount
}

#[test]
fn feat_history_ac2_item_history_newest_first() {
    let f = Fixture::new();
    let id = create(&f, rewe(&f, dec!(42.50)));
    change_amount(&f, id, dec!(45.00));
    let h = f
        .session
        .history_item(&EntityRef::Transaction(id), None, 500, SignMode::Plain)
        .unwrap();
    assert_eq!(h.entries.len(), 2);
    assert_eq!(h.entries[0].row.summary.key, "history.update_transaction");
    assert_eq!(h.entries[1].row.summary.key, "history.create_transaction");
    assert!(h.complete);
    assert!(!h.more);
    assert_eq!(h.deleted_at, None);
    let change = &h.entries[0].changes[0];
    let before = change.change.before.as_ref().unwrap();
    let after = change.change.after.as_ref().unwrap();
    assert_eq!(
        shown(&change.before_shown, &f, f.checking, before),
        dec!(-42.50)
    );
    assert_eq!(
        shown(&change.after_shown, &f, f.checking, after),
        dec!(-45.00)
    );
    assert_eq!(
        shown(&change.before_shown, &f, f.groceries, before),
        dec!(42.50)
    );
    assert_eq!(
        shown(&change.after_shown, &f, f.groceries, after),
        dec!(45.00)
    );
}

#[test]
fn shown_lines_negate_income_in_plain_only() {
    let f = Fixture::new();
    let id = create(
        &f,
        draft(
            f.eur,
            d(2026, 2, 27),
            "Salary",
            &[
                (f.checking, dec!(2400.00), dec!(2400.00)),
                (f.salary, dec!(-2400.00), dec!(-2400.00)),
            ],
        ),
    );
    let view = |sign| {
        let h = f
            .session
            .history_item(&EntityRef::Transaction(id), None, 500, sign)
            .unwrap();
        h.entries[0].changes[0].clone()
    };
    let plain = view(SignMode::Plain);
    let after = plain.change.after.clone().unwrap();
    assert!(plain.before_shown.is_empty());
    assert_eq!(
        shown(&plain.after_shown, &f, f.salary, &after),
        dec!(2400.00)
    );
    assert_eq!(
        shown(&plain.after_shown, &f, f.checking, &after),
        dec!(2400.00)
    );
    let expert = view(SignMode::Expert);
    assert_eq!(
        shown(&expert.after_shown, &f, f.salary, &after),
        dec!(-2400.00)
    );
}

#[test]
fn feat_history_ac3_deleted_item() {
    let f = Fixture::new();
    let id = create(&f, rewe(&f, dec!(42.50)));
    change_amount(&f, id, dec!(45.00));
    f.session
        .void_transaction(Origin::Desktop, id, "Duplicate")
        .unwrap();
    f.clock.set("2026-03-05T09:00:00Z");
    let deletion = f
        .session
        .delete_transaction(Origin::Desktop, id)
        .unwrap()
        .seq;
    let h = f
        .session
        .history_item(&EntityRef::Transaction(id), None, 500, SignMode::Plain)
        .unwrap();
    assert_eq!(h.entries.len(), 4);
    assert_eq!(h.entries[0].row.seq, deletion);
    assert_eq!(h.deleted_at, Some(h.entries[0].row.recorded_at));
    match &h.state {
        EntityState::Transaction(t) => {
            assert_eq!(t.description, "REWE Markt");
            assert!(t.void.is_some());
        }
        other => panic!("{other:?}"),
    }
    assert!(h.complete);
}

#[test]
fn feat_history_ac9_deleted_reference() {
    let f = Fixture::new();
    let coffee = category(&f, 80, "Coffee");
    let eating_out = category(&f, 81, "Eating out");
    let id = create(
        &f,
        draft(
            f.eur,
            d(2026, 2, 26),
            "Café",
            &[
                (coffee, dec!(3.20), dec!(3.20)),
                (f.checking, dec!(-3.20), dec!(-3.20)),
            ],
        ),
    );
    f.session
        .delete_account_moving(Origin::Desktop, coffee, Some(eating_out), None)
        .unwrap();
    let h = f
        .session
        .history_item(&EntityRef::Transaction(id), None, 500, SignMode::Plain)
        .unwrap();
    assert_eq!(h.deleted.len(), 1);
    let gone = &h.deleted[0];
    assert_eq!(gone.entity, EntityRef::Account(coffee));
    assert_eq!(gone.name, "Coffee");
    // Its last recorded state, for its currency and direction labels.
    let account = gone
        .account
        .as_ref()
        .expect("the deleted account's last state");
    assert_eq!(account.id, coffee);
    assert_eq!(account.commodity, f.eur);
}

#[test]
fn feat_history_ac10_derived_price() {
    let f = Fixture::new();
    let t = draft(
        f.eur,
        d(2026, 2, 20),
        "Transfer",
        &[
            (f.savings_us, dec!(920.00), dec!(1000.00)),
            (f.checking, dec!(-920.00), dec!(-920.00)),
        ],
    );
    let committed = f.session.create_transaction(Origin::Desktop, t).unwrap();
    let page = f
        .session
        .history_entry_changes(committed.seq, 0, 100, SignMode::Plain)
        .unwrap();
    assert_eq!(page.total, 2);
    let price = page
        .changes
        .iter()
        .find(|c| matches!(c.change.entity, EntityRef::Price(_)))
        .unwrap();
    assert_eq!(price.derived_from, Some(committed.value.id));
    let txn = page
        .changes
        .iter()
        .find(|c| matches!(c.change.entity, EntityRef::Transaction(_)))
        .unwrap();
    assert_eq!(txn.derived_from, None);
}

fn import(f: &Fixture, n: usize) -> kuducash_app::history::Seq {
    let drafts = (0..n).map(|_| rewe(f, dec!(1.00))).collect();
    f.session
        .create_transactions(Origin::Import("bank".into()), drafts)
        .unwrap()
        .seq
}

#[test]
fn feat_history_ac11_changes_paged() {
    let f = Fixture::new();
    let seq = import(&f, 2000);
    let header = f.session.history_entry(seq).unwrap();
    assert_eq!(header.row.change_count, 2000);
    assert_eq!(
        header.counts,
        vec![ChangeCount {
            entity: EntityType::Transaction,
            added: 2000,
            changed: 0,
            removed: 0
        }]
    );
    let page = f
        .session
        .history_entry_changes(seq, 0, 100, SignMode::Plain)
        .unwrap();
    assert_eq!(page.total, 2000);
    assert_eq!(page.offset, 0);
    assert_eq!(page.changes.len(), 100);
    let last = f
        .session
        .history_entry_changes(seq, 1950, 100, SignMode::Plain)
        .unwrap();
    assert_eq!(last.changes.len(), 50);
    let err = f
        .session
        .history_entry_changes(seq, 0, 101, SignMode::Plain)
        .unwrap_err();
    assert_eq!(err.code(), "app.page_size");
}

#[test]
fn history_item_loads_only_the_items_changes() {
    let f = Fixture::new();
    let seq = import(&f, 2000);
    let first = f
        .session
        .history_entry_changes(seq, 0, 1, SignMode::Plain)
        .unwrap()
        .changes[0]
        .change
        .entity;
    let h = f
        .session
        .history_item(&first, None, 500, SignMode::Plain)
        .unwrap();
    assert_eq!(h.entries[0].row.change_count, 2000);
    assert_eq!(h.entries[0].changes.len(), 1);
}

#[test]
fn feat_history_ac16_not_found_and_incomplete() {
    let f = Fixture::new();
    let unknown = EntityRef::Transaction(TransactionId::from_uuid(Uuid::from_u128(4242)));
    let err = f
        .session
        .history_item(&unknown, None, 500, SignMode::Plain)
        .unwrap_err();
    assert_eq!(err.code(), "app.not_found");

    // A deleted transaction whose entries were all removed, and an account whose creation was.
    let id = create(&f, rewe(&f, dec!(1.00)));
    f.session.delete_transaction(Origin::Desktop, id).unwrap();
    f.session
        .rename_account(
            Origin::Desktop,
            f.checking,
            AccountName::parse("Giro").unwrap(),
        )
        .unwrap();
    f.clock.set("2026-03-10T08:00:00Z");
    f.session
        .compact_history(Origin::Desktop, d(2026, 3, 10), utc(d(2026, 3, 10)))
        .unwrap();
    let err = f
        .session
        .history_item(&EntityRef::Transaction(id), None, 500, SignMode::Plain)
        .unwrap_err();
    assert_eq!(err.code(), "app.not_found");
    let h = f
        .session
        .history_item(&EntityRef::Account(f.checking), None, 500, SignMode::Plain)
        .unwrap();
    assert!(h.entries.is_empty());
    assert!(!h.complete);
    assert!(matches!(h.state, EntityState::Account(_)));
}

#[test]
fn feat_history_ac21_unknown_seq() {
    let f = Fixture::new();
    let err = f.session.history_entry(999_999).unwrap_err();
    assert!(matches!(err, AppError::EntryNotFound));
    assert_eq!(err.code(), "app.not_found");
    let err = f
        .session
        .history_entry_changes(999_999, 0, 10, SignMode::Plain)
        .unwrap_err();
    assert_eq!(err.code(), "app.not_found");
}

#[test]
fn undo_entry_reports_its_target() {
    let f = Fixture::new();
    create(&f, rewe(&f, dec!(1.00)));
    let undo = f.session.undo(Origin::Desktop).unwrap().seq;
    assert!(f.session.history_entry(undo).unwrap().target_exists);
    // Compacting the target away keeps the undo entry when it is newer than the cutoff.
    f.clock.set("2026-03-10T08:00:00Z");
    let fresh = {
        f.session.redo(Origin::Desktop).unwrap();
        f.session.undo(Origin::Desktop).unwrap().seq
    };
    f.session
        .compact_history(Origin::Desktop, d(2026, 3, 10), utc(d(2026, 3, 10)))
        .unwrap();
    assert!(!f.session.history_entry(fresh).unwrap().target_exists);
}

#[test]
fn reconciled_states_survive_in_item_history() {
    // The item view shows lines with their states; a reconciled split keeps its state.
    let f = Fixture::new();
    let mut t = rewe(&f, dec!(5.00));
    t.splits[1].reconcile = ReconcileState::Reconciled { on: d(2026, 2, 28) };
    let id = create(&f, t);
    let h = f
        .session
        .history_item(&EntityRef::Transaction(id), None, 500, SignMode::Expert)
        .unwrap();
    match h.entries[0].changes[0].change.after.as_ref().unwrap() {
        EntityState::Transaction(t) => assert!(matches!(
            t.splits[1].reconcile,
            ReconcileState::Reconciled { .. }
        )),
        other => panic!("{other:?}"),
    }
}
