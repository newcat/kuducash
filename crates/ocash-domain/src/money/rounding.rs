use rust_decimal::{Decimal, RoundingStrategy};

use super::Scale;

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
    let strategy = match rule {
        RoundingRule::HalfEven => RoundingStrategy::MidpointNearestEven,
        RoundingRule::HalfUp => RoundingStrategy::MidpointAwayFromZero,
        RoundingRule::Down => RoundingStrategy::ToZero,
        RoundingRule::Up => RoundingStrategy::AwayFromZero,
    };
    let mut rounded = value.round_dp_with_strategy(u32::from(scale.get()), strategy);
    if rounded.is_zero() {
        rounded.set_sign_positive(true);
    }
    rounded
}
