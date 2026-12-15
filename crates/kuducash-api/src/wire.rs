//! Wire formats (ADR 0005): decimals, dates, timestamps and ids travel as strings, and
//! secrets arrive in zeroing buffers.

use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;
use jiff::civil::Date;
use kuducash_app::recovery_key;
use kuducash_app::secret::{Passphrase, RawKey};
use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::error::ApiError;

/// An exact decimal as text, for example `"-12.50"`. Never a JSON number.
#[derive(Serialize, Deserialize, TS, Clone, PartialEq, Eq)]
#[serde(transparent)]
pub struct DecimalText(pub String);

/// A calendar date, `YYYY-MM-DD`.
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[serde(transparent)]
pub struct DateText(pub String);

/// A UTC timestamp in RFC 3339 with `Z`.
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[serde(transparent)]
pub struct TimestampText(pub String);

/// A UUID.
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[serde(transparent)]
pub struct IdText(pub String);

/// Amounts are user data: `Debug` doesn't show them (NFR-SECURITY 9.3).
impl fmt::Debug for DecimalText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

impl From<Decimal> for DecimalText {
    fn from(d: Decimal) -> Self {
        DecimalText(d.to_string())
    }
}

impl From<Date> for DateText {
    fn from(d: Date) -> Self {
        DateText(d.to_string())
    }
}

impl From<Timestamp> for TimestampText {
    fn from(t: Timestamp) -> Self {
        TimestampText(t.to_string())
    }
}

impl From<Uuid> for IdText {
    fn from(u: Uuid) -> Self {
        IdText(u.to_string())
    }
}

impl DecimalText {
    /// Plain decimal notation only: an optional `-`, digits, and an optional fraction.
    pub fn parse(&self, field: &str) -> Result<Decimal, ApiError> {
        let s = self.0.as_str();
        let digits = s.strip_prefix('-').unwrap_or(s);
        let (int, frac) = digits.split_once('.').unwrap_or((digits, "0"));
        let plain = !int.is_empty()
            && !frac.is_empty()
            && int.bytes().all(|b| b.is_ascii_digit())
            && frac.bytes().all(|b| b.is_ascii_digit());
        if !plain {
            return Err(ApiError::bad_field(field));
        }
        Decimal::from_str_exact(s).map_err(|_| ApiError::bad_field(field))
    }
}

impl DateText {
    pub fn parse(&self, field: &str) -> Result<Date, ApiError> {
        let s = self.0.as_str();
        if s.len() != 10 {
            return Err(ApiError::bad_field(field));
        }
        Date::from_str(s).map_err(|_| ApiError::bad_field(field))
    }
}

impl TimestampText {
    pub fn parse(&self, field: &str) -> Result<Timestamp, ApiError> {
        if !self.0.ends_with('Z') {
            return Err(ApiError::bad_field(field));
        }
        Timestamp::from_str(&self.0).map_err(|_| ApiError::bad_field(field))
    }
}

impl IdText {
    pub fn parse(&self, field: &str) -> Result<Uuid, ApiError> {
        Uuid::parse_str(&self.0).map_err(|_| ApiError::bad_field(field))
    }
}

/// A passphrase or recovery key as it arrives (NFR-SECURITY 7.1). It can't be
/// serialised, cloned or shown, and is zeroed when dropped.
#[derive(TS)]
#[ts(type = "string")]
pub struct SecretText(Zeroizing<String>);

impl<'de> Deserialize<'de> for SecretText {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(SecretText(Zeroizing::new(String::deserialize(d)?)))
    }
}

impl fmt::Debug for SecretText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

impl SecretText {
    #[must_use]
    pub fn new(text: &str) -> SecretText {
        SecretText(Zeroizing::new(text.to_owned()))
    }

    /// The text itself, still zeroed when dropped. Only for handing a secret to the OS on
    /// the user's request: the clipboard, or a file the user chose (NFR-SECURITY 2.4).
    #[must_use]
    pub fn into_zeroizing(self) -> Zeroizing<String> {
        self.0
    }

    pub fn into_passphrase(self) -> Result<Passphrase, ApiError> {
        Passphrase::new(&self.0).map_err(|e| ApiError::new(e.code()))
    }

    pub fn into_recovery_key(self) -> Result<RawKey, ApiError> {
        recovery_key::parse(&self.0).map_err(|e| {
            let err = ApiError::new(e.code());
            match e {
                recovery_key::RecoveryKeyError::InvalidChar { group } => {
                    err.with("group", group.to_string())
                }
                _ => err,
            }
        })
    }
}

/// A recovery key on its way to the UI (ADR 0011): 14 groups of 4 characters. It is built
/// only from a raw key, can't be cloned or shown, and is zeroed when dropped.
#[derive(TS)]
#[ts(type = "string")]
pub struct RecoveryKeyText(Zeroizing<String>);

impl RecoveryKeyText {
    #[must_use]
    pub fn from_raw(key: &RawKey) -> RecoveryKeyText {
        RecoveryKeyText(recovery_key::encode(key))
    }
}

impl Serialize for RecoveryKeyText {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl fmt::Debug for RecoveryKeyText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}
