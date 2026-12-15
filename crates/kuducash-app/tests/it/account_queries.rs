//! The queries the account dialogs use instead of copying rules (M6b plan, decision 6).

use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::queries::accounts::TargetPurpose;
use kuducash_app::session::{AccountDraft, CommodityChoice};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::Money;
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

fn pay(f: &Fixture, from: AccountId, splits: &[(AccountId, rust_decimal::Decimal)]) {
    let mut s: Vec<_> = splits.iter().map(|(a, v)| (*a, *v, *v)).collect();
    let total: rust_decimal::Decimal = splits.iter().map(|(_, v)| *v).sum();
    s.push((from, -total, -total));
    f.session
        .create_transaction(Origin::Desktop, draft(f.eur, d(2026, 12, 1), "x", &s))
        .unwrap();
}

fn sorted(mut v: Vec<AccountId>) -> Vec<AccountId> {
    v.sort();
    v
}

#[test]
fn usage_counts_transactions_children_and_balances() {
    let f = Fixture::new();
    let restaurants = expense(&f, "Restaurants", None);
    let lunch = expense(&f, "Lunch", Some(restaurants.id));
    expense(&f, "Dinner", Some(restaurants.id));
    pay(&f, f.checking, &[(restaurants.id, dec!(10))]);
    pay(&f, f.checking, &[(restaurants.id, dec!(5))]);
    pay(
        &f,
        f.checking,
        &[(restaurants.id, dec!(1)), (restaurants.id, dec!(2))],
    );
    pay(&f, f.checking, &[(lunch.id, dec!(7))]);
    let u = f
        .session
        .account_usage(restaurants.id, d(2026, 12, 7))
        .unwrap();
    assert_eq!(u.transactions, 3);
    assert_eq!(u.children, 2);
    assert_eq!(u.balances, vec![Money::new(dec!(25), f.eur)]);
    let u = f.session.account_usage(f.salary, d(2026, 12, 7)).unwrap();
    assert_eq!((u.transactions, u.children), (0, 0));
    assert!(u.balances.is_empty(), "zero amounts are left out");
}

#[test]
fn feat_accounts_ac13_parent_targets_are_same_class_without_self_and_descendants() {
    let f = Fixture::new();
    let drinks = expense(&f, "Drinks", Some(f.food));
    let coffee = expense(&f, "Coffee", Some(drinks.id));
    let beans = expense(&f, "Beans", Some(coffee.id));
    let targets = f
        .session
        .account_targets(coffee.id, TargetPurpose::Parent)
        .unwrap();
    assert_eq!(
        sorted(targets),
        sorted(vec![f.groceries, f.food, drinks.id])
    );
    assert!(
        !f.session
            .account_targets(coffee.id, TargetPurpose::Parent)
            .unwrap()
            .contains(&beans.id)
    );
}

#[test]
fn feat_accounts_ac18_transaction_targets_have_the_same_commodity_and_no_placeholder() {
    let f = Fixture::new();
    let us2 = add(
        &f,
        "US two",
        AccountClass::Asset,
        AccountKind::Bank,
        f.usd,
        None,
    );
    let child = add(
        &f,
        "US child",
        AccountClass::Asset,
        AccountKind::Bank,
        f.usd,
        Some(f.savings_us),
    );
    let mut group = AccountDraft {
        name: AccountName::parse("US group").unwrap(),
        class: AccountClass::Asset,
        kind: Some(AccountKind::Bank),
        commodity: CommodityChoice::Existing(f.usd),
        parent: None,
        placeholder: true,
        hidden: false,
        code: None,
        description: None,
        notes: None,
        statement_ref: None,
    };
    group.placeholder = true;
    f.session.create_account(Origin::Desktop, group).unwrap();
    let usd_card = add(
        &f,
        "USD card",
        AccountClass::Liability,
        AccountKind::CreditCard,
        f.usd,
        None,
    );
    let targets = f
        .session
        .account_targets(f.savings_us, TargetPurpose::Transactions)
        .unwrap();
    assert_eq!(sorted(targets), sorted(vec![us2.id, usd_card.id]));
    let _ = child;
}

#[test]
fn children_targets_are_same_class_parents() {
    let f = Fixture::new();
    let drinks = expense(&f, "Drinks", Some(f.food));
    expense(&f, "Coffee", Some(drinks.id));
    let targets = f
        .session
        .account_targets(drinks.id, TargetPurpose::Children)
        .unwrap();
    assert_eq!(sorted(targets), sorted(vec![f.groceries, f.food]));
}

#[test]
fn targets_leave_out_hidden_accounts_and_their_subtrees() {
    let f = Fixture::new();
    let old = expense(&f, "Old", None);
    let old_child = expense(&f, "Old child", Some(old.id));
    f.session
        .set_account_hidden(Origin::Desktop, old.id, true)
        .unwrap();
    let coffee = expense(&f, "Coffee", None);
    let targets = f
        .session
        .account_targets(coffee.id, TargetPurpose::Parent)
        .unwrap();
    assert!(!targets.contains(&old.id));
    assert!(!targets.contains(&old_child.id));
    let t = f
        .session
        .account_targets(coffee.id, TargetPurpose::Transactions)
        .unwrap();
    assert!(!t.contains(&old_child.id));
}

#[test]
fn name_free_folds_case_and_ignores_the_account_itself() {
    let f = Fixture::new();
    let g = expense(&f, "Groceries", Some(f.food));
    let n = |s: &str| AccountName::parse(s).unwrap();
    assert!(
        !f.session
            .account_name_free(Some(f.food), &n("GROCERIES"), None)
            .unwrap()
    );
    assert!(
        f.session
            .account_name_free(Some(f.food), &n("GROCERIES"), Some(g.id))
            .unwrap()
    );
    assert!(
        f.session
            .account_name_free(None, &n("Something"), None)
            .unwrap()
    );
    expense(&f, "STRASSE", None);
    assert!(
        !f.session
            .account_name_free(None, &n("Straße"), None)
            .unwrap()
    );
}
