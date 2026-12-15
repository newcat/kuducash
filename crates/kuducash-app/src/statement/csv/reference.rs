//! Derived bank references for CSV lines (FEAT-IMPORT-CSV 6.2).

use std::collections::HashMap;

use kuducash_domain::money::{Scale, format_amount};
use rust_decimal::Decimal;
use sha2::{Digest, Sha256};

use crate::statement::RawLine;

/// Separates the values in the hashed text (U+001F).
const UNIT_SEPARATOR: char = '\u{1f}';

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// An amount in canonical text at the currency's scale; more digits are kept as they are.
fn canonical(value: Decimal, scale: Option<Scale>) -> String {
    scale
        .and_then(|s| format_amount(value, s).ok())
        .unwrap_or_else(|| value.normalize().to_string())
}

/// Sets `bank_ref` on every line without a problem: `csv:` and the first 32 hex digits of
/// the SHA-256 of date, amount, description, memo, number and balance, then `#` and the
/// line's occurrence among lines with the same values. `balances` has one entry per line.
pub fn derived_refs(lines: &mut [RawLine], scale: u32, balances: &[Option<Decimal>]) {
    let scale = u8::try_from(scale).ok().and_then(|s| Scale::new(s).ok());
    let mut seen: HashMap<String, u32> = HashMap::new();
    for (i, line) in lines.iter_mut().enumerate() {
        let (None, Some(date), Some(amount)) = (&line.problem, line.date, line.amount) else {
            continue;
        };
        let balance = balances.get(i).copied().flatten();
        let parts = [
            date.to_string(),
            canonical(amount, scale),
            collapse(&line.name),
            collapse(&line.payment_text),
            line.number
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .to_owned(),
            balance.map(|b| canonical(b, scale)).unwrap_or_default(),
        ];
        let digest = Sha256::digest(parts.join(&UNIT_SEPARATOR.to_string()).as_bytes());
        let hex: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
        let occurrence = seen.entry(hex.clone()).or_insert(0);
        *occurrence += 1;
        line.bank_ref = Some(format!("csv:{hex}#{occurrence}"));
    }
}
