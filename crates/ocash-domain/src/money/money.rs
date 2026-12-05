//! `Money`: an exact amount in one commodity (DOM-MONEY 6–9).

use std::cmp::Ordering;
use std::fmt;

use rust_decimal::Decimal;

use super::{Commodity, MAX_DIGITS, MoneyError, canonical_digits, significant_digits};
use crate::ids::CommodityId;

/// An exact decimal amount of one commodity. Zero never carries a sign.
#[derive(Clone, PartialEq, Eq)]
pub struct Money {
    amount: Decimal,
    commodity: CommodityId,
}

/// Adds two decimals exactly, or fails with `Overflow`.
///
/// The operands are normalised first, so trailing zeros don't count against the limit.
/// rust_decimal rounds instead of failing when a result needs more than 96 bits at the
/// operands' scale; a result with fewer decimal places than the normalised operands
/// therefore means digits were lost. The result keeps the operands' scale where it fits.
pub(crate) fn exact_add(a: Decimal, b: Decimal) -> Result<Decimal, MoneyError> {
    let (na, nb) = (a.normalize(), b.normalize());
    let result = na.checked_add(nb).ok_or(MoneyError::Overflow)?;
    if result.scale() < na.scale().max(nb.scale())
        || significant_digits(result.normalize()) > MAX_DIGITS
    {
        return Err(MoneyError::Overflow);
    }
    let mut kept = result;
    kept.rescale(a.scale().max(b.scale()));
    if kept != result {
        kept = result;
    }
    Ok(unsigned_zero(kept))
}

fn unsigned_zero(mut value: Decimal) -> Decimal {
    if value.is_zero() {
        value.set_sign_positive(true);
    }
    value
}

impl Money {
    #[must_use]
    pub fn new(amount: Decimal, commodity: CommodityId) -> Money {
        Money {
            amount: unsigned_zero(amount),
            commodity,
        }
    }

    #[must_use]
    pub fn zero(commodity: CommodityId) -> Money {
        Money::new(Decimal::ZERO, commodity)
    }

    #[must_use]
    pub fn amount(&self) -> Decimal {
        self.amount
    }

    #[must_use]
    pub fn commodity(&self) -> CommodityId {
        self.commodity
    }

    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.amount.is_zero()
    }

    fn same_commodity(&self, other: &Money) -> Result<(), MoneyError> {
        if self.commodity == other.commodity {
            Ok(())
        } else {
            Err(MoneyError::CommodityMismatch)
        }
    }

    fn exact(&self, result: Result<Decimal, MoneyError>) -> Result<Money, MoneyError> {
        Ok(Money::new(result?, self.commodity))
    }

    pub fn checked_add(&self, other: &Money) -> Result<Money, MoneyError> {
        self.same_commodity(other)?;
        self.exact(exact_add(self.amount, other.amount))
    }

    pub fn checked_sub(&self, other: &Money) -> Result<Money, MoneyError> {
        self.same_commodity(other)?;
        self.exact(exact_add(self.amount, -other.amount))
    }

    #[must_use]
    pub fn neg(&self) -> Money {
        Money::new(-self.amount, self.commodity)
    }

    pub fn try_cmp(&self, other: &Money) -> Result<Ordering, MoneyError> {
        self.same_commodity(other)?;
        Ok(self.amount.cmp(&other.amount))
    }

    /// Whether this value may be stored in `commodity`: same commodity, no more decimal
    /// places than its scale, at most 28 significant digits. Never rounds.
    pub fn validate_for(&self, commodity: &Commodity) -> Result<(), MoneyError> {
        if self.commodity != commodity.id() {
            return Err(MoneyError::CommodityMismatch);
        }
        let scale = commodity.scale();
        if self.amount.normalize().scale() > u32::from(scale.get()) {
            return Err(MoneyError::ScaleExceeded { max: scale.get() });
        }
        if canonical_digits(self.amount, scale) > MAX_DIGITS {
            return Err(MoneyError::Overflow);
        }
        Ok(())
    }

    /// The exact sum of `items`, all of which must be in `commodity`.
    pub fn sum<'a>(
        commodity: CommodityId,
        items: impl IntoIterator<Item = &'a Money>,
    ) -> Result<Money, MoneyError> {
        items
            .into_iter()
            .try_fold(Money::zero(commodity), |total, item| {
                total.checked_add(item)
            })
    }
}

impl fmt::Debug for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Money")
            .field("amount", &format_args!("[redacted]"))
            .field("commodity", &self.commodity)
            .finish()
    }
}
