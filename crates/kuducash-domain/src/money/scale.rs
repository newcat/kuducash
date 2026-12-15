use super::MoneyError;

/// The number of decimal places of a commodity's smallest unit, 0–18 (DOM-MONEY 1).
#[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Scale(u8);

impl Scale {
    pub const MAX: u8 = 18;

    pub fn new(places: u8) -> Result<Scale, MoneyError> {
        if places <= Self::MAX {
            Ok(Scale(places))
        } else {
            Err(MoneyError::InvalidScale)
        }
    }

    #[must_use]
    pub fn get(self) -> u8 {
        self.0
    }
}
