use kuducash_domain::price_provider::RawPrice;
use rust_decimal::Decimal;

use crate::{caught, eval, returned};

#[track_caller]
fn is(expr: &str, expected: &str) {
    assert_eq!(eval(expr).as_deref(), Ok(expected), "{expr}");
}

#[test]
fn dom_price_provider_ac11_div_and_round() {
    is("decimal('984.12'):div(10, 4)", "98.4120");
    is("decimal('984.12'):div(decimal('10'), 4)", "98.4120");
    is("decimal('984.12'):div('10', 4)", "98.4120");
    is("decimal('0.125'):round(2)", "0.12");
    is("decimal('0.135'):round(2)", "0.14");
}

#[test]
fn dom_price_provider_ac11_arithmetic_keeps_scale() {
    is("decimal('2.50') * decimal('3')", "7.50");
    is("decimal('1.5') + decimal('0.25')", "1.75");
    is("decimal('1') - decimal('0.250')", "0.750");
    is("-decimal('1.50')", "-1.50");
    is("'Price: ' .. decimal('1.50')", "Price: 1.50");
    is("decimal('1.50') .. ' EUR'", "1.50 EUR");
    is("decimal(decimal('3.0'))", "3.0");
    is("decimal(2^53)", "9007199254740992");
    is("decimal(-7)", "-7");
}

#[test]
fn dom_price_provider_ac11_comparisons() {
    is("decimal('1.0') == decimal('1')", "true");
    is("decimal('1') == 1", "false");
    is("decimal('1') ~= decimal('2')", "true");
    is("decimal('1') < decimal('2')", "true");
    is("decimal('2') <= decimal('2.0')", "true");
    is("decimal('3') > decimal('2')", "true");
    assert!(
        caught("decimal('1') < 2").contains("attempt to compare"),
        "{}",
        caught("decimal('1') < 2")
    );
    assert!(caught("decimal('1') >= 2").contains("attempt to compare"));
}

#[test]
fn dom_price_provider_ac11_errors_named_in_5_2() {
    assert_eq!(
        caught("decimal('1') / 3"),
        "Use d:div(x, places) to divide."
    );
    assert_eq!(
        caught("decimal('1') // 3"),
        "Use d:div(x, places) to divide."
    );
    assert_eq!(
        caught("decimal('1') % 3"),
        "Use d:div(x, places) to divide."
    );
    assert_eq!(
        caught("decimal('1') ^ 3"),
        "Use d:div(x, places) to divide."
    );
    assert_eq!(
        caught("decimal('1') + 1"),
        "Use decimal(...) instead of a number."
    );
    assert_eq!(
        caught("2 * decimal('1')"),
        "Use decimal(...) instead of a number."
    );
    assert_eq!(
        caught("decimal(2.5)"),
        "Use decimal(\"2.5\") for fractional numbers."
    );
    assert_eq!(caught("decimal('1,5')"), "'1,5' is not a decimal.");
    for bad in ["1e3", " 1", "+1", ""] {
        assert_eq!(
            caught(&format!("decimal('{bad}')")),
            format!("'{bad}' is not a decimal.")
        );
    }
    assert!(!caught("decimal(2^53 + 2)").contains("no error"));
    assert!(caught("decimal('1'):div(0, 2)").contains("zero"));
    assert!(caught("decimal('1'):div(3, 29)").contains("0 to 28"));
    assert!(
        caught("decimal('9999999999999999999999999999') + decimal('1')")
            .contains("more than 28 digits")
    );
}

#[test]
fn errors_are_catchable_with_pcall_inside_the_script() {
    is(
        "(function() local ok = pcall(decimal, 'x') return ok end)()",
        "false",
    );
}

#[test]
fn decimal_result_reaches_the_domain_exactly() {
    let raw = returned("function fetch() return { price = decimal('98.4120') } end");
    assert_eq!(
        raw.price,
        RawPrice::Decimal("98.4120".parse::<Decimal>().unwrap())
    );
    assert_eq!(raw.price, RawPrice::Decimal(Decimal::new(984120, 4)));
}

#[test]
fn dom_price_provider_ac11_division_overflow_is_a_catchable_error() {
    assert!(
        caught("decimal('9999999999999999999999999999'):div(decimal('0.00000000001'), 0)")
            .contains("more than 28 digits")
    );
}
