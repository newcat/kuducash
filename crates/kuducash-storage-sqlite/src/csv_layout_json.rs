//! The stored form of an account's CSV layout (FEAT-IMPORT-CSV 5.3): a versioned JSON
//! document. The domain type has no serde; this mirror owns the wire names.

use kuducash_domain::account::{
    CsvDateFormat, CsvEncoding, CsvFileSettings, CsvLayout, CsvRole, CsvSeparator, DecimalSeparator,
};
use serde::{Deserialize, Serialize};

use crate::StorageError;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CsvLayoutJson {
    version: u32,
    encoding: String,
    separator: String,
    skip_top: u8,
    skip_bottom: u8,
    header: bool,
    roles: Vec<String>,
    header_texts: Option<Vec<String>>,
    reverse_signs: bool,
    direction_in: String,
    direction_out: String,
    date_format: String,
    decimal: String,
}

// One table per enum keeps encode and decode from drifting apart.
const ENCODINGS: [(CsvEncoding, &str); 6] = [
    (CsvEncoding::Utf8, "utf8"),
    (CsvEncoding::Utf16Le, "utf16le"),
    (CsvEncoding::Utf16Be, "utf16be"),
    (CsvEncoding::Windows1252, "windows1252"),
    (CsvEncoding::Iso8859_1, "iso8859_1"),
    (CsvEncoding::Iso8859_15, "iso8859_15"),
];
const SEPARATORS: [(CsvSeparator, &str); 4] = [
    (CsvSeparator::Comma, "comma"),
    (CsvSeparator::Semicolon, "semicolon"),
    (CsvSeparator::Tab, "tab"),
    (CsvSeparator::Pipe, "pipe"),
];
const DATE_FORMATS: [(CsvDateFormat, &str); 9] = [
    (CsvDateFormat::Ymd, "ymd"),
    (CsvDateFormat::DmyDot, "dmy_dot"),
    (CsvDateFormat::DmySlash, "dmy_slash"),
    (CsvDateFormat::MdySlash, "mdy_slash"),
    (CsvDateFormat::DmyDash, "dmy_dash"),
    (CsvDateFormat::YmdCompact, "ymd_compact"),
    (CsvDateFormat::DmyDotShort, "dmy_dot_short"),
    (CsvDateFormat::DmySlashShort, "dmy_slash_short"),
    (CsvDateFormat::MdySlashShort, "mdy_slash_short"),
];
const DECIMALS: [(DecimalSeparator, &str); 2] = [
    (DecimalSeparator::Point, "point"),
    (DecimalSeparator::Comma, "comma"),
];
const ROLES: [(CsvRole, &str); 12] = [
    (CsvRole::Ignore, "ignore"),
    (CsvRole::Date, "date"),
    (CsvRole::Amount, "amount"),
    (CsvRole::MoneyIn, "money_in"),
    (CsvRole::MoneyOut, "money_out"),
    (CsvRole::Direction, "direction"),
    (CsvRole::Description, "description"),
    // Stored as "memo", the role's name before it became Payment text, so saved layouts
    // keep reading.
    (CsvRole::PaymentText, "memo"),
    (CsvRole::Number, "number"),
    (CsvRole::BankRef, "bank_ref"),
    (CsvRole::Balance, "balance"),
    (CsvRole::Currency, "currency"),
];

fn name<T: Copy + PartialEq>(table: &[(T, &'static str)], v: T) -> &'static str {
    table.iter().find(|(x, _)| *x == v).map_or("", |(_, n)| n)
}

fn value<T: Copy>(table: &[(T, &'static str)], text: &str) -> Option<T> {
    table.iter().find(|(_, n)| *n == text).map(|(v, _)| *v)
}

impl CsvLayoutJson {
    pub(crate) fn from_domain(l: &CsvLayout) -> CsvLayoutJson {
        CsvLayoutJson {
            version: VERSION,
            encoding: name(&ENCODINGS, l.settings.encoding).to_owned(),
            separator: name(&SEPARATORS, l.settings.separator).to_owned(),
            skip_top: l.settings.skip_top,
            skip_bottom: l.settings.skip_bottom,
            header: l.settings.header,
            roles: l
                .roles
                .iter()
                .map(|r| name(&ROLES, *r).to_owned())
                .collect(),
            header_texts: l.header_texts.clone(),
            reverse_signs: l.reverse_signs,
            direction_in: l.direction_in.clone(),
            direction_out: l.direction_out.clone(),
            date_format: name(&DATE_FORMATS, l.date_format).to_owned(),
            decimal: name(&DECIMALS, l.decimal).to_owned(),
        }
    }

    /// A document of another version, an unknown name or an invalid layout is corrupt.
    pub(crate) fn into_domain(
        self,
        table: &'static str,
        column: &'static str,
    ) -> Result<CsvLayout, StorageError> {
        let bad = || StorageError::CorruptRow { table, column };
        if self.version != VERSION {
            return Err(bad());
        }
        let roles = self
            .roles
            .iter()
            .map(|r| value(&ROLES, r).ok_or_else(bad))
            .collect::<Result<Vec<_>, _>>()?;
        let layout = CsvLayout {
            settings: CsvFileSettings {
                encoding: value(&ENCODINGS, &self.encoding).ok_or_else(bad)?,
                separator: value(&SEPARATORS, &self.separator).ok_or_else(bad)?,
                skip_top: self.skip_top,
                skip_bottom: self.skip_bottom,
                header: self.header,
            },
            roles,
            header_texts: self.header_texts,
            reverse_signs: self.reverse_signs,
            direction_in: self.direction_in,
            direction_out: self.direction_out,
            date_format: value(&DATE_FORMATS, &self.date_format).ok_or_else(bad)?,
            decimal: value(&DECIMALS, &self.decimal).ok_or_else(bad)?,
        };
        layout.validate().map_err(|_| bad())?;
        Ok(layout)
    }

    pub(crate) fn encode(l: &CsvLayout) -> Result<String, StorageError> {
        serde_json::to_string(&CsvLayoutJson::from_domain(l)).map_err(|_| {
            StorageError::CorruptRow {
                table: "account",
                column: "csv_layout",
            }
        })
    }

    pub(crate) fn decode(text: &str) -> Result<CsvLayout, StorageError> {
        let j: CsvLayoutJson =
            serde_json::from_str(text).map_err(|_| StorageError::CorruptRow {
                table: "account",
                column: "csv_layout",
            })?;
        j.into_domain("account", "csv_layout")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layout_saved_with_the_memo_tag_still_reads_as_payment_text() {
        let stored = r#"{"version":1,"encoding":"utf8","separator":"semicolon","skip_top":0,
            "skip_bottom":0,"header":false,"roles":["date","description","memo","amount"],
            "header_texts":null,"reverse_signs":false,"direction_in":"","direction_out":"",
            "date_format":"dmy_dot","decimal":"comma"}"#;
        let layout = CsvLayoutJson::decode(stored).unwrap();
        assert_eq!(
            layout.roles,
            [
                CsvRole::Date,
                CsvRole::Description,
                CsvRole::PaymentText,
                CsvRole::Amount
            ]
        );
        let again = CsvLayoutJson::encode(&layout).unwrap();
        assert!(again.contains(r#""roles":["date","description","memo","amount"]"#));
    }
}
