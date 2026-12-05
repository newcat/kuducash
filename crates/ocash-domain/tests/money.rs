use ocash_domain::money::*;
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
