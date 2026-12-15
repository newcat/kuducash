//! NFR-SECURITY-AC19: `Debug` of user data is redacted, so accidental logging leaks
//! nothing.

use jiff::Timestamp;
use jiff::civil::date;
use kuducash_domain::account::{Account, AccountClass, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use kuducash_domain::money::{Commodity, Money};
use kuducash_domain::transaction::{ReconcileState, Split, Transaction};
use rust_decimal_macros::dec;
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001)
}

#[test]
fn nfr_security_ac19_debug_of_money_transaction_and_account_is_redacted() {
    let eur = CommodityId::from_uuid(id());
    let money = format!("{:?}", Money::new(dec!(123.45), eur));

    let split = |value| Split {
        id: SplitId::from_uuid(id()),
        account: AccountId::from_uuid(id()),
        value,
        amount: value,
        memo: "Brötchen Memo".into(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
        bank_ref: Some("FITID-secret-1".into()),
    };
    let transaction = format!(
        "{:?}",
        Transaction {
            id: TransactionId::from_uuid(id()),
            currency: eur,
            post_date: date(2026, 3, 1),
            entered_at: Timestamp::UNIX_EPOCH,
            number: None,
            description: "Groceries Aldi".into(),
            notes: Some("Secret note".into()),
            splits: vec![split(dec!(123.45)), split(dec!(-123.45))],
            void: None,
        }
    );

    let commodity = Commodity::currency(eur, "EUR").unwrap();
    let account = format!(
        "{:?}",
        Account::new(
            AccountId::from_uuid(id()),
            AccountName::parse("Girokonto").unwrap(),
            AccountClass::Asset,
            None,
            &commodity,
            None,
        )
        .unwrap()
    );

    for out in [&money, &transaction, &account] {
        assert!(out.contains("[redacted]"), "{out}");
        for secret in [
            "123.45",
            "Groceries",
            "Girokonto",
            "Brötchen",
            "Secret note",
            "FITID-secret-1",
        ] {
            assert!(!out.contains(secret), "{secret} in {out}");
        }
    }
}
