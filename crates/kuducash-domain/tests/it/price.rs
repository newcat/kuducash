use crate::common;
use std::collections::HashMap;

use common::*;
use kuducash_domain::account::{AccountClass, AccountKind, AccountTree};
use kuducash_domain::money::{Commodity, RoundingRule, round_significant};
use kuducash_domain::price::*;
use kuducash_domain::transaction::{Catalog, Transaction, unvoid, void};
use rust_decimal_macros::dec;

fn derive(t: &Transaction) -> Vec<TransactionPrice> {
    let (tree, commodities) = fixture();
    transaction_prices(
        t,
        &Catalog {
            tree: &tree,
            commodities: &commodities,
        },
    )
    .unwrap()
}

/// The fixture accounts plus 8 "ACME shares 2" (ACME investment).
fn derive_with_account8(t: &Transaction) -> Vec<TransactionPrice> {
    use AccountClass::*;
    use AccountKind::*;
    let tree = AccountTree::new(
        [
            acct(1, "Checking", Asset, Bank, &eur(), None),
            acct(4, "ACME shares", Asset, Investment, &acme(), None),
            acct(8, "ACME shares 2", Asset, Investment, &acme(), None),
        ],
        [],
    );
    let commodities: HashMap<_, _> = [eur(), acme()].into_iter().map(|c| (c.id(), c)).collect();
    transaction_prices(
        t,
        &Catalog {
            tree: &tree,
            commodities: &commodities,
        },
    )
    .unwrap()
}

fn transfer() -> Transaction {
    txn(
        1,
        &eur(),
        vec![
            split(1, 1, dec!(-920.00), dec!(-920.00)),
            split(2, 3, dec!(920.00), dec!(1000.00)),
        ],
    )
}

#[test]
fn round_significant_examples() {
    use RoundingRule::HalfEven;
    assert_eq!(
        round_significant(dec!(100) / dec!(3), 16, HalfEven).to_string(),
        "33.33333333333333"
    );
    assert_eq!(
        round_significant(dec!(2) / dec!(3), 16, HalfEven).to_string(),
        "0.6666666666666667"
    );
    assert_eq!(
        round_significant(dec!(0.920000), 16, HalfEven).to_string(),
        "0.92"
    );
    assert_eq!(
        round_significant(dec!(12345678901234567890), 16, HalfEven).to_string(),
        "12345678901234570000"
    );
    assert_eq!(
        round_significant(dec!(0.00000000000000000012345), 3, HalfEven).to_string(),
        "0.000000000000000000123"
    );
    assert_eq!(round_significant(dec!(-2.5), 1, HalfEven).to_string(), "-2");
    assert_eq!(round_significant(dec!(0), 16, HalfEven).to_string(), "0");
}

#[test]
fn dom_price_ac1_currency_transfer_records_usd_eur_price() {
    let t = transfer();
    let prices = derive(&t);
    assert_eq!(prices.len(), 1);
    assert_eq!(
        (prices[0].commodity, prices[0].currency, prices[0].date),
        (usd().id(), eur().id(), date(2026, 3, 1))
    );
    assert_eq!(prices[0].value.to_string(), "0.92");
    let p = Price::from_transaction(pid(9), &t, &prices[0]);
    assert_eq!(
        (p.id, p.source, p.transaction, p.entered_at, p.value),
        (
            pid(9),
            PriceSource::Transaction,
            Some(t.id),
            t.entered_at,
            dec!(0.92)
        )
    );
}

#[test]
fn dom_price_ac2_sixteen_significant_digits() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 4, dec!(100.00), dec!(3.0000)),
            split(2, 5, dec!(-100.00), dec!(-100.00)),
        ],
    );
    let prices = derive(&t);
    assert_eq!(prices.len(), 1);
    assert_eq!(prices[0].commodity, acme().id());
    assert_eq!(prices[0].value.to_string(), "33.33333333333333");
}

#[test]
fn dom_price_ac3_stock_split_records_no_price() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 4, dec!(0.00), dec!(5.0000)),
            split(2, 4, dec!(0.00), dec!(0.0000)),
        ],
    );
    assert!(derive(&t).is_empty());
}

#[test]
fn amounts_cancelling_out_record_no_price() {
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 4, dec!(-50.00), dec!(-2.0000)),
            split(2, 8, dec!(50.00), dec!(2.0000)),
        ],
    );
    assert!(derive_with_account8(&t).is_empty());
}

#[test]
fn a_purchase_with_a_fee_uses_only_the_priced_splits() {
    // 3 ACME for 100.00, 2.00 fee in EUR: only the ACME split is priced
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 4, dec!(100.00), dec!(3.0000)),
            split(2, 6, dec!(2.00), dec!(2.00)),
            split(3, 5, dec!(-102.00), dec!(-102.00)),
        ],
    );
    assert_eq!(derive(&t)[0].value.to_string(), "33.33333333333333");
}

#[test]
fn dom_price_ac15_voided_transaction_has_no_price_and_unvoid_restores_it() {
    let voided = void(&transfer(), "duplicate", ts(100)).unwrap();
    assert!(derive(&voided).is_empty());
    let restored = derive(&unvoid(&voided).unwrap());
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].value.to_string(), "0.92");
}

#[test]
fn unknown_account_is_an_error() {
    let (tree, commodities) = fixture();
    let t = txn(
        1,
        &eur(),
        vec![
            split(1, 99, dec!(1.00), dec!(1.00)),
            split(2, 1, dec!(-1.00), dec!(-1.00)),
        ],
    );
    let e = transaction_prices(
        &t,
        &Catalog {
            tree: &tree,
            commodities: &commodities,
        },
    )
    .unwrap_err();
    assert_eq!(e.code(), "price.unknown_account");
}

#[test]
fn dom_price_ac14_invalid_prices_rejected() {
    let commodities: HashMap<_, _> = [eur(), usd(), acme()]
        .into_iter()
        .map(|c| (c.id(), c))
        .collect();
    let code = |p: Price| validate_price(&p, &commodities).unwrap_err()[0].code();
    let d = date(2026, 3, 1);
    assert_eq!(
        code(price(1, &acme(), &eur(), d, dec!(0), PriceSource::User)),
        "price.not_positive"
    );
    assert_eq!(
        code(price(1, &acme(), &eur(), d, dec!(-1), PriceSource::User)),
        "price.not_positive"
    );
    assert_eq!(
        code(price(1, &eur(), &eur(), d, dec!(1), PriceSource::User)),
        "price.same_commodity"
    );
    assert_eq!(
        code(price(1, &eur(), &acme(), d, dec!(1), PriceSource::User)),
        "price.currency_not_a_currency"
    );
    let mut linked = price(1, &acme(), &eur(), d, dec!(1), PriceSource::User);
    linked.transaction = Some(tid(1));
    assert_eq!(code(linked), "price.transaction_link");
    let mut unlinked = price(1, &acme(), &eur(), d, dec!(1), PriceSource::Transaction);
    unlinked.transaction = None;
    assert_eq!(code(unlinked), "price.transaction_link");
    let xyz = Commodity::security(cid(11), "OTC", "XYZ", "Xyz", 4).unwrap();
    assert_eq!(
        code(price(1, &xyz, &eur(), d, dec!(1), PriceSource::User)),
        "price.unknown_commodity"
    );
    assert_eq!(
        code(price(
            1,
            &acme(),
            &eur(),
            date(1899, 12, 31),
            dec!(1),
            PriceSource::User
        )),
        "price.date_out_of_range"
    );
    assert_eq!(
        code(price(
            1,
            &acme(),
            &eur(),
            d,
            dec!(1.0000000000000000000000000001),
            PriceSource::User
        )),
        "price.too_many_digits"
    );
    assert!(
        validate_price(
            &price(1, &acme(), &eur(), d, dec!(101.5), PriceSource::User),
            &commodities
        )
        .is_ok()
    );
}

#[test]
fn several_violations_are_all_reported() {
    let commodities: HashMap<_, _> = [eur()].into_iter().map(|c| (c.id(), c)).collect();
    let errors = validate_price(
        &price(
            1,
            &eur(),
            &eur(),
            date(2026, 3, 1),
            dec!(0),
            PriceSource::User,
        ),
        &commodities,
    )
    .unwrap_err();
    let codes: Vec<_> = errors.iter().map(PriceError::code).collect();
    assert!(codes.contains(&"price.not_positive") && codes.contains(&"price.same_commodity"));
}

#[test]
fn price_debug_is_redacted() {
    let p = price(
        1,
        &acme(),
        &eur(),
        date(2026, 3, 1),
        dec!(101.5),
        PriceSource::User,
    );
    assert!(!format!("{p:?}").contains("101.5"));
}
