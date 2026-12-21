//! A commodity's online price lookup: ISIN, provider and parameters (DOM-PRICE-PROVIDER 2).

use super::ProviderError;
use crate::ids::PriceProviderId;
use crate::text::char_len;

const MAX_PARAMS: usize = 20;

/// An International Securities Identification Number, stored in uppercase.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Isin(String);

impl Isin {
    /// Two letters, nine letters or digits and a Luhn check digit; case-insensitive input.
    pub fn parse(text: &str) -> Result<Isin, ProviderError> {
        let upper = text.to_ascii_uppercase();
        let bytes = upper.as_bytes();
        let shape_ok = bytes.len() == 12
            && bytes[..2].iter().all(u8::is_ascii_uppercase)
            && bytes[2..11]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            && bytes[11].is_ascii_digit();
        if !shape_ok || !luhn_valid(&upper) {
            return Err(ProviderError::InvalidIsin);
        }
        Ok(Isin(upper))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Luhn over the digits, with letters expanded to 10–35.
fn luhn_valid(isin: &str) -> bool {
    let mut digits: Vec<u32> = Vec::new();
    for b in isin.bytes() {
        if b.is_ascii_digit() {
            digits.push(u32::from(b - b'0'));
        } else {
            let n = u32::from(b - b'A') + 10;
            digits.push(n / 10);
            digits.push(n % 10);
        }
    }
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| {
            if i % 2 == 1 {
                let doubled = d * 2;
                doubled / 10 + doubled % 10
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// An ordered map of provider parameters (up to 20 entries).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProviderParams(Vec<(String, String)>);

impl ProviderParams {
    /// Keys match `[a-z0-9_]{1,32}` and are unique; values have 1–256 characters without
    /// control characters. Errors name the first offending entry. Order is kept.
    pub fn new(entries: Vec<(String, String)>) -> Result<ProviderParams, ProviderError> {
        if entries.len() > MAX_PARAMS {
            return Err(ProviderError::TooManyParams);
        }
        for (index, (key, value)) in entries.iter().enumerate() {
            let key_ok = (1..=32).contains(&key.len())
                && key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !key_ok {
                return Err(ProviderError::InvalidParamKey { index });
            }
            if entries[..index].iter().any(|(earlier, _)| earlier == key) {
                return Err(ProviderError::DuplicateParamKey { index });
            }
            let value_ok =
                (1..=256).contains(&char_len(value)) && !value.chars().any(char::is_control);
            if !value_ok {
                return Err(ProviderError::InvalidParamValue { index });
            }
        }
        Ok(ProviderParams(entries))
    }

    #[must_use]
    pub fn as_slice(&self) -> &[(String, String)] {
        &self.0
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// How a commodity's price is fetched online. The provider reference isn't checked
/// against existing providers: a deleted provider leaves the reference in place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PriceLookup {
    pub isin: Option<Isin>,
    pub provider: Option<PriceProviderId>,
    pub params: ProviderParams,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::CommodityId;
    use crate::money::Commodity;
    use uuid::Uuid;

    fn p(entries: &[(&str, &str)]) -> Result<ProviderParams, ProviderError> {
        ProviderParams::new(
            entries
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        )
    }

    #[test]
    fn dom_price_provider_ac2_isin() {
        assert_eq!(
            Isin::parse("ie00bk5bqt80").unwrap().as_str(),
            "IE00BK5BQT80"
        );
        assert_eq!(Isin::parse("IE00BK5BQT81"), Err(ProviderError::InvalidIsin));
        assert_eq!(Isin::parse("IE00BK5BQT8"), Err(ProviderError::InvalidIsin));
        assert_eq!(Isin::parse("1E00BK5BQT80"), Err(ProviderError::InvalidIsin));
    }

    #[test]
    fn dom_price_provider_ac2_isin_on_currency_rejected() {
        let eur = Commodity::currency(CommodityId::from_uuid(Uuid::nil()), "EUR").unwrap();
        let lookup = PriceLookup {
            isin: Some(Isin::parse("IE00BK5BQT80").unwrap()),
            ..PriceLookup::default()
        };
        assert_eq!(
            eur.clone().with_lookup(lookup.clone()).unwrap_err(),
            ProviderError::IsinOnCurrency
        );
        let fund = Commodity::security(
            CommodityId::from_uuid(Uuid::nil()),
            "FUND",
            "VWRL",
            "World",
            4,
        )
        .unwrap();
        let fund = fund.with_lookup(lookup.clone()).unwrap();
        assert_eq!(fund.lookup(), &lookup);
        // A currency may have a provider and params, only no ISIN.
        let with_params = PriceLookup {
            params: p(&[("pair", "x")]).unwrap(),
            ..PriceLookup::default()
        };
        assert!(eur.with_lookup(with_params).is_ok());
    }

    #[test]
    fn params_rules() {
        let many: Vec<(String, String)> = (0..21).map(|i| (format!("k{i}"), "v".into())).collect();
        assert_eq!(ProviderParams::new(many), Err(ProviderError::TooManyParams));
        assert_eq!(
            p(&[("ok", "v"), ("Fund", "v")]),
            Err(ProviderError::InvalidParamKey { index: 1 })
        );
        assert_eq!(
            p(&[("", "v")]),
            Err(ProviderError::InvalidParamKey { index: 0 })
        );
        assert_eq!(
            p(&[("a", "x\ny")]),
            Err(ProviderError::InvalidParamValue { index: 0 })
        );
        assert_eq!(
            p(&[("a", "")]),
            Err(ProviderError::InvalidParamValue { index: 0 })
        );
        assert_eq!(
            p(&[("a", &"é".repeat(257))]),
            Err(ProviderError::InvalidParamValue { index: 0 })
        );
        assert!(p(&[("a", &"é".repeat(256))]).is_ok());
        assert_eq!(
            p(&[("a", "1"), ("b", "2"), ("a", "3")]),
            Err(ProviderError::DuplicateParamKey { index: 2 })
        );
        let ordered = p(&[("z", "1"), ("a", "2")]).unwrap();
        assert_eq!(ordered.as_slice()[0].0, "z");
        assert_eq!(ordered.as_slice()[1].0, "a");
    }
}
