//! Exact conversion of GnuCash rationals to decimals (FEAT-IMPORT-GNUCASH 4.3, 6.5;
//! DOM-MONEY rule 7). All arithmetic is in i128, so no stored value can overflow it.

use rust_decimal::Decimal;

use crate::raw::Rational;

/// The most significant digits an amount may have (DOM-MONEY rule 7).
pub const MAX_DIGITS: u32 = 28;
/// The finest scale searched for a security (FEAT-IMPORT-GNUCASH 4.3).
pub const MAX_SCALE: u32 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountIssue {
    /// Not exactly representable at the scale.
    Inexact,
    /// More than 28 significant digits.
    TooManyDigits,
    /// A denominator of zero or below: a damaged file.
    BadDenominator,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

/// `r` as a decimal with exactly `scale` places, if it is exact there.
pub fn to_decimal(r: Rational, scale: u32) -> Result<Decimal, AmountIssue> {
    if r.denom <= 0 {
        return Err(AmountIssue::BadDenominator);
    }
    let (mut num, mut denom) = (i128::from(r.num), i128::from(r.denom));
    let g = gcd(num, denom).max(1);
    num /= g;
    denom /= g;
    // |num| < 2^63 and 10^18 < 2^60, so up to scale 18 the product fits in i128.
    let factor = 10_i128
        .checked_pow(scale)
        .ok_or(AmountIssue::TooManyDigits)?;
    let scaled = num.checked_mul(factor).ok_or(AmountIssue::TooManyDigits)?;
    if scaled % denom != 0 {
        return Err(AmountIssue::Inexact);
    }
    let mantissa = scaled / denom;
    let digits = mantissa
        .unsigned_abs()
        .checked_ilog10()
        .map_or(1, |d| d + 1);
    if digits > MAX_DIGITS {
        return Err(AmountIssue::TooManyDigits);
    }
    Decimal::try_from_i128_with_scale(mantissa, scale).map_err(|_| AmountIssue::TooManyDigits)
}

/// Whether `r` is exact at `scale`, ignoring the digit limit.
#[must_use]
pub fn exact_at(r: Rational, scale: u32) -> bool {
    !matches!(to_decimal(r, scale), Err(AmountIssue::Inexact))
}

/// The smallest scale from `from` up to 18 at which every rational is exact; damaged
/// ones (bad denominators) are left out. `None` when no scale works.
pub fn smallest_scale(rs: impl Iterator<Item = Rational> + Clone, from: u32) -> Option<u32> {
    (from..=MAX_SCALE).find(|&s| rs.clone().filter(|r| r.denom > 0).all(|r| exact_at(r, s)))
}

/// `n` when `fraction` is 10ⁿ.
#[must_use]
pub fn power_of_ten(fraction: i64) -> Option<u32> {
    let mut n = 0;
    let mut f = fraction;
    if f <= 0 {
        return None;
    }
    while f % 10 == 0 {
        f /= 10;
        n += 1;
    }
    (f == 1).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn r(num: i64, denom: i64) -> Rational {
        Rational { num, denom }
    }

    #[test]
    fn amount_exact_and_inexact() {
        assert_eq!(to_decimal(r(4250, 100), 2), Ok(dec!(42.50)));
        assert_eq!(to_decimal(r(4250, 100), 2).unwrap().scale(), 2);
        assert_eq!(to_decimal(r(-4250, 100), 2), Ok(dec!(-42.50)));
        assert_eq!(to_decimal(r(85, 20), 2), Ok(dec!(4.25)));
        assert_eq!(to_decimal(r(12345, 1000), 2), Err(AmountIssue::Inexact));
        assert_eq!(to_decimal(r(i64::MAX, 1), 0), Ok(Decimal::from(i64::MAX)));
        assert_eq!(to_decimal(r(i64::MIN, 1), 0), Ok(Decimal::from(i64::MIN)));
        assert_eq!(to_decimal(r(1, 0), 2), Err(AmountIssue::BadDenominator));
        assert_eq!(to_decimal(r(1, -5), 2), Err(AmountIssue::BadDenominator));
        // 19 digits at scale 10 make 29 significant digits.
        assert_eq!(
            to_decimal(r(1_000_000_000_000_000_000, 1), 10),
            Err(AmountIssue::TooManyDigits)
        );
        assert_eq!(
            to_decimal(r(i64::MAX, 1), 18),
            Err(AmountIssue::TooManyDigits)
        );
        assert_eq!(to_decimal(r(0, 7), 2), Ok(dec!(0.00)));
    }

    #[test]
    fn smallest_exact_scale() {
        let rs = [r(125, 1000), r(1, 2)];
        assert_eq!(smallest_scale(rs.iter().copied(), 2), Some(3));
        assert_eq!(smallest_scale(rs.iter().copied(), 0), Some(3));
        assert_eq!(smallest_scale([r(5, 1)].into_iter(), 0), Some(0));
        assert_eq!(smallest_scale([r(1, 3)].into_iter(), 0), None);
        assert_eq!(smallest_scale(std::iter::empty(), 4), Some(4));
        assert_eq!(power_of_ten(1000), Some(3));
        assert_eq!(power_of_ten(1), Some(0));
        assert_eq!(power_of_ten(250), None);
        assert_eq!(power_of_ten(0), None);
    }
}
