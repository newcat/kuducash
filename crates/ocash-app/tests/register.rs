mod common;

use common::*;
use ocash_app::Origin;
use ocash_app::queries::register::{
    RegisterOrder, RegisterPage, RegisterQuery, RegisterScope, RowStatus,
};
use ocash_app::queries::sidebar::SignMode;
use ocash_app::session::{AccountDraft, CommodityChoice, TransactionDraft};
use ocash_domain::account::{AccountClass, AccountKind, AccountName};
use ocash_domain::ids::AccountId;
use ocash_domain::money::Money;
use ocash_domain::transaction::ReconcileState;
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
    commodity: ocash_domain::ids::CommodityId,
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
) -> ocash_domain::transaction::Transaction {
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
    let row = ocash_app::ports::RegisterRow {
        transaction: page.rows[0].transaction.id,
        amount: dec!(42.57),
        balance: dec!(1234.56),
    };
    let text = format!("{row:?}");
    assert!(
        !text.contains("42.57") && !text.contains("1234.56"),
        "{text}"
    );
    let draft = ocash_app::session::SecurityDraft {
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
