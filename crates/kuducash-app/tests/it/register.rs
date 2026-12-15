use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::queries::register::{
    RegisterFilter, RegisterOrder, RegisterPage, RegisterQuery, RegisterScope, RowStatus,
};
use kuducash_app::queries::sidebar::SignMode;
use kuducash_app::session::{AccountDraft, CommodityChoice, TransactionDraft};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::AccountId;
use kuducash_domain::money::Money;
use kuducash_domain::search::SearchTerm;
use kuducash_domain::transaction::ReconcileState;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn q(account: AccountId, order: RegisterOrder) -> RegisterQuery {
    RegisterQuery {
        scope: RegisterScope {
            account,
            include_subaccounts: false,
        },
        order,
        sign: SignMode::Plain,
        filter: None,
    }
}

fn scoped(account: AccountId, include: bool, sign: SignMode) -> RegisterQuery {
    RegisterQuery {
        scope: RegisterScope {
            account,
            include_subaccounts: include,
        },
        order: RegisterOrder::OldestFirst,
        sign,
        filter: None,
    }
}

fn oldest(f: &Fixture, q: &RegisterQuery) -> RegisterPage {
    f.session.register_page(q, 0, 500).unwrap()
}

fn amounts(page: &RegisterPage) -> Vec<Decimal> {
    page.rows.iter().map(|r| r.amounts[0].amount()).collect()
}

fn balances(page: &RegisterPage) -> Vec<Option<Decimal>> {
    page.rows.iter().map(|r| r.balance).collect()
}

fn new_account(
    f: &Fixture,
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    commodity: kuducash_domain::ids::CommodityId,
    parent: Option<AccountId>,
    placeholder: bool,
) -> AccountId {
    f.session
        .create_account(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse(name).unwrap(),
                class,
                kind: Some(kind),
                commodity: CommodityChoice::Existing(commodity),
                parent,
                placeholder,
                hidden: false,
                code: None,
                description: None,
                notes: None,
                statement_ref: None,
            },
        )
        .unwrap()
        .value
        .id
}

fn txn(
    f: &Fixture,
    day: jiff::civil::Date,
    splits: &[(AccountId, Decimal, Decimal)],
) -> kuducash_domain::transaction::Transaction {
    f.session
        .create_transaction(Origin::Desktop, draft(f.eur, day, "T", splits))
        .unwrap()
        .value
}

fn payment(f: &Fixture, day: jiff::civil::Date, amount: Decimal) -> TransactionDraft {
    draft(
        f.eur,
        day,
        "Payment",
        &[
            (f.checking, amount, amount),
            (f.groceries, -amount, -amount),
        ],
    )
}

#[test]
fn a_transaction_with_two_splits_in_the_account_is_one_row_with_the_sum() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 1),
                "Two",
                &[
                    (f.checking, dec!(10.00), dec!(10.00)),
                    (f.checking, dec!(5.00), dec!(5.00)),
                    (f.groceries, dec!(-15.00), dec!(-15.00)),
                ],
            ),
        )
        .unwrap()
        .value;
    let page = f
        .session
        .register_page(&q(f.checking, RegisterOrder::NewestFirst), 0, 50)
        .unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.rows.len(), 1);
    assert_eq!(page.rows[0].transaction, t);
    assert_eq!(
        (
            page.rows[0].amounts[0].amount(),
            page.rows[0].balance.unwrap()
        ),
        (dec!(15.00), dec!(15.00))
    );
}

#[test]
fn newest_first_pages_and_go_to_date() {
    let f = Fixture::new();
    let drafts = (1..=30)
        .map(|day| payment(&f, d(2026, 3, day), dec!(1.00)))
        .collect();
    f.session
        .create_transactions(Origin::Desktop, drafts)
        .unwrap();
    let page = f
        .session
        .register_page(&q(f.checking, RegisterOrder::NewestFirst), 0, 10)
        .unwrap();
    assert_eq!((page.total, page.offset), (30, 0));
    assert_eq!(page.rows[0].transaction.post_date, d(2026, 3, 30));
    let balances: Vec<Decimal> = page.rows.iter().map(|r| r.balance.unwrap()).collect();
    assert_eq!(
        balances,
        (21..=30)
            .rev()
            .map(|n| Decimal::new(n * 100, 2))
            .collect::<Vec<_>>()
    );
    let last = f
        .session
        .register_page(&q(f.checking, RegisterOrder::NewestFirst), 25, 10)
        .unwrap();
    assert_eq!(last.rows.len(), 5);
    assert_eq!(last.rows[4].balance.unwrap(), dec!(1.00));
    let oldest = f
        .session
        .register_page(&q(f.checking, RegisterOrder::OldestFirst), 0, 3)
        .unwrap();
    assert_eq!(oldest.rows[0].transaction.post_date, d(2026, 3, 1));
    let go = |order, day| {
        f.session
            .register_go_to_date(&q(f.checking, order), day)
            .unwrap()
    };
    assert_eq!(go(RegisterOrder::NewestFirst, d(2026, 3, 5)), 25);
    assert_eq!(go(RegisterOrder::OldestFirst, d(2026, 3, 5)), 4);
    assert_eq!(go(RegisterOrder::OldestFirst, d(2026, 2, 1)), 0);
    assert_eq!(go(RegisterOrder::NewestFirst, d(2026, 2, 1)), 29);
    let t = &oldest.rows[2].transaction;
    assert_eq!(
        f.session
            .register_position_of(&q(f.checking, RegisterOrder::NewestFirst), t.id)
            .unwrap(),
        Some(27)
    );
}

#[test]
fn an_empty_register_has_no_rows() {
    let f = Fixture::new();
    let page = f
        .session
        .register_page(&q(f.checking, RegisterOrder::NewestFirst), 0, 50)
        .unwrap();
    assert_eq!((page.total, page.rows.len()), (0, 0));
    assert_eq!(
        f.session
            .register_go_to_date(&q(f.checking, RegisterOrder::NewestFirst), d(2026, 1, 1))
            .unwrap(),
        0
    );
}

#[test]
fn a_voided_transaction_is_a_row_of_zero() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(Origin::Desktop, payment(&f, d(2026, 3, 1), dec!(7.00)))
        .unwrap()
        .value;
    f.session
        .void_transaction(Origin::Desktop, t.id, "x")
        .unwrap();
    let page = f
        .session
        .register_page(&q(f.checking, RegisterOrder::OldestFirst), 0, 50)
        .unwrap();
    assert_eq!(
        (
            page.rows[0].amounts[0].amount(),
            page.rows[0].balance.unwrap()
        ),
        (dec!(0.00), dec!(0.00))
    );
}

#[test]
fn moving_a_split_to_another_account_and_undoing_keeps_both_registers_right() {
    let f = Fixture::new();
    let cash = f
        .session
        .create_account(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse("Cash").unwrap(),
                class: AccountClass::Asset,
                kind: Some(AccountKind::Cash),
                commodity: CommodityChoice::Existing(f.eur),
                parent: None,
                placeholder: false,
                hidden: false,
                code: None,
                description: None,
                notes: None,
                statement_ref: None,
            },
        )
        .unwrap()
        .value
        .id;
    let drafts = (0..1100)
        .map(|i| {
            payment(
                &f,
                d(2026, 1, 1) + jiff::Span::new().days(i % 300),
                dec!(1.00),
            )
        })
        .collect();
    let all = f
        .session
        .create_transactions(Origin::Desktop, drafts)
        .unwrap()
        .value;
    let last_balance = |account| {
        let total = f
            .session
            .register_page(&q(account, RegisterOrder::NewestFirst), 0, 1)
            .unwrap();
        total
            .rows
            .first()
            .map(|r| r.balance.unwrap())
            .unwrap_or_default()
    };
    assert_eq!(last_balance(f.checking), dec!(1100.00));
    // Move the earliest transaction's Checking split to Cash.
    let first = all
        .iter()
        .min_by_key(|t| (t.post_date, t.entered_at, t.id))
        .unwrap();
    let mut edit = payment(&f, first.post_date, dec!(1.00));
    for (s, old) in edit.splits.iter_mut().zip(&first.splits) {
        s.id = Some(old.id);
    }
    edit.splits[0].account = cash;
    f.session
        .update_transaction(Origin::Desktop, first.id, edit)
        .unwrap();
    assert_eq!(last_balance(f.checking), dec!(1099.00));
    assert_eq!(last_balance(cash), dec!(1.00));
    assert_eq!(f.own_balance(f.checking), dec!(1099.00));
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(last_balance(f.checking), dec!(1100.00));
    assert_eq!(last_balance(cash), dec!(0));
}

#[test]
fn a_page_size_over_500_or_of_zero_is_rejected() {
    let f = Fixture::new();
    for limit in [0, 501] {
        let err = f
            .session
            .register_page(&q(f.checking, RegisterOrder::NewestFirst), 0, limit)
            .unwrap_err();
        assert_eq!(err.code(), "app.page_size");
    }
}

#[test]
fn register_rows_and_drafts_keep_amounts_and_names_out_of_debug_output() {
    let f = Fixture::new();
    f.session
        .create_transaction(Origin::Desktop, payment(&f, d(2026, 3, 1), dec!(42.57)))
        .unwrap();
    let page = f
        .session
        .register_page(&q(f.checking, RegisterOrder::NewestFirst), 0, 10)
        .unwrap();
    let text = format!("{:?}", page.rows[0]);
    assert!(!text.contains("42.57"), "{text}");
    let row = kuducash_app::ports::RegisterRow {
        transaction: page.rows[0].transaction.id,
        amount: dec!(42.57),
        balance: dec!(1234.56),
    };
    let text = format!("{row:?}");
    assert!(
        !text.contains("42.57") && !text.contains("1234.56"),
        "{text}"
    );
    let draft = kuducash_app::session::SecurityDraft {
        namespace: "XETRA".into(),
        symbol: "SECRETSYM".into(),
        name: "Secret Holdings".into(),
        scale: 4,
    };
    let text = format!("{draft:?}");
    assert!(
        !text.contains("SECRETSYM") && !text.contains("Secret Holdings"),
        "{text}"
    );
}

#[test]
fn feat_register_ac4_credit_card_balance_is_negative_in_plain_signs() {
    let f = Fixture::new();
    let visa = new_account(
        &f,
        "Visa",
        AccountClass::Liability,
        AccountKind::CreditCard,
        f.eur,
        None,
        false,
    );
    txn(
        &f,
        d(2026, 3, 1),
        &[
            (visa, dec!(-312.40), dec!(-312.40)),
            (f.groceries, dec!(312.40), dec!(312.40)),
        ],
    );
    txn(
        &f,
        d(2026, 3, 2),
        &[
            (visa, dec!(-20.00), dec!(-20.00)),
            (f.groceries, dec!(20.00), dec!(20.00)),
        ],
    );
    let page = oldest(&f, &scoped(visa, false, SignMode::Plain));
    assert_eq!(amounts(&page), vec![dec!(-312.40), dec!(-20.00)]);
    assert_eq!(
        balances(&page),
        vec![Some(dec!(-312.40)), Some(dec!(-332.40))]
    );
}

#[test]
fn feat_register_ac5_expense_register_shows_spent_positive() {
    let f = Fixture::new();
    txn(
        &f,
        d(2026, 3, 1),
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    txn(
        &f,
        d(2026, 3, 2),
        &[
            (f.checking, dec!(10.00), dec!(10.00)),
            (f.groceries, dec!(-10.00), dec!(-10.00)),
        ],
    );
    let page = oldest(&f, &scoped(f.groceries, false, SignMode::Plain));
    assert_eq!(amounts(&page), vec![dec!(42.50), dec!(-10.00)]);
    assert_eq!(balances(&page), vec![Some(dec!(42.50)), Some(dec!(32.50))]);
}

#[test]
fn income_register_negates_in_plain_and_not_in_expert() {
    let f = Fixture::new();
    txn(
        &f,
        d(2026, 3, 1),
        &[
            (f.checking, dec!(2400.00), dec!(2400.00)),
            (f.salary, dec!(-2400.00), dec!(-2400.00)),
        ],
    );
    let plain = oldest(&f, &scoped(f.salary, false, SignMode::Plain));
    assert_eq!(amounts(&plain), vec![dec!(2400.00)]);
    assert_eq!(balances(&plain), vec![Some(dec!(2400.00))]);
    let expert = oldest(&f, &scoped(f.salary, false, SignMode::Expert));
    assert_eq!(amounts(&expert), vec![dec!(-2400.00)]);
    assert_eq!(balances(&expert), vec![Some(dec!(-2400.00))]);
}

#[test]
fn feat_register_ac12_voided_row_has_zero_effect_and_its_original_amount() {
    let f = Fixture::new();
    txn(
        &f,
        d(2026, 3, 1),
        &[
            (f.checking, dec!(100.00), dec!(100.00)),
            (f.salary, dec!(-100.00), dec!(-100.00)),
        ],
    );
    let v = txn(
        &f,
        d(2026, 3, 2),
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    txn(
        &f,
        d(2026, 3, 3),
        &[
            (f.checking, dec!(-7.50), dec!(-7.50)),
            (f.groceries, dec!(7.50), dec!(7.50)),
        ],
    );
    f.session
        .void_transaction(Origin::Desktop, v.id, "cheque cancelled")
        .unwrap();
    let page = oldest(&f, &scoped(f.checking, false, SignMode::Plain));
    assert_eq!(amounts(&page), vec![dec!(100.00), dec!(0), dec!(-7.50)]);
    assert_eq!(
        balances(&page),
        vec![Some(dec!(100.00)), Some(dec!(100.00)), Some(dec!(92.50))]
    );
    assert_eq!(
        page.rows[1].voided_amounts,
        vec![Money::new(dec!(-42.50), f.eur)]
    );
    assert!(page.rows[0].voided_amounts.is_empty());
}

#[test]
fn row_status_is_the_lowest_state_of_the_scopes_splits() {
    let f = Fixture::new();
    let states = |a: ReconcileState, b: ReconcileState| {
        let mut dr = draft(
            f.eur,
            d(2026, 3, 1),
            "Two",
            &[
                (f.checking, dec!(1.00), dec!(1.00)),
                (f.checking, dec!(2.00), dec!(2.00)),
                (f.groceries, dec!(-3.00), dec!(-3.00)),
            ],
        );
        dr.splits[0].reconcile = a;
        dr.splits[1].reconcile = b;
        f.session
            .create_transaction(Origin::Desktop, dr)
            .unwrap()
            .value
            .id
    };
    let rec = || ReconcileState::Reconciled { on: d(2026, 3, 31) };
    let t1 = states(ReconcileState::Cleared, ReconcileState::NotReconciled);
    let t2 = states(ReconcileState::Cleared, rec());
    let t3 = states(rec(), rec());
    let page = oldest(&f, &scoped(f.checking, false, SignMode::Plain));
    let status = |id| {
        page.rows
            .iter()
            .find(|r| r.transaction.id == id)
            .unwrap()
            .status
    };
    assert_eq!(status(t1), RowStatus::NotReconciled);
    assert_eq!(status(t2), RowStatus::Cleared);
    assert_eq!(status(t3), RowStatus::Reconciled);
}

#[test]
fn feat_register_ac21_subaccount_register_shows_the_total_balance() {
    let f = Fixture::new();
    let food = new_account(
        &f,
        "Food stuff",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        None,
        false,
    );
    let groc = new_account(
        &f,
        "Groceries",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        Some(food),
        false,
    );
    txn(
        &f,
        d(2026, 3, 1),
        &[
            (f.checking, dec!(-10.00), dec!(-10.00)),
            (food, dec!(10.00), dec!(10.00)),
        ],
    );
    txn(
        &f,
        d(2026, 3, 2),
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (groc, dec!(42.50), dec!(42.50)),
        ],
    );
    txn(
        &f,
        d(2026, 3, 3),
        &[
            (f.checking, dec!(-7.50), dec!(-7.50)),
            (groc, dec!(7.50), dec!(7.50)),
        ],
    );
    let with = oldest(&f, &scoped(food, true, SignMode::Plain));
    assert_eq!(with.total, 3);
    assert_eq!(
        balances(&with),
        vec![Some(dec!(10.00)), Some(dec!(52.50)), Some(dec!(60.00))]
    );
    let without = oldest(&f, &scoped(food, false, SignMode::Plain));
    assert_eq!(without.total, 1);
}

#[test]
fn placeholder_register_always_includes_subaccounts() {
    let f = Fixture::new();
    let groc = new_account(
        &f,
        "Fresh",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        Some(f.food),
        false,
    );
    txn(
        &f,
        d(2026, 3, 2),
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (groc, dec!(42.50), dec!(42.50)),
        ],
    );
    let page = oldest(&f, &scoped(f.food, false, SignMode::Plain));
    assert_eq!(page.total, 1);
    assert_eq!(balances(&page), vec![Some(dec!(42.50))]);
}

#[test]
fn subaccount_register_nets_a_transfer_inside_the_scope() {
    let f = Fixture::new();
    let food = new_account(
        &f,
        "Food stuff",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        None,
        true,
    );
    let groc = new_account(
        &f,
        "Groceries",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        Some(food),
        false,
    );
    let rest = new_account(
        &f,
        "Restaurants",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        Some(food),
        false,
    );
    txn(
        &f,
        d(2026, 3, 1),
        &[
            (f.checking, dec!(-20.00), dec!(-20.00)),
            (groc, dec!(20.00), dec!(20.00)),
        ],
    );
    txn(
        &f,
        d(2026, 3, 2),
        &[
            (groc, dec!(-5.00), dec!(-5.00)),
            (rest, dec!(5.00), dec!(5.00)),
        ],
    );
    let page = oldest(&f, &scoped(food, true, SignMode::Plain));
    assert_eq!(page.total, 2);
    assert_eq!(amounts(&page), vec![dec!(20.00), dec!(0)]);
    assert_eq!(balances(&page), vec![Some(dec!(20.00)), Some(dec!(20.00))]);
}

#[test]
fn mixed_commodity_scope_has_no_balance_and_amounts_per_commodity() {
    let f = Fixture::new();
    let assets = new_account(
        &f,
        "Savings group",
        AccountClass::Asset,
        AccountKind::Other,
        f.eur,
        None,
        true,
    );
    let eur = new_account(
        &f,
        "Savings",
        AccountClass::Asset,
        AccountKind::Bank,
        f.eur,
        Some(assets),
        false,
    );
    let usd = new_account(
        &f,
        "Dollars",
        AccountClass::Asset,
        AccountKind::Bank,
        f.usd,
        Some(assets),
        false,
    );
    txn(
        &f,
        d(2026, 3, 1),
        &[
            (eur, dec!(10.00), dec!(10.00)),
            (f.salary, dec!(-10.00), dec!(-10.00)),
        ],
    );
    txn(
        &f,
        d(2026, 3, 2),
        &[
            (eur, dec!(-92.00), dec!(-92.00)),
            (usd, dec!(92.00), dec!(100.00)),
        ],
    );
    let page = oldest(&f, &scoped(assets, true, SignMode::Plain));
    assert_eq!(balances(&page), vec![None, None]);
    let mut expected = vec![
        Money::new(dec!(-92.00), f.eur),
        Money::new(dec!(100.00), f.usd),
    ];
    expected.sort_by_key(Money::commodity);
    assert_eq!(page.rows[1].amounts, expected);
}

#[test]
fn feat_register_ac25_security_row_has_shares_value_and_price() {
    let f = Fixture::new();
    txn(
        &f,
        d(2026, 3, 1),
        &[
            (f.acme_shares, dec!(1000.00), dec!(5.0000)),
            (f.checking, dec!(-1000.00), dec!(-1000.00)),
        ],
    );
    let page = oldest(&f, &scoped(f.acme_shares, false, SignMode::Plain));
    let row = &page.rows[0];
    assert_eq!(row.amounts, vec![Money::new(dec!(5.0000), f.acme)]);
    let sec = row.security.as_ref().unwrap();
    assert_eq!(sec.value, dec!(1000.00));
    assert_eq!(sec.price, Some(dec!(200)));
    assert_eq!(row.balance, Some(dec!(5.0000)));
    let cash = oldest(&f, &scoped(f.checking, false, SignMode::Plain));
    assert!(cash.rows[0].security.is_none());
}

#[test]
fn register_query_on_a_missing_account_is_not_found() {
    let f = Fixture::new();
    let missing = AccountId::from_uuid(uuid::Uuid::from_u128(999));
    let err = f
        .session
        .register_page(&q(missing, RegisterOrder::NewestFirst), 0, 10)
        .unwrap_err();
    assert_eq!(err.code(), "app.not_found");
}

fn filtered(account: AccountId, filter: RegisterFilter) -> RegisterQuery {
    RegisterQuery {
        filter: Some(filter),
        ..scoped(account, false, SignMode::Plain)
    }
}

fn described(
    f: &Fixture,
    day: jiff::civil::Date,
    description: &str,
    amount: Decimal,
) -> kuducash_domain::transaction::Transaction {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                day,
                description,
                &[
                    (f.checking, -amount, -amount),
                    (f.groceries, amount, amount),
                ],
            ),
        )
        .unwrap()
        .value
}

#[test]
fn feat_register_ac22_filter_keeps_full_history_balances() {
    let f = Fixture::new();
    let mut rewe = Vec::new();
    for i in 0..40i64 {
        let day = d(2025, 1, 1)
            .checked_add(jiff::Span::new().days(i * 17))
            .unwrap();
        let t = described(&f, day, "Bakery", Decimal::new(100 + i, 2));
        let _ = t;
    }
    for day in [3, 10, 17] {
        rewe.push(described(&f, d(2026, 11, day), "REWE Markt", dec!(42.50)).id);
    }
    let all = oldest(&f, &scoped(f.checking, false, SignMode::Plain));
    let page = oldest(
        &f,
        &filtered(
            f.checking,
            RegisterFilter {
                from: Some(d(2026, 11, 1)),
                to: Some(d(2026, 11, 30)),
                terms: vec![SearchTerm::word("rewe")],
                ..RegisterFilter::default()
            },
        ),
    );
    assert_eq!((page.matched, page.total), (3, 43));
    let ids: Vec<_> = page.rows.iter().map(|r| r.transaction.id).collect();
    assert_eq!(ids, rewe);
    for row in &page.rows {
        let same = all
            .rows
            .iter()
            .find(|r| r.transaction.id == row.transaction.id)
            .unwrap();
        assert_eq!(row.balance, same.balance);
    }
}

#[test]
fn text_matches_memo_number_and_other_account_name_accent_insensitively() {
    let f = Fixture::new();
    let cafe = new_account(
        &f,
        "Café Central",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        None,
        false,
    );
    let mut memo = draft(
        f.eur,
        d(2026, 3, 1),
        "A",
        &[
            (f.checking, dec!(-1), dec!(-1)),
            (f.groceries, dec!(1), dec!(1)),
        ],
    );
    memo.splits[0].memo = "Wöchentlich".into();
    let memo = f
        .session
        .create_transaction(Origin::Desktop, memo)
        .unwrap()
        .value
        .id;
    let mut num = draft(
        f.eur,
        d(2026, 3, 2),
        "B",
        &[
            (f.checking, dec!(-2), dec!(-2)),
            (f.groceries, dec!(2), dec!(2)),
        ],
    );
    num.number = Some("1042".into());
    let num = f
        .session
        .create_transaction(Origin::Desktop, num)
        .unwrap()
        .value
        .id;
    let other = txn(
        &f,
        d(2026, 3, 3),
        &[(f.checking, dec!(-3), dec!(-3)), (cafe, dec!(3), dec!(3))],
    )
    .id;
    let find = |text: &str| -> Vec<_> {
        oldest(
            &f,
            &filtered(
                f.checking,
                RegisterFilter {
                    terms: vec![SearchTerm::word(text)],
                    ..RegisterFilter::default()
                },
            ),
        )
        .rows
        .iter()
        .map(|r| r.transaction.id)
        .collect()
    };
    assert_eq!(find("wochent"), vec![memo]);
    assert_eq!(find("104"), vec![num]);
    assert_eq!(find("cafe"), vec![other]);
    assert!(
        find("checking").is_empty(),
        "this account's own name doesn't match"
    );
}

#[test]
fn amount_filter_matches_magnitude() {
    let f = Fixture::new();
    let plain = described(&f, d(2026, 3, 1), "One", dec!(42.50)).id;
    described(&f, d(2026, 3, 2), "Two", dec!(10.00));
    let three = txn(
        &f,
        d(2026, 3, 3),
        &[
            (f.checking, dec!(-100.00), dec!(-100.00)),
            (f.groceries, dec!(42.50), dec!(42.50)),
            (f.salary, dec!(57.50), dec!(57.50)),
        ],
    )
    .id;
    let page = oldest(
        &f,
        &filtered(
            f.checking,
            RegisterFilter {
                terms: vec![SearchTerm::amount_word("42,50", dec!(42.50))],
                ..RegisterFilter::default()
            },
        ),
    );
    let ids: Vec<_> = page.rows.iter().map(|r| r.transaction.id).collect();
    assert_eq!(ids, vec![plain, three]);
}

#[test]
fn status_filter_uses_the_row_status() {
    let f = Fixture::new();
    described(&f, d(2026, 3, 1), "One", dec!(1.00));
    let mut c = draft(
        f.eur,
        d(2026, 3, 2),
        "Two",
        &[
            (f.checking, dec!(-2), dec!(-2)),
            (f.groceries, dec!(2), dec!(2)),
        ],
    );
    c.splits[0].reconcile = ReconcileState::Cleared;
    let cleared = f
        .session
        .create_transaction(Origin::Desktop, c)
        .unwrap()
        .value
        .id;
    let page = oldest(
        &f,
        &filtered(
            f.checking,
            RegisterFilter {
                status: Some(RowStatus::Cleared),
                ..RegisterFilter::default()
            },
        ),
    );
    let ids: Vec<_> = page.rows.iter().map(|r| r.transaction.id).collect();
    assert_eq!(ids, vec![cleared]);
    assert_eq!(page.total, 2);
}

#[test]
fn voided_rows_match_by_original_amount() {
    let f = Fixture::new();
    described(&f, d(2026, 3, 1), "Bakery", dec!(5.00));
    let v = described(&f, d(2026, 3, 2), "REWE", dec!(42.50)).id;
    f.session
        .void_transaction(Origin::Desktop, v, "duplicate")
        .unwrap();
    for filter in [
        RegisterFilter {
            terms: vec![SearchTerm::word("rewe")],
            ..RegisterFilter::default()
        },
        RegisterFilter {
            terms: vec![SearchTerm::amount_word("42.50", dec!(42.50))],
            ..RegisterFilter::default()
        },
    ] {
        let page = oldest(&f, &filtered(f.checking, filter));
        assert_eq!(page.rows.len(), 1);
        assert_eq!(page.rows[0].transaction.id, v);
        assert_eq!(page.rows[0].balance, Some(dec!(-5.00)));
    }
}

#[test]
fn go_to_date_and_position_of_respect_the_filter() {
    let f = Fixture::new();
    let mut rewe = Vec::new();
    for day in 1..=20 {
        let name = if day % 5 == 0 { "REWE" } else { "Bakery" };
        let t = described(&f, d(2026, 3, day), name, dec!(1.00));
        if day % 5 == 0 {
            rewe.push(t.id);
        }
    }
    let other = described(&f, d(2026, 3, 21), "Bakery", dec!(1.00)).id;
    let q = RegisterQuery {
        order: RegisterOrder::OldestFirst,
        ..filtered(
            f.checking,
            RegisterFilter {
                terms: vec![SearchTerm::word("rewe")],
                ..RegisterFilter::default()
            },
        )
    };
    // Matches on 5, 10, 15, 20: the last one on or before the 12th is the 10th (index 1).
    assert_eq!(
        f.session.register_go_to_date(&q, d(2026, 3, 12)).unwrap(),
        1
    );
    assert_eq!(
        f.session.register_position_of(&q, rewe[2]).unwrap(),
        Some(2)
    );
    assert_eq!(f.session.register_position_of(&q, other).unwrap(), None);
    let newest = RegisterQuery {
        order: RegisterOrder::NewestFirst,
        ..q
    };
    assert_eq!(
        f.session.register_position_of(&newest, rewe[0]).unwrap(),
        Some(3)
    );
}

fn summary(
    f: &Fixture,
    account: AccountId,
    today: jiff::civil::Date,
) -> kuducash_app::queries::register::RegisterSummary {
    f.session
        .register_summary(
            &RegisterScope {
                account,
                include_subaccounts: true,
            },
            SignMode::Plain,
            today,
        )
        .unwrap()
}

#[test]
fn feat_register_ac11_summary_separates_upcoming() {
    let f = Fixture::new();
    described(&f, d(2026, 12, 6), "In", dec!(-100.00));
    described(&f, d(2026, 12, 7), "Today", dec!(20.00));
    let s = summary(&f, f.checking, d(2026, 12, 7));
    assert_eq!(s.balance, vec![Money::new(dec!(80.00), f.eur)]);
    assert_eq!(s.including_upcoming, None);
    described(&f, d(2026, 12, 14), "Rent", dec!(50.00));
    let s = summary(&f, f.checking, d(2026, 12, 7));
    assert_eq!(s.balance, vec![Money::new(dec!(80.00), f.eur)]);
    assert_eq!(
        s.including_upcoming,
        Some(vec![Money::new(dec!(30.00), f.eur)])
    );
}

#[test]
fn feat_register_ac1_empty_account_summary_is_zero() {
    let f = Fixture::new();
    let s = summary(&f, f.checking, d(2026, 12, 7));
    assert_eq!(s.balance, vec![Money::zero(f.eur)]);
    assert_eq!(s.cleared, vec![Money::zero(f.eur)]);
    assert_eq!(s.including_upcoming, None);
    assert!(!s.has_numbers);
    assert!(!s.mixed);
}

#[test]
fn cleared_sums_cleared_and_reconciled_and_is_empty_for_categories() {
    let f = Fixture::new();
    let make = |amount: Decimal, state: ReconcileState| {
        let mut t = draft(
            f.eur,
            d(2026, 3, 1),
            "X",
            &[
                (f.checking, amount, amount),
                (f.groceries, -amount, -amount),
            ],
        );
        t.splits[0].reconcile = state;
        f.session.create_transaction(Origin::Desktop, t).unwrap();
    };
    make(dec!(2400.00), ReconcileState::Cleared);
    make(
        dec!(-42.50),
        ReconcileState::Reconciled { on: d(2026, 3, 31) },
    );
    make(dec!(-950.00), ReconcileState::NotReconciled);
    let s = summary(&f, f.checking, d(2026, 12, 7));
    assert_eq!(s.cleared, vec![Money::new(dec!(2357.50), f.eur)]);
    assert_eq!(s.balance, vec![Money::new(dec!(1407.50), f.eur)]);
    assert!(summary(&f, f.groceries, d(2026, 12, 7)).cleared.is_empty());
}

#[test]
fn summary_of_a_mixed_scope_is_per_commodity() {
    let f = Fixture::new();
    let assets = new_account(
        &f,
        "Savings group",
        AccountClass::Asset,
        AccountKind::Other,
        f.eur,
        None,
        true,
    );
    let eur = new_account(
        &f,
        "Savings",
        AccountClass::Asset,
        AccountKind::Bank,
        f.eur,
        Some(assets),
        false,
    );
    let usd = new_account(
        &f,
        "Dollars",
        AccountClass::Asset,
        AccountKind::Bank,
        f.usd,
        Some(assets),
        false,
    );
    txn(
        &f,
        d(2026, 3, 1),
        &[
            (eur, dec!(10.00), dec!(10.00)),
            (f.salary, dec!(-10.00), dec!(-10.00)),
        ],
    );
    txn(
        &f,
        d(2026, 3, 2),
        &[
            (eur, dec!(-9.20), dec!(-9.20)),
            (usd, dec!(9.20), dec!(10.00)),
        ],
    );
    let s = summary(&f, assets, d(2026, 12, 7));
    assert!(s.mixed);
    let mut expected = vec![
        Money::new(dec!(0.80), f.eur),
        Money::new(dec!(10.00), f.usd),
    ];
    expected.sort_by_key(Money::commodity);
    assert_eq!(s.balance, expected);
}

#[test]
fn has_numbers_reflects_any_row_with_a_number() {
    let f = Fixture::new();
    described(&f, d(2026, 3, 1), "A", dec!(1.00));
    assert!(!summary(&f, f.checking, d(2026, 12, 7)).has_numbers);
    let mut t = draft(
        f.eur,
        d(2026, 3, 2),
        "B",
        &[
            (f.checking, dec!(-1), dec!(-1)),
            (f.groceries, dec!(1), dec!(1)),
        ],
    );
    t.number = Some("1042".into());
    f.session.create_transaction(Origin::Desktop, t).unwrap();
    assert!(summary(&f, f.checking, d(2026, 12, 7)).has_numbers);
    assert!(summary(&f, f.groceries, d(2026, 12, 7)).has_numbers);
}

/// A −210.00 purchase from Checking split into three categories (FEAT-REGISTER-AC39).
fn ikea(f: &Fixture) -> (kuducash_domain::transaction::Transaction, AccountId) {
    let household = new_account(
        f,
        "Household",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        None,
        false,
    );
    let t = txn(
        f,
        d(2026, 11, 25),
        &[
            (f.checking, dec!(-210.00), dec!(-210.00)),
            (f.groceries, dec!(150.00), dec!(150.00)),
            (household, dec!(35.00), dec!(35.00)),
            (f.salary, dec!(25.00), dec!(25.00)),
        ],
    );
    (t, household)
}

fn line_values(page: &RegisterPage) -> Vec<(AccountId, Option<Decimal>)> {
    let row = &page.rows[0];
    row.lines
        .iter()
        .map(|l| {
            let s = row
                .transaction
                .splits
                .iter()
                .find(|s| s.id == l.split)
                .unwrap();
            (s.account, l.value)
        })
        .collect()
}

#[test]
fn feat_register_ac39_plain_lines_are_the_other_side_in_this_accounts_direction() {
    let f = Fixture::new();
    let (_, household) = ikea(&f);
    let page = oldest(&f, &scoped(f.checking, false, SignMode::Plain));
    assert_eq!(
        line_values(&page),
        vec![
            (f.groceries, Some(dec!(-150.00))),
            (household, Some(dec!(-35.00))),
            (f.salary, Some(dec!(-25.00))),
        ]
    );
    // An income register negates in plain signs; its lines follow it.
    let income = oldest(&f, &scoped(f.salary, false, SignMode::Plain));
    let total: Decimal = line_values(&income).iter().filter_map(|(_, v)| *v).sum();
    assert_eq!(total, income.rows[0].amounts[0].amount());
}

#[test]
fn feat_register_ac39_a_row_with_one_other_split_and_no_memos_has_no_lines() {
    let f = Fixture::new();
    f.session
        .create_transaction(Origin::Desktop, payment(&f, d(2026, 3, 1), dec!(-42.50)))
        .unwrap();
    let plain = oldest(&f, &scoped(f.checking, false, SignMode::Plain));
    assert!(plain.rows[0].lines.is_empty());
    let expert = oldest(&f, &scoped(f.checking, false, SignMode::Expert));
    assert!(expert.rows[0].lines.is_empty());
}

#[test]
fn feat_register_ac32_expert_lines_are_every_split_with_raw_values() {
    let f = Fixture::new();
    let (_, household) = ikea(&f);
    let page = oldest(&f, &scoped(f.checking, false, SignMode::Expert));
    assert_eq!(
        line_values(&page),
        vec![
            (f.checking, Some(dec!(-210.00))),
            (f.groceries, Some(dec!(150.00))),
            (household, Some(dec!(35.00))),
            (f.salary, Some(dec!(25.00))),
        ]
    );
}

#[test]
fn a_voided_split_transaction_has_no_lines() {
    let f = Fixture::new();
    let (t, _) = ikea(&f);
    f.session
        .void_transaction(Origin::Desktop, t.id, "wrong")
        .unwrap();
    let page = oldest(&f, &scoped(f.checking, false, SignMode::Plain));
    assert!(page.rows[0].lines.is_empty());
}

/// A −42.50 payment from Checking to Groceries with the given memos (FEAT-REGISTER-AC43).
fn payment_with_memos(f: &Fixture, own: &str, other: &str) {
    let mut dr = payment(f, d(2026, 3, 1), dec!(-42.50));
    dr.splits[0].memo = own.into();
    dr.splits[1].memo = other.into();
    f.session.create_transaction(Origin::Desktop, dr).unwrap();
}

#[test]
fn feat_register_ac43_a_two_split_row_with_memos_has_own_memo_line_first() {
    let f = Fixture::new();
    payment_with_memos(&f, "card 4711", "milk");
    let page = oldest(&f, &scoped(f.checking, false, SignMode::Plain));
    assert_eq!(
        line_values(&page),
        vec![(f.checking, None), (f.groceries, Some(dec!(-42.50)))]
    );
}

#[test]
fn feat_register_ac43_only_the_other_side_has_a_memo() {
    let f = Fixture::new();
    payment_with_memos(&f, "", "milk");
    let page = oldest(&f, &scoped(f.checking, false, SignMode::Plain));
    assert_eq!(line_values(&page), vec![(f.groceries, Some(dec!(-42.50)))]);
}

#[test]
fn feat_register_ac43_expert_two_splits_with_a_memo_show_both() {
    let f = Fixture::new();
    payment_with_memos(&f, "card 4711", "");
    let page = oldest(&f, &scoped(f.checking, false, SignMode::Expert));
    assert_eq!(
        line_values(&page),
        vec![
            (f.checking, Some(dec!(-42.50))),
            (f.groceries, Some(dec!(42.50)))
        ]
    );
}

#[test]
fn a_voided_transaction_with_memos_has_no_lines() {
    let f = Fixture::new();
    payment_with_memos(&f, "card 4711", "milk");
    let t = oldest(&f, &scoped(f.checking, false, SignMode::Plain)).rows[0]
        .transaction
        .id;
    f.session
        .void_transaction(Origin::Desktop, t, "wrong")
        .unwrap();
    for sign in [SignMode::Plain, SignMode::Expert] {
        let page = oldest(&f, &scoped(f.checking, false, sign));
        assert!(page.rows[0].lines.is_empty());
    }
}

#[test]
fn feat_register_ac45_text_filter_matches_notes() {
    let f = Fixture::new();
    let mut dr = payment(&f, d(2026, 3, 1), dec!(-30.00));
    dr.notes = Some("Mum's birthday\nflowers".into());
    let noted = f
        .session
        .create_transaction(Origin::Desktop, dr)
        .unwrap()
        .value
        .id;
    described(&f, d(2026, 3, 2), "REWE Markt", dec!(42.50));
    for text in ["birthday", "BIRTHDAY", "flowers"] {
        let page = oldest(
            &f,
            &filtered(
                f.checking,
                RegisterFilter {
                    terms: vec![SearchTerm::word(text)],
                    ..RegisterFilter::default()
                },
            ),
        );
        let ids: Vec<_> = page.rows.iter().map(|r| r.transaction.id).collect();
        assert_eq!(ids, vec![noted], "{text}");
    }
}

fn find_terms(f: &Fixture, terms: Vec<SearchTerm>) -> Vec<kuducash_domain::ids::TransactionId> {
    oldest(
        f,
        &filtered(
            f.checking,
            RegisterFilter {
                terms,
                ..RegisterFilter::default()
            },
        ),
    )
    .rows
    .iter()
    .map(|r| r.transaction.id)
    .collect()
}

#[test]
fn feat_search_ac19_words_each_match_in_the_register() {
    let f = Fixture::new();
    let hit = described(&f, d(2026, 3, 1), "REWE Markt", dec!(42.50)).id;
    described(&f, d(2026, 3, 2), "REWE Markt", dec!(10.00));
    described(&f, d(2026, 3, 3), "Bakery", dec!(42.50));
    let got = find_terms(
        &f,
        vec![
            SearchTerm::word("rewe"),
            SearchTerm::amount_word("42.50", dec!(42.50)),
        ],
    );
    assert_eq!(got, vec![hit]);
}

#[test]
fn feat_search_ac19_phrase_in_the_register() {
    let f = Fixture::new();
    let hit = described(&f, d(2026, 3, 1), "REWE 42 Markt", dec!(5.00)).id;
    described(&f, d(2026, 3, 2), "REWE Markt 42", dec!(5.00));
    let got = find_terms(&f, vec![SearchTerm::phrase("rewe 42")]);
    assert_eq!(got, vec![hit]);
}

#[test]
fn feat_search_ac25_register_never_matches_closely() {
    let f = Fixture::new();
    described(&f, d(2026, 3, 1), "REWE Markt", dec!(5.00));
    assert!(find_terms(&f, vec![SearchTerm::word("reew")]).is_empty());
}
