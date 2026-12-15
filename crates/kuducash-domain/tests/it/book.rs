use crate::common;
use std::collections::HashMap;

use common::*;
use kuducash_domain::book::*;
use kuducash_domain::ids::BookId;

#[test]
fn dom_book_rule2_defaults() {
    let s = BookSettings::new(eur().id());
    assert_eq!(s.fiscal_year_start.to_string(), "01-01");
    assert_eq!(s.price_policy, PricePolicy::NearestInTime);
    assert_eq!(
        (s.stale.securities_days(), s.stale.currencies_days()),
        (7, 3)
    );
    assert_eq!(s.default_currency, eur().id());
}

#[test]
fn dom_book_ac14_fiscal_year_start_rejects_feb_29() {
    assert_eq!(
        FiscalYearStart::parse("02-29").unwrap_err().code(),
        "book.invalid_fiscal_year_start"
    );
    for bad in [
        "13-01", "00-10", "04-31", "1-01", "01-1", "0101", "", "01-001", "+1-01",
    ] {
        assert!(FiscalYearStart::parse(bad).is_err(), "{bad}");
    }
    assert_eq!(
        FiscalYearStart::parse("02-28").unwrap().to_string(),
        "02-28"
    );
    assert_eq!(
        FiscalYearStart::parse("12-31").unwrap().to_string(),
        "12-31"
    );
    assert_eq!(FiscalYearStart::default().to_string(), "01-01");
}

#[test]
fn stale_thresholds_range() {
    assert!(StaleThresholds::new(3650, 0).is_ok());
    assert_eq!(
        StaleThresholds::new(3651, 3).unwrap_err().code(),
        "book.threshold_out_of_range"
    );
    assert_eq!(
        StaleThresholds::new(7, 3651).unwrap_err().code(),
        "book.threshold_out_of_range"
    );
}

#[test]
fn default_currency_must_be_a_known_currency() {
    let commodities: HashMap<_, _> = [eur(), acme()].into_iter().map(|c| (c.id(), c)).collect();
    assert!(BookSettings::new(eur().id()).validate(&commodities).is_ok());
    assert_eq!(
        BookSettings::new(acme().id())
            .validate(&commodities)
            .unwrap_err()
            .code(),
        "book.default_currency_not_a_currency"
    );
    assert_eq!(
        BookSettings::new(usd().id())
            .validate(&commodities)
            .unwrap_err()
            .code(),
        "book.unknown_commodity"
    );
}

#[test]
fn book_name_rules_and_redaction() {
    assert_eq!(
        BookName::parse("  Household ").unwrap().as_str(),
        "Household"
    );
    assert_eq!(
        BookName::parse("   ").unwrap_err().code(),
        "book.invalid_name"
    );
    assert!(BookName::parse(&"x".repeat(201)).is_err());
    assert!(BookName::parse(&"é".repeat(200)).is_ok());
    assert!(BookName::parse("a\u{7}b").is_err());
    assert!(!format!("{:?}", BookName::parse("Household").unwrap()).contains("Household"));
}

#[test]
fn book_id_round_trips() {
    let id = BookId::parse("0190f5c2-7b1e-7c3a-8d2e-1234567890ab").unwrap();
    assert_eq!(id.to_string(), "0190f5c2-7b1e-7c3a-8d2e-1234567890ab");
}
