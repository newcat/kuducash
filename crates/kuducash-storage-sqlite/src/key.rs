//! Key derivation and keying for encrypted books (ADR 0010).
//!
//! KuduCash derives the database key itself with SQLCipher 4's KDF (PBKDF2-HMAC-SHA512,
//! 256,000 rounds, the file's 16-byte salt) and always keys SQLCipher with the raw key.
//! So the KDF runs once, the raw key is available for the recovery key and the keychain,
//! and no passphrase text ever goes into SQL. The passphrase still opens the book in any
//! SQLCipher 4 tool, because the KDF and salt are SQLCipher's own.

use zeroize::Zeroizing;

pub use kuducash_app::secret::{BookKey, KeyError, Passphrase, RawKey};

/// SQLCipher 4's default number of PBKDF2 rounds.
const KDF_ROUNDS: u32 = 256_000;

/// The raw key for a file with `salt`, deriving it from a passphrase if needed.
pub(crate) fn into_raw(key: BookKey, salt: &[u8; 16]) -> RawKey {
    match key {
        BookKey::Raw(raw) => raw,
        BookKey::Passphrase(p) => derive_raw_key(&p, salt),
    }
}

/// SQLCipher 4's key derivation: PBKDF2-HMAC-SHA512, 256,000 rounds, 32-byte key.
#[must_use]
pub fn derive_raw_key(passphrase: &Passphrase, salt: &[u8; 16]) -> RawKey {
    let mut key = Zeroizing::new([0_u8; 32]);
    pbkdf2::pbkdf2_hmac::<sha2::Sha512>(passphrase.as_bytes(), salt, KDF_ROUNDS, &mut *key);
    RawKey::from_zeroizing(key)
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
