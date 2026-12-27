//! Validating what a provider script returned, and the request date (DOM-PRICE-PROVIDER 3).

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use rust_decimal::Decimal;

use crate::book::StaleThresholds;
use crate::money::{Commodity, format_price, iso_currency, significant_digits};
use crate::transaction::{FIRST_POST_DATE, LAST_POST_DATE};

/// The `price` field as the script returned it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RawPrice {
    /// A `decimal` value.
    Decimal(Decimal),
    /// A string of decimal text.
    Text(String),
    /// A Luau number, which is never accepted.
    Number,
    /// No `price` field.
    #[default]
    Missing,
    /// Any other Luau type, by name.
    Other(&'static str),
}

/// The table `fetch` returned. A `currency` or `date` that wasn't a string is `None` with
/// its `*_wrong_type` flag set; a missing one is `None` with the flag clear.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawResult {
    pub price: RawPrice,
    pub currency: Option<String>,
    pub currency_wrong_type: bool,
    pub date: Option<String>,
    pub date_wrong_type: bool,
}

/// The field of a result that is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultField {
    Price,
    Currency,
    Date,
}

/// Why a result field is wrong. Variants carry no sentences (NFR-I18N 7.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultReason {
    NotDecimal,
    NumberNotDecimal,
    NotPositive,
    TooManyDigits,
    UnknownCurrency,
    SameAsCommodity,
    InvalidDate,
    AfterRequest,
}

/// A warning on an accepted result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchWarning {
    /// The price's date is further before the request date than the stale threshold.
    PriceIsOld { date: Date },
}

/// A validated result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchedPrice {
    /// Normalised to DOM-MONEY rule 11's form for prices (no trailing zeros).
    pub value: Decimal,
    /// The ISO 4217 code.
    pub currency: String,
    pub date: Date,
    pub warnings: Vec<FetchWarning>,
}

/// Checks a script's result against DOM-PRICE-PROVIDER 3.4. The first wrong field wins,
/// in the order price, currency, date.
pub fn validate_result(
    raw: &RawResult,
    commodity: &Commodity,
    request_date: Date,
    stale: &StaleThresholds,
) -> Result<FetchedPrice, (ResultField, ResultReason)> {
    let value = validate_price(&raw.price).map_err(|r| (ResultField::Price, r))?;
    let currency = validate_currency(raw, commodity).map_err(|r| (ResultField::Currency, r))?;
    let date = validate_date(raw, request_date).map_err(|r| (ResultField::Date, r))?;

    let threshold = if commodity.is_currency() {
        stale.currencies_days()
    } else {
        stale.securities_days()
    };
    let age = i64::from(request_date.since(date).map_or(0, |s| s.get_days()));
    let warnings = if age > i64::from(threshold) {
        vec![FetchWarning::PriceIsOld { date }]
    } else {
        Vec::new()
    };
    Ok(FetchedPrice {
        value,
        currency,
        date,
        warnings,
    })
}

fn validate_price(raw: &RawPrice) -> Result<Decimal, ResultReason> {
    let value = match raw {
        RawPrice::Decimal(value) => *value,
        RawPrice::Text(text) => parse_decimal_text(text)?,
        RawPrice::Number => return Err(ResultReason::NumberNotDecimal),
        RawPrice::Missing | RawPrice::Other(_) => return Err(ResultReason::NotDecimal),
    };
    if value <= Decimal::ZERO {
        return Err(ResultReason::NotPositive);
    }
    let value = value.normalize();
    if significant_digits(value) > crate::money::MAX_DIGITS {
        return Err(ResultReason::TooManyDigits);
    }
    // Normalising through the canonical text keeps one representation of each price.
    Ok(format_price(value).parse().unwrap_or(value))
}

/// `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$` with at most 28 decimal places. Text that a decimal
/// can't hold exactly, trailing zeros aside, has too many digits: it is never rounded.
fn parse_decimal_text(text: &str) -> Result<Decimal, ResultReason> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (int, frac) = match unsigned.split_once('.') {
        Some((int, frac)) => (int, Some(frac)),
        None => (unsigned, None),
    };
    let int_ok = !int.is_empty()
        && int.bytes().all(|b| b.is_ascii_digit())
        && (int == "0" || !int.starts_with('0'));
    let frac_ok = frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()));
    if !int_ok || !frac_ok {
        return Err(ResultReason::NotDecimal);
    }
    if frac.is_some_and(|f| f.len() > 28) {
        return Err(ResultReason::TooManyDigits);
    }
    let significant = if frac.is_some() {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    };
    Decimal::from_str_exact(significant).map_err(|_| ResultReason::TooManyDigits)
}

fn validate_currency(raw: &RawResult, commodity: &Commodity) -> Result<String, ResultReason> {
    let code = raw
        .currency
        .as_deref()
        .ok_or(ResultReason::UnknownCurrency)?;
    let iso = iso_currency(code).ok_or(ResultReason::UnknownCurrency)?;
    if commodity.is_currency() && commodity.symbol() == iso.code {
        return Err(ResultReason::SameAsCommodity);
    }
    Ok(iso.code.to_owned())
}

fn validate_date(raw: &RawResult, request_date: Date) -> Result<Date, ResultReason> {
    if raw.date_wrong_type {
        return Err(ResultReason::InvalidDate);
    }
    let Some(text) = raw.date.as_deref() else {
        return Ok(request_date);
    };
    let bytes = text.as_bytes();
    let shape_ok = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    let date: Date = text
        .parse()
        .ok()
        .filter(|_| shape_ok)
        .filter(|d| (FIRST_POST_DATE..=LAST_POST_DATE).contains(d))
        .ok_or(ResultReason::InvalidDate)?;
    if date > request_date {
        return Err(ResultReason::AfterRequest);
    }
    Ok(date)
}

/// A request date may be at most one day after the clock's UTC date, which covers every
/// time zone the caller may be in (DOM-PRICE-PROVIDER 3.3).
#[allow(clippy::result_unit_err)] // the only failure is "too late"; the caller names the field
pub fn check_request_date(date: Date, now: Timestamp) -> Result<(), ()> {
    let today = TimeZone::UTC.to_datetime(now).date();
    match today.tomorrow() {
        Ok(limit) if date <= limit => Ok(()),
        Ok(_) => Err(()),
        // Today is the last representable date, so every date is within a day of it.
        Err(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::CommodityId;
    use jiff::civil::date;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    fn security() -> Commodity {
        Commodity::security(
            CommodityId::from_uuid(Uuid::nil()),
            "FUND",
            "VWRL",
            "World",
            4,
        )
        .unwrap()
    }

    fn eur() -> Commodity {
        Commodity::currency(CommodityId::from_uuid(Uuid::nil()), "EUR").unwrap()
    }

    fn raw(price: RawPrice, currency: &str, date: Option<&str>) -> RawResult {
        RawResult {
            price,
            currency: Some(currency.to_owned()),
            date: date.map(str::to_owned),
            ..RawResult::default()
        }
    }

    fn text(t: &str) -> RawPrice {
        RawPrice::Text(t.to_owned())
    }

    fn run(r: &RawResult, c: &Commodity) -> Result<FetchedPrice, (ResultField, ResultReason)> {
        validate_result(r, c, date(2026, 12, 21), &StaleThresholds::default())
    }

    #[test]
    fn dom_price_provider_ac6_price_rejected() {
        let c = security();
        let cases = [
            (RawPrice::Number, ResultReason::NumberNotDecimal),
            (text("0"), ResultReason::NotPositive),
            (text("-1"), ResultReason::NotPositive),
            (text("1,5"), ResultReason::NotDecimal),
            (text("1e5"), ResultReason::NotDecimal),
            (text("01"), ResultReason::NotDecimal),
            (text(".5"), ResultReason::NotDecimal),
            (text("5."), ResultReason::NotDecimal),
            (text(" 5"), ResultReason::NotDecimal),
            (text(""), ResultReason::NotDecimal),
            (RawPrice::Missing, ResultReason::NotDecimal),
            (RawPrice::Other("table"), ResultReason::NotDecimal),
            (RawPrice::Decimal(dec!(0)), ResultReason::NotPositive),
            (
                text("0.12345678901234567890123456789"),
                ResultReason::TooManyDigits,
            ),
            (
                text("12345678901234567890123456789"),
                ResultReason::TooManyDigits,
            ),
            (
                text("99999999999999999999999999999999"),
                ResultReason::TooManyDigits,
            ),
            // Never rounded to the 28 digits that would fit.
            (
                text("99999999999.1234567890123456789012"),
                ResultReason::TooManyDigits,
            ),
        ];
        for (price, reason) in cases {
            let result = run(&raw(price.clone(), "USD", None), &c);
            assert_eq!(result, Err((ResultField::Price, reason)), "{price:?}");
        }
    }

    #[test]
    fn dom_price_provider_ac6_price_normalised() {
        let ok = run(&raw(text("98.4120"), "USD", None), &security()).unwrap();
        assert_eq!(ok.value, dec!(98.412));
        assert_eq!(ok.value.scale(), 3);
        // 29 digits as written, 27 without the trailing zeros.
        let long = run(
            &raw(text("2.9292474087426768814781433100"), "USD", None),
            &security(),
        );
        assert_eq!(long.unwrap().value, dec!(2.92924740874267688147814331));
        let zeros = run(
            &raw(text("12.5000000000000000000000000000"), "USD", None),
            &security(),
        );
        assert_eq!(zeros.unwrap().value, dec!(12.5));
        let from_decimal = run(
            &raw(RawPrice::Decimal(dec!(5.500)), "USD", None),
            &security(),
        );
        assert_eq!(from_decimal.unwrap().value.scale(), 1);
    }

    #[test]
    fn dom_price_provider_ac6_currency_rejected() {
        let c = security();
        assert_eq!(
            run(&raw(text("1"), "XYZ", None), &c),
            Err((ResultField::Currency, ResultReason::UnknownCurrency))
        );
        assert_eq!(
            run(&raw(text("1"), "usd", None), &c),
            Err((ResultField::Currency, ResultReason::UnknownCurrency))
        );
        let missing = RawResult {
            price: text("1"),
            ..RawResult::default()
        };
        assert_eq!(
            run(&missing, &c),
            Err((ResultField::Currency, ResultReason::UnknownCurrency))
        );
        let wrong_type = RawResult {
            currency_wrong_type: true,
            ..missing
        };
        assert_eq!(
            run(&wrong_type, &c),
            Err((ResultField::Currency, ResultReason::UnknownCurrency))
        );
        assert_eq!(
            run(&raw(text("1"), "EUR", None), &eur()),
            Err((ResultField::Currency, ResultReason::SameAsCommodity))
        );
        // A security may be quoted in any ISO currency; a currency in another one.
        assert!(run(&raw(text("1"), "EUR", None), &security()).is_ok());
        assert_eq!(
            run(&raw(text("1.08"), "USD", None), &eur())
                .unwrap()
                .currency,
            "USD"
        );
    }

    #[test]
    fn dom_price_provider_ac6_date_rules() {
        let c = security();
        assert_eq!(
            run(&raw(text("1"), "USD", Some("2026-12-22")), &c),
            Err((ResultField::Date, ResultReason::AfterRequest))
        );
        for bad in ["2026-13-01", "2026-02-30", "20261221", "2026-12-2", "x", ""] {
            assert_eq!(
                run(&raw(text("1"), "USD", Some(bad)), &c),
                Err((ResultField::Date, ResultReason::InvalidDate)),
                "{bad}"
            );
        }
        let wrong_type = RawResult {
            price: text("1"),
            currency: Some("USD".into()),
            date_wrong_type: true,
            ..RawResult::default()
        };
        assert_eq!(
            run(&wrong_type, &c),
            Err((ResultField::Date, ResultReason::InvalidDate))
        );
        let ok = run(&raw(text("1"), "USD", None), &c).unwrap();
        assert_eq!(ok.date, date(2026, 12, 21));
        assert!(ok.warnings.is_empty());
    }

    #[test]
    fn dom_price_provider_ac6_price_is_old() {
        let old = run(&raw(text("1"), "USD", Some("2026-12-10")), &security()).unwrap();
        assert_eq!(
            old.warnings,
            vec![FetchWarning::PriceIsOld {
                date: date(2026, 12, 10)
            }]
        );
        let fresh = run(&raw(text("1"), "USD", Some("2026-12-15")), &security()).unwrap();
        assert!(fresh.warnings.is_empty());
        let edge = run(&raw(text("1"), "USD", Some("2026-12-14")), &security()).unwrap();
        assert!(edge.warnings.is_empty(), "exactly 7 days is not old");
        let currency = run(&raw(text("1.08"), "USD", Some("2026-12-17")), &eur()).unwrap();
        assert_eq!(
            currency.warnings,
            vec![FetchWarning::PriceIsOld {
                date: date(2026, 12, 17)
            }]
        );
        let currency_ok = run(&raw(text("1.08"), "USD", Some("2026-12-18")), &eur()).unwrap();
        assert!(currency_ok.warnings.is_empty());
    }

    #[test]
    fn dom_price_provider_ac6_request_date_limit() {
        let now: Timestamp = "2026-12-21T23:30:00Z".parse().unwrap();
        assert_eq!(check_request_date(date(2026, 12, 22), now), Ok(()));
        assert_eq!(check_request_date(date(2026, 12, 21), now), Ok(()));
        assert_eq!(check_request_date(date(2026, 12, 23), now), Err(()));
        let early: Timestamp = "2026-12-21T00:00:00Z".parse().unwrap();
        assert_eq!(check_request_date(date(2026, 12, 22), early), Ok(()));
        assert_eq!(check_request_date(date(2026, 12, 23), early), Err(()));
    }
}
