//! Delete account… and Merge into… (FEAT-ACCOUNTS 7) as one command.

use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::session::{AccountDraft, CommodityChoice, ParentChoice, TransactionDraft};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId, TransactionId};
use kuducash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal_macros::dec;

fn add(
    f: &Fixture,
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    commodity: CommodityId,
    parent: Option<AccountId>,
) -> Account {
    let draft = AccountDraft {
        name: AccountName::parse(name).unwrap(),
        class,
        kind: Some(kind),
        commodity: CommodityChoice::Existing(commodity),
        parent,
        placeholder: false,
        hidden: false,
        code: None,
        description: None,
        notes: None,
        statement_ref: None,
    };
    f.session
        .create_account(Origin::Desktop, draft)
        .unwrap()
        .value
}

fn expense(f: &Fixture, name: &str, parent: Option<AccountId>) -> Account {
    add(
        f,
        name,
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        parent,
    )
}

fn payment(f: &Fixture, to: AccountId, n: i64, reconciled: bool) -> TransactionDraft {
    let mut t = draft(
        f.eur,
        d(2026, 3, 1),
        "Meal",
        &[
            (
                to,
                dec!(1.00) * rust_decimal::Decimal::from(n),
                dec!(1.00) * rust_decimal::Decimal::from(n),
            ),
            (
                f.checking,
                -dec!(1.00) * rust_decimal::Decimal::from(n),
                -dec!(1.00) * rust_decimal::Decimal::from(n),
            ),
        ],
    );
    if reconciled {
        t.splits[0].reconcile = ReconcileState::Cleared;
    }
    t
}

fn many(f: &Fixture, to: AccountId, n: usize) -> Vec<Transaction> {
    let drafts = (0..n)
        .map(|i| payment(f, to, (i % 7 + 1) as i64, i % 3 == 0))
        .collect();
    f.session
        .create_transactions(Origin::Desktop, drafts)
        .unwrap()
        .value
}

fn txn(f: &Fixture, id: TransactionId) -> Transaction {
    f.book().read(|r| r.transaction(id)).unwrap().unwrap()
}

fn exists(f: &Fixture, id: AccountId) -> bool {
    f.book()
        .read(|r| r.accounts())
        .unwrap()
        .iter()
        .any(|a| a.id == id)
}

fn parent_of(f: &Fixture, id: AccountId) -> Option<AccountId> {
    f.book()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.id == id)
        .unwrap()
        .parent
}

#[test]
fn feat_accounts_ac17_merge_moves_all_transactions_in_one_undoable_entry() {
    let f = Fixture::new();
    let restaurants = expense(&f, "Restaurants", None);
    let eating_out = expense(&f, "Eating out", None);
    let moved = many(&f, restaurants.id, 214);
    many(&f, eating_out.id, 10);
    let total = f.own_balance(restaurants.id) + f.own_balance(eating_out.id);
    let prices_before: Vec<_> = moved.iter().map(|t| f.prices_for(t.id)).collect();
    let before = f.history_count();
    let c = f
        .session
        .delete_account_moving(Origin::Desktop, restaurants.id, Some(eating_out.id), None)
        .unwrap();
    assert_eq!(f.history_count(), before + 1);
    assert_eq!(f.entry(c.seq).summary.key, "history.merge_account");
    assert!(!exists(&f, restaurants.id));
    let n = f
        .book()
        .read(|r| r.transactions_with_splits_in(&[eating_out.id]))
        .unwrap()
        .len();
    assert_eq!(n, 224);
    assert_eq!(f.own_balance(eating_out.id), total);
    for (t, prices) in moved.iter().zip(&prices_before) {
        let now = txn(&f, t.id);
        assert_eq!(now.splits[0].account, eating_out.id);
        assert_eq!(now.splits[0].reconcile, t.splits[0].reconcile);
        assert_eq!(&f.prices_for(t.id), prices);
    }

    f.session.undo(Origin::Desktop).unwrap();
    assert!(exists(&f, restaurants.id));
    for t in &moved {
        assert_eq!(&txn(&f, t.id), t, "the original splits, ids included");
    }
}

#[test]
fn merge_keeps_a_transaction_that_already_touches_the_target() {
    let f = Fixture::new();
    let restaurants = expense(&f, "Restaurants", None);
    let eating_out = expense(&f, "Eating out", None);
    many(&f, restaurants.id, 3);
    let transfer = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 2),
                "Move",
                &[
                    (restaurants.id, dec!(-50.00), dec!(-50.00)),
                    (eating_out.id, dec!(50.00), dec!(50.00)),
                ],
            ),
        )
        .unwrap()
        .value;
    let total = f.own_balance(restaurants.id) + f.own_balance(eating_out.id);
    f.session
        .delete_account_moving(Origin::Desktop, restaurants.id, Some(eating_out.id), None)
        .unwrap();
    let t = txn(&f, transfer.id);
    assert_eq!(t.splits.len(), 2);
    assert!(t.splits.iter().all(|s| s.account == eating_out.id));
    assert_eq!(f.own_balance(eating_out.id), total);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(txn(&f, transfer.id), transfer);
}

#[test]
fn delete_moving_children_to_the_top_level() {
    let f = Fixture::new();
    let fun = expense(&f, "Fun", None);
    let a = expense(&f, "Cinema", Some(fun.id));
    let b = expense(&f, "Games", Some(fun.id));
    f.session
        .delete_account_moving(Origin::Desktop, fun.id, None, Some(ParentChoice::TopLevel))
        .unwrap();
    assert!(!exists(&f, fun.id));
    assert_eq!(parent_of(&f, a.id), None);
    assert_eq!(parent_of(&f, b.id), None);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(parent_of(&f, a.id), Some(fun.id));
}

#[test]
fn delete_moving_children_into_a_name_collision_changes_nothing() {
    let f = Fixture::new();
    let fun = expense(&f, "Fun", None);
    expense(&f, "Cinema", Some(fun.id));
    let child = expense(&f, "Savings", Some(fun.id));
    expense(&f, "Savings", None);
    let before = f.history_count();
    let err = f
        .session
        .delete_account_moving(Origin::Desktop, fun.id, None, Some(ParentChoice::TopLevel))
        .unwrap_err();
    assert_eq!(err.code(), "account.duplicate_name");
    assert!(
        matches!(err, kuducash_app::AppError::ChildNameTaken { child: c } if c == child.id),
        "the error names the colliding child by id, not by its (private) name"
    );
    assert_eq!(f.history_count(), before);
    assert!(exists(&f, fun.id));
}

#[test]
fn delete_without_a_needed_target_is_refused() {
    let f = Fixture::new();
    let fun = expense(&f, "Fun", None);
    expense(&f, "Cinema", Some(fun.id));
    let err = f
        .session
        .delete_account_moving(Origin::Desktop, fun.id, None, None)
        .unwrap_err();
    assert_eq!(err.code(), "account.delete_needs_target");
    let r = expense(&f, "Restaurants", None);
    many(&f, r.id, 2);
    let err = f
        .session
        .delete_account_moving(Origin::Desktop, r.id, None, None)
        .unwrap_err();
    assert_eq!(err.code(), "account.delete_needs_target");
}

#[test]
fn feat_accounts_ac18_a_target_in_another_commodity_is_refused() {
    let f = Fixture::new();
    let r = expense(&f, "Restaurants", None);
    many(&f, r.id, 2);
    let err = f
        .session
        .delete_account_moving(Origin::Desktop, r.id, Some(f.savings_us), None)
        .unwrap_err();
    assert_eq!(err.code(), "account.invalid_target");
    let err = f
        .session
        .delete_account_moving(Origin::Desktop, r.id, Some(f.food), None)
        .unwrap_err();
    assert_eq!(
        err.code(),
        "account.invalid_target",
        "a placeholder takes no splits"
    );
}

#[test]
fn opening_balance_account_with_transactions_cannot_be_deleted() {
    let f = Fixture::new();
    f.session
        .create_account_starting(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse("Main").unwrap(),
                class: AccountClass::Asset,
                kind: Some(AccountKind::Bank),
                commodity: CommodityChoice::Existing(f.eur),
                parent: None,
                placeholder: false,
                hidden: false,
                code: None,
                description: None,
                notes: None,
                statement_ref: None,
            },
            Some(kuducash_app::session::StartingBalance {
                amount: dec!(5),
                as_of: d(2026, 1, 1),
                labels: kuducash_app::session::StartingBalanceLabels {
                    account_name: "Starting balances".into(),
                    description: "Starting balance".into(),
                },
            }),
        )
        .unwrap();
    let opening = f
        .book()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.kind == AccountKind::OpeningBalance)
        .unwrap();
    let other = add(
        &f,
        "Adjustments",
        AccountClass::Equity,
        AccountKind::Other,
        f.eur,
        None,
    );
    let err = f
        .session
        .delete_account_moving(Origin::Desktop, opening.id, Some(other.id), None)
        .unwrap_err();
    assert_eq!(err.code(), "account.opening_balance_in_use");
}

#[test]
fn undoing_a_merge_of_more_than_1000_transactions_writes_a_backup_first() {
    let f = Fixture::new();
    let r = expense(&f, "Restaurants", None);
    let e = expense(&f, "Eating out", None);
    many(&f, r.id, 1001);
    f.session
        .delete_account_moving(Origin::Desktop, r.id, Some(e.id), None)
        .unwrap();
    let backups = || {
        std::fs::read_dir(f.dir.path())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with("-bulk-undo.kuducash")
            })
            .count()
    };
    assert_eq!(backups(), 0);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(backups(), 1);
    assert!(exists(&f, r.id));
}
