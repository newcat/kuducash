//! Settings → Book → Starting balances in the core (FEAT-ACCOUNTS 4.4).

use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::ports::{BookStore, StoreRead};
use kuducash_app::session::{
    AccountDraft, CommodityChoice, StartingBalance, StartingBalanceLabels,
};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_domain::transaction::Transaction;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn labels() -> StartingBalanceLabels {
    StartingBalanceLabels {
        account_name: "Starting balances".into(),
        description: "Starting balance".into(),
    }
}

fn add(
    f: &Fixture,
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    bal: Option<Decimal>,
) -> Account {
    let draft = AccountDraft {
        name: AccountName::parse(name).unwrap(),
        class,
        kind: Some(kind),
        commodity: CommodityChoice::Existing(f.eur),
        parent: None,
        placeholder: false,
        hidden: false,
        code: None,
        description: None,
        notes: None,
        statement_ref: None,
    };
    let starting = bal.map(|amount| StartingBalance {
        amount,
        as_of: d(2026, 11, 1),
        labels: labels(),
    });
    f.session
        .create_account_starting(Origin::Desktop, draft, starting)
        .unwrap()
        .value
}

fn txn(f: &Fixture, id: TransactionId) -> Option<Transaction> {
    BookStore::read(f.book(), |r: &dyn StoreRead| r.transaction(id)).unwrap()
}

fn only_txn(f: &Fixture, account: AccountId) -> TransactionId {
    let ids = BookStore::read(f.book(), |r: &dyn StoreRead| {
        r.transactions_with_splits_in(&[account])
    })
    .unwrap();
    assert_eq!(ids.len(), 1);
    ids[0]
}

#[test]
fn starting_balances_lists_each_starting_balance_transaction() {
    let f = Fixture::new();
    let main = add(
        &f,
        "Main",
        AccountClass::Asset,
        AccountKind::Bank,
        Some(dec!(1250.00)),
    );
    let visa = add(
        &f,
        "Visa",
        AccountClass::Liability,
        AccountKind::CreditCard,
        Some(dec!(-312.40)),
    );
    add(&f, "Cash", AccountClass::Asset, AccountKind::Cash, None);
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 11, 3),
                "REWE",
                &[
                    (f.groceries, dec!(5), dec!(5)),
                    (main.id, dec!(-5), dec!(-5)),
                ],
            ),
        )
        .unwrap();
    let rows = f.session.starting_balances().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].account, main.id);
    assert_eq!(rows[0].amount, dec!(1250.00));
    assert_eq!(rows[0].date, d(2026, 11, 1));
    assert_eq!(rows[1].account, visa.id);
    assert_eq!(rows[1].amount, dec!(-312.40));
}

#[test]
fn feat_accounts_ac19_editing_a_starting_balance_changes_that_transaction_and_undoes() {
    let f = Fixture::new();
    let main = add(
        &f,
        "Main",
        AccountClass::Asset,
        AccountKind::Bank,
        Some(dec!(1250.00)),
    );
    let id = only_txn(&f, main.id);
    let before = txn(&f, id).unwrap();
    let done = f
        .session
        .set_starting_balance(
            Origin::Desktop,
            main.id,
            Some(id),
            dec!(1300.00),
            d(2026, 11, 1),
            labels(),
        )
        .unwrap();
    assert_eq!(done.value, Some(id));
    let after = txn(&f, id).unwrap();
    let split_ids = |t: &Transaction| t.splits.iter().map(|s| s.id).collect::<Vec<_>>();
    assert_eq!(split_ids(&after), split_ids(&before));
    assert_eq!(f.own_balance(main.id), dec!(1300.00));
    let rows = f.session.starting_balances().unwrap();
    assert_eq!(rows[0].amount, dec!(1300.00));
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(f.own_balance(main.id), dec!(1250.00));
}

#[test]
fn adding_a_starting_balance_to_an_existing_account() {
    let f = Fixture::new();
    add(
        &f,
        "Main",
        AccountClass::Asset,
        AccountKind::Bank,
        Some(dec!(1)),
    );
    let cash = add(&f, "Cash", AccountClass::Asset, AccountKind::Cash, None);
    let done = f
        .session
        .set_starting_balance(
            Origin::Desktop,
            cash.id,
            None,
            dec!(40.00),
            d(2026, 10, 1),
            labels(),
        )
        .unwrap();
    assert!(done.value.is_some());
    assert_eq!(f.own_balance(cash.id), dec!(40.00));
    let opening: Vec<_> = f
        .book()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .filter(|a| a.kind == AccountKind::OpeningBalance)
        .collect();
    assert_eq!(opening.len(), 1, "the opening-balance account is reused");
    assert_eq!(f.own_balance(opening[0].id), dec!(-41.00));
}

#[test]
fn zero_amount_removes_the_starting_balance() {
    let f = Fixture::new();
    let main = add(
        &f,
        "Main",
        AccountClass::Asset,
        AccountKind::Bank,
        Some(dec!(1250.00)),
    );
    let id = only_txn(&f, main.id);
    let done = f
        .session
        .set_starting_balance(
            Origin::Desktop,
            main.id,
            Some(id),
            dec!(0),
            d(2026, 11, 1),
            labels(),
        )
        .unwrap();
    assert_eq!(done.value, None);
    assert!(txn(&f, id).is_none());
    f.session.undo(Origin::Desktop).unwrap();
    assert!(txn(&f, id).is_some());
}

#[test]
fn another_transaction_is_not_a_starting_balance() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 11, 3),
                "REWE",
                &[
                    (f.groceries, dec!(5), dec!(5)),
                    (f.checking, dec!(-5), dec!(-5)),
                ],
            ),
        )
        .unwrap()
        .value;
    let err = f
        .session
        .set_starting_balance(
            Origin::Desktop,
            f.checking,
            Some(t.id),
            dec!(9),
            d(2026, 11, 1),
            labels(),
        )
        .unwrap_err();
    assert_eq!(err.code(), "account.not_a_starting_balance");
}
