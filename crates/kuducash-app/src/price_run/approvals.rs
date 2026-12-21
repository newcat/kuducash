//! Device approvals of provider versions (DOM-PRICE-PROVIDER 5, AC12). An approval is
//! kept per device, not in the book: a book copied to another device starts unapproved.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use kuducash_domain::ids::{BookId, PriceProviderId};
use kuducash_domain::price_provider::VersionHash;
use serde::{Deserialize, Serialize};

use crate::AppError;

/// Which provider versions this device has approved to run.
pub trait Approvals: Send + Sync {
    fn is_approved(&self, book: BookId, provider: PriceProviderId, hash: &VersionHash) -> bool;

    /// Approves `hash`, replacing any earlier approval of the same provider: one version
    /// of a provider is approved at a time.
    fn approve(
        &self,
        book: BookId,
        provider: PriceProviderId,
        hash: &VersionHash,
    ) -> Result<(), AppError>;
}

type Key = (String, String, String);

fn key(book: BookId, provider: PriceProviderId, hash: &VersionHash) -> Key {
    (
        book.to_string(),
        provider.to_string(),
        hash.as_str().to_owned(),
    )
}

/// Approvals in memory, for tests.
#[derive(Default)]
pub struct MemoryApprovals(Mutex<Vec<Key>>);

impl Approvals for MemoryApprovals {
    fn is_approved(&self, book: BookId, provider: PriceProviderId, hash: &VersionHash) -> bool {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.contains(&key(book, provider, hash))
    }

    fn approve(
        &self,
        book: BookId,
        provider: PriceProviderId,
        hash: &VersionHash,
    ) -> Result<(), AppError> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let k = key(book, provider, hash);
        all.retain(|e| !(e.0 == k.0 && e.1 == k.1));
        all.push(k);
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct FileContent {
    version: u32,
    approvals: Vec<FileEntry>,
}

#[derive(Serialize, Deserialize)]
struct FileEntry {
    book: String,
    provider: String,
    hash: String,
}

/// Approvals in a JSON file on this device.
pub struct FileApprovals {
    path: PathBuf,
    /// Keeps two approvals in this process from overwriting each other.
    write: Mutex<()>,
}

impl FileApprovals {
    /// Never fails: a missing, empty or corrupt file reads as "nothing approved", and the
    /// next approval rewrites it.
    #[must_use]
    pub fn open(path: PathBuf) -> FileApprovals {
        FileApprovals {
            path,
            write: Mutex::new(()),
        }
    }

    fn read(&self) -> Vec<FileEntry> {
        let bytes = match fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == ErrorKind::NotFound => return Vec::new(),
            Err(_) => return unreadable(),
        };
        match serde_json::from_slice::<FileContent>(&bytes) {
            Ok(content) if content.version == 1 => content.approvals,
            // Only the code is logged, never the file's content (NFR-SECURITY 9).
            _ => unreadable(),
        }
    }
}

fn unreadable() -> Vec<FileEntry> {
    tracing::warn!(code = "price_provider.approvals_unreadable");
    Vec::new()
}

impl Approvals for FileApprovals {
    fn is_approved(&self, book: BookId, provider: PriceProviderId, hash: &VersionHash) -> bool {
        let k = key(book, provider, hash);
        self.read()
            .iter()
            .any(|e| e.book == k.0 && e.provider == k.1 && e.hash == k.2)
    }

    fn approve(
        &self,
        book: BookId,
        provider: PriceProviderId,
        hash: &VersionHash,
    ) -> Result<(), AppError> {
        let _guard = self.write.lock().unwrap_or_else(PoisonError::into_inner);
        let k = key(book, provider, hash);
        let mut approvals = self.read();
        approvals.retain(|e| !(e.book == k.0 && e.provider == k.1));
        approvals.push(FileEntry {
            book: k.0,
            provider: k.1,
            hash: k.2,
        });
        let json = serde_json::to_vec(&FileContent {
            version: 1,
            approvals,
        })
        .map_err(|_| write_failed())?;
        // A crash leaves the old file or the new one, never half of one.
        let mut temp = self.path.clone().into_os_string();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|_| write_failed())?;
        }
        let mut file = fs::File::create(&temp).map_err(|_| write_failed())?;
        file.write_all(&json)
            .and_then(|()| file.sync_all())
            .map_err(|_| write_failed())?;
        drop(file);
        fs::rename(&temp, &self.path).map_err(|_| write_failed())
    }
}

fn write_failed() -> AppError {
    AppError::Store {
        code: "price_provider.approvals_unwritable",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuducash_domain::price_provider::{AllowedHosts, ProviderSource, version_hash};
    use uuid::Uuid;

    fn hash(source: &str) -> VersionHash {
        version_hash(
            &ProviderSource::new(source.into()).unwrap(),
            &AllowedHosts::new(vec!["api.example.com".into()]).unwrap(),
        )
    }

    fn ids() -> (BookId, PriceProviderId) {
        (
            BookId::from_uuid(Uuid::from_u128(1)),
            PriceProviderId::from_uuid(Uuid::from_u128(2)),
        )
    }

    #[test]
    fn approvals_file_corrupt_reads_empty() {
        let dir = tempfile::tempdir().unwrap();
        let (book, provider) = ids();
        let h = hash("a");
        for content in [Some("{not json"), Some(""), None] {
            let path = dir.path().join("approvals.json");
            let _ = fs::remove_file(&path);
            if let Some(c) = content {
                fs::write(&path, c).unwrap();
            }
            let approvals = FileApprovals::open(path.clone());
            assert!(!approvals.is_approved(book, provider, &h));
            approvals.approve(book, provider, &h).unwrap();
            let parsed: FileContent = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(parsed.version, 1);
            assert_eq!(parsed.approvals.len(), 1);
            assert!(approvals.is_approved(book, provider, &h));
            assert!(FileApprovals::open(path).is_approved(book, provider, &h));
        }
    }

    #[test]
    fn approvals_one_hash_per_provider() {
        let dir = tempfile::tempdir().unwrap();
        let (book, provider) = ids();
        let (h1, h2) = (hash("a"), hash("b"));
        let file = FileApprovals::open(dir.path().join("approvals.json"));
        let memory = MemoryApprovals::default();
        for approvals in [&file as &dyn Approvals, &memory] {
            approvals.approve(book, provider, &h1).unwrap();
            approvals.approve(book, provider, &h2).unwrap();
            assert!(!approvals.is_approved(book, provider, &h1));
            assert!(approvals.is_approved(book, provider, &h2));
        }
    }
}
