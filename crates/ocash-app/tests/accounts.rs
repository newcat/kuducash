mod common;

use common::*;
use ocash_app::Origin;
use ocash_app::history::EntityRef;
use ocash_app::session::{AccountDraft, CommodityChoice};
use ocash_domain::account::{AccountClass, AccountKind, AccountName};
use rust_decimal_macros::dec;

fn draft_account(name: &str, commodity: CommodityChoice) -> AccountDraft {
    AccountDraft {
        name: AccountName::parse(name).unwrap(),
        class: AccountClass::Asset,
        kind: Some(AccountKind::Bank),
        commodity,
        parent: None,
        placeholder: false,
        hidden: false,
        code: None,
        description: None,
        notes: None,
    }
}

#[test]
fn dom_account_ac8_a_deleted_account_is_restored_by_undo_with_all_attributes() {
    let f = Fixture::new();
    let mut d0 = draft_account("Cash box", CommodityChoice::Existing(f.eur));
    d0.kind = Some(AccountKind::Cash);
    d0.code = Some("1200".into());
    d0.description = Some("The tin in the kitchen".into());
    d0.notes = Some("Counted monthly".into());
    d0.hidden = true;
    let a = f.session.create_account(Origin::Desktop, d0).unwrap().value;
    assert!(a.hidden);
    f.session.delete_account(Origin::Desktop, a.id).unwrap();
    assert!(!f.book().read(|r| r.accounts()).unwrap().contains(&a));
    f.session.undo(Origin::Desktop).unwrap();
    assert!(f.book().read(|r| r.accounts()).unwrap().contains(&a));
}

#[test]
fn an_account_with_splits_cannot_be_deleted() {
    let f = Fixture::new();
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 1),
                "x",
                &[
                    (f.groceries, dec!(1.00), dec!(1.00)),
                    (f.checking, dec!(-1.00), dec!(-1.00)),
                ],
            ),
        )
        .unwrap();
    let err = f
        .session
        .delete_account(Origin::Desktop, f.checking)
        .unwrap_err();
    assert_eq!(err.code(), "account.delete_with_splits");
}

#[test]
fn creating_an_account_in_a_new_currency_adds_the_currency_in_the_same_entry() {
    let f = Fixture::new();
    let c = f
        .session
        .create_account(
            Origin::Desktop,
            draft_account("Swiss account", CommodityChoice::Currency("CHF".into())),
        )
        .unwrap();
    let e = f.entry(c.seq);
    assert_eq!(e.changes.len(), 2);
    assert!(matches!(e.changes[0].entity, EntityRef::Commodity(_)));
    assert_eq!(e.changes[1].entity, EntityRef::Account(c.value.id));
    let chf = c.value.commodity;
    assert!(
        f.book()
            .read(|r| r.commodities())
            .unwrap()
            .iter()
            .any(|x| x.id() == chf && x.symbol() == "CHF")
    );
    // A second CHF account reuses the currency.
    let c2 = f
        .session
        .create_account(
            Origin::Desktop,
            draft_account("Swiss savings", CommodityChoice::Currency("CHF".into())),
        )
        .unwrap();
    assert_eq!(c2.value.commodity, chf);
    assert_eq!(f.entry(c2.seq).changes.len(), 1);
    f.session.undo(Origin::Desktop).unwrap();
    let u = f.session.undo(Origin::Desktop).unwrap();
    assert!(
        !f.book()
            .read(|r| r.commodities())
            .unwrap()
            .iter()
            .any(|x| x.id() == chf)
    );
    // The undo entry's states still decode, though the currency is gone (Review Focus 2).
    assert_eq!(f.entry(u.seq).changes.len(), 2);
}

#[test]
fn a_child_account_needs_its_parents_class() {
    let f = Fixture::new();
    let mut child = draft_account("Sub", CommodityChoice::Existing(f.eur));
    child.parent = Some(f.groceries);
    let err = f
        .session
        .create_account(Origin::Desktop, child)
        .unwrap_err();
    assert_eq!(err.code(), "account.class_mismatch");
}

#[test]
fn updating_an_account_is_recorded_and_undoable() {
    let f = Fixture::new();
    let mut a = f
        .book()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.id == f.checking)
        .unwrap();
    let before = a.clone();
    a.name = AccountName::parse("Main account").unwrap();
    let c = f
        .session
        .update_account(Origin::Desktop, a.clone())
        .unwrap();
    assert_eq!(f.entry(c.seq).summary.params["name"], "Main account");
    assert!(f.book().read(|r| r.accounts()).unwrap().contains(&a));
    f.session.undo(Origin::Desktop).unwrap();
    assert!(f.book().read(|r| r.accounts()).unwrap().contains(&before));
}
