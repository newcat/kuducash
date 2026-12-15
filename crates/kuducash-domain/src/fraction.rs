//! Exact non-negative fractions (FEAT-IMPORT-RULES 3.6): similarity and confidence are
//! compared with their thresholds without rounding and without floats.

use std::cmp::Ordering;
use std::fmt;

/// A reduced fraction `num/den` with `den > 0`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fraction {
    num: u128,
    den: u128,
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Fraction {
    pub const ZERO: Fraction = Fraction { num: 0, den: 1 };
    pub const ONE: Fraction = Fraction { num: 1, den: 1 };

    /// `num/den` reduced, or `None` when `den` is 0.
    #[must_use]
    pub fn new(num: u128, den: u128) -> Option<Fraction> {
        if den == 0 {
            return None;
        }
        let g = gcd(num, den); // den > 0, so g > 0
        Some(Fraction {
            num: num / g,
            den: den / g,
        })
    }

    #[must_use]
    pub fn num(self) -> u128 {
        self.num
    }

    #[must_use]
    pub fn den(self) -> u128 {
        self.den
    }

    /// The exact sum, or `None` when it doesn't fit.
    #[must_use]
    pub fn checked_add(self, other: Fraction) -> Option<Fraction> {
        let g = gcd(self.den, other.den);
        let den = (self.den / g).checked_mul(other.den)?;
        let left = self.num.checked_mul(other.den / g)?;
        let right = other.num.checked_mul(self.den / g)?;
        Fraction::new(left.checked_add(right)?, den)
    }

    /// The exact quotient, or `None` when dividing by zero or when it doesn't fit.
    #[must_use]
    pub fn checked_div(self, other: Fraction) -> Option<Fraction> {
        if other.num == 0 {
            return None;
        }
        // (a/b) / (c/d) = (a*d) / (b*c), cross-reduced first to keep the products small.
        let g1 = gcd(self.num, other.num).max(1);
        let g2 = gcd(other.den, self.den);
        let num = (self.num / g1).checked_mul(other.den / g2)?;
        let den = (self.den / g2).checked_mul(other.num / g1)?;
        Fraction::new(num, den)
    }
}

/// Compares `an/ad` with `bn/bd` exactly, without overflow: compare the integer parts,
/// then the remainders by comparing their reciprocals the other way round.
fn compare(mut an: u128, mut ad: u128, mut bn: u128, mut bd: u128) -> Ordering {
    loop {
        let (qa, qb) = (an / ad, bn / bd);
        if qa != qb {
            return qa.cmp(&qb);
        }
        let (ra, rb) = (an % ad, bn % bd);
        match (ra == 0, rb == 0) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            (false, false) => {
                // ra/ad ? rb/bd  <=>  bd/rb ? ad/ra
                (an, ad, bn, bd) = (bd, rb, ad, ra);
            }
        }
    }
}

impl Ord for Fraction {
    fn cmp(&self, other: &Self) -> Ordering {
        match (
            self.num.checked_mul(other.den),
            other.num.checked_mul(self.den),
        ) {
            (Some(l), Some(r)) => l.cmp(&r),
            _ => compare(self.num, self.den, other.num, other.den),
        }
    }
}

impl PartialOrd for Fraction {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Debug for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}
