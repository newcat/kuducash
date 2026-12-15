use crate::common;
use common::*;
use kuducash_domain::transaction::*;
use rust_decimal_macros::dec;

fn check(t: &Transaction) -> Result<(), Vec<TransactionError>> {
    let (tree, commodities) = fixture();
    validate(
        t,
        &Catalog {
            tree: &tree,
            commodities: &commodities,
        },
    )
}

#[test]
fn dom_transaction_ac1_simple_payment_is_valid() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-42.50), dec!(-42.50)),
            split(2, 2, dec!(42.50), dec!(42.50)),
        ],
    );
    assert!(check(&t).is_ok());
}

#[test]
fn dom_transaction_ac2_unbalanced_reports_imbalance() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-42.50), dec!(-42.50)),
            split(2, 2, dec!(42.00), dec!(42.00)),
        ],
    );
    assert_eq!(
        check(&t).unwrap_err(),
        vec![TransactionError::Unbalanced {
            imbalance: dec!(-0.50)
        }]
    );
}

#[test]
fn dom_transaction_ac3_needs_two_splits() {
    let t = txn(1, &eur(), vec![split(1, 1, dec!(0.00), dec!(0.00))]);
    assert!(
        check(&t)
            .unwrap_err()
            .iter()
            .any(|e| e.code() == "transaction.too_few_splits")
    );
}

#[test]
fn dom_transaction_ac4_amount_equals_value_in_transaction_currency() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(10.00), dec!(12.00)),
            split(2, 2, dec!(-10.00), dec!(-10.00)),
        ],
    );
    assert_eq!(
        check(&t).unwrap_err(),
        vec![TransactionError::AmountNotEqualValue { split: 0 }]
    );
}

#[test]
fn rule12_examples_are_valid_and_dom_transaction_ac7_signs_must_agree() {
    let fx = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-920.00), dec!(-920.00)),
            split(2, 3, dec!(920.00), dec!(1000.00)),
        ],
    );
    assert!(check(&fx).is_ok());
    let buy = txn(
        2,
        &eur(),
        vec![
            split(1, 5, dec!(-1005.00), dec!(-1005.00)),
            split(2, 4, dec!(1000.00), dec!(5.0000)),
            split(3, 6, dec!(5.00), dec!(5.00)),
        ],
    );
    assert!(check(&buy).is_ok());
    let bad = txn(
        3,
        &eur(),
        vec![
            split(1, 4, dec!(100.00), dec!(-1.0000)),
            split(2, 5, dec!(-100.00), dec!(-100.00)),
        ],
    );
    assert_eq!(
        check(&bad).unwrap_err(),
        vec![TransactionError::InconsistentSigns { split: 0 }]
    );
}

#[test]
fn dom_transaction_ac8_stock_split_with_zero_value_is_valid() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 4, dec!(0.00), dec!(5.0000)),
            split(2, 5, dec!(0.00), dec!(0.00)),
        ],
    );
    assert!(check(&t).is_ok());
}

#[test]
fn dom_transaction_ac9_and_dom_account_ac7_placeholder_accounts_rejected() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-5.00), dec!(-5.00)),
            split(2, 7, dec!(5.00), dec!(5.00)),
        ],
    );
    assert_eq!(
        check(&t).unwrap_err(),
        vec![TransactionError::PlaceholderAccount { split: 1 }]
    );
}

#[test]
fn dom_transaction_ac16_all_violations_reported_together() {
    let mut t = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-5.00), dec!(-5.00)),
            split(2, 7, dec!(4.999), dec!(4.999)),
        ],
    );
    t.description = "x".repeat(501);
    let codes: Vec<&str> = check(&t).unwrap_err().iter().map(|e| e.code()).collect();
    for c in [
        "transaction.unbalanced",
        "transaction.placeholder_account",
        "transaction.value_precision",
        "transaction.field_too_long",
    ] {
        assert!(codes.contains(&c), "{c} missing in {codes:?}");
    }
}

#[test]
fn same_account_may_appear_in_several_splits() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-30.00), dec!(-30.00)),
            split(2, 1, dec!(-12.50), dec!(-12.50)),
            split(3, 2, dec!(42.50), dec!(42.50)),
        ],
    );
    assert!(check(&t).is_ok());
}

#[test]
fn transaction_debug_is_redacted() {
    let mut t = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-42.57), dec!(-42.57)),
            split(2, 2, dec!(42.57), dec!(42.57)),
        ],
    );
    t.description = "Secret Shop".into();
    t.splits[0].memo = "private memo".into();
    let text = format!(
        "{t:?} {:?}",
        TransactionError::Unbalanced {
            imbalance: dec!(-0.53)
        }
    );
    for leak in ["42.57", "Secret", "private", "0.53"] {
        assert!(!text.contains(leak), "{leak} leaked in {text}");
    }
    assert!(text.contains("[redacted]"));
}

#[test]
fn duplicate_split_ids_are_rejected() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-10.00), dec!(-10.00)),
            split(1, 2, dec!(10.00), dec!(10.00)),
        ],
    );
    assert_eq!(
        check(&t).unwrap_err(),
        vec![TransactionError::DuplicateSplitId { split: 1 }]
    );
}

#[test]
fn voided_transactions_must_have_zero_values_and_balanced_originals() {
    let mut t = txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-10.00), dec!(-10.00)),
            split(2, 2, dec!(10.00), dec!(10.00)),
        ],
    );
    t.void = Some(VoidRecord {
        reason: "r".into(),
        voided_at: ts(1),
        originals: vec![],
    });
    let codes: Vec<&str> = check(&t).unwrap_err().iter().map(|e| e.code()).collect();
    assert!(
        codes.contains(&"transaction.voided_with_values"),
        "{codes:?}"
    );
    assert!(
        codes.contains(&"transaction.invalid_void_record"),
        "{codes:?}"
    );
}

fn with_bank_ref(bank_ref: Option<String>) -> Transaction {
    let mut s1 = split(1, 1, dec!(-42.50), dec!(-42.50));
    s1.bank_ref = bank_ref;
    txn(1, &eur(), vec![s1, split(2, 2, dec!(42.50), dec!(42.50))])
}

#[test]
fn bank_ref_length_is_checked() {
    let too_short = check(&with_bank_ref(Some(String::new()))).unwrap_err();
    assert!(too_short.contains(&TransactionError::BankRefLength));
    let too_long = check(&with_bank_ref(Some("a".repeat(256)))).unwrap_err();
    assert!(too_long.contains(&TransactionError::BankRefLength));
    assert_eq!(
        TransactionError::BankRefLength.code(),
        "transaction.bank_ref_length"
    );
    assert!(check(&with_bank_ref(Some("a".repeat(255)))).is_ok());
    assert!(check(&with_bank_ref(None)).is_ok());
}
