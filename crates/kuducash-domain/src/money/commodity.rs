//! Commodities: currencies from ISO 4217 and user-defined securities (DOM-MONEY 1–5).

use std::collections::HashSet;

use rust_decimal::Decimal;

use super::iso4217::iso_currency;
use super::{MoneyError, Scale};
use crate::ids::{CommodityId, TransactionId};
use crate::price_provider::{PriceLookup, ProviderError};
use crate::text::{char_len, normalized_key};

const CURRENCY_NAMESPACE: &str = "CURRENCY";

/// The namespace of a commodity: ISO currencies or a user-defined group of securities.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Namespace {
    Currency,
    Custom(String),
}

impl Namespace {
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Namespace::Currency => CURRENCY_NAMESPACE,
            Namespace::Custom(name) => name,
        }
    }
}

/// A currency or security. Fields are validated on construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commodity {
    id: CommodityId,
    namespace: Namespace,
    symbol: String,
    name: String,
    scale: Scale,
    lookup: PriceLookup,
}

impl Commodity {
    /// A currency from the built-in ISO 4217 table; the scale is its minor unit.
    pub fn currency(id: CommodityId, iso_code: &str) -> Result<Commodity, MoneyError> {
        let iso = iso_currency(iso_code).ok_or(MoneyError::UnknownCurrency)?;
        Ok(Commodity {
            id,
            namespace: Namespace::Currency,
            symbol: iso.code.to_owned(),
            name: iso.name.to_owned(),
            scale: Scale::new(iso.minor_unit)?,
            lookup: PriceLookup::default(),
        })
    }

    /// A user-defined security.
    pub fn security(
        id: CommodityId,
        namespace: &str,
        symbol: &str,
        name: &str,
        scale: u8,
    ) -> Result<Commodity, MoneyError> {
        let namespace_ok = (1..=32).contains(&namespace.len())
            && namespace
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            && namespace != CURRENCY_NAMESPACE;
        if !namespace_ok {
            return Err(MoneyError::InvalidNamespace);
        }
        let symbol_ok = (1..=32).contains(&char_len(symbol))
            && !symbol
                .chars()
                .any(|ch| ch.is_whitespace() || ch.is_control());
        if !symbol_ok {
            return Err(MoneyError::InvalidSymbol);
        }
        if !(1..=200).contains(&char_len(name)) {
            return Err(MoneyError::InvalidName);
        }
        Ok(Commodity {
            id,
            namespace: Namespace::Custom(namespace.to_owned()),
            symbol: symbol.to_owned(),
            name: name.to_owned(),
            scale: Scale::new(scale)?,
            lookup: PriceLookup::default(),
        })
    }

    #[must_use]
    pub fn id(&self) -> CommodityId {
        self.id
    }

    #[must_use]
    pub fn namespace(&self) -> &Namespace {
        &self.namespace
    }

    #[must_use]
    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// The ISIN, price provider and parameters of this commodity (DOM-PRICE-PROVIDER 2).
    #[must_use]
    pub fn lookup(&self) -> &PriceLookup {
        &self.lookup
    }

    /// The commodity with a new price lookup. A currency has no ISIN.
    pub fn with_lookup(self, lookup: PriceLookup) -> Result<Commodity, ProviderError> {
        if self.is_currency() && lookup.isin.is_some() {
            return Err(ProviderError::IsinOnCurrency);
        }
        Ok(Commodity { lookup, ..self })
    }

    #[must_use]
    pub fn is_currency(&self) -> bool {
        self.namespace == Namespace::Currency
    }

    /// The symbol as compared for uniqueness (case-insensitive, NFC).
    #[must_use]
    pub fn symbol_key(&self) -> String {
        normalized_key(&self.symbol)
    }

    /// The commodity with a new scale (DOM-MONEY 4). Increasing always works. Decreasing
    /// works only if every stored amount fits; otherwise the error names the offending
    /// transactions in input order, each once. Currency scales follow ISO and are fixed.
    pub fn with_scale(
        &self,
        new_scale: u8,
        stored: impl IntoIterator<Item = (TransactionId, Decimal)>,
    ) -> Result<Commodity, MoneyError> {
        let scale = Scale::new(new_scale)?;
        if scale == self.scale {
            return Ok(self.clone());
        }
        if self.is_currency() {
            return Err(MoneyError::CurrencyScaleFixed);
        }
        if scale < self.scale {
            let mut offending: Vec<TransactionId> = Vec::new();
            let mut seen = HashSet::new();
            for (transaction, amount) in stored {
                let fits = amount.normalize().scale() <= u32::from(new_scale);
                if !fits && seen.insert(transaction) {
                    offending.push(transaction);
                }
            }
            if !offending.is_empty() {
                return Err(MoneyError::ScaleDecreaseBlocked {
                    transactions: offending,
                });
            }
        }
        Ok(Commodity {
            scale,
            ..self.clone()
        })
    }
}

/// Fails if another commodity has the same namespace and symbol (ignoring case).
pub fn check_unique(existing: &[Commodity], candidate: &Commodity) -> Result<(), MoneyError> {
    let key = candidate.symbol_key();
    let clash = existing.iter().any(|other| {
        other.id != candidate.id
            && other.namespace == candidate.namespace
            && other.symbol_key() == key
    });
    if clash {
        Err(MoneyError::DuplicateCommodity)
    } else {
        Ok(())
    }
}
