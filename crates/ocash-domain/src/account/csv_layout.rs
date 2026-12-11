//! How a bank's CSV file is read, saved per account (FEAT-IMPORT-CSV 3, 5.3).
//!
//! Plain data and its structural validation. Reading cells is the application's job.

use std::fmt;

/// Highest number of lines to skip at the top or bottom.
pub const MAX_CSV_SKIP: u8 = 50;
/// Highest number of columns a layout may describe.
pub const MAX_CSV_COLUMNS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvEncoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    Windows1252,
    Iso8859_1,
    Iso8859_15,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvSeparator {
    Comma,
    Semicolon,
    Tab,
    Pipe,
}

impl CsvSeparator {
    #[must_use]
    pub fn as_byte(self) -> u8 {
        match self {
            CsvSeparator::Comma => b',',
            CsvSeparator::Semicolon => b';',
            CsvSeparator::Tab => b'\t',
            CsvSeparator::Pipe => b'|',
        }
    }
}

/// The date formats of FEAT-IMPORT-CSV 3.4, in the order that breaks ties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvDateFormat {
    Ymd,
    DmyDot,
    DmySlash,
    MdySlash,
    DmyDash,
    YmdCompact,
    DmyDotShort,
    DmySlashShort,
    MdySlashShort,
}

impl CsvDateFormat {
    pub const ALL: [CsvDateFormat; 9] = [
        CsvDateFormat::Ymd,
        CsvDateFormat::DmyDot,
        CsvDateFormat::DmySlash,
        CsvDateFormat::MdySlash,
        CsvDateFormat::DmyDash,
        CsvDateFormat::YmdCompact,
        CsvDateFormat::DmyDotShort,
        CsvDateFormat::DmySlashShort,
        CsvDateFormat::MdySlashShort,
    ];

    #[must_use]
    pub fn pattern(self) -> &'static str {
        match self {
            CsvDateFormat::Ymd => "YYYY-MM-DD",
            CsvDateFormat::DmyDot => "DD.MM.YYYY",
            CsvDateFormat::DmySlash => "DD/MM/YYYY",
            CsvDateFormat::MdySlash => "MM/DD/YYYY",
            CsvDateFormat::DmyDash => "DD-MM-YYYY",
            CsvDateFormat::YmdCompact => "YYYYMMDD",
            CsvDateFormat::DmyDotShort => "DD.MM.YY",
            CsvDateFormat::DmySlashShort => "DD/MM/YY",
            CsvDateFormat::MdySlashShort => "MM/DD/YY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalSeparator {
    Point,
    Comma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvRole {
    Ignore,
    Date,
    Amount,
    MoneyIn,
    MoneyOut,
    Direction,
    Description,
    /// The bank's payment text (FEAT-IMPORT-CSV 3.2); stored as "memo" in layouts.
    PaymentText,
    Number,
    BankRef,
    Balance,
    Currency,
}

impl CsvRole {
    /// Roles that may sit on several columns (FEAT-IMPORT-CSV 3.2).
    fn repeatable(self) -> bool {
        matches!(
            self,
            CsvRole::Ignore | CsvRole::Description | CsvRole::PaymentText
        )
    }
}

/// Settings that decide how the file is split into a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CsvFileSettings {
    pub encoding: CsvEncoding,
    pub separator: CsvSeparator,
    pub skip_top: u8,
    pub skip_bottom: u8,
    pub header: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CsvLayout {
    pub settings: CsvFileSettings,
    /// One role per column; the length is the column count.
    pub roles: Vec<CsvRole>,
    /// Some exactly when `settings.header`, one text per column.
    pub header_texts: Option<Vec<String>>,
    pub reverse_signs: bool,
    pub direction_in: String,
    pub direction_out: String,
    pub date_format: CsvDateFormat,
    pub decimal: DecimalSeparator,
}

// Header texts and direction values come from the user's file: redact them.
impl fmt::Debug for CsvLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CsvLayout")
            .field("settings", &self.settings)
            .field("roles", &self.roles)
            .field("header_texts", &format_args!("[redacted]"))
            .field("reverse_signs", &self.reverse_signs)
            .field("direction", &format_args!("[redacted]"))
            .field("date_format", &self.date_format)
            .field("decimal", &self.decimal)
            .finish()
    }
}

/// How the amount is read, derived from the roles (plan decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountForm<'a> {
    Signed {
        column: usize,
        reverse: bool,
    },
    InOut {
        money_in: usize,
        money_out: usize,
    },
    WithDirection {
        amount: usize,
        direction: usize,
        money_in: &'a str,
        money_out: &'a str,
    },
}

/// What a layout still lacks to be usable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvMissing {
    Date,
    Amount,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CsvLayoutError {
    #[error("invalid CSV layout")]
    Invalid,
}

impl CsvLayoutError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        "csv.layout_invalid"
    }
}

impl CsvLayout {
    /// Structural checks only; whether the layout is complete is `missing`.
    pub fn validate(&self) -> Result<(), CsvLayoutError> {
        let s = &self.settings;
        if s.skip_top > MAX_CSV_SKIP || s.skip_bottom > MAX_CSV_SKIP {
            return Err(CsvLayoutError::Invalid);
        }
        if self.roles.is_empty() || self.roles.len() > MAX_CSV_COLUMNS {
            return Err(CsvLayoutError::Invalid);
        }
        for (i, role) in self.roles.iter().enumerate() {
            if !role.repeatable() && self.roles[..i].contains(role) {
                return Err(CsvLayoutError::Invalid);
            }
        }
        match (&self.header_texts, s.header) {
            (Some(t), true) if t.len() == self.roles.len() => {}
            (None, false) => {}
            _ => return Err(CsvLayoutError::Invalid),
        }
        Ok(())
    }

    /// The columns carrying `role`, in column order.
    #[must_use]
    pub fn columns_with(&self, role: CsvRole) -> Vec<usize> {
        self.roles
            .iter()
            .enumerate()
            .filter(|(_, r)| **r == role)
            .map(|(i, _)| i)
            .collect()
    }

    fn first(&self, role: CsvRole) -> Option<usize> {
        self.roles.iter().position(|r| *r == role)
    }

    /// The amount form the roles describe, if complete (plan decision 4).
    #[must_use]
    pub fn amount_form(&self) -> Option<AmountForm<'_>> {
        let money_in = self.first(CsvRole::MoneyIn);
        let money_out = self.first(CsvRole::MoneyOut);
        let amount = self.first(CsvRole::Amount);
        let direction = self.first(CsvRole::Direction);
        if money_in.is_some() || money_out.is_some() {
            return Some(AmountForm::InOut {
                money_in: money_in?,
                money_out: money_out?,
            });
        }
        if let Some(direction) = direction {
            let i = self.direction_in.trim();
            let o = self.direction_out.trim();
            if i.is_empty() || o.is_empty() || i.to_lowercase() == o.to_lowercase() {
                return None;
            }
            return Some(AmountForm::WithDirection {
                amount: amount?,
                direction,
                money_in: i,
                money_out: o,
            });
        }
        amount.map(|column| AmountForm::Signed {
            column,
            reverse: self.reverse_signs,
        })
    }

    /// What the user still has to choose: the date first, then the amount.
    #[must_use]
    pub fn missing(&self) -> Option<CsvMissing> {
        if self.first(CsvRole::Date).is_none() {
            return Some(CsvMissing::Date);
        }
        self.amount_form().is_none().then_some(CsvMissing::Amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(roles: Vec<CsvRole>) -> CsvLayout {
        CsvLayout {
            settings: CsvFileSettings {
                encoding: CsvEncoding::Utf8,
                separator: CsvSeparator::Comma,
                skip_top: 0,
                skip_bottom: 0,
                header: false,
            },
            roles,
            header_texts: None,
            reverse_signs: false,
            direction_in: String::new(),
            direction_out: String::new(),
            date_format: CsvDateFormat::Ymd,
            decimal: DecimalSeparator::Point,
        }
    }

    #[test]
    fn csv_layout_missing_date_then_amount() {
        use CsvRole::*;
        assert_eq!(
            layout(vec![Ignore, Ignore]).missing(),
            Some(CsvMissing::Date)
        );
        assert_eq!(
            layout(vec![Date, Ignore]).missing(),
            Some(CsvMissing::Amount)
        );
        assert_eq!(layout(vec![Date, Amount]).missing(), None);
        assert_eq!(
            layout(vec![Date, MoneyIn]).missing(),
            Some(CsvMissing::Amount)
        );
        assert_eq!(layout(vec![Date, MoneyIn, MoneyOut]).missing(), None);

        let mut l = layout(vec![Date, Amount, Direction]);
        l.direction_in = "H".into();
        assert_eq!(l.missing(), Some(CsvMissing::Amount));
        l.direction_out = "h".into();
        assert_eq!(l.missing(), Some(CsvMissing::Amount));
        l.direction_out = "S".into();
        assert_eq!(l.missing(), None);
    }

    #[test]
    fn csv_layout_validate() {
        use CsvRole::*;
        let mut l = layout(vec![Date, Amount]);
        assert!(l.validate().is_ok());
        l.settings.skip_top = 51;
        assert!(l.validate().is_err());
        assert!(layout(vec![CsvRole::Ignore; 501]).validate().is_err());
        assert!(layout(vec![Date, Date]).validate().is_err());
        let mut l = layout(vec![Date, Amount]);
        l.header_texts = Some(vec!["a".into(), "b".into()]);
        assert!(l.validate().is_err());
        l.settings.header = true;
        assert!(l.validate().is_ok());
        l.header_texts = Some(vec!["a".into()]);
        assert!(l.validate().is_err());
        assert!(layout(vec![Description, Description]).validate().is_ok());
    }

    #[test]
    fn debug_redacts_texts() {
        let mut l = layout(vec![CsvRole::Date]);
        l.direction_in = "Secret".into();
        assert!(!format!("{l:?}").contains("Secret"));
    }
}
