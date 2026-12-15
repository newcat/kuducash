use crate::common;
use common::*;
use kuducash_domain::account::*;

#[test]
fn dom_account_ac1_create_top_level_bank_account() {
    let a = Account::new(
        aid(1),
        name("Checking"),
        AccountClass::Asset,
        Some(AccountKind::Bank),
        &eur(),
        None,
    )
    .unwrap();
    assert_eq!((a.parent, a.placeholder, a.hidden), (None, false, false));
    assert_eq!(a.commodity, eur().id());
}

#[test]
fn dom_account_ac2_kind_must_fit_class() {
    let err = Account::new(
        aid(2),
        name("Salary"),
        AccountClass::Income,
        Some(AccountKind::Bank),
        &eur(),
        None,
    )
    .unwrap_err();
    assert_eq!(err.code(), "account.kind_not_allowed");
    let ok = Account::new(
        aid(3),
        name("Salary"),
        AccountClass::Income,
        None,
        &eur(),
        None,
    )
    .unwrap();
    assert_eq!(ok.kind, AccountKind::Category);
}

#[test]
fn dom_account_ac13_bank_accounts_need_a_currency() {
    let err = Account::new(
        aid(4),
        name("Broker"),
        AccountClass::Asset,
        Some(AccountKind::Bank),
        &acme(),
        None,
    )
    .unwrap_err();
    assert_eq!(err.code(), "account.commodity_must_be_currency");
    assert!(
        Account::new(
            aid(5),
            name("ACME"),
            AccountClass::Asset,
            Some(AccountKind::Investment),
            &acme(),
            None
        )
        .is_ok()
    );
}

#[test]
fn account_names_are_trimmed_and_validated() {
    assert_eq!(
        AccountName::parse("  Groceries ").unwrap().as_str(),
        "Groceries"
    );
    for bad in ["", "   ", "Tab\tName", &"x".repeat(201)] {
        assert_eq!(
            AccountName::parse(bad).unwrap_err().code(),
            "account.invalid_name"
        );
    }
    assert!(AccountName::parse(&"x".repeat(200)).is_ok());
}

#[test]
fn statement_debug_is_redacted() {
    let s = Statement {
        date: date(2026, 1, 1),
        ending_balance: rust_decimal_macros::dec!(1234.56),
    };
    let text = format!("{s:?}");
    assert!(
        !text.contains("1234") && text.contains("[redacted]"),
        "{text}"
    );
}

#[test]
fn statement_ref_up_to_64() {
    let mut a = Account::new(
        aid(1),
        name("Checking"),
        AccountClass::Asset,
        Some(AccountKind::Bank),
        &eur(),
        None,
    )
    .unwrap();
    a.statement_ref = Some("D".repeat(64));
    assert!(a.validate_fields(&eur()).is_ok());
    a.statement_ref = Some("D".repeat(65));
    assert_eq!(
        a.validate_fields(&eur()),
        Err(AccountError::FieldTooLong {
            field: "statement_ref"
        })
    );
}
