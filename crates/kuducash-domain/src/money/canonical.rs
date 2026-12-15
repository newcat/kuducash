//! The canonical text form of amounts and prices (DOM-MONEY 11).
//!
//! Grammar: `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`, ASCII digits only.

use rust_decimal::Decimal;

use super::{MoneyError, Scale};

/// What a string that matches the canonical grammar tells us beyond its value.
struct Parts<'a> {
    negative: bool,
    fraction: Option<&'a str>,
}

fn split_canonical(text: &str) -> Result<Parts<'_>, MoneyError> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (integer, fraction) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(integer) || (integer.len() > 1 && integer.starts_with('0')) {
        return Err(MoneyError::NotCanonical);
    }
    if let Some(f) = fraction
        && !all_digits(f)
    {
        return Err(MoneyError::NotCanonical);
    }
    Ok(Parts { negative, fraction })
}

fn to_decimal(text: &str) -> Result<Decimal, MoneyError> {
    // The grammar is already checked; this fails only when the value is out of range.
    Decimal::from_str_exact(text).map_err(|_| MoneyError::NotCanonical)
}

/// Parses an amount written with exactly `scale` fraction digits.
pub fn parse_amount(text: &str, scale: Scale) -> Result<Decimal, MoneyError> {
    let parts = split_canonical(text)?;
    let places = parts.fraction.map_or(0, str::len);
    if places != usize::from(scale.get()) {
        return Err(MoneyError::NotCanonical);
    }
    let value = to_decimal(text)?;
    if parts.negative && value.is_zero() {
        return Err(MoneyError::NotCanonical);
    }
    Ok(value)
}

/// The number of digits of `value` written canonically at `scale`: its integer digits
/// (at least 1) plus `scale` fraction digits. This is what the 28-digit limit counts, so
/// the limit doesn't depend on how a Decimal happens to be stored.
pub(crate) fn canonical_digits(value: Decimal, scale: Scale) -> u32 {
    let integer = value.trunc().abs().mantissa().unsigned_abs();
    let integer_digits = if integer == 0 {
        1
    } else {
        integer.ilog10() + 1
    };
    integer_digits + u32::from(scale.get())
}

/// Writes `value` with exactly `scale` fraction digits. Fails if that would lose digits
/// or need more than 28 digits; the fraction is never shortened.
pub fn format_amount(value: Decimal, scale: Scale) -> Result<String, MoneyError> {
    let places = u32::from(scale.get());
    if value.normalize().scale() > places {
        return Err(MoneyError::ScaleExceeded { max: scale.get() });
    }
    if canonical_digits(value, scale) > super::MAX_DIGITS {
        return Err(MoneyError::Overflow);
    }
    let mut fixed = value;
    fixed.rescale(places);
    if fixed.scale() != places {
        return Err(MoneyError::Overflow);
    }
    if fixed.is_zero() {
        fixed.set_sign_positive(true);
    }
    Ok(fixed.to_string())
}

/// Parses a price or rate: the canonical grammar without trailing fraction zeros.
pub fn parse_price(text: &str) -> Result<Decimal, MoneyError> {
    let parts = split_canonical(text)?;
    if parts.fraction.is_some_and(|f| f.ends_with('0')) {
        return Err(MoneyError::NotCanonical);
    }
    let value = to_decimal(text)?;
    if parts.negative && value.is_zero() {
        return Err(MoneyError::NotCanonical);
    }
    Ok(value)
}

/// Writes a price or rate without trailing zeros and without an exponent.
#[must_use]
pub fn format_price(value: Decimal) -> String {
    let mut normal = value.normalize();
    if normal.is_zero() {
        normal.set_sign_positive(true);
    }
    normal.to_string()
}

/// The number of digits in the value as written (its unscaled mantissa), at least 1.
#[must_use]
pub fn significant_digits(value: Decimal) -> u32 {
    let mantissa = value.mantissa().unsigned_abs();
    if mantissa == 0 {
        1
    } else {
        mantissa.ilog10() + 1
    }
}
