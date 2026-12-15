//! The raw model both readers produce: a GnuCash book as stored, with amounts kept as
//! rationals. One mapping turns it into KuduCash's import model, so both formats give the
//! same result (FEAT-IMPORT-GNUCASH 3.4).
//!
//! These types hold file content. They never leave this crate's mapping and are never
//! logged; their derived `Debug` exists for tests.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::Offset;

/// A GnuCash amount `num/denom`, as stored (not reduced).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rational {
    pub num: i64,
    pub denom: i64,
}

impl Rational {
    pub const ZERO: Rational = Rational { num: 0, denom: 1 };

    /// Parses GnuCash's `num/denom` text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Rational> {
        let (num, denom) = text.trim().split_once('/')?;
        Some(Rational {
            num: num.parse().ok()?,
            denom: denom.parse().ok()?,
        })
    }

    #[must_use]
    pub fn is_zero(self) -> bool {
        self.num == 0
    }
}

/// A commodity reference: (namespace, mnemonic).
pub type CommodityRef = (String, String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GncCommodity {
    pub namespace: String,
    pub mnemonic: String,
    /// Empty for currencies, whose name comes from KuduCash's table.
    pub fullname: String,
    /// 0 for currencies, whose scale comes from KuduCash's table.
    pub fraction: i64,
    /// Whether online quotes are set up (FEAT-IMPORT-GNUCASH 4.4); false for currencies.
    pub quote_settings: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GncAccountSlots {
    pub notes: Option<String>,
    pub hidden: bool,
    pub placeholder: bool,
    /// `equity-type` = `opening-balance`.
    pub opening_balance: bool,
    /// Colour, tax settings and other account options (FEAT-IMPORT-GNUCASH 10).
    pub has_options: bool,
    /// An attachment link (`assoc_uri`).
    pub has_link: bool,
    /// Online banking import matching data (`import-map*` slots).
    pub has_online: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GncAccount {
    pub guid: String,
    pub name: String,
    /// The GnuCash account type, e.g. `BANK`.
    pub kind: String,
    pub commodity: Option<CommodityRef>,
    pub parent: Option<String>,
    pub code: String,
    pub description: String,
    pub slots: GncAccountSlots,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GncSplit {
    pub guid: String,
    pub account: String,
    pub value: Rational,
    pub quantity: Rational,
    pub memo: String,
    pub action: String,
    pub reconcile: char,
    pub reconcile_date: Option<Timestamp>,
    pub void_former_value: Option<Rational>,
    pub void_former_amount: Option<Rational>,
    /// The bank's id of the imported statement line (slot `online_id`).
    pub online_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GncTransaction {
    pub guid: String,
    pub currency: CommodityRef,
    pub num: String,
    pub post_date: Option<Timestamp>,
    pub entered: Option<Timestamp>,
    pub description: String,
    pub notes: Option<String>,
    pub void_reason: Option<String>,
    pub has_link: bool,
    /// Slot `online_id` of the transaction (older books keep the bank id here).
    pub online_id: Option<String>,
    pub splits: Vec<GncSplit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GncPrice {
    pub commodity: CommodityRef,
    pub currency: CommodityRef,
    pub time: Timestamp,
    pub value: Rational,
}

/// Counts of GnuCash data KuduCash doesn't import (FEAT-IMPORT-GNUCASH 10). The readers
/// fill the object counts; the mapping derives links, online data, account options and
/// quote settings from the flags of the imported items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NotImportedCounts {
    pub scheduled: u64,
    pub budgets: u64,
    pub business: u64,
    pub lots: u64,
    pub links: u64,
    pub online: u64,
    pub account_options: u64,
    pub quote_settings: u64,
    pub book_options: u64,
    pub report_settings: u64,
}

/// A whole GnuCash book. Both readers sort accounts and transactions by GUID, and prices
/// by (commodity, currency, time, value), so their order never depends on the format.
/// Commodities and splits keep the file's order: "the later" of two securities whose
/// symbols clash is the later one in the file (FEAT-IMPORT-GNUCASH 4.3).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GncBook {
    pub commodities: Vec<GncCommodity>,
    pub root: Option<String>,
    pub template_root: Option<String>,
    /// Every account, template accounts included (the mapping drops that subtree).
    pub accounts: Vec<GncAccount>,
    /// Every transaction except the templates of scheduled transactions.
    pub transactions: Vec<GncTransaction>,
    pub prices: Vec<GncPrice>,
    pub not_imported: NotImportedCounts,
    /// The book option "Use split action field for number" (FEAT-IMPORT-GNUCASH 6.2).
    pub split_action_as_number: bool,
    /// GnuCash may still have the book open (FEAT-IMPORT-GNUCASH 11.2).
    pub locked: bool,
}

impl GncBook {
    /// Puts the lists into the format-independent order.
    pub(crate) fn sort(&mut self) {
        self.accounts.sort_by(|a, b| a.guid.cmp(&b.guid));
        self.transactions.sort_by(|a, b| a.guid.cmp(&b.guid));
        self.prices.sort_by(|a, b| {
            (
                &a.commodity,
                &a.currency,
                a.time,
                a.value.num,
                a.value.denom,
            )
                .cmp(&(
                    &b.commodity,
                    &b.currency,
                    b.time,
                    b.value.num,
                    b.value.denom,
                ))
        });
    }
}

/// Whether a namespace is GnuCash's currency namespace (old books use `ISO4217`).
#[must_use]
pub fn is_currency_namespace(namespace: &str) -> bool {
    namespace == "CURRENCY" || namespace == "ISO4217"
}

/// Parses a GnuCash timestamp: `YYYY-MM-DD HH:MM:SS ±HHMM` (XML),
/// `YYYY-MM-DD HH:MM:SS` (SQLite, UTC) or `YYYYMMDDHHMMSS` (old SQLite, UTC). The Unix
/// epoch itself means "not set", as GnuCash writes it for missing dates.
#[must_use]
pub fn parse_timestamp(text: &str) -> Option<Timestamp> {
    let text = text.trim();
    let num = |s: &str| -> Option<i32> {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse().ok())
            .flatten()
    };
    let (date_time, offset) = if text.len() == 14 && text.bytes().all(|b| b.is_ascii_digit()) {
        let p = |a: usize, b: usize| num(&text[a..b]);
        let dt = (
            p(0, 4)?,
            p(4, 6)?,
            p(6, 8)?,
            p(8, 10)?,
            p(10, 12)?,
            p(12, 14)?,
        );
        (dt, 0)
    } else {
        let mut parts = text.split(' ');
        let date = parts.next()?;
        let time = parts.next()?;
        let zone = parts.next();
        if parts.next().is_some() {
            return None;
        }
        let mut d = date.split('-');
        let mut t = time.split(':');
        let dt = (
            num(d.next()?)?,
            num(d.next()?)?,
            num(d.next()?)?,
            num(t.next()?)?,
            num(t.next()?)?,
            num(t.next()?)?,
        );
        if d.next().is_some() || t.next().is_some() {
            return None;
        }
        let offset = match zone {
            None => 0,
            Some(z) if z.len() == 5 => {
                let sign = match z.as_bytes()[0] {
                    b'+' => 1,
                    b'-' => -1,
                    _ => return None,
                };
                sign * (num(&z[1..3])? * 3600 + num(&z[3..5])? * 60)
            }
            Some(_) => return None,
        };
        (dt, offset)
    };
    let (y, mo, d, h, mi, s) = date_time;
    let dt = DateTime::new(
        i16::try_from(y).ok()?,
        i8::try_from(mo).ok()?,
        i8::try_from(d).ok()?,
        i8::try_from(h).ok()?,
        i8::try_from(mi).ok()?,
        i8::try_from(s).ok()?,
        0,
    )
    .ok()?;
    let ts = Offset::from_seconds(offset).ok()?.to_timestamp(dt).ok()?;
    (ts != Timestamp::UNIX_EPOCH).then_some(ts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_in_every_stored_form() {
        let want: Timestamp = "2010-03-01T10:59:00Z".parse().unwrap();
        assert_eq!(parse_timestamp("2010-03-01 10:59:00 +0000"), Some(want));
        assert_eq!(parse_timestamp("2010-03-01 11:59:00 +0100"), Some(want));
        assert_eq!(parse_timestamp("2010-03-01 05:59:00 -0500"), Some(want));
        assert_eq!(parse_timestamp("2010-03-01 10:59:00"), Some(want));
        assert_eq!(parse_timestamp("20100301105900"), Some(want));
        assert_eq!(parse_timestamp("1970-01-01 00:00:00"), None);
        assert_eq!(parse_timestamp("2010-03-01"), None);
        assert_eq!(parse_timestamp("2010-13-01 10:59:00"), None);
        assert_eq!(
            parse_timestamp("1899-12-31 10:59:00 +0000"),
            Some("1899-12-31T10:59:00Z".parse().unwrap())
        );
    }

    #[test]
    fn rationals_parse_as_stored() {
        assert_eq!(
            Rational::parse("-4250/100"),
            Some(Rational {
                num: -4250,
                denom: 100
            })
        );
        assert_eq!(Rational::parse("1/0"), Some(Rational { num: 1, denom: 0 }));
        assert_eq!(Rational::parse("12"), None);
        assert_eq!(Rational::parse("a/b"), None);
    }
}
