mod common;

use common::*;
use ocash_app::Origin;
use ocash_app::queries::register::RegisterOrder;
use ocash_app::session::{AccountDraft, CommodityChoice, TransactionDraft};
use ocash_domain::account::{AccountClass, AccountKind, AccountName};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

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
        .register_page(f.checking, RegisterOrder::NewestFirst, 0, 50)
        .unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.rows.len(), 1);
    assert_eq!(page.rows[0].transaction, t);
    assert_eq!(
        (page.rows[0].amount, page.rows[0].balance),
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
        .register_page(f.checking, RegisterOrder::NewestFirst, 0, 10)
        .unwrap();
    assert_eq!((page.total, page.offset), (30, 0));
    assert_eq!(page.rows[0].transaction.post_date, d(2026, 3, 30));
    let balances: Vec<Decimal> = page.rows.iter().map(|r| r.balance).collect();
    assert_eq!(
        balances,
        (21..=30)
            .rev()
            .map(|n| Decimal::new(n * 100, 2))
            .collect::<Vec<_>>()
    );
    let last = f
        .session
        .register_page(f.checking, RegisterOrder::NewestFirst, 25, 10)
        .unwrap();
    assert_eq!(last.rows.len(), 5);
    assert_eq!(last.rows[4].balance, dec!(1.00));
    let oldest = f
        .session
        .register_page(f.checking, RegisterOrder::OldestFirst, 0, 3)
        .unwrap();
    assert_eq!(oldest.rows[0].transaction.post_date, d(2026, 3, 1));
    let go = |order, day| {
        f.session
            .register_go_to_date(f.checking, order, day)
            .unwrap()
    };
    assert_eq!(go(RegisterOrder::NewestFirst, d(2026, 3, 5)), 25);
    assert_eq!(go(RegisterOrder::OldestFirst, d(2026, 3, 5)), 4);
    assert_eq!(go(RegisterOrder::OldestFirst, d(2026, 2, 1)), 0);
    assert_eq!(go(RegisterOrder::NewestFirst, d(2026, 2, 1)), 29);
    let t = &oldest.rows[2].transaction;
    assert_eq!(
        f.session
            .register_position_of(f.checking, RegisterOrder::NewestFirst, t.id)
            .unwrap(),
        Some(27)
    );
}

#[test]
fn an_empty_register_has_no_rows() {
    let f = Fixture::new();
    let page = f
        .session
        .register_page(f.checking, RegisterOrder::NewestFirst, 0, 50)
        .unwrap();
    assert_eq!((page.total, page.rows.len()), (0, 0));
    assert_eq!(
        f.session
            .register_go_to_date(f.checking, RegisterOrder::NewestFirst, d(2026, 1, 1))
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
        .register_page(f.checking, RegisterOrder::OldestFirst, 0, 50)
        .unwrap();
    assert_eq!(
        (page.rows[0].amount, page.rows[0].balance),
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
            .register_page(account, RegisterOrder::NewestFirst, 0, 1)
            .unwrap();
        total.rows.first().map(|r| r.balance).unwrap_or_default()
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
            .register_page(f.checking, RegisterOrder::NewestFirst, 0, limit)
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
        .register_page(f.checking, RegisterOrder::NewestFirst, 0, 10)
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
