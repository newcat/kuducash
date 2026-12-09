//! Commodities (FEAT-IMPORT-GNUCASH 4): currencies by ISO code, securities with a valid
//! namespace, symbol, name and the smallest exact scale.

use std::collections::{BTreeSet, HashMap, HashSet};

use ocash_app::import::{AdjustmentKind, ImportEnv, ImportError, ItemRef, ProblemKind};
use ocash_domain::ids::CommodityId;
use ocash_domain::money::Commodity;
use ocash_domain::text::normalized_key;

use super::amount::{MAX_SCALE, power_of_ten, smallest_scale};
use super::text::{shorten, with_suffix};
use super::{Collect, Scope, new_id};
use crate::raw::{CommodityRef, GncBook, Rational, is_currency_namespace};

/// What a GnuCash commodity reference resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Resolved {
    Ok(usize),
    /// A currency outside ocash's table; already reported.
    Unsupported,
    /// A commodity that isn't in the file, or the skipped template commodity.
    Missing,
}

pub(crate) struct CommodityMap {
    /// Currencies by code, then securities in file order.
    pub list: Vec<Commodity>,
    currencies: HashMap<String, usize>,
    securities: HashMap<(String, String), usize>,
    unsupported: HashSet<String>,
}

impl CommodityMap {
    #[must_use]
    pub fn resolve(&self, r: &CommodityRef) -> Resolved {
        if is_currency_namespace(&r.0) {
            if let Some(&i) = self.currencies.get(&r.1) {
                return Resolved::Ok(i);
            }
            if self.unsupported.contains(&r.1) {
                return Resolved::Unsupported;
            }
            return Resolved::Missing;
        }
        self.securities
            .get(r)
            .map_or(Resolved::Missing, |&i| Resolved::Ok(i))
    }

    #[must_use]
    pub fn get(&self, i: usize) -> &Commodity {
        &self.list[i]
    }
}

/// The security namespace rule of 4.3.
fn sanitize_namespace(ns: &str) -> String {
    let mut out: String = ns
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .take(32)
        .collect();
    if out.is_empty() {
        out.push('_');
    }
    // Reserved for currencies.
    if out == "CURRENCY" {
        out.push('_');
    }
    out
}

fn sanitize_symbol(sym: &str) -> String {
    let out: String = sym
        .chars()
        .map(|c| {
            if c.is_whitespace() || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .take(32)
        .collect();
    if out.is_empty() { "_".to_owned() } else { out }
}

pub(crate) fn map(
    book: &GncBook,
    scope: &Scope<'_>,
    env: &ImportEnv<'_>,
    collect: &mut Collect,
) -> Result<CommodityMap, ImportError> {
    // Every commodity reference that counts as a use (4.2).
    let mut used: Vec<&CommodityRef> = Vec::new();
    for a in &book.accounts {
        if scope.imported.contains(a.guid.as_str())
            && let Some(c) = &a.commodity
        {
            used.push(c);
        }
    }
    for t in &book.transactions {
        used.push(&t.currency);
    }
    for p in &book.prices {
        used.push(&p.commodity);
        used.push(&p.currency);
    }

    let mut map = CommodityMap {
        list: Vec::new(),
        currencies: HashMap::new(),
        securities: HashMap::new(),
        unsupported: HashSet::new(),
    };
    let codes: BTreeSet<&str> = used
        .iter()
        .filter(|r| is_currency_namespace(&r.0))
        .map(|r| r.1.as_str())
        .collect();
    let mut unsupported = Vec::new();
    for code in codes {
        match Commodity::currency(CommodityId::from_uuid(new_id(env)?), code) {
            Ok(c) => {
                map.currencies.insert(code.to_owned(), map.list.len());
                map.list.push(c);
            }
            Err(_) => {
                map.unsupported.insert(code.to_owned());
                unsupported.push(code.to_owned());
            }
        }
    }
    if !unsupported.is_empty() {
        collect.problem(
            ProblemKind::UnsupportedCurrencies {
                codes: unsupported,
            },
            ItemRef::Book,
            None,
            None,
            "",
        );
    }

    // The amounts held in each security: split quantities of its accounts, including
    // the originals of voided splits (6.7).
    let account_commodity: HashMap<&str, &CommodityRef> = book
        .accounts
        .iter()
        .filter_map(|a| a.commodity.as_ref().map(|c| (a.guid.as_str(), c)))
        .collect();
    let mut amounts: HashMap<&CommodityRef, Vec<Rational>> = HashMap::new();
    for t in &book.transactions {
        for s in &t.splits {
            if let Some(c) = account_commodity.get(s.account.as_str()) {
                let list = amounts.entry(*c).or_default();
                list.push(s.quantity);
                if let Some(q) = s.void_former_amount {
                    list.push(q);
                }
            }
        }
    }

    let mut taken: HashSet<(String, String)> = HashSet::new();
    for (index, g) in book.commodities.iter().enumerate() {
        if is_currency_namespace(&g.namespace) {
            continue;
        }
        let guid = format!("commodity-{index:08}");
        let item = ItemRef::Security {
            namespace: g.namespace.clone(),
            symbol: g.mnemonic.clone(),
        };
        let namespace = sanitize_namespace(&g.namespace);
        if namespace != g.namespace {
            collect.adjust(
                AdjustmentKind::NamespaceChanged,
                item.clone(),
                Some(g.namespace.clone()),
                Some(namespace.clone()),
                &guid,
            );
        }
        let base = sanitize_symbol(&g.mnemonic);
        if base != g.mnemonic {
            collect.adjust(
                AdjustmentKind::SymbolChanged,
                item.clone(),
                Some(g.mnemonic.clone()),
                Some(base.clone()),
                &guid,
            );
        }
        let mut symbol = base.clone();
        let mut n = 2;
        while taken.contains(&(namespace.clone(), normalized_key(&symbol))) {
            symbol = with_suffix(&base, &format!("_{n}"), 32);
            n += 1;
        }
        if symbol != base {
            collect.adjust(
                AdjustmentKind::SymbolDeduplicated,
                item.clone(),
                Some(base.clone()),
                Some(symbol.clone()),
                &guid,
            );
        }
        taken.insert((namespace.clone(), normalized_key(&symbol)));

        let mut name = g.fullname.clone();
        if name.trim().is_empty() {
            name.clone_from(&symbol);
            collect.adjust(
                AdjustmentKind::SecurityNameMissing,
                item.clone(),
                None,
                Some(name.clone()),
                &guid,
            );
        }
        if let Some(short) = shorten(&name, 200) {
            collect.adjust(
                AdjustmentKind::SecurityNameShortened,
                item.clone(),
                Some(name.clone()),
                Some(short.clone()),
                &guid,
            );
            name = short;
        }

        let nominal = power_of_ten(g.fraction);
        let held = amounts
            .get(&(g.namespace.clone(), g.mnemonic.clone()))
            .cloned()
            .unwrap_or_default();
        // Without an exact scale the transactions report the inexact amounts.
        let scale = smallest_scale(held.iter().copied(), nominal.unwrap_or(0))
            .unwrap_or(MAX_SCALE);
        if nominal != Some(scale) {
            collect.adjust(
                AdjustmentKind::ScaleChanged,
                item.clone(),
                Some(match nominal {
                    Some(n) => n.to_string(),
                    None => format!("1/{}", g.fraction),
                }),
                Some(scale.to_string()),
                &guid,
            );
        }
        let security = Commodity::security(
            CommodityId::from_uuid(new_id(env)?),
            &namespace,
            &symbol,
            &name,
            u8::try_from(scale).unwrap_or(18),
        );
        match security {
            Ok(c) => {
                map.securities
                    .insert((g.namespace.clone(), g.mnemonic.clone()), map.list.len());
                map.list.push(c);
            }
            // Can't happen after the rules above; reported rather than trusted.
            Err(_) => collect.problem(ProblemKind::MissingReference, item, None, None, &guid),
        }
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespaces_and_symbols_are_sanitized() {
        assert_eq!(sanitize_namespace("Fonds"), "FONDS");
        assert_eq!(sanitize_namespace("NYSE Arca"), "NYSE_ARCA");
        assert_eq!(sanitize_namespace("Börse"), "B_RSE");
        assert_eq!(sanitize_namespace("currency"), "CURRENCY_");
        assert_eq!(sanitize_namespace(&"x".repeat(40)).len(), 32);
        assert_eq!(sanitize_symbol("A B\tC"), "A_B_C");
        assert_eq!(sanitize_symbol(""), "_");
    }
}
