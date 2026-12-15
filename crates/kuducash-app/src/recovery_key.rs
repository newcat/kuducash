//! The recovery-key format (NFR-SECURITY §2): the 256-bit raw database key in Crockford
//! base32 (52 characters), then a 4-character checksum (the first 20 bits of SHA-256
//! over the key), shown as 14 groups of 4 separated by hyphens.

use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::secret::RawKey;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const DATA_CHARS: usize = 52;
const CHECK_CHARS: usize = 4;
const TOTAL_CHARS: usize = DATA_CHARS + CHECK_CHARS;

/// Why typed text isn't a recovery key. Checked before any decryption attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecoveryKeyError {
    #[error("a recovery key has 56 characters")]
    Length,
    /// A character that isn't Crockford base32, in this group (1-based).
    #[error("group {group} has a character that can't be part of a recovery key")]
    InvalidChar { group: u8 },
    #[error("the recovery key has a typo")]
    Checksum,
}

impl RecoveryKeyError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            RecoveryKeyError::Length => "recovery_key.length",
            RecoveryKeyError::InvalidChar { .. } => "recovery_key.invalid_char",
            RecoveryKeyError::Checksum => "recovery_key.checksum",
        }
    }
}

/// The first 20 bits of SHA-256 over the key.
fn checksum(key: &[u8; 32]) -> u32 {
    let digest = Sha256::digest(key);
    (u32::from(digest[0]) << 12) | (u32::from(digest[1]) << 4) | (u32::from(digest[2]) >> 4)
}

/// The key as 14 hyphen-separated groups of 4 characters.
#[must_use]
pub fn encode(key: &RawKey) -> Zeroizing<String> {
    let bytes = key.as_bytes();
    let mut chars = Zeroizing::new([0_u8; TOTAL_CHARS]);
    // 256 key bits plus 4 zero bits, most significant first, 5 bits per character.
    for (i, c) in chars.iter_mut().take(DATA_CHARS).enumerate() {
        let mut v = 0_usize;
        for bit in i * 5..i * 5 + 5 {
            let set = bit < 256 && bytes[bit / 8] & (0x80 >> (bit % 8)) != 0;
            v = (v << 1) | usize::from(set);
        }
        *c = ALPHABET[v];
    }
    let check = checksum(bytes);
    for i in 0..CHECK_CHARS {
        let v = (check >> (5 * (CHECK_CHARS - 1 - i))) & 31;
        chars[DATA_CHARS + i] = ALPHABET[v as usize];
    }
    let mut out = Zeroizing::new(String::with_capacity(TOTAL_CHARS + 13));
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push('-');
        }
        out.push(char::from(*c));
    }
    out
}

/// The value of one Crockford character, with the substitutions of NFR-SECURITY 2.2.
fn value(c: u8) -> Option<u8> {
    let c = match c.to_ascii_uppercase() {
        b'I' | b'L' => b'1',
        b'O' => b'0',
        other => other,
    };
    ALPHABET
        .iter()
        .position(|&a| a == c)
        .and_then(|p| u8::try_from(p).ok())
}

/// Reads a typed or pasted recovery key: upper or lower case, spaces and hyphens anywhere,
/// `I`/`L` for `1` and `O` for `0`.
pub fn parse(text: &str) -> Result<RawKey, RecoveryKeyError> {
    let mut chars = Zeroizing::new(Vec::with_capacity(TOTAL_CHARS));
    for c in text.bytes().filter(|c| !matches!(c, b' ' | b'-')) {
        if chars.len() == TOTAL_CHARS {
            return Err(RecoveryKeyError::Length);
        }
        chars.push(c);
    }
    if chars.len() != TOTAL_CHARS {
        return Err(RecoveryKeyError::Length);
    }
    let mut values = Zeroizing::new([0_u8; TOTAL_CHARS]);
    for (i, &c) in chars.iter().enumerate() {
        values[i] = value(c).ok_or(RecoveryKeyError::InvalidChar {
            group: u8::try_from(i / 4 + 1).unwrap_or(u8::MAX),
        })?;
    }
    let mut key = Zeroizing::new([0_u8; 32]);
    for (i, &v) in values.iter().take(DATA_CHARS).enumerate() {
        for j in 0..5 {
            let bit = i * 5 + j;
            let set = v & (0x10 >> j) != 0;
            if bit >= 256 {
                // The padding bits must be zero.
                if set {
                    return Err(RecoveryKeyError::Checksum);
                }
            } else if set {
                key[bit / 8] |= 0x80 >> (bit % 8);
            }
        }
    }
    let typed_check = values[DATA_CHARS..]
        .iter()
        .fold(0_u32, |acc, &v| (acc << 5) | u32::from(v));
    if typed_check != checksum(&key) {
        return Err(RecoveryKeyError::Checksum);
    }
    Ok(RawKey::from_zeroizing(key))
}
