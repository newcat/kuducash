use crate::common;
use common::*;
use kuducash_domain::account::{AccountClass::*, AccountKind::*, *};
use rust_decimal_macros::dec;
use std::collections::HashMap;

#[test]
fn dom_account_ac9_own_and_total_balance() {
    let t = AccountTree::new(
        [
            acct(1, "Food", Expense, Category, &eur(), None),
            acct(2, "Groceries", Expense, Category, &eur(), Some(1)),
        ],
        [],
    );
    let own = HashMap::from([(aid(1), dec!(10.00)), (aid(2), dec!(90.00))]);
    assert_eq!(
        total_balance(&t, aid(1), &own).unwrap()[&eur().id()],
        dec!(100.00)
    );
    assert_eq!(own[&aid(1)], dec!(10.00));
}

#[test]
fn dom_account_ac10_totals_stay_per_commodity() {
    let t = AccountTree::new(
        [
            acct(1, "Savings", Asset, Other, &eur(), None),
            acct(2, "EUR part", Asset, Bank, &eur(), Some(1)),
            acct(3, "USD part", Asset, Bank, &usd(), Some(1)),
        ],
        [],
    );
    let own = HashMap::from([(aid(2), dec!(50.00)), (aid(3), dec!(20.00))]);
    let total = total_balance(&t, aid(1), &own).unwrap();
    assert_eq!(total.len(), 2);
    assert_eq!(
        (total[&eur().id()], total[&usd().id()]),
        (dec!(50.00), dec!(20.00))
    );
}

#[test]
fn dom_account_ac11_plain_display_sign() {
    assert_eq!(plain_display(Income, dec!(-3000.00)), dec!(3000.00));
    assert_eq!(plain_display(Liability, dec!(-312.40)), dec!(-312.40));
    assert_eq!(plain_display(Expense, dec!(42.50)), dec!(42.50));
}

#[test]
fn own_balance_respects_as_of_date() {
    let splits = [
        (date(2026, 11, 1), dec!(100.00)),
        (date(2026, 12, 1), dec!(-950.00)),
    ];
    assert_eq!(
        own_balance(splits, date(2026, 11, 30)).unwrap(),
        dec!(100.00)
    );
    assert_eq!(
        own_balance(splits, date(2026, 12, 1)).unwrap(),
        dec!(-850.00)
    );
}
