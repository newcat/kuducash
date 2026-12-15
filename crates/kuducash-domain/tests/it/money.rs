use crate::common;
use common::*;
use kuducash_domain::money::*;
use rust_decimal_macros::dec;

fn s(n: u8) -> Scale {
    Scale::new(n).unwrap()
}

#[test]
fn dom_money_ac4_canonical_text_uses_commodity_scale() {
    assert_eq!(format_amount(dec!(1000), s(0)).unwrap(), "1000");
    assert_eq!(format_amount(dec!(0.001), s(8)).unwrap(), "0.00100000");
    assert_eq!(format_amount(dec!(12.5), s(2)).unwrap(), "12.50");
    assert_eq!(
        format_amount(dec!(12.345), s(2)).unwrap_err().code(),
        "money.scale_exceeded"
    );
}

#[test]
fn dom_money_ac5_non_canonical_strings_are_rejected() {
    for t in ["+1.00", "1,00", "1e2", "01.00", "-0.00"] {
        assert_eq!(
            parse_amount(t, s(2)).unwrap_err().code(),
            "money.not_canonical",
            "{t}"
        );
    }
    assert_eq!(parse_amount("0.00", s(2)).unwrap(), dec!(0));
    assert_eq!(parse_amount("-12.50", s(2)).unwrap(), dec!(-12.50));
}

#[test]
fn dom_money_ac6_rounding_rules() {
    use RoundingRule::*;
    for (v, he, hu, dn, up) in [
        (dec!(2.345), dec!(2.34), dec!(2.35), dec!(2.34), dec!(2.35)),
        (
            dec!(-2.345),
            dec!(-2.34),
            dec!(-2.35),
            dec!(-2.34),
            dec!(-2.35),
        ),
    ] {
        assert_eq!(round(v, s(2), HalfEven), he);
        assert_eq!(round(v, s(2), HalfUp), hu);
        assert_eq!(round(v, s(2), Down), dn);
        assert_eq!(round(v, s(2), Up), up);
    }
}

#[test]
fn negative_zero_formats_without_sign() {
    assert_eq!(
        format_amount(dec!(1.00) - dec!(1.00), s(2)).unwrap(),
        "0.00"
    );
    assert_eq!(format_amount(-dec!(0.00), s(2)).unwrap(), "0.00");
}

#[test]
fn precision_extremes_round_trip() {
    let tiny = "0.000000000000000001";
    assert_eq!(
        format_amount(parse_amount(tiny, s(18)).unwrap(), s(18)).unwrap(),
        tiny
    );
    let big = "1234567890123456789012345678";
    assert_eq!(
        format_amount(parse_amount(big, s(0)).unwrap(), s(0)).unwrap(),
        big
    );
}

#[test]
fn almost_canonical_strings_are_rejected() {
    for t in [" 1.00", "1.", ".5", "1.0", "1.000", "١٫٠٠", ""] {
        assert!(parse_amount(t, s(2)).is_err(), "{t:?}");
    }
    assert!(parse_amount("1.00", s(0)).is_err());
}

#[test]
fn prices_use_grammar_without_fixed_scale() {
    assert_eq!(parse_price("0.92").unwrap(), dec!(0.92));
    assert_eq!(format_price(dec!(200.000)), "200");
    assert_eq!(format_price(dec!(33.33333333333333)), "33.33333333333333");
    assert!(parse_price("0.920").is_err());
}

#[test]
fn significant_digits_count_the_written_digits() {
    assert_eq!(significant_digits(dec!(1.00)), 3);
    assert_eq!(significant_digits(dec!(0)), 1);
    assert_eq!(significant_digits(dec!(9999999999999999999999999999)), 28);
}

#[test]
fn dom_money_ac1_ten_dimes_make_one_euro() {
    let dime = Money::new(dec!(0.10), eur().id());
    let total = Money::sum(eur().id(), std::iter::repeat_n(&dime, 10)).unwrap();
    assert_eq!(total, Money::new(dec!(1.00), eur().id()));
    assert_eq!(
        format_amount(total.amount(), eur().scale()).unwrap(),
        "1.00"
    );
}

#[test]
fn dom_money_ac2_mixing_commodities_fails() {
    let e = Money::new(dec!(10.00), eur().id());
    let u = Money::new(dec!(10.00), usd().id());
    assert_eq!(
        e.checked_add(&u).unwrap_err().code(),
        "money.commodity_mismatch"
    );
    assert!(e.try_cmp(&u).is_err());
}

#[test]
fn dom_money_ac3_too_many_decimals_rejected_not_rounded() {
    let m = Money::new(dec!(12.345), eur().id());
    assert_eq!(
        m.validate_for(&eur()).unwrap_err().code(),
        "money.scale_exceeded"
    );
    assert_eq!(m.amount(), dec!(12.345));
}

#[test]
fn dom_money_ac9_overflow_beyond_28_digits_fails() {
    let a = Money::new(dec!(9999999999999999999999999999), jpy().id());
    let b = Money::new(dec!(1), jpy().id());
    assert_eq!(a.checked_add(&b).unwrap_err().code(), "money.overflow");
}

proptest::proptest! {
    #[test]
    fn dom_money_ac10_sums_are_order_independent(cents in proptest::collection::vec(-10_000_000_000i64..10_000_000_000, 0..50)) {
        let items: Vec<Money> = cents.iter().map(|c| Money::new(rust_decimal::Decimal::new(*c, 2), eur().id())).collect();
        let forward = Money::sum(eur().id(), items.iter()).unwrap();
        let backward = Money::sum(eur().id(), items.iter().rev()).unwrap();
        proptest::prop_assert_eq!(&forward, &backward);
        for m in &items { proptest::prop_assert!(m.checked_add(&m.neg()).unwrap().is_zero()); }
    }
}

#[test]
fn money_debug_is_redacted_and_zero_is_unsigned() {
    let m = Money::new(dec!(42.50), eur().id());
    let text = format!("{m:?}");
    assert!(text.contains("[redacted]") && !text.contains("42.5"));
    let z = m.checked_sub(&m).unwrap();
    assert!(z.is_zero() && !z.amount().is_sign_negative());
    assert!(!Money::zero(eur().id()).neg().amount().is_sign_negative());
}

#[test]
fn sums_that_would_need_rounding_overflow_instead() {
    // 11 integer digits + 18 decimals need more than 96 bits: rust_decimal would round.
    let a = Money::new(dec!(99999999999), acme().id());
    let b = Money::new(dec!(0.000000000000000001), acme().id());
    assert_eq!(a.checked_add(&b).unwrap_err().code(), "money.overflow");
}

fn crypto() -> Commodity {
    Commodity::security(cid(20), "CRYPTO", "TOK", "Token", 18).unwrap()
}

#[test]
fn format_amount_never_shortens_the_fraction() {
    // 12 integer digits + 18 decimals = 30 canonical digits: not representable.
    assert_eq!(
        format_amount(dec!(100000000000), s(18)).unwrap_err().code(),
        "money.overflow"
    );
    assert_eq!(
        format_amount(dec!(1000000000000000000000000000), s(2))
            .unwrap_err()
            .code(),
        "money.overflow"
    );
}

#[test]
fn digit_limit_counts_canonical_digits_not_representation() {
    let five = Money::new(dec!(5), acme().id());
    let five_padded = Money::new(dec!(5.0000000000000000000000000000), acme().id());
    assert!(five.validate_for(&acme()).is_ok());
    assert!(five_padded.validate_for(&acme()).is_ok());
    let big_padded = Money::new(dec!(10000000000.000000000000000000), acme().id());
    assert!(
        big_padded
            .checked_add(&Money::new(dec!(1.0000), acme().id()))
            .is_ok()
    );
    let too_big = Money::new(dec!(100000000000), crypto().id());
    assert_eq!(
        too_big.validate_for(&crypto()).unwrap_err().code(),
        "money.overflow"
    );
}
