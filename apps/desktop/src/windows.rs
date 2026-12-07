//! The desktop's state: one `Library` for the process, each window's book handle, and the
//! OS keychain. Windows on the same book share its session (DOM-BOOK rule 13).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use ocash_api::dto::lifecycle::{
    BookInfoDto, DesktopOpenDto, EmptyResponse, KeychainAvailableDto, OpenBookRequest,
    OpenResultDto,
};
use ocash_api::dto::requests::EmptyRequest;
use ocash_api::{ApiError, parse_request, to_response};
use ocash_app::library::{BookHandle, Library};
use ocash_app::open::OpenOutcome;
use ocash_app::secret::{BookKey, RawKey};
use ocash_app::{AppError, RandomIds, SystemClock};
use ocash_storage_sqlite::SqliteBookFiles;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::keychain::KeyStore;

pub struct Desktop {
    pub library: Library<SqliteBookFiles>,
    windows: Mutex<HashMap<String, BookHandle>>,
    keychain: Box<dyn KeyStore>,
}

/// The keychain account that maps a book file to its book id: an encrypted file's header
/// doesn't reveal the id, so the key entry couldn't be found before opening otherwise.
fn path_account(canonical: &Path) -> String {
    let digest = Sha256::digest(canonical.as_os_str().as_encoded_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("path:{hex}")
}

impl Desktop {
    #[must_use]
    pub fn new(keychain: Box<dyn KeyStore>) -> Desktop {
        Desktop {
            library: Library::new(
                SqliteBookFiles,
                std::sync::Arc::new(SystemClock),
                std::sync::Arc::new(RandomIds),
            ),
            windows: Mutex::new(HashMap::new()),
            keychain,
        }
    }

    fn windows(&self) -> MutexGuard<'_, HashMap<String, BookHandle>> {
        self.windows.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The book open in window `label`.
    #[must_use]
    pub fn handle_of(&self, label: &str) -> Option<BookHandle> {
        self.windows().get(label).cloned()
    }

    /// A window closed: its handle goes back to the library.
    pub fn window_closed(&self, label: &str) {
        let handle = self.windows().remove(label);
        if let Some(h) = handle {
            let _ = self.library.release(h);
        }
    }

    /// Runs a desktop operation for window `label`.
    pub fn call(&self, label: &str, name: &str, request: Value) -> Result<Value, ApiError> {
        match name {
            "open_book" => self.open_book(label, parse_request(request)?),
            "close_book" => {
                parse_request::<EmptyRequest>(request)?;
                let h = self.windows().remove(label).ok_or_else(missing)?;
                self.library.release(h)?;
                to_response(&EmptyResponse {})
            }
            "lock_book" => {
                parse_request::<EmptyRequest>(request)?;
                let h = self.windows().remove(label).ok_or_else(missing)?;
                // Closes the book in every window; the key leaves memory (decision 11).
                self.library.close_all(&h.path)?;
                to_response(&EmptyResponse {})
            }
            "forget_device" => {
                parse_request::<EmptyRequest>(request)?;
                let h = self.handle_of(label).ok_or_else(missing)?;
                let book_id = self.library.book_id_of(&h).map_err(locked)?;
                self.forget(&book_id.to_string(), &h.path);
                to_response(&EmptyResponse {})
            }
            "keychain_available" => {
                parse_request::<EmptyRequest>(request)?;
                to_response(&KeychainAvailableDto {
                    available: self.keychain.available(),
                })
            }
            _ => Err(ApiError::unknown_operation()),
        }
    }

    fn forget(&self, book_id: &str, canonical: &Path) {
        if self.keychain.delete(book_id).is_err()
            || self.keychain.delete(&path_account(canonical)).is_err()
        {
            tracing::warn!(
                code = "keychain.delete_failed",
                "removing a keychain entry failed"
            );
        }
    }

    /// The remembered key of the book at `path`, if both keychain entries exist.
    fn remembered(&self, path: &Path) -> Option<(String, PathBuf, Option<RawKey>)> {
        let canonical = std::fs::canonicalize(path).ok()?;
        let id = self.keychain.get(&path_account(&canonical)).ok()??;
        let id = String::from_utf8(id.to_vec()).ok()?;
        let secret = self.keychain.get(&id).ok()??;
        // A malformed entry is treated like a wrong key: it is removed.
        let raw = <[u8; 32]>::try_from(secret.as_slice())
            .ok()
            .map(RawKey::from_bytes);
        Some((id, canonical, raw))
    }

    fn remember(&self, h: &BookHandle) {
        let stored = (|| -> Result<bool, AppError> {
            let Some(raw) = self.library.raw_key_of(h)? else {
                return Ok(false);
            };
            let id = self.library.book_id_of(h)?.to_string();
            let ok = self.keychain.set(&id, raw.as_bytes()).is_ok()
                && self
                    .keychain
                    .set(&path_account(&h.path), id.as_bytes())
                    .is_ok();
            Ok(ok)
        })();
        if !matches!(stored, Ok(true)) {
            tracing::warn!(code = "keychain.store_failed", "remembering the key failed");
        }
    }

    fn open_book(&self, label: &str, req: OpenBookRequest) -> Result<Value, ApiError> {
        let path = PathBuf::from(&req.path);
        let mut remembered_key_failed = false;
        let outcome = match req.key {
            Some(key) => self.library.open(&path, Some(key.into_book_key()?))?,
            None => match self.remembered(&path) {
                None => self.library.open(&path, None)?,
                Some((id, canonical, raw)) => {
                    let outcome = match raw {
                        Some(raw) => self.library.open(&path, Some(BookKey::Raw(raw)))?,
                        None => OpenOutcome::WrongKey,
                    };
                    if let OpenOutcome::WrongKey = outcome {
                        self.forget(&id, &canonical);
                        remembered_key_failed = true;
                        OpenOutcome::NeedsKey
                    } else {
                        outcome
                    }
                }
            },
        };
        let backup_name = || {
            ocash_app::files::backup_file_name(
                &path,
                ocash_app::Clock::now(&ocash_app::SystemClock),
                ocash_app::BackupReason::Migration,
            )
        };
        let result = OpenResultDto::from_outcome(outcome, backup_name, |handle| {
            let info = match book_info(&self.library, &handle) {
                Ok(info) => info,
                Err(e) => {
                    let _ = self.library.release(handle);
                    return Err(e);
                }
            };
            if req.remember {
                self.remember(&handle);
            }
            let previous = self.windows().insert(label.to_owned(), handle);
            if let Some(old) = previous {
                let _ = self.library.release(old);
            }
            Ok(info)
        })?;
        to_response(&DesktopOpenDto {
            result,
            remembered_key_failed,
        })
    }
}

fn missing() -> ApiError {
    ApiError::new("session.missing")
}

/// A handle whose book was closed by Lock book in another window.
#[must_use]
pub fn locked(e: AppError) -> ApiError {
    match e {
        AppError::BookClosed => ApiError::new("session.locked"),
        other => ApiError::from(other),
    }
}

fn book_info(library: &Library<SqliteBookFiles>, h: &BookHandle) -> Result<BookInfoDto, ApiError> {
    library.with_session(h, |session| {
        let book = session.store();
        let meta = book
            .read(|r| r.meta())
            .map_err(|e| ApiError::from(AppError::from(e)))?;
        Ok(BookInfoDto {
            book_id: meta.book_id.as_uuid().into(),
            name: meta.name.as_str().to_owned(),
            encrypted: book.raw_key().is_some(),
            format_version: meta.format_version,
        })
    })?
}
