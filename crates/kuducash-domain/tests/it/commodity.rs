use crate::common;
use common::*;
use kuducash_domain::money::*;
use rust_decimal_macros::dec;

#[test]
fn iso_table_has_standard_minor_units() {
    assert_eq!(eur().scale().get(), 2);
    assert_eq!(jpy().scale().get(), 0);
    assert_eq!(bhd().scale().get(), 3);
    assert!(eur().is_currency());
    assert_eq!(
        Commodity::currency(cid(99), "ABC").unwrap_err().code(),
        "money.unknown_currency"
    );
}

#[test]
fn dom_money_ac7_scale_decrease_only_when_amounts_fit() {
    let ok = acme()
        .with_scale(2, [(tid(1), dec!(1.5000)), (tid(2), dec!(2.2500))])
        .unwrap();
    assert_eq!(ok.scale().get(), 2);
    let err = acme()
        .with_scale(2, [(tid(1), dec!(1.5000)), (tid(3), dec!(1.1250))])
        .unwrap_err();
    assert_eq!(
        err,
        MoneyError::ScaleDecreaseBlocked {
            transactions: vec![tid(3)]
        }
    );
    assert_eq!(acme().with_scale(6, []).unwrap().scale().get(), 6);
    // Each offending transaction once, in input order.
    let amounts = [tid(3), tid(1), tid(3), tid(2), tid(1)].map(|t| (t, dec!(1.125)));
    assert_eq!(
        acme().with_scale(2, amounts).unwrap_err(),
        MoneyError::ScaleDecreaseBlocked {
            transactions: vec![tid(3), tid(1), tid(2)]
        }
    );
}

#[test]
fn dom_money_ac8_currency_scale_cannot_change() {
    assert_eq!(
        eur().with_scale(3, []).unwrap_err().code(),
        "money.currency_scale_fixed"
    );
}

#[test]
fn dom_money_ac11_security_symbols_unique_per_namespace_ignoring_case() {
    let lower = Commodity::security(cid(11), "NASDAQ", "aapl", "Apple", 4).unwrap();
    let upper = Commodity::security(cid(12), "NASDAQ", "AAPL", "Apple", 4).unwrap();
    assert_eq!(
        check_unique(std::slice::from_ref(&upper), &lower)
            .unwrap_err()
            .code(),
        "money.duplicate_commodity"
    );
    let other_ns = Commodity::security(cid(13), "XETRA", "AAPL", "Apple", 4).unwrap();
    assert!(check_unique(&[upper], &other_ns).is_ok());
}

#[test]
fn security_fields_are_validated() {
    assert_eq!(
        Commodity::security(cid(14), "nasdaq", "X", "X", 4)
            .unwrap_err()
            .code(),
        "money.invalid_namespace"
    );
    assert_eq!(
        Commodity::security(cid(15), "CURRENCY", "X", "X", 4)
            .unwrap_err()
            .code(),
        "money.invalid_namespace"
    );
    assert_eq!(
        Commodity::security(cid(16), "FUND", "A B", "X", 4)
            .unwrap_err()
            .code(),
        "money.invalid_symbol"
    );
    assert_eq!(
        Commodity::security(cid(17), "FUND", "X", "", 4)
            .unwrap_err()
            .code(),
        "money.invalid_name"
    );
    assert_eq!(
        Commodity::security(cid(18), "FUND", "X", "X", 19)
            .unwrap_err()
            .code(),
        "money.invalid_scale"
    );
}
