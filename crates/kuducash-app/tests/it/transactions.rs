use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::history::EntityRef;
use kuducash_app::session::TransactionDraft;
use kuducash_domain::price::PriceSource;
use kuducash_domain::transaction::ReconcileState;
use rust_decimal_macros::dec;

fn transfer(f: &Fixture, eur: rust_decimal::Decimal) -> TransactionDraft {
    draft(
        f.eur,
        d(2026, 3, 1),
        "Transfer",
        &[(f.checking, -eur, -eur), (f.savings_us, eur, dec!(1000.00))],
    )
}

fn rewe(f: &Fixture) -> TransactionDraft {
    draft(
        f.eur,
        d(2026, 3, 1),
        "REWE",
        &[
            (f.groceries, dec!(42.50), dec!(42.50)),
            (f.checking, dec!(-42.50), dec!(-42.50)),
        ],
    )
}

#[test]
fn dom_transaction_ac5_currency_transfer_records_a_transaction_price() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(Origin::Desktop, transfer(&f, dec!(920.00)))
        .unwrap()
        .value;
    assert_eq!(f.own_balance(f.savings_us), dec!(1000.00));
    let prices = f.prices_for(t.id);
    assert_eq!(prices.len(), 1);
    assert_eq!(
        (prices[0].commodity, prices[0].currency, prices[0].value),
        (f.usd, f.eur, dec!(0.92))
    );
    assert_eq!(prices[0].source, PriceSource::Transaction);
    assert_eq!(prices[0].date, d(2026, 3, 1));
    assert_eq!(prices[0].transaction, Some(t.id));
}

#[test]
fn dom_transaction_ac6_share_purchase_records_a_price_of_200() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 1),
                "Buy ACME",
                &[
                    (f.acme_shares, dec!(1000.00), dec!(5.0000)),
                    (f.checking, dec!(-1000.00), dec!(-1000.00)),
                ],
            ),
        )
        .unwrap()
        .value;
    assert_eq!(f.own_balance(f.acme_shares), dec!(5.0000));
    let prices = f.prices_for(t.id);
    assert_eq!(prices.len(), 1);
    assert_eq!((prices[0].commodity, prices[0].value), (f.acme, dec!(200)));
}

#[test]
fn dom_price_ac1_deleting_the_transaction_removes_its_price() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(Origin::Desktop, transfer(&f, dec!(920.00)))
        .unwrap()
        .value;
    assert_eq!(f.prices_for(t.id).len(), 1);
    f.session.delete_transaction(Origin::Desktop, t.id).unwrap();
    assert!(f.prices_for(t.id).is_empty());
    assert!(f.book().read(|r| r.transaction(t.id)).unwrap().is_none());
}

#[test]
fn dom_price_ac15_void_removes_the_price_and_unvoid_restores_it() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(Origin::Desktop, transfer(&f, dec!(920.00)))
        .unwrap()
        .value;
    let voided = f
        .session
        .void_transaction(Origin::Desktop, t.id, "Entered twice")
        .unwrap()
        .value;
    assert!(voided.void.is_some());
    assert!(f.prices_for(t.id).is_empty());
    assert_eq!(f.own_balance(f.savings_us), dec!(0));
    f.session.unvoid_transaction(Origin::Desktop, t.id).unwrap();
    let prices = f.prices_for(t.id);
    assert_eq!(prices.len(), 1);
    assert_eq!(prices[0].value, dec!(0.92));
    assert_eq!(f.own_balance(f.savings_us), dec!(1000.00));
}

#[test]
fn editing_the_transfer_updates_its_price_in_place() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(Origin::Desktop, transfer(&f, dec!(920.00)))
        .unwrap()
        .value;
    let before = f.prices_for(t.id).remove(0);
    let mut edit = transfer(&f, dec!(930.00));
    for (s, old) in edit.splits.iter_mut().zip(&t.splits) {
        s.id = Some(old.id);
    }
    let e = f
        .session
        .update_transaction(Origin::Desktop, t.id, edit)
        .unwrap()
        .value;
    assert_eq!(e.transaction.entered_at, t.entered_at);
    assert_eq!(e.transaction.splits[0].id, t.splits[0].id);
    let after = f.prices_for(t.id).remove(0);
    assert_eq!(after.id, before.id);
    assert_eq!(after.value, dec!(0.93));
}

#[test]
fn dom_history_ac5_a_failed_command_records_nothing() {
    let f = Fixture::new();
    let n = f.history_count();
    let unbalanced = draft(
        f.eur,
        d(2026, 3, 1),
        "Oops",
        &[
            (f.groceries, dec!(42.50), dec!(42.50)),
            (f.checking, dec!(-40.00), dec!(-40.00)),
        ],
    );
    let err = f
        .session
        .create_transaction(Origin::Desktop, unbalanced)
        .unwrap_err();
    assert_eq!(err.code(), "transaction.invalid");
    assert_eq!(f.history_count(), n);
    let missing = kuducash_domain::ids::TransactionId::from_uuid(uuid::Uuid::from_u128(999));
    let err = f
        .session
        .delete_transaction(Origin::Desktop, missing)
        .unwrap_err();
    assert_eq!(err.code(), "app.not_found");
    assert_eq!(f.history_count(), n);
}

#[test]
fn dom_data_model_ac10_edit_before_equals_creation_after() {
    let f = Fixture::new();
    let c = f
        .session
        .create_transaction(Origin::Desktop, rewe(&f))
        .unwrap();
    let mut edit = rewe(&f);
    edit.description = "REWE Markt".into();
    for (s, old) in edit.splits.iter_mut().zip(&c.value.splits) {
        s.id = Some(old.id);
    }
    let e = f
        .session
        .update_transaction(Origin::Desktop, c.value.id, edit)
        .unwrap();
    let created_after = f.change_json(c.seq)[0].1.clone().unwrap();
    let edit_before = f.change_json(e.seq)[0].0.clone().unwrap();
    assert_eq!(edit_before, created_after);
    assert!(created_after.contains(r#""value":"42.50""#));
    assert!(created_after.contains(r#""value":"-42.50""#));
    let p0 = created_after.find(r#""position":0"#).unwrap();
    let p1 = created_after.find(r#""position":1"#).unwrap();
    assert!(p0 < p1);
}

#[test]
fn each_command_records_one_entry_with_its_name_and_origin() {
    let f = Fixture::new();
    let c = f
        .session
        .create_transaction(Origin::Import("csv".into()), rewe(&f))
        .unwrap();
    let id = c.value.id;
    let mut edit = rewe(&f);
    for (s, old) in edit.splits.iter_mut().zip(&c.value.splits) {
        s.id = Some(old.id);
    }
    let seqs = [
        c.seq,
        f.session
            .update_transaction(Origin::Web, id, edit)
            .unwrap()
            .seq,
        f.session
            .void_transaction(Origin::Desktop, id, "x")
            .unwrap()
            .seq,
        f.session
            .unvoid_transaction(Origin::Desktop, id)
            .unwrap()
            .seq,
        f.session
            .delete_transaction(Origin::Desktop, id)
            .unwrap()
            .seq,
    ];
    let names = [
        "create_transaction",
        "update_transaction",
        "void_transaction",
        "unvoid_transaction",
        "delete_transaction",
    ];
    for (seq, name) in seqs.iter().zip(names) {
        let e = f.entry(*seq);
        assert_eq!(e.command, name);
        assert_eq!(e.summary.key, format!("history.{name}"));
        assert_eq!(e.summary.params["description"], "REWE");
        assert_eq!(e.summary.params["amount"], "42.50");
        assert_eq!(e.summary.params["commodity"], f.eur.to_string());
        assert_eq!(e.summary.params["date"], "2026-03-01");
        assert_eq!(e.changes[0].entity, EntityRef::Transaction(id));
    }
    let first = f.entry(seqs[0]);
    assert_eq!(first.origin, Origin::Import("csv".into()));
    assert_eq!(f.history_count(), 6); // the creation entry plus five
}

#[test]
fn updating_a_reconciled_split_is_flagged() {
    let f = Fixture::new();
    let mut d0 = rewe(&f);
    d0.splits[1].reconcile = ReconcileState::Reconciled { on: d(2026, 3, 31) };
    let c = f
        .session
        .create_transaction(Origin::Desktop, d0.clone())
        .unwrap();
    let mut edit = d0.clone();
    edit.description = "REWE!".into();
    for (s, old) in edit.splits.iter_mut().zip(&c.value.splits) {
        s.id = Some(old.id);
    }
    let e = f
        .session
        .update_transaction(Origin::Desktop, c.value.id, edit.clone())
        .unwrap();
    assert!(!e.value.reconciled_split_changed);
    edit.splits[0].value = dec!(40.00);
    edit.splits[0].amount = dec!(40.00);
    edit.splits[1].value = dec!(-40.00);
    edit.splits[1].amount = dec!(-40.00);
    let e = f
        .session
        .update_transaction(Origin::Desktop, c.value.id, edit)
        .unwrap();
    assert!(e.value.reconciled_split_changed);
}

#[test]
fn a_split_id_from_elsewhere_is_refused() {
    let f = Fixture::new();
    let a = f
        .session
        .create_transaction(Origin::Desktop, rewe(&f))
        .unwrap()
        .value;
    let b = f
        .session
        .create_transaction(Origin::Desktop, rewe(&f))
        .unwrap()
        .value;
    let mut edit = rewe(&f);
    edit.splits[0].id = Some(a.splits[0].id);
    let err = f
        .session
        .update_transaction(Origin::Desktop, b.id, edit)
        .unwrap_err();
    assert_eq!(err.code(), "app.unknown_split");
}

#[test]
fn create_transactions_records_one_entry_for_all() {
    let f = Fixture::new();
    let n = f.history_count();
    let all = f
        .session
        .create_transactions(
            Origin::Import("csv".into()),
            vec![rewe(&f), rewe(&f), transfer(&f, dec!(920.00))],
        )
        .unwrap();
    assert_eq!(all.value.len(), 3);
    assert_eq!(f.history_count(), n + 1);
    let e = f.entry(all.seq);
    assert_eq!(e.summary.params["count"], "3");
    assert_eq!(e.changes.len(), 4); // three transactions and one price

    let mut bad = rewe(&f);
    bad.splits[0].value = dec!(1.00);
    let err = f
        .session
        .create_transactions(Origin::Desktop, vec![rewe(&f), bad])
        .unwrap_err();
    assert_eq!(err.code(), "app.batch");
    assert!(matches!(
        err,
        kuducash_app::AppError::Batch { index: 1, .. }
    ));
    assert_eq!(f.history_count(), n + 1);
}

fn reconcile_of(
    f: &Fixture,
    id: kuducash_domain::ids::TransactionId,
) -> Vec<(kuducash_domain::ids::AccountId, ReconcileState)> {
    let t = f.book().read(|r| r.transaction(id)).unwrap().unwrap();
    t.splits.iter().map(|s| (s.account, s.reconcile)).collect()
}

fn checking_payment(f: &Fixture, states: &[ReconcileState]) -> kuducash_domain::ids::TransactionId {
    let mut splits: Vec<_> = states
        .iter()
        .map(|_| (f.checking, dec!(-1.00), dec!(-1.00)))
        .collect();
    let total = rust_decimal::Decimal::from(states.len());
    splits.push((f.groceries, total, total));
    let mut t = draft(f.eur, d(2026, 3, 1), "REWE Markt", &splits);
    for (i, s) in states.iter().enumerate() {
        t.splits[i].reconcile = *s;
    }
    f.session
        .create_transaction(Origin::Desktop, t)
        .unwrap()
        .value
        .id
}

#[test]
fn feat_register_ac15_set_cleared_toggles_and_undoes() {
    let f = Fixture::new();
    let t = checking_payment(&f, &[ReconcileState::NotReconciled]);
    let before = f.history_count();
    let c = f
        .session
        .set_cleared(Origin::Desktop, f.checking, &[t], true)
        .unwrap();
    assert_eq!(f.history_count(), before + 1);
    let e = f.entry(c.seq);
    assert_eq!(e.summary.key, "history.mark_cleared");
    assert_eq!(e.summary.params["count"], "1");
    assert_eq!(e.summary.params["description"], "REWE Markt");
    assert_eq!(
        reconcile_of(&f, t),
        vec![
            (f.checking, ReconcileState::Cleared),
            (f.groceries, ReconcileState::NotReconciled)
        ]
    );
    let c = f
        .session
        .set_cleared(Origin::Desktop, f.checking, &[t], false)
        .unwrap();
    assert_eq!(f.entry(c.seq).summary.key, "history.mark_not_cleared");
    assert_eq!(reconcile_of(&f, t)[0].1, ReconcileState::NotReconciled);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(reconcile_of(&f, t)[0].1, ReconcileState::Cleared);
}

#[test]
fn set_cleared_sets_every_split_of_the_account() {
    let f = Fixture::new();
    let t = checking_payment(
        &f,
        &[ReconcileState::Cleared, ReconcileState::NotReconciled],
    );
    f.session
        .set_cleared(Origin::Desktop, f.checking, &[t], true)
        .unwrap();
    let states = reconcile_of(&f, t);
    assert_eq!(
        &states[..2],
        &[
            (f.checking, ReconcileState::Cleared),
            (f.checking, ReconcileState::Cleared)
        ]
    );
    f.session
        .set_cleared(Origin::Desktop, f.checking, &[t], false)
        .unwrap();
    let states = reconcile_of(&f, t);
    assert_eq!(
        &states[..2],
        &[
            (f.checking, ReconcileState::NotReconciled),
            (f.checking, ReconcileState::NotReconciled)
        ]
    );
}

#[test]
fn set_cleared_refuses_a_reconciled_split() {
    let f = Fixture::new();
    let t = checking_payment(&f, &[ReconcileState::Reconciled { on: d(2026, 3, 31) }]);
    let before = f.history_count();
    let err = f
        .session
        .set_cleared(Origin::Desktop, f.checking, &[t], false)
        .unwrap_err();
    assert_eq!(err.code(), "transaction.reconciled_not_toggled");
    assert_eq!(f.history_count(), before);
    assert_eq!(
        reconcile_of(&f, t)[0].1,
        ReconcileState::Reconciled { on: d(2026, 3, 31) }
    );
}

#[test]
fn set_cleared_on_many_transactions_is_one_entry() {
    let f = Fixture::new();
    let ids: Vec<_> = (0..3)
        .map(|_| checking_payment(&f, &[ReconcileState::NotReconciled]))
        .collect();
    let before = f.history_count();
    let c = f
        .session
        .set_cleared(Origin::Desktop, f.checking, &ids, true)
        .unwrap();
    assert_eq!(f.history_count(), before + 1);
    let e = f.entry(c.seq);
    assert_eq!(e.summary.params["count"], "3");
    assert!(!e.summary.params.contains_key("description"));
    assert_eq!(c.value.len(), 3);
}

#[test]
fn feat_import_bank_ac31_edit_keeps_the_bank_reference() {
    let f = Fixture::new();
    let mut t = f
        .session
        .create_transaction(Origin::Desktop, rewe(&f))
        .unwrap()
        .value;
    let checking = t
        .splits
        .iter()
        .position(|s| s.account == f.checking)
        .unwrap();
    t.splits[checking].bank_ref = Some("F-1".into());
    f.book().write(|w| w.replace_transaction(&t)).unwrap();
    let mut edit = rewe(&f);
    edit.description = "REWE Markt".into();
    for (draft_split, stored) in edit.splits.iter_mut().zip(&t.splits) {
        draft_split.id = Some(stored.id);
    }
    let edited = f
        .session
        .update_transaction(Origin::Desktop, t.id, edit)
        .unwrap()
        .value
        .transaction;
    let kept = edited
        .splits
        .iter()
        .find(|s| s.account == f.checking)
        .unwrap();
    assert_eq!(kept.bank_ref.as_deref(), Some("F-1"));
    assert_eq!(edited.description, "REWE Markt");
}
