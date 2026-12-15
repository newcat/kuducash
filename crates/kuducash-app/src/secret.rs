//! Secrets that open encrypted books (ADR 0010, NFR-SECURITY §1 and §7): passphrases,
//! raw keys and the choice between them. They are zeroed when dropped and never shown
//! by `Debug`. Storage derives raw keys from passphrases (SQLCipher 4's KDF).

use std::fmt;

use icu_normalizer::ComposingNormalizer;
use zeroize::Zeroizing;

/// The most code points a passphrase may have after NFC (NFR-SECURITY 1.2).
const MAX_PASSPHRASE_CHARS: usize = 1024;

/// A passphrase that can't be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error("the passphrase is empty")]
    Empty,
    #[error("the passphrase is too long")]
    TooLong,
}

impl KeyError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            KeyError::Empty => "key.empty",
            KeyError::TooLong => "key.too_long",
        }
    }
}

/// A passphrase in Unicode NFC (NFR-SECURITY 1.1), zeroed when dropped.
pub struct Passphrase(Zeroizing<String>);

impl Passphrase {
    /// Normalises to NFC and checks the length: 1 to 1,024 code points. Nothing else is
    /// changed: no trimming, no case folding.
    pub fn new(text: &str) -> Result<Passphrase, KeyError> {
        // Room for NFC's worst-case growth up front, so the buffer is never reallocated
        // (a reallocation would leave an unzeroed copy behind).
        let mut normalized = Zeroizing::new(String::with_capacity(text.len() * 3 + 16));
        ComposingNormalizer::new_nfc()
            .normalize_to(text, &mut *normalized)
            .map_err(|_| KeyError::TooLong)?;
        match normalized.chars().count() {
            0 => Err(KeyError::Empty),
            n if n > MAX_PASSPHRASE_CHARS => Err(KeyError::TooLong),
            _ => Ok(Passphrase(normalized)),
        }
    }

    /// The NFC bytes, for the key derivation only.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

/// The raw 256-bit database key (also the recovery key, ADR 0010), zeroed when dropped.
pub struct RawKey(Zeroizing<[u8; 32]>);

impl RawKey {
    #[must_use]
    pub fn from_bytes(bytes: [u8; 32]) -> RawKey {
        RawKey(Zeroizing::new(bytes))
    }

    /// Takes a key that is already in a zeroing buffer, without copying it.
    #[must_use]
    pub fn from_zeroizing(bytes: Zeroizing<[u8; 32]>) -> RawKey {
        RawKey(bytes)
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Compares in constant time, so timing reveals nothing about the key.
    #[must_use]
    pub fn matches(&self, other: &RawKey) -> bool {
        self.0
            .iter()
            .zip(other.0.iter())
            .fold(0_u8, |acc, (a, b)| acc | (a ^ b))
            == 0
    }
}

impl fmt::Debug for RawKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

/// Whether a new or rewritten book is encrypted, and with which passphrase (DOM-BOOK
/// rule 8, FEAT-BOOK-ENCRYPTION 7).
pub enum NewEncryption {
    None,
    Passphrase(Passphrase),
}

impl fmt::Debug for NewEncryption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NewEncryption::None => f.write_str("None"),
            NewEncryption::Passphrase(_) => f.write_str("Passphrase([redacted])"),
        }
    }
}

/// What opens an encrypted book: its passphrase or its raw key (the recovery key).
pub enum BookKey {
    Passphrase(Passphrase),
    Raw(RawKey),
}

impl BookKey {
    /// A second copy, also zeroed when dropped. Only for a migration the user still has to
    /// confirm: the transport keeps the key until then (M6a plan, decision 9).
    #[must_use]
    pub fn duplicate(&self) -> BookKey {
        match self {
            BookKey::Passphrase(p) => BookKey::Passphrase(Passphrase(p.0.clone())),
            BookKey::Raw(k) => BookKey::Raw(RawKey::from_bytes(*k.as_bytes())),
        }
    }
}

impl fmt::Debug for BookKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}
