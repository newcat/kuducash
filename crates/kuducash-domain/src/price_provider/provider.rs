//! The provider itself: name, allowed hosts, source and version hash (DOM-PRICE-PROVIDER 1).

use std::fmt::Write as _;
use std::net::IpAddr;

use jiff::Timestamp;
use sha2::{Digest, Sha256};

use super::ProviderError;
use crate::ids::PriceProviderId;
use crate::text::{char_len, normalized_key};

const MAX_HOSTS: usize = 10;

/// A provider name: 1–64 characters, unique ignoring case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderName(String);

impl ProviderName {
    pub fn new(name: &str) -> Result<ProviderName, ProviderError> {
        if !(1..=64).contains(&char_len(name)) {
            return Err(ProviderError::InvalidName);
        }
        Ok(ProviderName(name.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name as compared for uniqueness (case-insensitive, NFC).
    #[must_use]
    pub fn key(&self) -> String {
        normalized_key(&self.0)
    }
}

/// A host name an `http` call may reach: lowercase ASCII (IDNA), no trailing dot.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AllowedHost(String);

impl AllowedHost {
    pub fn parse(text: &str) -> Result<AllowedHost, ProviderError> {
        Self::parse_at(text, 0)
    }

    fn parse_at(text: &str, index: usize) -> Result<AllowedHost, ProviderError> {
        let invalid = ProviderError::InvalidHost { index };
        let bare = text.strip_suffix('.').unwrap_or(text);
        let unbracketed = bare
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
            .unwrap_or(bare);
        if unbracketed.parse::<IpAddr>().is_ok() {
            return Err(ProviderError::HostIsAddress { index });
        }
        if bare.is_empty()
            || bare.chars().any(|c| {
                c.is_whitespace()
                    || c.is_control()
                    || matches!(
                        c,
                        ':' | '/' | '*' | '[' | ']' | '@' | '?' | '#' | '\\' | '%'
                    )
            })
        {
            return Err(invalid);
        }
        let ascii = idna::domain_to_ascii_strict(bare).map_err(|_| invalid.clone())?;
        let ascii = ascii.to_ascii_lowercase();
        // A dotted-number name such as `10.1` or `0x7f.1` is an address in disguise.
        let last_label = ascii.rsplit('.').next().unwrap_or("");
        if !last_label.is_empty()
            && (last_label.bytes().all(|b| b.is_ascii_digit())
                || (last_label.starts_with("0x")
                    && last_label[2..].bytes().all(|b| b.is_ascii_hexdigit())))
        {
            return Err(ProviderError::HostIsAddress { index });
        }
        if ascii.is_empty() || ascii == "localhost" || ascii.ends_with(".localhost") {
            return Err(invalid);
        }
        Ok(AllowedHost(ascii))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 1–10 distinct allowed hosts, in the order first given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowedHosts(Vec<AllowedHost>);

impl AllowedHosts {
    /// Normalises each host; duplicates collapse. Errors name the index in the input.
    pub fn new(hosts: Vec<String>) -> Result<AllowedHosts, ProviderError> {
        if hosts.is_empty() {
            return Err(ProviderError::NoHosts);
        }
        if hosts.len() > MAX_HOSTS {
            return Err(ProviderError::TooManyHosts);
        }
        let mut unique: Vec<AllowedHost> = Vec::new();
        for (index, text) in hosts.iter().enumerate() {
            let host = AllowedHost::parse_at(text, index)?;
            if !unique.contains(&host) {
                unique.push(host);
            }
        }
        Ok(AllowedHosts(unique))
    }

    /// Whether a host (normalised the same way) is allowed. An invalid host isn't.
    #[must_use]
    pub fn contains(&self, host: &str) -> bool {
        AllowedHost::parse(host).is_ok_and(|h| self.0.contains(&h))
    }

    #[must_use]
    pub fn as_slice(&self) -> &[AllowedHost] {
        &self.0
    }
}

/// A script's source text: 1 to 65,536 bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct ProviderSource(String);

impl ProviderSource {
    pub fn new(source: String) -> Result<ProviderSource, ProviderError> {
        if !(1..=65_536).contains(&source.len()) {
            return Err(ProviderError::InvalidSource);
        }
        Ok(ProviderSource(source))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// Sources are never logged (NFR-SECURITY 9).
impl std::fmt::Debug for ProviderSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ProviderSource({} bytes)", self.0.len())
    }
}

/// A price provider (DOM-PRICE-PROVIDER 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceProvider {
    pub id: PriceProviderId,
    pub name: ProviderName,
    pub source: ProviderSource,
    pub allowed_hosts: AllowedHosts,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Fails if another provider has the same name (ignoring case).
pub fn check_unique_name(
    existing: &[PriceProvider],
    name: &ProviderName,
    except: Option<PriceProviderId>,
) -> Result<(), ProviderError> {
    let key = name.key();
    let clash = existing
        .iter()
        .any(|other| Some(other.id) != except && other.name.key() == key);
    if clash {
        Err(ProviderError::DuplicateName)
    } else {
        Ok(())
    }
}

/// The hash that identifies a provider's source and hosts for approvals: lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VersionHash(String);

impl VersionHash {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// SHA-256 over `{"allowed_hosts":[…sorted…],"source":"…"}` in RFC 8785 form.
#[must_use]
pub fn version_hash(source: &ProviderSource, hosts: &AllowedHosts) -> VersionHash {
    let mut sorted: Vec<&str> = hosts.0.iter().map(AllowedHost::as_str).collect();
    sorted.sort_unstable();
    let mut canonical = String::from("{\"allowed_hosts\":[");
    for (i, host) in sorted.iter().enumerate() {
        if i > 0 {
            canonical.push(',');
        }
        push_json_string(&mut canonical, host);
    }
    canonical.push_str("],\"source\":");
    push_json_string(&mut canonical, source.as_str());
    canonical.push('}');
    let digest = Sha256::digest(canonical.as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    VersionHash(hex)
}

/// A JSON string as RFC 8785 writes it.
fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < '\u{20}' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn src(text: &str) -> ProviderSource {
        ProviderSource::new(text.to_owned()).unwrap()
    }

    fn hosts(list: &[&str]) -> AllowedHosts {
        AllowedHosts::new(list.iter().map(|h| (*h).to_owned()).collect()).unwrap()
    }

    #[test]
    fn dom_price_provider_ac1_hosts_rejected() {
        for bad in [
            "https://api.example.com",
            "192.168.1.10",
            "*.example.com",
            "localhost",
            "api.example.com:443",
            "api.example.com/x",
            "[::1]",
            "",
            "10.1",
        ] {
            assert!(AllowedHost::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(
            AllowedHost::parse("192.168.1.10"),
            Err(ProviderError::HostIsAddress { index: 0 })
        );
        assert_eq!(
            AllowedHosts::new(vec!["a.example.com".into(), "[::1]".into()]),
            Err(ProviderError::HostIsAddress { index: 1 })
        );
    }

    #[test]
    fn dom_price_provider_ac1_host_normalised() {
        assert_eq!(
            AllowedHost::parse("API.Example.com").unwrap().as_str(),
            "api.example.com"
        );
        assert_eq!(
            AllowedHost::parse("api.example.com.").unwrap().as_str(),
            "api.example.com"
        );
        assert_eq!(
            AllowedHost::parse("bücher.example").unwrap().as_str(),
            "xn--bcher-kva.example"
        );
        let allowed = hosts(&["API.Example.com.", "bücher.example"]);
        assert!(allowed.contains("api.example.com"));
        assert!(allowed.contains("xn--bcher-kva.example"));
        assert!(!allowed.contains("other.example.com"));
        assert!(!allowed.contains("https://api.example.com"));
    }

    #[test]
    fn hosts_count_and_duplicates() {
        assert_eq!(AllowedHosts::new(vec![]), Err(ProviderError::NoHosts));
        let eleven: Vec<String> = (0..11).map(|i| format!("h{i}.example.com")).collect();
        assert_eq!(AllowedHosts::new(eleven), Err(ProviderError::TooManyHosts));
        let ten: Vec<String> = (0..10).map(|i| format!("h{i}.example.com")).collect();
        assert_eq!(AllowedHosts::new(ten).unwrap().as_slice().len(), 10);
        let dup = hosts(&["a.example.com", "A.EXAMPLE.com."]);
        assert_eq!(dup.as_slice().len(), 1);
    }

    #[test]
    fn source_and_name_limits() {
        assert_eq!(
            ProviderSource::new(String::new()),
            Err(ProviderError::InvalidSource)
        );
        assert!(ProviderSource::new("a".repeat(65_536)).is_ok());
        assert_eq!(
            ProviderSource::new("a".repeat(65_537)),
            Err(ProviderError::InvalidSource)
        );
        assert_eq!(ProviderName::new(""), Err(ProviderError::InvalidName));
        assert!(ProviderName::new(&"é".repeat(64)).is_ok());
        assert_eq!(
            ProviderName::new(&"é".repeat(65)),
            Err(ProviderError::InvalidName)
        );
    }

    #[test]
    fn dom_price_provider_ac1_duplicate_name_case_insensitive() {
        let id = |n: u128| PriceProviderId::from_uuid(Uuid::from_u128(n));
        let provider = PriceProvider {
            id: id(1),
            name: ProviderName::new("My bank").unwrap(),
            source: src("x"),
            allowed_hosts: hosts(&["a.example.com"]),
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
        };
        let existing = [provider];
        let other = ProviderName::new("my BANK").unwrap();
        assert_eq!(
            check_unique_name(&existing, &other, None),
            Err(ProviderError::DuplicateName)
        );
        // Renaming a provider to its own name in another case is fine.
        assert_eq!(check_unique_name(&existing, &other, Some(id(1))), Ok(()));
        assert_eq!(
            check_unique_name(&existing, &ProviderName::new("Other").unwrap(), None),
            Ok(())
        );
    }

    #[test]
    fn dom_price_provider_ac17_hash_unambiguous() {
        let h1 = version_hash(&src("ab"), &hosts(&["c.example.com"]));
        let h2 = version_hash(&src("a"), &hosts(&["bc.example.com"]));
        assert_ne!(h1, h2);
    }

    #[test]
    fn dom_price_provider_ac17_hash_order_independent() {
        let a = version_hash(&src("s"), &hosts(&["a.example.com", "b.example.com"]));
        let b = version_hash(&src("s"), &hosts(&["b.example.com", "a.example.com"]));
        assert_eq!(a, b);
    }

    #[test]
    fn dom_price_provider_ac17_hash_fixed_value() {
        // canonical: {"allowed_hosts":["a.example.com","b.example.com"],"source":"function fetch() end"}
        let hash = version_hash(
            &src("function fetch() end"),
            &hosts(&["b.example.com", "a.example.com"]),
        );
        assert_eq!(
            hash.as_str(),
            "1a03d1623db8404fdc86817fa677bbbb80211283ac8210811f2b7a47d21adf4e"
        );
    }

    #[test]
    fn dom_price_provider_ac17_hash_escapes() {
        // canonical: {"allowed_hosts":["a.example.com"],"source":"\"\\\n\u0001é"}
        let hash = version_hash(&src("\"\\\n\u{1}é"), &hosts(&["a.example.com"]));
        assert_eq!(
            hash.as_str(),
            "beca0332d024cb5c03e43947558b27b8979341ddabcd20b80d3f034eae9a3b1c"
        );
    }
}
