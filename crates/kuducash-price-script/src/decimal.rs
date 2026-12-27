//! The `decimal` type of scripts (DOM-PRICE-PROVIDER 5.2): exact `rust_decimal` values that
//! keep their scale. No float is ever involved: arithmetic runs on the 96-bit mantissas,
//! and a result that wouldn't fit exactly in 28 digits is an error, never rounded.

use std::cmp::Ordering;

use mlua::{AnyUserData, Error, Lua, MetaMethod, Result, UserData, UserDataMethods, Value};
use rust_decimal::{Decimal, RoundingStrategy};

/// A script's decimal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LuaDecimal(pub(crate) Decimal);

/// The widest decimal: 28 digits, so every decimal text of 28 places round-trips.
const MAX_DIGITS: u32 = 28;
const MAX_SCALE: u32 = 28;
/// 2^53: the largest magnitude from which a double holds every integer exactly.
const MAX_EXACT_INTEGER: i64 = 1 << 53;

const MSG_DIVIDE: &str = "Use d:div(x, places) to divide.";
const MSG_NUMBER: &str = "Use decimal(...) instead of a number.";
const MSG_DIGITS: &str = "This number has more than 28 digits.";

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::runtime(message.into()))
}

/// `10^n` for n up to 38, which `u128` holds.
fn pow10(n: u32) -> Option<u128> {
    10u128.checked_pow(n)
}

/// A decimal from a mantissa and a scale, only if it has at most 28 digits.
fn from_parts(mantissa: i128, scale: u32) -> Option<Decimal> {
    if scale > MAX_SCALE || mantissa.unsigned_abs() >= pow10(MAX_DIGITS)? {
        return None;
    }
    Decimal::try_from_i128_with_scale(mantissa, scale).ok()
}

fn too_many_digits<T>(value: Option<T>) -> Result<T> {
    value.ok_or_else(|| Error::runtime(MSG_DIGITS))
}

/// The text of `decimal(text)`: `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$` with at most 28 places.
/// `None` too if a decimal can't hold it exactly: it is never rounded.
pub(crate) fn parse_text(text: &str) -> Option<Decimal> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (int, frac) = match unsigned.split_once('.') {
        Some((int, frac)) => (int, Some(frac)),
        None => (unsigned, None),
    };
    let int_ok = !int.is_empty()
        && int.bytes().all(|b| b.is_ascii_digit())
        && (int == "0" || !int.starts_with('0'));
    let frac_ok = frac.is_none_or(|f| {
        !f.is_empty() && f.len() <= MAX_SCALE as usize && f.bytes().all(|b| b.is_ascii_digit())
    });
    if !(int_ok && frac_ok) {
        return None;
    }
    Decimal::from_str_exact(text).ok()
}

/// A JSON number's exact value, `None` if it needs more than 28 digits or 28 places.
/// The exponent shifts the scale; digits are never rounded.
pub(crate) fn from_json_number(text: &str) -> Option<Decimal> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mantissa_text, exponent) = match rest.find(['e', 'E']) {
        Some(at) => (&rest[..at], rest[at + 1..].parse::<i64>().ok()?),
        None => (rest, 0),
    };
    let (int, frac) = mantissa_text.split_once('.').unwrap_or((mantissa_text, ""));
    let digits = format!("{int}{frac}");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || digits.len() > 38 {
        return None;
    }
    let mut mantissa: i128 = digits.parse().ok()?;
    let scale = i64::try_from(frac.len()).ok()?.checked_sub(exponent)?;
    let scale = if scale < 0 {
        let factor = pow10(u32::try_from(-scale).ok()?)?;
        mantissa = mantissa.checked_mul(i128::try_from(factor).ok()?)?;
        0
    } else {
        u32::try_from(scale).ok()?
    };
    if negative {
        mantissa = -mantissa;
    }
    from_parts(mantissa, scale)
}

/// A decimal from a Luau value, as `decimal(...)` and `d:div(...)` take it.
fn to_decimal(value: &Value) -> Result<Decimal> {
    match value {
        Value::UserData(ud) => Ok(ud.borrow::<LuaDecimal>()?.0),
        Value::String(text) => {
            let text = text.to_string_lossy();
            match parse_text(&text) {
                Some(d) => Ok(d),
                None => fail(format!("'{text}' is not a decimal.")),
            }
        }
        Value::Integer(i) => from_integer(*i),
        Value::Number(n) => {
            if n.fract() != 0.0 {
                return fail("Use decimal(\"2.5\") for fractional numbers.");
            }
            // Integer-valued and finite, so the conversion is exact whenever it is in range.
            #[allow(clippy::cast_possible_truncation)]
            let integer = *n as i64;
            if n.abs() > MAX_EXACT_INTEGER as f64 {
                return from_integer(MAX_EXACT_INTEGER + 1);
            }
            from_integer(integer)
        }
        other => fail(format!(
            "decimal() takes text or a whole number, not a {}.",
            other.type_name()
        )),
    }
}

fn from_integer(n: i64) -> Result<Decimal> {
    if n.abs() > MAX_EXACT_INTEGER {
        return fail("Numbers beyond 2^53 can't be exact. Use decimal(\"...\") with text.");
    }
    Ok(Decimal::from(n))
}

/// Both operands of an arithmetic operator must be decimals.
fn operands(a: &Value, b: &Value) -> Result<(Decimal, Decimal)> {
    match (decimal_of(a), decimal_of(b)) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => fail(MSG_NUMBER),
    }
}

fn decimal_of(value: &Value) -> Option<Decimal> {
    match value {
        Value::UserData(ud) => ud.borrow::<LuaDecimal>().ok().map(|d| d.0),
        _ => None,
    }
}

/// Brings two decimals to the larger scale, as exact mantissas.
fn aligned(a: Decimal, b: Decimal) -> Option<(i128, i128, u32)> {
    let scale = a.scale().max(b.scale());
    let lift = |d: Decimal| {
        let factor = i128::try_from(pow10(scale - d.scale())?).ok()?;
        d.mantissa().checked_mul(factor)
    };
    Some((lift(a)?, lift(b)?, scale))
}

fn add(a: Decimal, b: Decimal) -> Result<Decimal> {
    let sum = aligned(a, b).and_then(|(x, y, s)| from_parts(x.checked_add(y)?, s));
    too_many_digits(sum)
}

fn sub(a: Decimal, b: Decimal) -> Result<Decimal> {
    let difference = aligned(a, b).and_then(|(x, y, s)| from_parts(x.checked_sub(y)?, s));
    too_many_digits(difference)
}

fn mul(a: Decimal, b: Decimal) -> Result<Decimal> {
    let product = a
        .mantissa()
        .checked_mul(b.mantissa())
        .and_then(|m| from_parts(m, a.scale() + b.scale()));
    too_many_digits(product)
}

/// `a / b` rounded half to even to exactly `places` places, by long division on the
/// mantissas, so that no intermediate rounding can change a tie.
fn divide(a: Decimal, b: Decimal, places: u32) -> Result<Decimal> {
    if b.is_zero() {
        return fail("Division by zero.");
    }
    let negative = a.is_sign_negative() != b.is_sign_negative() && !a.is_zero();
    // a/b = (am / 10^as) / (bm / 10^bs) = (am * 10^(bs-s)) / (bm * 10^(as-s)) for s = min scale
    let common = a.scale().min(b.scale());
    let scaled = |d: Decimal, other: Decimal| {
        pow10(other.scale() - common).and_then(|f| d.mantissa().unsigned_abs().checked_mul(f))
    };
    let numerator = too_many_digits(scaled(a, b))?;
    let denominator = too_many_digits(scaled(b, a))?;
    let mut quotient = numerator / denominator;
    let mut remainder = numerator % denominator;
    let mut digits = 0;
    while digits < places {
        remainder = too_many_digits(remainder.checked_mul(10))?;
        quotient = too_many_digits(quotient.checked_mul(10))?
            .checked_add(remainder / denominator)
            .ok_or_else(|| Error::runtime(MSG_DIGITS))?;
        remainder %= denominator;
        digits += 1;
    }
    // Half to even: compare the remainder with half of the denominator without halving.
    let other_half = denominator - remainder;
    let round_up = match remainder.cmp(&other_half) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => quotient % 2 == 1,
    };
    if round_up {
        quotient = too_many_digits(quotient.checked_add(1))?;
    }
    let signed = i128::try_from(quotient)
        .ok()
        .map(|q| if negative { -q } else { q });
    too_many_digits(signed.and_then(|m| from_parts(m, places)))
}

/// `d` rounded half to even to exactly `places` places (padded with zeros if it has fewer).
fn round_to(d: Decimal, places: u32) -> Result<Decimal> {
    if d.scale() > places {
        return Ok(d.round_dp_with_strategy(places, RoundingStrategy::MidpointNearestEven));
    }
    let padded = pow10(places - d.scale())
        .and_then(|f| i128::try_from(f).ok())
        .and_then(|f| d.mantissa().checked_mul(f))
        .and_then(|m| from_parts(m, places));
    too_many_digits(padded)
}

fn places_of(value: &Value) -> Result<u32> {
    let invalid = || Error::runtime("The number of places must be a whole number from 0 to 28.");
    let places = match value {
        Value::Integer(i) => *i,
        #[allow(clippy::cast_possible_truncation)]
        Value::Number(n) if n.fract() == 0.0 && n.abs() < 1e6 => *n as i64,
        _ => return Err(invalid()),
    };
    u32::try_from(places)
        .ok()
        .filter(|p| *p <= MAX_SCALE)
        .ok_or_else(invalid)
}

/// What `..` makes of one operand.
fn concat_part(value: &Value) -> Result<String> {
    match value {
        Value::String(text) => Ok(text.to_string_lossy()),
        Value::Integer(_) | Value::Number(_) => value.to_string(),
        other => match decimal_of(other) {
            Some(d) => Ok(d.to_string()),
            None => fail(format!(
                "attempt to concatenate a {} value",
                other.type_name()
            )),
        },
    }
}

impl UserData for LuaDecimal {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_function(MetaMethod::Add, |_, (a, b): (Value, Value)| {
            let (a, b) = operands(&a, &b)?;
            add(a, b).map(LuaDecimal)
        });
        methods.add_meta_function(MetaMethod::Sub, |_, (a, b): (Value, Value)| {
            let (a, b) = operands(&a, &b)?;
            sub(a, b).map(LuaDecimal)
        });
        methods.add_meta_function(MetaMethod::Mul, |_, (a, b): (Value, Value)| {
            let (a, b) = operands(&a, &b)?;
            mul(a, b).map(LuaDecimal)
        });
        methods.add_meta_method(MetaMethod::Unm, |_, this, ()| Ok(LuaDecimal(-this.0)));
        for operator in [
            MetaMethod::Div,
            MetaMethod::IDiv,
            MetaMethod::Mod,
            MetaMethod::Pow,
        ] {
            methods.add_meta_function(operator, |_, _: (Value, Value)| -> Result<LuaDecimal> {
                fail(MSG_DIVIDE)
            });
        }
        methods.add_meta_function(MetaMethod::Eq, |_, (a, b): (Value, Value)| {
            Ok(matches!((decimal_of(&a), decimal_of(&b)), (Some(a), Some(b)) if a == b))
        });
        methods.add_meta_function(MetaMethod::Lt, |_, (a, b): (Value, Value)| {
            let (a, b) = operands(&a, &b)?;
            Ok(a < b)
        });
        methods.add_meta_function(MetaMethod::Le, |_, (a, b): (Value, Value)| {
            let (a, b) = operands(&a, &b)?;
            Ok(a <= b)
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| Ok(this.0.to_string()));
        methods.add_meta_function(MetaMethod::Concat, |_, (a, b): (Value, Value)| {
            Ok(format!("{}{}", concat_part(&a)?, concat_part(&b)?))
        });
        methods.add_method("div", |_, this, (divisor, places): (Value, Value)| {
            let divisor = to_decimal(&divisor)?;
            divide(this.0, divisor, places_of(&places)?).map(LuaDecimal)
        });
        methods.add_method("round", |_, this, places: Value| {
            round_to(this.0, places_of(&places)?).map(LuaDecimal)
        });
    }
}

/// Installs the callable `decimal`.
pub(crate) fn install(lua: &Lua) -> Result<()> {
    let decimal = lua.create_function(|lua, value: Value| -> Result<AnyUserData> {
        crate::limits::check(lua)?;
        if let Value::UserData(ud) = &value
            && ud.is::<LuaDecimal>()
        {
            return Ok(ud.clone());
        }
        lua.create_userdata(LuaDecimal(to_decimal(&value)?))
    })?;
    lua.globals().set("decimal", decimal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(text: &str) -> Decimal {
        parse_text(text).unwrap()
    }

    #[test]
    fn text_grammar() {
        for bad in [
            "1,5",
            "1e3",
            " 1",
            "+1",
            "",
            "-",
            "01",
            "1.",
            ".5",
            "0.12345678901234567890123456789",
        ] {
            assert!(parse_text(bad).is_none(), "{bad}");
        }
        assert_eq!(d("-0.50").to_string(), "-0.50");
    }

    #[test]
    fn json_numbers_are_exact() {
        let cases = [
            ("123.4500", Some("123.4500")),
            ("1.5e3", Some("1500")),
            ("2.50e-1", Some("0.250")),
            ("-0.5E+1", Some("-5")),
            ("1e30", None),
            ("1e-30", None),
            ("12345678901234567890123456789", None),
            (
                "1234567890123456789012345678",
                Some("1234567890123456789012345678"),
            ),
            ("1e99999999999999999999", None),
        ];
        for (text, expected) in cases {
            assert_eq!(
                from_json_number(text).map(|d| d.to_string()).as_deref(),
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn division_is_half_to_even_on_exact_quotients() {
        let q = |a: &str, b: &str, p| divide(d(a), d(b), p).unwrap().to_string();
        assert_eq!(q("984.12", "10", 4), "98.4120");
        assert_eq!(q("1", "3", 4), "0.3333");
        assert_eq!(q("2", "3", 4), "0.6667");
        assert_eq!(q("0.125", "1", 2), "0.12");
        assert_eq!(q("0.375", "1", 2), "0.38");
        assert_eq!(q("-1", "3", 2), "-0.33");
        assert_eq!(q("7", "2", 0), "4");
        assert_eq!(q("5", "2", 0), "2");
        assert!(divide(d("1"), d("0"), 2).is_err());
    }

    #[test]
    fn division_overflow_is_an_error_not_a_panic() {
        let big = d("9999999999999999999999999999");
        assert!(divide(big, d("0.00000000001"), 0).is_err());
    }

    #[test]
    fn arithmetic_never_rounds() {
        assert_eq!(mul(d("2.50"), d("3")).unwrap().to_string(), "7.50");
        assert_eq!(add(d("1.5"), d("0.25")).unwrap().to_string(), "1.75");
        assert_eq!(sub(d("1"), d("0.250")).unwrap().to_string(), "0.750");
        assert!(mul(d("0.1234567890123456789"), d("0.1234567890123456789")).is_err());
        assert!(mul(d("9999999999999999999999"), d("9999999999999999999999")).is_err());
        assert!(add(d("9999999999999999999999999999"), d("1")).is_err());
    }

    #[test]
    fn round_pads_and_rounds_half_to_even() {
        assert_eq!(round_to(d("0.125"), 2).unwrap().to_string(), "0.12");
        assert_eq!(round_to(d("0.135"), 2).unwrap().to_string(), "0.14");
        assert_eq!(round_to(d("1.5"), 3).unwrap().to_string(), "1.500");
        assert_eq!(round_to(d("1.995"), 2).unwrap().to_string(), "2.00");
    }
}
