use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::history::EntityRef;
use kuducash_app::session::{AccountDraft, CommodityChoice};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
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
        statement_ref: None,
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

fn labels() -> kuducash_app::session::StartingBalanceLabels {
    kuducash_app::session::StartingBalanceLabels {
        account_name: "Starting balances".into(),
        description: "Starting balance".into(),
    }
}

fn starting(amount: rust_decimal::Decimal) -> kuducash_app::session::StartingBalance {
    kuducash_app::session::StartingBalance {
        amount,
        as_of: d(2026, 11, 1),
        labels: labels(),
    }
}

fn named(f: &Fixture, name: &str) -> kuducash_domain::account::Account {
    f.book()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.name.as_str() == name)
        .unwrap_or_else(|| panic!("no account {name}"))
}

fn txns_of(
    f: &Fixture,
    id: kuducash_domain::ids::AccountId,
) -> Vec<kuducash_domain::transaction::Transaction> {
    use kuducash_app::ports::{BookStore, StoreRead};
    BookStore::read(f.book(), |r: &dyn StoreRead| {
        let ids = r.transactions_with_splits_in(&[id])?;
        r.transactions(&ids)
    })
    .unwrap()
}

#[test]
fn feat_accounts_ac2_create_with_starting_balance_is_one_undoable_entry() {
    let f = Fixture::new();
    let before = f.history_count();
    let checking = f
        .session
        .create_account_starting(
            Origin::Desktop,
            draft_account("Main account", CommodityChoice::Currency("EUR".into())),
            Some(starting(dec!(1250.00))),
        )
        .unwrap()
        .value;
    assert_eq!(checking.class, AccountClass::Asset);
    assert_eq!(checking.kind, AccountKind::Bank);
    assert_eq!(checking.commodity, f.eur);
    let equity = named(&f, "Starting balances");
    assert_eq!(equity.class, AccountClass::Equity);
    assert_eq!(equity.kind, AccountKind::OpeningBalance);
    assert_eq!(equity.commodity, f.eur);
    let txns = txns_of(&f, checking.id);
    assert_eq!(txns.len(), 1);
    assert_eq!(txns[0].post_date, d(2026, 11, 1));
    assert_eq!(txns[0].description, "Starting balance");
    assert_eq!(f.own_balance(checking.id), dec!(1250.00));
    assert_eq!(f.own_balance(equity.id), dec!(-1250.00));
    assert_eq!(f.history_count(), before + 1);

    f.session.undo(Origin::Desktop).unwrap();
    let names: Vec<String> = f
        .book()
        .read(|r| r.accounts())
        .unwrap()
        .iter()
        .map(|a| a.name.as_str().to_owned())
        .collect();
    assert!(!names.contains(&"Main account".to_owned()));
    assert!(!names.contains(&"Starting balances".to_owned()));
    let ids = {
        use kuducash_app::ports::{BookStore, StoreRead};
        BookStore::read(f.book(), |r: &dyn StoreRead| {
            r.transactions_with_splits_in(&[checking.id, equity.id])
        })
        .unwrap()
    };
    assert!(ids.is_empty());
}

#[test]
fn feat_accounts_ac3_usd_account_uses_its_own_starting_balances_account() {
    let f = Fixture::new();
    f.session
        .create_account_starting(
            Origin::Desktop,
            draft_account("Main account", CommodityChoice::Existing(f.eur)),
            Some(starting(dec!(10))),
        )
        .unwrap();
    let eur_equity = named(&f, "Starting balances");
    let us = f
        .session
        .create_account_starting(
            Origin::Desktop,
            draft_account("US account", CommodityChoice::Existing(f.usd)),
            Some(starting(dec!(500.00))),
        )
        .unwrap()
        .value;
    let usd_equity = named(&f, "Starting balances (USD)");
    assert_eq!(usd_equity.commodity, f.usd);
    assert_eq!(f.own_balance(usd_equity.id), dec!(-500.00));
    assert_eq!(f.own_balance(us.id), dec!(500.00));
    assert_eq!(f.own_balance(eur_equity.id), dec!(-10));
}

#[test]
fn feat_accounts_ac4_credit_card_charge_is_a_negative_balance() {
    let f = Fixture::new();
    let mut dr = draft_account("Visa", CommodityChoice::Existing(f.eur));
    dr.class = AccountClass::Liability;
    dr.kind = Some(AccountKind::CreditCard);
    let visa = f
        .session
        .create_account_starting(Origin::Desktop, dr, Some(starting(dec!(-312.40))))
        .unwrap()
        .value;
    assert_eq!(f.own_balance(visa.id), dec!(-312.40));
}

#[test]
fn zero_starting_balance_creates_no_transaction() {
    let f = Fixture::new();
    let a = f
        .session
        .create_account_starting(
            Origin::Desktop,
            draft_account("Main account", CommodityChoice::Existing(f.eur)),
            Some(starting(dec!(0.00))),
        )
        .unwrap()
        .value;
    assert!(txns_of(&f, a.id).is_empty());
    assert!(
        f.book()
            .read(|r| r.accounts())
            .unwrap()
            .iter()
            .all(|a| a.kind != AccountKind::OpeningBalance)
    );
}

#[test]
fn starting_balance_on_a_security_account_is_refused() {
    let f = Fixture::new();
    let before = f.history_count();
    let mut dr = draft_account("More ACME", CommodityChoice::Existing(f.acme));
    dr.kind = Some(AccountKind::Investment);
    let err = f
        .session
        .create_account_starting(Origin::Desktop, dr, Some(starting(dec!(5))))
        .unwrap_err();
    assert_eq!(err.code(), "account.starting_balance_needs_currency");
    assert_eq!(f.history_count(), before);
}

#[test]
fn starting_balance_on_a_category_is_refused() {
    let f = Fixture::new();
    let mut dr = draft_account("Coffee", CommodityChoice::Existing(f.eur));
    dr.class = AccountClass::Expense;
    dr.kind = Some(AccountKind::Category);
    let err = f
        .session
        .create_account_starting(Origin::Desktop, dr, Some(starting(dec!(5))))
        .unwrap_err();
    assert_eq!(err.code(), "account.starting_balance_not_allowed");
}

#[test]
fn opening_balance_kind_is_reserved() {
    let f = Fixture::new();
    let mut dr = draft_account("My equity", CommodityChoice::Existing(f.eur));
    dr.class = AccountClass::Equity;
    dr.kind = Some(AccountKind::OpeningBalance);
    let err = f
        .session
        .create_account_starting(Origin::Desktop, dr, None)
        .unwrap_err();
    assert_eq!(err.code(), "account.kind_reserved");

    f.session
        .create_account_starting(
            Origin::Desktop,
            draft_account("Main account", CommodityChoice::Existing(f.eur)),
            Some(starting(dec!(1))),
        )
        .unwrap();
    let mut equity = named(&f, "Starting balances");
    equity.kind = AccountKind::Other;
    let err = f
        .session
        .update_account(Origin::Desktop, equity)
        .unwrap_err();
    assert_eq!(err.code(), "account.kind_reserved");

    let mut other = draft_account("Other equity", CommodityChoice::Existing(f.eur));
    other.class = AccountClass::Equity;
    other.kind = Some(AccountKind::Other);
    let mut other = f
        .session
        .create_account(Origin::Desktop, other)
        .unwrap()
        .value;
    other.kind = AccountKind::OpeningBalance;
    let err = f
        .session
        .update_account(Origin::Desktop, other)
        .unwrap_err();
    assert_eq!(err.code(), "account.kind_reserved");
}

fn category(
    f: &Fixture,
    name: &str,
    parent: Option<kuducash_domain::ids::AccountId>,
) -> kuducash_domain::account::Account {
    let mut dr = draft_account(name, CommodityChoice::Existing(f.eur));
    dr.class = AccountClass::Expense;
    dr.kind = Some(AccountKind::Category);
    dr.parent = parent;
    f.session.create_account(Origin::Desktop, dr).unwrap().value
}

fn parent_of(
    f: &Fixture,
    id: kuducash_domain::ids::AccountId,
) -> Option<kuducash_domain::ids::AccountId> {
    f.book()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.id == id)
        .unwrap()
        .parent
}

#[test]
fn feat_accounts_ac21_rename_is_one_entry_and_refuses_a_sibling_name() {
    let f = Fixture::new();
    let before = f.history_count();
    let c = f
        .session
        .rename_account(
            Origin::Desktop,
            f.groceries,
            AccountName::parse("Supermarket").unwrap(),
        )
        .unwrap();
    assert_eq!(c.value.name.as_str(), "Supermarket");
    assert_eq!(f.history_count(), before + 1);
    let e = f.entry(c.seq);
    assert_eq!(e.summary.key, "history.rename_account");
    category(&f, "Rent", None);
    let err = f
        .session
        .rename_account(
            Origin::Desktop,
            f.groceries,
            AccountName::parse("rent").unwrap(),
        )
        .unwrap_err();
    assert_eq!(err.code(), "account.duplicate_name");
}

#[test]
fn feat_accounts_ac13_move_into_a_same_class_parent() {
    let f = Fixture::new();
    let coffee = category(&f, "Coffee", None);
    let c = f
        .session
        .move_account(Origin::Desktop, coffee.id, Some(f.food))
        .unwrap();
    assert_eq!(parent_of(&f, coffee.id), Some(f.food));
    assert_eq!(f.entry(c.seq).summary.key, "history.move_account");
    f.session
        .move_account(Origin::Desktop, coffee.id, None)
        .unwrap();
    assert_eq!(parent_of(&f, coffee.id), None);
}

#[test]
fn feat_accounts_ac12_move_into_another_class_is_refused() {
    let f = Fixture::new();
    let coffee = category(&f, "Coffee", None);
    let err = f
        .session
        .move_account(Origin::Desktop, coffee.id, Some(f.checking))
        .unwrap_err();
    assert_eq!(err.code(), "account.class_mismatch");
}

#[test]
fn feat_accounts_ac14_move_into_a_name_collision_is_refused() {
    let f = Fixture::new();
    category(&f, "Groceries", Some(f.food));
    let before = f.history_count();
    let err = f
        .session
        .move_account(Origin::Desktop, f.groceries, Some(f.food))
        .unwrap_err();
    assert_eq!(err.code(), "account.duplicate_name");
    assert_eq!(f.history_count(), before);
    assert_eq!(parent_of(&f, f.groceries), None);
}

#[test]
fn move_below_itself_is_refused() {
    let f = Fixture::new();
    let drinks = category(&f, "Drinks", Some(f.food));
    let err = f
        .session
        .move_account(Origin::Desktop, f.food, Some(drinks.id))
        .unwrap_err();
    assert_eq!(err.code(), "account.cycle");
}

#[test]
fn feat_accounts_ac15_hidden_account_still_counts_in_net_worth() {
    use kuducash_app::queries::sidebar::{CategoryPeriod, SignMode};
    let f = Fixture::new();
    let old = f
        .session
        .create_account_starting(
            Origin::Desktop,
            draft_account("Old savings", CommodityChoice::Existing(f.eur)),
            Some(starting(dec!(120.00))),
        )
        .unwrap()
        .value;
    let today = d(2026, 12, 7);
    let worth = || {
        f.session
            .sidebar_balances(today, CategoryPeriod::ThisMonth, SignMode::Plain)
            .unwrap()
            .net_worth
    };
    let before = worth();
    let c = f
        .session
        .set_account_hidden(Origin::Desktop, old.id, true)
        .unwrap();
    assert!(c.value.hidden);
    assert_eq!(f.entry(c.seq).summary.key, "history.hide_account");
    assert_eq!(worth(), before);
    f.session.undo(Origin::Desktop).unwrap();
    assert!(!named(&f, "Old savings").hidden);
    let c = f
        .session
        .set_account_hidden(Origin::Desktop, old.id, false)
        .unwrap();
    assert_eq!(f.entry(c.seq).summary.key, "history.unhide_account");
}

#[test]
fn statement_ref_is_stored_and_empty_means_none() {
    let f = Fixture::new();
    let read = |f: &Fixture| {
        f.book()
            .read(|r| r.accounts())
            .unwrap()
            .into_iter()
            .find(|a| a.id == f.checking)
            .unwrap()
    };
    let mut a = read(&f);
    a.statement_ref = Some("DE89370400440532013000".into());
    f.session
        .update_account(Origin::Desktop, a.clone())
        .unwrap();
    assert_eq!(
        read(&f).statement_ref.as_deref(),
        Some("DE89370400440532013000")
    );
    a.statement_ref = Some(String::new());
    f.session
        .update_account(Origin::Desktop, a.clone())
        .unwrap();
    assert_eq!(read(&f).statement_ref, None);
    a.statement_ref = Some("D".repeat(65));
    let err = f.session.update_account(Origin::Desktop, a).unwrap_err();
    assert_eq!(err.code(), "account.field_too_long");
}

fn sample_layout() -> kuducash_domain::account::CsvLayout {
    use kuducash_domain::account::*;
    CsvLayout {
        settings: CsvFileSettings {
            encoding: CsvEncoding::Utf8,
            separator: CsvSeparator::Semicolon,
            skip_top: 1,
            skip_bottom: 0,
            header: false,
        },
        roles: vec![CsvRole::Date, CsvRole::Amount],
        header_texts: None,
        reverse_signs: false,
        direction_in: String::new(),
        direction_out: String::new(),
        date_format: CsvDateFormat::Ymd,
        decimal: DecimalSeparator::Point,
    }
}

fn checking(f: &Fixture) -> kuducash_domain::account::Account {
    f.book()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.id == f.checking)
        .unwrap()
}

#[test]
fn update_account_keeps_csv_layout() {
    let f = Fixture::new();
    let mut a = checking(&f);
    a.csv_layout = Some(sample_layout());
    f.session.update_account(Origin::Desktop, a).unwrap();
    // An edit that doesn't mention the layout (it can't carry one) keeps the stored one.
    let mut edit = checking(&f);
    edit.csv_layout = None;
    edit.name = AccountName::parse("Main account").unwrap();
    f.session
        .update_account_edit(Origin::Desktop, edit, false)
        .unwrap();
    assert_eq!(checking(&f).csv_layout, Some(sample_layout()));
}

#[test]
fn feat_import_csv_ac22_forget_layout_is_undoable() {
    let f = Fixture::new();
    let mut a = checking(&f);
    a.csv_layout = Some(sample_layout());
    f.session.update_account(Origin::Desktop, a).unwrap();
    let mut edit = checking(&f);
    edit.csv_layout = None;
    f.session
        .update_account_edit(Origin::Desktop, edit, true)
        .unwrap();
    assert_eq!(checking(&f).csv_layout, None);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(checking(&f).csv_layout, Some(sample_layout()));
}
