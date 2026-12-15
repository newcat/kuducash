use crate::common;
use common::*;
use kuducash_domain::{account::own_balance, transaction::*};
use rust_decimal_macros::dec;

fn payment() -> Transaction {
    txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-42.50), dec!(-42.50)),
            split(2, 2, dec!(42.50), dec!(42.50)),
        ],
    )
}

#[test]
fn dom_transaction_ac10_void_zeroes_and_unvoid_restores() {
    let voided = void(&payment(), "cheque cancelled", ts(100)).unwrap();
    assert!(
        voided
            .splits
            .iter()
            .all(|s| s.value.is_zero() && s.amount.is_zero())
    );
    assert_eq!(voided.void.as_ref().unwrap().reason, "cheque cancelled");
    let checking = voided
        .splits
        .iter()
        .filter(|s| s.account == aid(1))
        .map(|s| (voided.post_date, s.amount));
    assert_eq!(own_balance(checking, date(2026, 12, 31)).unwrap(), dec!(0));
    assert_eq!(unvoid(&voided).unwrap(), payment());
}

#[test]
fn dom_transaction_ac11_voided_transactions_need_unvoid_and_reasons() {
    let voided = void(&payment(), "x", ts(100)).unwrap();
    let mut edited = voided.clone();
    edited.description = "changed".into();
    assert_eq!(
        check_edit(&voided, &edited).unwrap_err().code(),
        "transaction.voided_not_editable"
    );
    assert_eq!(
        void(&payment(), "   ", ts(100)).unwrap_err().code(),
        "transaction.empty_void_reason"
    );
    assert_eq!(
        void(&voided, "again", ts(101)).unwrap_err().code(),
        "transaction.already_voided"
    );
    assert_eq!(
        unvoid(&payment()).unwrap_err().code(),
        "transaction.not_voided"
    );
}

#[test]
fn dom_transaction_ac12_editing_a_reconciled_split_is_flagged() {
    let mut old = payment();
    old.splits[0].reconcile = ReconcileState::Reconciled {
        on: date(2026, 3, 31),
    };
    let mut new = old.clone();
    new.splits[0].value = dec!(-40.00);
    new.splits[0].amount = dec!(-40.00);
    new.splits[1].value = dec!(40.00);
    new.splits[1].amount = dec!(40.00);
    assert!(check_edit(&old, &new).unwrap().reconciled_split_changed);
    let mut memo_only = old.clone();
    memo_only.splits[1].memo = "note".into();
    assert!(
        !check_edit(&old, &memo_only)
            .unwrap()
            .reconciled_split_changed
    );
    let mut reordered = old.clone();
    reordered.splits.reverse();
    assert!(
        !check_edit(&old, &reordered)
            .unwrap()
            .reconciled_split_changed
    );
}

#[test]
fn dom_transaction_ac13_canonical_order() {
    let mut a = payment();
    a.entered_at = ts(300);
    let mut b = payment();
    b.id = tid(2);
    b.entered_at = ts(100);
    let mut c = payment();
    c.id = tid(3);
    c.entered_at = ts(200);
    let mut v = vec![a.clone(), b.clone(), c.clone()];
    v.sort_by(canonical_cmp);
    assert_eq!(v, vec![b, c, a]);
}

#[test]
fn edits_cannot_change_identity_or_entry_time() {
    let mut moved = payment();
    moved.entered_at = ts(999);
    assert_eq!(
        check_edit(&payment(), &moved).unwrap_err().code(),
        "transaction.entered_at_changed"
    );
}

proptest::proptest! {
    #[test]
    fn void_unvoid_round_trips_and_balanced_stays_valid(cents in proptest::collection::vec(1i64..10_000_000, 1..6)) {
        let mut splits: Vec<Split> = cents.iter().enumerate()
            .map(|(i, c)| { let v = rust_decimal::Decimal::new(*c, 2); split(i as u128 + 10, 2, v, v) }).collect();
        let total: rust_decimal::Decimal = splits.iter().map(|s| s.value).sum();
        splits.push(split(1, 1, -total, -total));
        let t = txn(1, &eur(), splits);
        let (tree, commodities) = fixture();
        let catalog = Catalog { tree: &tree, commodities: &commodities };
        proptest::prop_assert!(validate(&t, &catalog).is_ok());
        let v = void(&t, "r", ts(1)).unwrap();
        proptest::prop_assert!(v.splits.iter().all(|s| s.value.is_zero()));
        proptest::prop_assert!(validate(&v, &catalog).is_ok());
        proptest::prop_assert_eq!(unvoid(&v).unwrap(), t);
    }
}

#[test]
fn voiding_through_an_edit_is_rejected() {
    let mut sneaky = payment();
    sneaky.void = Some(VoidRecord {
        reason: "r".into(),
        voided_at: ts(1),
        originals: vec![],
    });
    assert_eq!(
        check_edit(&payment(), &sneaky).unwrap_err().code(),
        "transaction.void_changed"
    );
}
