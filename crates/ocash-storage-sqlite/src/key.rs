//! Keys for encrypted books (ADR 0010, NFR-SECURITY §1 and §7).
//!
//! ocash derives the database key itself with SQLCipher 4's KDF (PBKDF2-HMAC-SHA512,
//! 256,000 rounds, the file's 16-byte salt) and always keys SQLCipher with the raw key.
//! So the KDF runs once, the raw key is available for the recovery key and the keychain,
//! and no passphrase text ever goes into SQL. The passphrase still opens the book in any
//! SQLCipher 4 tool, because the KDF and salt are SQLCipher's own.

use std::fmt;

use icu_normalizer::ComposingNormalizer;
use zeroize::Zeroizing;

/// SQLCipher 4's default number of PBKDF2 rounds.
const KDF_ROUNDS: u32 = 256_000;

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

    fn as_bytes(&self) -> &[u8] {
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

    #[must_use]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Compares in constant time, so timing reveals nothing about the key.
    pub(crate) fn matches(&self, other: &RawKey) -> bool {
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

/// What opens an encrypted book: its passphrase or its raw key (the recovery key).
pub enum BookKey {
    Passphrase(Passphrase),
    Raw(RawKey),
}

impl BookKey {
    /// The raw key for a file with `salt`, deriving it from a passphrase if needed.
    pub(crate) fn into_raw(self, salt: &[u8; 16]) -> RawKey {
        match self {
            BookKey::Raw(raw) => raw,
            BookKey::Passphrase(p) => derive_raw_key(&p, salt),
        }
    }
}

impl fmt::Debug for BookKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

/// SQLCipher 4's key derivation: PBKDF2-HMAC-SHA512, 256,000 rounds, 32-byte key.
#[must_use]
pub fn derive_raw_key(passphrase: &Passphrase, salt: &[u8; 16]) -> RawKey {
    let mut key = Zeroizing::new([0_u8; 32]);
    pbkdf2::pbkdf2_hmac::<sha2::Sha512>(passphrase.as_bytes(), salt, KDF_ROUNDS, &mut *key);
    RawKey(key)
}

const HEX: &[u8; 16] = b"0123456789abcdef";

fn push_hex(out: &mut String, bytes: &[u8]) {
    for b in bytes {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
}

/// `PRAGMA key = "x'<key>'"`, or `"x'<key><salt>'"` to set the salt of a new file.
pub(crate) fn key_pragma(key: &RawKey, salt: Option<&[u8; 16]>) -> Zeroizing<String> {
    let mut sql = Zeroizing::new(String::with_capacity(160));
    sql.push_str("PRAGMA key = \"x'");
    push_hex(&mut sql, key.as_bytes());
    if let Some(salt) = salt {
        push_hex(&mut sql, salt);
    }
    sql.push_str("'\";");
    sql
}
