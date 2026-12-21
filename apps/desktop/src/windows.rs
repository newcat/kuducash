//! The desktop's state: one `Library` for the process, each window's book handle, and the
//! OS keychain. Windows on the same book share its session (DOM-BOOK rule 13).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use jiff::Timestamp;
use kuducash_api::dto::lifecycle::{
    BookInfoDto, CreateBookDto, CreateBookRequest, DesktopOpenDto, EmptyResponse, ExistsDto,
    KeychainAvailableDto, MigrateResultDto, OpenBookRequest, OpenResultDto, PathRequest,
    PathsRequest, PreviewBookFileDto, PreviewBookFileRequest, ProtectionDto, WindowStartDto,
};
use kuducash_api::dto::protection::{DeviceStatusDto, RememberDeviceRequest};
use kuducash_api::dto::requests::EmptyRequest;
use kuducash_api::import::{
    ImportCall, ImportOutcome, import_lifecycle_call, imported_response, source_response,
};
use kuducash_api::price_run::{PriceRunCall, price_run_call};
use kuducash_api::statement::{StatementCall, statement_call, statement_source_response};
use kuducash_api::wire::RecoveryKeyText;
use kuducash_api::{ApiError, parse_request, to_response};
use kuducash_app::import::{ImportSources, PendingImports};
use kuducash_app::library::{BookHandle, Library, MigrateOutcome};
use kuducash_app::open::OpenOutcome;
use kuducash_app::price_run::PriceEnv;
use kuducash_app::secret::{BookKey, NewEncryption, RawKey};
use kuducash_app::statement::StatementSources;
use kuducash_app::{AppError, BackupReason, Clock, Origin, RandomIds, SystemClock};
use kuducash_domain::book::BookName;
use kuducash_import_bank::BankStatementReader;
use kuducash_import_gnucash::GnucashReader;
use kuducash_storage_sqlite::SqliteBookFiles;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::keychain::KeyStore;
use crate::price_env::{self, DeferredApprovals};

pub struct Desktop {
    pub library: Library<SqliteBookFiles>,
    windows: Mutex<HashMap<String, BookHandle>>,
    /// The book a window was made for, taken once by `window_start`.
    pending_paths: Mutex<HashMap<String, PathBuf>>,
    /// Per window, the book waiting for the user to agree to its upgrade (plan decision 9).
    migrations: Mutex<HashMap<String, PendingMigration>>,
    next_window: AtomicU64,
    keychain: Box<dyn KeyStore>,
    /// The import sources of every window, owned by the window's label (ADR 0012).
    imports: ImportSources,
    /// The bank statement sources of every window, owned by its label (FEAT-IMPORT-BANK).
    statements: StatementSources,
    /// The journal of imports being written, in the app data folder; set at start-up.
    pending: OnceLock<PendingImports>,
    /// Windows opened for the import, with the dropped file if any; taken by
    /// `window_start`.
    pending_imports: Mutex<HashMap<String, Option<PathBuf>>>,
    /// The price providers' environment; its approvals move to a file once the app data
    /// folder is known.
    price_env: std::sync::Arc<PriceEnv>,
    price_approvals: Option<std::sync::Arc<DeferredApprovals>>,
}

/// A book that needs an upgrade, kept until the user agrees or cancels. The key stays here,
/// never in the UI; the backup's name is computed from `planned_at`, so the name shown is
/// the name written (DOM-BOOK rule 17).
pub struct PendingMigration {
    pub path: PathBuf,
    pub key: Option<BookKey>,
    pub planned_at: Timestamp,
    pub remember: bool,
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
        let approvals = std::sync::Arc::new(DeferredApprovals::default());
        let mut desktop = Desktop::with_price_env(keychain, price_env::real(approvals.clone()));
        desktop.price_approvals = Some(approvals);
        desktop
    }

    /// Like `new`, with the price providers' environment given: tests inject fakes of the
    /// script engine and the network.
    #[must_use]
    pub fn with_price_env(
        keychain: Box<dyn KeyStore>,
        price_env: std::sync::Arc<PriceEnv>,
    ) -> Desktop {
        Desktop {
            library: Library::new(
                SqliteBookFiles,
                std::sync::Arc::new(SystemClock),
                std::sync::Arc::new(RandomIds),
            )
            .with_price_env(price_env.clone()),
            price_env,
            price_approvals: None,
            windows: Mutex::new(HashMap::new()),
            pending_paths: Mutex::new(HashMap::new()),
            migrations: Mutex::new(HashMap::new()),
            next_window: AtomicU64::new(1),
            keychain,
            imports: ImportSources::new(std::sync::Arc::new(GnucashReader)),
            statements: StatementSources::new(std::sync::Arc::new(BankStatementReader)),
            pending: OnceLock::new(),
            pending_imports: Mutex::new(HashMap::new()),
        }
    }

    /// Uses `journal` for imports being written and removes what a crash left behind
    /// (FEAT-IMPORT-GNUCASH-AC22). Returns how many temporary files were removed.
    pub fn set_import_journal(&self, journal: PathBuf) -> std::io::Result<u32> {
        let pending = PendingImports::new(journal);
        let removed = pending.clean_up()?;
        let _ = self.pending.set(pending);
        Ok(removed)
    }

    /// Keeps the device's approvals of price providers in `path` from now on.
    pub fn use_price_approvals_file(&self, path: PathBuf) {
        if let Some(approvals) = &self.price_approvals {
            approvals.use_file(path);
        }
    }

    /// Window `label` was opened for the import, with `path` at step 2 if given.
    pub fn set_pending_import(&self, label: &str, path: Option<PathBuf>) {
        lock(&self.pending_imports).insert(label.to_owned(), path);
    }

    /// Window `label` was made to open `path`; `window_start` hands it out once.
    pub fn set_pending_path(&self, label: &str, path: PathBuf) {
        lock(&self.pending_paths).insert(label.to_owned(), path);
    }

    /// Window `label` shows the upgrade screen for `pending`.
    pub fn set_pending_migration(&self, label: &str, pending: PendingMigration) {
        lock(&self.migrations).insert(label.to_owned(), pending);
    }

    /// A label for a new book window that no window uses yet.
    #[must_use]
    pub fn next_window_label(&self) -> String {
        format!("book-{}", self.next_window.fetch_add(1, Ordering::Relaxed))
    }

    /// The window showing the book at `path`, other than `except` (DOM-BOOK rule 13).
    #[must_use]
    pub fn window_with(&self, path: &Path, except: Option<&str>) -> Option<String> {
        let canonical = std::fs::canonicalize(path).ok()?;
        let windows = self.windows();
        let mut labels: Vec<&String> = windows
            .iter()
            .filter(|(label, h)| h.path == canonical && Some(label.as_str()) != except)
            .map(|(label, _)| label)
            .collect();
        labels.sort();
        labels.first().map(|l| (*l).clone())
    }

    /// Whether window `label` shows the start screen: no book, no upgrade screen, and no
    /// book on its way.
    #[must_use]
    pub fn shows_start(&self, label: &str) -> bool {
        !self.windows().contains_key(label)
            && !lock(&self.migrations).contains_key(label)
            && !lock(&self.pending_paths).contains_key(label)
            && !lock(&self.pending_imports).contains_key(label)
    }

    fn windows(&self) -> MutexGuard<'_, HashMap<String, BookHandle>> {
        lock(&self.windows)
    }

    /// The book open in window `label`.
    #[must_use]
    pub fn handle_of(&self, label: &str) -> Option<BookHandle> {
        self.windows().get(label).cloned()
    }

    /// A window closed: its handle goes back to the library.
    pub fn window_closed(&self, label: &str) {
        lock(&self.pending_paths).remove(label);
        lock(&self.pending_imports).remove(label);
        self.imports.discard_owner(label);
        self.statements.discard_owner(label);
        self.price_env.runs.cancel_owner(label);
        lock(&self.migrations).remove(label);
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
                self.statements.discard_owner(label);
                self.price_env.runs.cancel_owner(label);
                self.library.release(h)?;
                to_response(&EmptyResponse {})
            }
            "lock_book" => {
                parse_request::<EmptyRequest>(request)?;
                let h = self.windows().remove(label).ok_or_else(missing)?;
                self.statements.discard_owner(label);
                self.price_env.runs.cancel_owner(label);
                // Closes the book in every window; the key leaves memory (decision 11).
                self.library.close_all(&h.path)?;
                to_response(&EmptyResponse {})
            }
            "forget_device" => {
                parse_request::<EmptyRequest>(request)?;
                let h = self.handle_of(label).ok_or_else(missing)?;
                let book_id = self.library.book_id_of(&h).map_err(locked)?;
                if !self.forget(&book_id.to_string(), &h.path) {
                    return Err(ApiError::new("keychain.failed"));
                }
                to_response(&EmptyResponse {})
            }
            "keychain_available" => {
                parse_request::<EmptyRequest>(request)?;
                to_response(&KeychainAvailableDto {
                    available: self.keychain.available(),
                })
            }
            "preview_book_file" => {
                let req: PreviewBookFileRequest = parse_request(request)?;
                let stem = kuducash_app::files::book_file_stem(&req.name);
                let path = kuducash_app::files::free_book_path(Path::new(&req.folder), &stem);
                to_response(&PreviewBookFileDto {
                    file_name: file_name_of(&path),
                })
            }
            "book_files_exist" => {
                let req: PathsRequest = parse_request(request)?;
                to_response(&ExistsDto {
                    exists: req.paths.iter().map(|p| Path::new(p).is_file()).collect(),
                })
            }
            "remember_device" => {
                let req: RememberDeviceRequest = parse_request(request)?;
                let h = self.handle_of(label).ok_or_else(missing)?;
                // A device setting, not a change to the book: no history entry.
                if req.on {
                    self.try_remember(&h)?;
                } else {
                    let book_id = self.library.book_id_of(&h).map_err(locked)?;
                    if !self.keychain.available() {
                        return Err(ApiError::new("keychain.unavailable"));
                    }
                    if !self.forget(&book_id.to_string(), &h.path) {
                        return Err(ApiError::new("keychain.failed"));
                    }
                }
                to_response(&EmptyResponse {})
            }
            "device_status" => {
                parse_request::<EmptyRequest>(request)?;
                let h = self.handle_of(label).ok_or_else(missing)?;
                let book_id = self.library.book_id_of(&h).map_err(locked)?;
                to_response(&DeviceStatusDto {
                    remembered: matches!(self.keychain.get(&book_id.to_string()), Ok(Some(_))),
                    keychain_available: self.keychain.available(),
                })
            }
            "window_start" => {
                parse_request::<EmptyRequest>(request)?;
                let path = lock(&self.pending_paths).remove(label);
                let import = lock(&self.pending_imports).remove(label);
                to_response(&WindowStartDto {
                    pending_path: path.map(|p| p.to_string_lossy().into_owned()),
                    import: import.is_some(),
                    import_path: import.flatten().map(|p| p.to_string_lossy().into_owned()),
                })
            }
            "import_source_from_path" => {
                let req: PathRequest = parse_request(request)?;
                let path = PathBuf::from(&req.path);
                let file_name = file_name_of(&path);
                to_response(&source_response(
                    &self.imports,
                    label,
                    path,
                    file_name,
                    false,
                )?)
            }
            "statement_source_from_path" => {
                let req: PathRequest = parse_request(request)?;
                let h = self.handle_of(label).ok_or_else(missing)?;
                let book = self.library.book_id_of(&h).map_err(locked)?;
                let path = PathBuf::from(&req.path);
                let file_name = file_name_of(&path);
                to_response(&statement_source_response(
                    &self.statements,
                    label,
                    book,
                    path,
                    file_name,
                    false,
                )?)
            }
            _ => Err(ApiError::unknown_operation()),
        }
    }

    /// Runs a bank statement operation on window `label`'s book (FEAT-IMPORT-BANK).
    pub fn statement(&self, label: &str, name: &str, request: Value) -> Result<Value, ApiError> {
        let handle = self.handle_of(label).ok_or_else(missing)?;
        let call = StatementCall {
            sources: &self.statements,
            library: &self.library,
            handle: &handle,
            owner: label,
        };
        statement_call(&call, name, request)
    }

    /// Runs a price run operation on window `label`'s book. The window owns the run; the
    /// four runs at a time are counted per open book, whichever window started them.
    pub fn price_run(&self, label: &str, name: &str, request: Value) -> Result<Value, ApiError> {
        let handle = self.handle_of(label).ok_or_else(missing)?;
        let slot = handle.path.to_string_lossy();
        let call = PriceRunCall {
            library: &self.library,
            handle: &handle,
            owner: label,
            slot: &slot,
        };
        price_run_call(&call, name, request)
    }

    /// Runs a library operation on window `label`'s book, then keeps the keychain in step:
    /// a remembered key is replaced after a passphrase change (FEAT-BOOK-ENCRYPTION 5.4)
    /// and removed with protection (7.3).
    pub fn library_call(&self, label: &str, name: &str, request: Value) -> Result<Value, ApiError> {
        let h = self.handle_of(label).ok_or_else(missing)?;
        let book_id = self.library.book_id_of(&h).map_err(locked)?.to_string();
        let remembered = matches!(self.keychain.get(&book_id), Ok(Some(_)));
        let out = kuducash_api::call_library(&self.library, &h, Origin::Desktop, name, request)?;
        match name {
            "change_passphrase" if remembered => {
                if self.try_remember(&h).is_err() {
                    // The old key no longer opens the book; don't leave it behind.
                    self.forget(&book_id, &h.path);
                }
            }
            "remove_protection" => {
                self.forget(&book_id, &h.path);
            }
            _ => {}
        }
        Ok(out)
    }

    /// Runs a lifecycle operation (creating and migrating books) for window `label`.
    pub fn lifecycle(&self, label: &str, name: &str, request: Value) -> Result<Value, ApiError> {
        match name {
            "create_book" => self.create_book(label, parse_request(request)?),
            "migrate_book" => {
                parse_request::<EmptyRequest>(request)?;
                self.migrate_book(label)
            }
            "import_check"
            | "import_items"
            | "import_progress"
            | "cancel_import"
            | "discard_import_source"
            | "import_gnucash" => self.import(label, name, request),
            "cancel_migration" => {
                parse_request::<EmptyRequest>(request)?;
                // The key leaves memory with the pending migration.
                lock(&self.migrations).remove(label).ok_or_else(missing)?;
                to_response(&EmptyResponse {})
            }
            _ => Err(ApiError::unknown_operation()),
        }
    }

    /// Runs an import operation for window `label`; a new book is shown in it, as after
    /// `create_book`.
    fn import(&self, label: &str, name: &str, request: Value) -> Result<Value, ApiError> {
        let call = ImportCall {
            sources: &self.imports,
            library: &self.library,
            pending: self.pending.get(),
            owner: label,
            books_folder: None,
            protection_required: false,
        };
        let (created, remember, report) = match import_lifecycle_call(&call, name, request)? {
            ImportOutcome::Response(v) => return Ok(v),
            ImportOutcome::Imported {
                created,
                remember,
                report,
            } => (created, remember, report),
        };
        let handle = created.handle;
        let described = book_info(&self.library, &handle).and_then(|info| {
            let raw = self.library.raw_key_of(&handle)?;
            Ok((info, raw))
        });
        let (info, raw) = match described {
            Ok(d) => d,
            Err(e) => {
                let _ = self.library.release(handle);
                return Err(e);
            }
        };
        if remember && raw.is_some() {
            self.remember(&handle);
        }
        self.show(label, handle);
        imported_response(
            info,
            created.file_name,
            raw.as_ref().map(RecoveryKeyText::from_raw),
            &report,
        )
    }

    /// Puts `handle` in window `label`, releasing the book it showed before.
    fn show(&self, label: &str, handle: BookHandle) {
        lock(&self.migrations).remove(label);
        // A statement belongs to the book it was opened for.
        self.statements.discard_owner(label);
        let previous = self.windows().insert(label.to_owned(), handle);
        if let Some(old) = previous {
            let _ = self.library.release(old);
        }
    }

    /// Creates a book in the chosen folder and shows it in window `label`
    /// (FEAT-BOOK-CREATE 2).
    fn create_book(&self, label: &str, req: CreateBookRequest) -> Result<Value, ApiError> {
        let folder = req.folder.ok_or_else(|| ApiError::bad_field("folder"))?;
        let name = BookName::parse(&req.name).map_err(|e| ApiError::new(e.code()))?;
        let encryption = match req.protection {
            ProtectionDto::None => NewEncryption::None,
            ProtectionDto::Passphrase { passphrase } => {
                NewEncryption::Passphrase(passphrase.into_passphrase()?)
            }
        };
        let created = self.library.create(
            Path::new(&folder),
            name,
            &req.default_currency,
            encryption,
            Origin::Desktop,
        )?;
        let handle = created.handle;
        let described = book_info(&self.library, &handle).and_then(|info| {
            let raw = self.library.raw_key_of(&handle)?;
            Ok((info, raw))
        });
        let (info, raw) = match described {
            Ok(d) => d,
            Err(e) => {
                let _ = self.library.release(handle);
                return Err(e);
            }
        };
        if req.remember && raw.is_some() {
            self.remember(&handle);
        }
        self.show(label, handle);
        to_response(&CreateBookDto {
            book: info,
            file_name: created.file_name,
            recovery_key: raw.as_ref().map(RecoveryKeyText::from_raw),
        })
    }

    /// Upgrades the book window `label` is waiting on, with the key kept for it.
    fn migrate_book(&self, label: &str) -> Result<Value, ApiError> {
        let pending = lock(&self.migrations).remove(label).ok_or_else(missing)?;
        let outcome = self.library.migrate(
            &pending.path,
            pending.key,
            Origin::Desktop,
            pending.planned_at,
        )?;
        let result = match outcome {
            MigrateOutcome::Done(OpenOutcome::Opened(handle)) => {
                let info = match book_info(&self.library, &handle) {
                    Ok(info) => info,
                    Err(e) => {
                        let _ = self.library.release(handle);
                        return Err(e);
                    }
                };
                if pending.remember {
                    self.remember(&handle);
                }
                self.show(label, handle);
                MigrateResultDto::Opened { book: info }
            }
            // The desktop shows where the backup is (FEAT-BOOK-CREATE 5).
            MigrateOutcome::Failed { backup } => MigrateResultDto::Failed {
                backup: backup.display().to_string(),
            },
            MigrateOutcome::Done(other) => {
                let path = pending.path;
                let planned_at = pending.planned_at;
                MigrateResultDto::Other {
                    result: OpenResultDto::from_outcome(
                        other,
                        || backup_name(&path, planned_at),
                        |h| {
                            // Unreachable: `Opened` is handled above.
                            let _ = self.library.release(h);
                            Err(ApiError::new("api.internal"))
                        },
                    )?,
                }
            }
        };
        to_response(&result)
    }

    /// Removes the book's keychain entries; false if the keychain refused.
    fn forget(&self, book_id: &str, canonical: &Path) -> bool {
        if self.keychain.delete(book_id).is_err()
            || self.keychain.delete(&path_account(canonical)).is_err()
        {
            tracing::warn!(
                code = "keychain.delete_failed",
                "removing a keychain entry failed"
            );
            return false;
        }
        true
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

    /// Remembers the key when the user asked while opening or creating; a failure is
    /// logged, and the book opens anyway.
    fn remember(&self, h: &BookHandle) {
        if self.try_remember(h).is_err() {
            tracing::warn!(code = "keychain.store_failed", "remembering the key failed");
        }
    }

    /// Stores the book's raw key under its id, and the id under its path (NFR-SECURITY
    /// 8.1). An existing entry is replaced.
    fn try_remember(&self, h: &BookHandle) -> Result<(), ApiError> {
        let raw = self
            .library
            .raw_key_of(h)
            .map_err(locked)?
            .ok_or_else(|| ApiError::new("app.not_protected"))?;
        if !self.keychain.available() {
            return Err(ApiError::new("keychain.unavailable"));
        }
        let id = self.library.book_id_of(h).map_err(locked)?.to_string();
        self.keychain
            .set(&id, raw.as_bytes())
            .and_then(|()| self.keychain.set(&path_account(&h.path), id.as_bytes()))
            .map_err(|e| match e {
                crate::keychain::KeyStoreError::Unavailable => {
                    ApiError::new("keychain.unavailable")
                }
                crate::keychain::KeyStoreError::Failed => ApiError::new("keychain.failed"),
            })
    }

    fn open_book(&self, label: &str, req: OpenBookRequest) -> Result<Value, ApiError> {
        let path = PathBuf::from(&req.path);
        let mut remembered_key_failed = false;
        // Kept for a migration the user still has to agree to (plan decision 9).
        let mut retained: Option<BookKey> = None;
        let outcome = match req.key {
            Some(key) => {
                let key = key.into_book_key()?;
                retained = Some(key.duplicate());
                self.library.open(&path, Some(key))?
            }
            None => match self.remembered(&path) {
                None => self.library.open(&path, None)?,
                Some((id, canonical, raw)) => {
                    let outcome = match raw {
                        Some(raw) => {
                            let key = BookKey::Raw(raw);
                            retained = Some(key.duplicate());
                            self.library.open(&path, Some(key))?
                        }
                        None => OpenOutcome::WrongKey,
                    };
                    if let OpenOutcome::WrongKey = outcome {
                        let _ = self.forget(&id, &canonical);
                        remembered_key_failed = true;
                        OpenOutcome::NeedsKey
                    } else {
                        outcome
                    }
                }
            },
        };
        let planned_at = SystemClock.now();
        if let OpenOutcome::NeedsMigration { .. } = outcome {
            self.set_pending_migration(
                label,
                PendingMigration {
                    path: path.clone(),
                    key: retained.take(),
                    planned_at,
                    remember: req.remember,
                },
            );
        }
        drop(retained);
        let backup = || backup_name(&path, planned_at);
        let result = OpenResultDto::from_outcome(outcome, backup, |handle| {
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
            self.show(label, handle);
            Ok(info)
        })?;
        to_response(&DesktopOpenDto {
            result,
            remembered_key_failed,
        })
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The name of the backup a migration planned at `at` writes next to the book.
fn backup_name(path: &Path, at: Timestamp) -> String {
    kuducash_app::files::backup_file_name(path, at, BackupReason::Migration)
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
