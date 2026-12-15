//! The OS keychain, for books whose key the user chose to remember (NFR-SECURITY 8.1).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use zeroize::Zeroizing;

/// The keychain service every entry is filed under.
pub const SERVICE: &str = "KuduCash";

#[derive(Debug, thiserror::Error)]
pub enum KeyStoreError {
    #[error("the keychain is not available")]
    Unavailable,
    #[error("the keychain refused the operation")]
    Failed,
}

/// Secrets stored by account name under the service `KuduCash`.
pub trait KeyStore: Send + Sync {
    fn available(&self) -> bool;
    fn get(&self, account: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError>;
    fn set(&self, account: &str, secret: &[u8]) -> Result<(), KeyStoreError>;
    fn delete(&self, account: &str) -> Result<(), KeyStoreError>;
}

/// The platform keychain: Keychain on macOS, Credential Manager on Windows, the Secret
/// Service on Linux.
pub struct OsKeyStore;

fn entry(account: &str) -> Result<keyring::Entry, KeyStoreError> {
    keyring::Entry::new(SERVICE, account).map_err(|_| KeyStoreError::Unavailable)
}

impl KeyStore for OsKeyStore {
    fn available(&self) -> bool {
        match entry("probe").and_then(|e| e.get_secret().map_err(|err| map(&err))) {
            Ok(_) => true,
            Err(KeyStoreError::Failed) => true,
            Err(KeyStoreError::Unavailable) => false,
        }
    }

    fn get(&self, account: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        match entry(account)?.get_secret() {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(map(&e)),
        }
    }

    fn set(&self, account: &str, secret: &[u8]) -> Result<(), KeyStoreError> {
        entry(account)?.set_secret(secret).map_err(|e| map(&e))
    }

    fn delete(&self, account: &str) -> Result<(), KeyStoreError> {
        match entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(map(&e)),
        }
    }
}

/// "No entry" means the keychain works; platform failures mean it doesn't.
fn map(e: &keyring::Error) -> KeyStoreError {
    match e {
        keyring::Error::NoEntry => KeyStoreError::Failed,
        keyring::Error::PlatformFailure(_) | keyring::Error::NoStorageAccess(_) => {
            KeyStoreError::Unavailable
        }
        _ => KeyStoreError::Failed,
    }
}

/// An in-memory keychain for tests.
#[derive(Default)]
pub struct MemoryKeyStore {
    entries: Mutex<BTreeMap<String, Zeroizing<Vec<u8>>>>,
}

impl MemoryKeyStore {
    /// Every entry, for tests that check what was stored.
    #[must_use]
    pub fn entries(&self) -> Vec<(String, Zeroizing<Vec<u8>>)> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
}

impl KeyStore for MemoryKeyStore {
    fn available(&self) -> bool {
        true
    }

    fn get(&self, account: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        Ok(self
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(account)
            .cloned())
    }

    fn set(&self, account: &str, secret: &[u8]) -> Result<(), KeyStoreError> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(account.to_owned(), Zeroizing::new(secret.to_vec()));
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), KeyStoreError> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(account);
        Ok(())
    }
}

impl<K: KeyStore + ?Sized> KeyStore for Arc<K> {
    fn available(&self) -> bool {
        (**self).available()
    }
    fn get(&self, account: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        (**self).get(account)
    }
    fn set(&self, account: &str, secret: &[u8]) -> Result<(), KeyStoreError> {
        (**self).set(account, secret)
    }
    fn delete(&self, account: &str) -> Result<(), KeyStoreError> {
        (**self).delete(account)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trip() {
        let k = MemoryKeyStore::default();
        k.set("a", b"secret").unwrap();
        assert_eq!(k.get("a").unwrap().unwrap().as_slice(), b"secret");
        k.delete("a").unwrap();
        assert!(k.get("a").unwrap().is_none());
    }

    #[test]
    #[ignore = "needs an OS keychain"]
    fn os_keychain_round_trip() {
        let k = OsKeyStore;
        assert!(k.available());
        k.set("kuducash-test-entry", b"secret").unwrap();
        assert_eq!(
            k.get("kuducash-test-entry").unwrap().unwrap().as_slice(),
            b"secret"
        );
        k.delete("kuducash-test-entry").unwrap();
        assert!(k.get("kuducash-test-entry").unwrap().is_none());
    }
}
