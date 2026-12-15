use rust_decimal::{Decimal, RoundingStrategy};

use super::{Scale, significant_digits};

/// A named rounding rule (DOM-MONEY 10). Every rounding names its rule and scale.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Default)]
pub enum RoundingRule {
    /// Half to even (banker's rounding), the default.
    #[default]
    HalfEven,
    /// Half away from zero.
    HalfUp,
    /// Towards zero.
    Down,
    /// Away from zero.
    Up,
}

/// Rounds `value` to `scale` places with `rule`. A zero result never carries a sign.
#[must_use]
pub fn round(value: Decimal, scale: Scale, rule: RoundingRule) -> Decimal {
    unsigned_zero(value.round_dp_with_strategy(u32::from(scale.get()), strategy(rule)))
}

/// Rounds `value` to `digits` significant digits with `rule` and removes trailing zeros
/// (DOM-PRICE rules 4, 8 and 10 use 16 digits). Values with more integer digits than
/// `digits` are rounded at integer positions: 12345678901234567890 → 12345678901234570000.
#[must_use]
pub fn round_significant(value: Decimal, digits: u32, rule: RoundingRule) -> Decimal {
    if value.is_zero() {
        return Decimal::ZERO;
    }
    // Zero significant digits means nothing; one is the least, and keeps 10^k in range.
    let digits = digits.max(1);
    let normal = value.normalize();
    // Position of the leading digit: the number of integer digits, or ≤ 0 for |value| < 1.
    let integer_digits = i64::from(significant_digits(normal)) - i64::from(normal.scale());
    let target_scale = i64::from(digits) - integer_digits;
    let rounded = if target_scale >= 0 {
        let dp = u32::try_from(target_scale).unwrap_or(u32::MAX);
        normal.round_dp_with_strategy(dp, strategy(rule))
    } else {
        // At most 28 digits exist, so 10^k fits whenever rounding at integer positions is needed.
        let k = u32::try_from(-target_scale).unwrap_or(u32::MAX);
        let factor = Decimal::from_i128_with_scale(10_i128.pow(k), 0);
        (normal / factor).round_dp_with_strategy(0, strategy(rule)) * factor
    };
    unsigned_zero(rounded.normalize())
}

fn strategy(rule: RoundingRule) -> RoundingStrategy {
    match rule {
        RoundingRule::HalfEven => RoundingStrategy::MidpointNearestEven,
        RoundingRule::HalfUp => RoundingStrategy::MidpointAwayFromZero,
        RoundingRule::Down => RoundingStrategy::ToZero,
        RoundingRule::Up => RoundingStrategy::AwayFromZero,
    }
}

fn unsigned_zero(mut value: Decimal) -> Decimal {
    if value.is_zero() {
        value.set_sign_positive(true);
    }
    value
}
