//! Text forms of stored values (DOM-DATA-MODEL §1): dates, timestamps, decimals and
//! enumerations. Every mapping is an exhaustive `match` in both directions.

use jiff::Timestamp;
use jiff::civil::Date;
use kuducash_domain::account::{AccountClass, AccountKind};
use kuducash_domain::book::PricePolicy;
use kuducash_domain::ids::PriceProviderId;
use kuducash_domain::money::{Scale, format_amount, format_price, parse_amount, parse_price};
use kuducash_domain::price::PriceSource;
use kuducash_domain::price_provider::{Isin, PriceLookup, ProviderParams};
use kuducash_domain::transaction::ReconcileState;
use rust_decimal::Decimal;

use crate::StorageError;

const TIMESTAMP_FORMAT: &str = "%Y-%m-%dT%H:%M:%S%.3fZ";

/// `2026-11-28T13:05:00.000Z`. Sub-millisecond precision is an error, never truncated:
/// a truncated `entered_at` would read back as a different value.
pub fn format_timestamp(t: Timestamp) -> Result<String, StorageError> {
    if t.subsec_nanosecond() % 1_000_000 != 0 {
        return Err(StorageError::TimestampPrecision);
    }
    Ok(t.strftime(TIMESTAMP_FORMAT).to_string())
}

/// Parses exactly the form `format_timestamp` writes.
#[must_use]
pub fn parse_timestamp(text: &str) -> Option<Timestamp> {
    if text.len() != 24 || !text.ends_with('Z') {
        return None;
    }
    let t: Timestamp = text.parse().ok()?;
    (format_timestamp(t).ok()? == text).then_some(t)
}

/// `YYYY-MM-DD`.
#[must_use]
pub fn format_date(d: Date) -> String {
    d.strftime("%Y-%m-%d").to_string()
}

/// Parses exactly `YYYY-MM-DD`.
#[must_use]
pub fn parse_date(text: &str) -> Option<Date> {
    if text.len() != 10 {
        return None;
    }
    let d: Date = text.parse().ok()?;
    (format_date(d) == text).then_some(d)
}

/// An amount or value in the canonical form with exactly the commodity's scale.
pub fn format_amount_column(value: Decimal, scale: Scale) -> Result<String, StorageError> {
    format_amount(value, scale).map_err(|_| StorageError::InvalidInput)
}

/// Reads an amount column; anything not canonical for `scale` is a corrupt row.
pub fn parse_amount_column(
    text: &str,
    scale: Scale,
    table: &'static str,
    column: &'static str,
) -> Result<Decimal, StorageError> {
    parse_amount(text, scale).map_err(|_| StorageError::CorruptRow { table, column })
}

/// A price in its canonical form without a fixed scale.
#[must_use]
pub fn format_price_column(value: Decimal) -> String {
    format_price(value)
}

/// Reads a price column; anything not canonical is a corrupt row.
pub fn parse_price_column(
    text: &str,
    table: &'static str,
    column: &'static str,
) -> Result<Decimal, StorageError> {
    parse_price(text).map_err(|_| StorageError::CorruptRow { table, column })
}

#[must_use]
pub fn class_to_text(class: AccountClass) -> &'static str {
    match class {
        AccountClass::Asset => "asset",
        AccountClass::Liability => "liability",
        AccountClass::Equity => "equity",
        AccountClass::Income => "income",
        AccountClass::Expense => "expense",
    }
}

#[must_use]
pub fn class_from_text(text: &str) -> Option<AccountClass> {
    Some(match text {
        "asset" => AccountClass::Asset,
        "liability" => AccountClass::Liability,
        "equity" => AccountClass::Equity,
        "income" => AccountClass::Income,
        "expense" => AccountClass::Expense,
        _ => return None,
    })
}

#[must_use]
pub fn kind_to_text(kind: AccountKind) -> &'static str {
    match kind {
        AccountKind::Bank => "bank",
        AccountKind::Cash => "cash",
        AccountKind::Investment => "investment",
        AccountKind::Receivable => "receivable",
        AccountKind::CreditCard => "credit_card",
        AccountKind::Loan => "loan",
        AccountKind::Payable => "payable",
        AccountKind::OpeningBalance => "opening_balance",
        AccountKind::Category => "category",
        AccountKind::Other => "other",
    }
}

#[must_use]
pub fn kind_from_text(text: &str) -> Option<AccountKind> {
    Some(match text {
        "bank" => AccountKind::Bank,
        "cash" => AccountKind::Cash,
        "investment" => AccountKind::Investment,
        "receivable" => AccountKind::Receivable,
        "credit_card" => AccountKind::CreditCard,
        "loan" => AccountKind::Loan,
        "payable" => AccountKind::Payable,
        "opening_balance" => AccountKind::OpeningBalance,
        "category" => AccountKind::Category,
        "other" => AccountKind::Other,
        _ => return None,
    })
}

#[must_use]
pub fn reconcile_state_to_text(state: &ReconcileState) -> &'static str {
    match state {
        ReconcileState::NotReconciled => "not_reconciled",
        ReconcileState::Cleared => "cleared",
        ReconcileState::Reconciled { .. } => "reconciled",
    }
}

/// `reconciled_on` is present exactly when the state is `reconciled`.
#[must_use]
pub fn reconcile_state_from_text(
    text: &str,
    reconciled_on: Option<Date>,
) -> Option<ReconcileState> {
    match (text, reconciled_on) {
        ("not_reconciled", None) => Some(ReconcileState::NotReconciled),
        ("cleared", None) => Some(ReconcileState::Cleared),
        ("reconciled", Some(on)) => Some(ReconcileState::Reconciled { on }),
        _ => None,
    }
}

#[must_use]
pub fn price_source_to_text(source: PriceSource) -> &'static str {
    match source {
        PriceSource::User => "user",
        PriceSource::Transaction => "transaction",
        PriceSource::Import => "import",
        PriceSource::Online => "online",
    }
}

#[must_use]
pub fn price_source_from_text(text: &str) -> Option<PriceSource> {
    Some(match text {
        "user" => PriceSource::User,
        "transaction" => PriceSource::Transaction,
        "import" => PriceSource::Import,
        "online" => PriceSource::Online,
        _ => return None,
    })
}

#[must_use]
pub fn price_policy_to_text(policy: PricePolicy) -> &'static str {
    match policy {
        PricePolicy::NearestInTime => "nearest_in_time",
        PricePolicy::LatestOnOrBefore => "latest_on_or_before",
    }
}

#[must_use]
pub fn price_policy_from_text(text: &str) -> Option<PricePolicy> {
    Some(match text {
        "nearest_in_time" => PricePolicy::NearestInTime,
        "latest_on_or_before" => PricePolicy::LatestOnOrBefore,
        _ => return None,
    })
}

/// A lookup's parameters as the JSON array of `[key, value]` pairs both the column and
/// the history states hold (DOM-PRICE-PROVIDER 2).
#[must_use]
pub fn params_to_pairs(params: &ProviderParams) -> Vec<[String; 2]> {
    params
        .as_slice()
        .iter()
        .map(|(k, v)| [k.clone(), v.clone()])
        .collect()
}

/// A lookup from its stored parts; `None` when they break the domain rules.
#[must_use]
pub fn lookup_from_parts(
    isin: Option<&str>,
    provider: Option<&str>,
    params: Vec<[String; 2]>,
) -> Option<PriceLookup> {
    Some(PriceLookup {
        isin: isin.map(Isin::parse).transpose().ok()?,
        provider: provider.map(PriceProviderId::parse).transpose().ok()?,
        params: ProviderParams::new(params.into_iter().map(|[k, v]| (k, v)).collect()).ok()?,
    })
}
