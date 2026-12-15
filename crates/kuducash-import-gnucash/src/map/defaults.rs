//! The defaults of step 3 (FEAT-IMPORT-GNUCASH 2.4).

use std::collections::BTreeMap;

use kuducash_domain::account::Account;
use kuducash_domain::money::Commodity;
use kuducash_domain::transaction::Transaction;

const EXTENSIONS: &[&str] = &[".gnucash", ".xml", ".gz", ".sqlite", ".sqlite3"];

/// The file name without its GnuCash extensions (`Household.xml.gz` → "Household").
#[must_use]
pub fn suggested_name(file_name: &str) -> String {
    let mut name = file_name;
    loop {
        let lower = name.to_ascii_lowercase();
        let Some(ext) = EXTENSIONS.iter().find(|e| lower.ends_with(*e)) else {
            break;
        };
        let stem = &name[..name.len() - ext.len()];
        if stem.is_empty() {
            break;
        }
        name = stem;
    }
    name.to_owned()
}

/// The code used most often, the alphabetically first on a tie.
fn most_used<'a>(codes: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    for code in codes {
        *counts.entry(code).or_default() += 1;
    }
    // BTreeMap iterates alphabetically; `max_by_key` keeps the last maximum, so compare
    // reversed to keep the first.
    counts
        .into_iter()
        .rev()
        .max_by_key(|(_, n)| *n)
        .map(|(code, _)| code.to_owned())
}

/// The currency of the most transactions; without transactions, of the most accounts.
#[must_use]
pub fn suggested_currency(
    commodities: &[Commodity],
    accounts: &[Account],
    transactions: &[Transaction],
) -> Option<String> {
    let code = |id| {
        commodities
            .iter()
            .find(|c| c.id() == id && c.is_currency())
            .map(Commodity::symbol)
    };
    if !transactions.is_empty() {
        return most_used(transactions.iter().filter_map(|t| code(t.currency)));
    }
    most_used(accounts.iter().filter_map(|a| code(a.commodity)))
}
