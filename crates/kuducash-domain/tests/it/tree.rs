use crate::common;
use common::*;
use kuducash_domain::account::{AccountClass::*, AccountKind::*, *};

fn food_tree() -> AccountTree {
    AccountTree::new(
        [
            acct(1, "Food", Expense, Category, &eur(), None),
            acct(2, "Groceries", Expense, Category, &eur(), Some(1)),
            acct(3, "Checking", Asset, Bank, &eur(), None),
        ],
        [aid(3)],
    )
}

#[test]
fn dom_account_ac3_child_class_must_match_parent() {
    let child = acct(9, "Wallet", Asset, Cash, &eur(), Some(1));
    assert_eq!(
        food_tree()
            .validate_create(&child, &eur())
            .unwrap_err()
            .code(),
        "account.class_mismatch"
    );
}

#[test]
fn dom_account_ac4_sibling_names_unique_ignoring_case_and_whitespace() {
    let t = food_tree();
    for n in ["groceries", "Groceries "] {
        let dup = acct(9, n, Expense, Category, &eur(), Some(1));
        assert_eq!(
            t.validate_create(&dup, &eur()).unwrap_err().code(),
            "account.duplicate_name"
        );
    }
    assert!(
        t.validate_create(
            &acct(9, "Groceries", Expense, Category, &eur(), None),
            &eur()
        )
        .is_ok()
    );
    let top_dup = acct(10, "food", Expense, Category, &eur(), None);
    assert_eq!(
        t.validate_create(&top_dup, &eur()).unwrap_err().code(),
        "account.duplicate_name"
    );
}

#[test]
fn unicode_equivalent_names_are_duplicates() {
    let t = AccountTree::new([acct(1, "Caf\u{e9}", Expense, Category, &eur(), None)], []);
    let decomposed = acct(2, "Cafe\u{301}", Expense, Category, &eur(), None);
    assert_eq!(
        t.validate_create(&decomposed, &eur()).unwrap_err().code(),
        "account.duplicate_name"
    );
}

#[test]
fn dom_account_ac5_moves_cannot_create_cycles() {
    let t = AccountTree::new(
        [
            acct(1, "A", Expense, Category, &eur(), None),
            acct(2, "B", Expense, Category, &eur(), Some(1)),
            acct(3, "C", Expense, Category, &eur(), Some(2)),
        ],
        [],
    );
    let mut a = t.get(aid(1)).unwrap().clone();
    a.parent = Some(aid(3));
    assert_eq!(
        t.validate_update(&a, &eur()).unwrap_err().code(),
        "account.cycle"
    );
}

#[test]
fn dom_account_ac6_accounts_with_splits_are_protected() {
    let t = food_tree();
    let mut c = t.get(aid(3)).unwrap().clone();
    c.placeholder = true;
    assert_eq!(
        t.validate_update(&c, &eur()).unwrap_err().code(),
        "account.placeholder_with_splits"
    );
    let mut c = t.get(aid(3)).unwrap().clone();
    c.commodity = usd().id();
    assert_eq!(
        t.validate_update(&c, &usd()).unwrap_err().code(),
        "account.commodity_change_with_splits"
    );
    assert_eq!(
        t.validate_delete(aid(3)).unwrap_err().code(),
        "account.delete_with_splits"
    );
    assert_eq!(
        t.validate_delete(aid(1)).unwrap_err().code(),
        "account.delete_with_children"
    );
    assert!(t.validate_delete(aid(2)).is_ok());
}

#[test]
fn dom_account_ac12_one_opening_balance_account_per_commodity() {
    let t = AccountTree::new(
        [acct(
            1,
            "Starting balances",
            Equity,
            OpeningBalance,
            &eur(),
            None,
        )],
        [],
    );
    let second = acct(2, "Opening 2", Equity, OpeningBalance, &eur(), None);
    assert_eq!(
        t.validate_create(&second, &eur()).unwrap_err().code(),
        "account.duplicate_opening_balance"
    );
    let usd_ob = acct(
        3,
        "Starting balances (USD)",
        Equity,
        OpeningBalance,
        &usd(),
        None,
    );
    assert!(t.validate_create(&usd_ob, &usd()).is_ok());
}

#[test]
fn class_change_only_without_children_and_full_names() {
    let t = food_tree();
    let mut food = t.get(aid(1)).unwrap().clone();
    food.class = Income;
    assert_eq!(
        t.validate_update(&food, &eur()).unwrap_err().code(),
        "account.class_change_with_children"
    );
    let path: Vec<&str> = t
        .full_name(aid(2))
        .unwrap()
        .iter()
        .map(|n| n.as_str())
        .collect();
    assert_eq!(path, ["Food", "Groceries"]);
}
