//! The books open in this process (DOM-BOOK rules 13 and 21). Each open book has one
//! `BookSession`, so every window, browser tab and web session on it shares one history
//! (DOM-HISTORY rule 12). Callers hold `BookHandle`s; the last one released closes the
//! book cleanly, which drops its key.

use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use kuducash_domain::account::Account;
use kuducash_domain::book::BookName;
use kuducash_domain::ids::{AccountId, BookId, CommodityId, PriceId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::{Price, transaction_prices};
use rust_decimal::Decimal;

use jiff::Timestamp;

use crate::files::{book_file_stem, free_book_path};
use crate::history::{EntryDetails, HistoryKind, NewEntry, Summary};
use crate::import::write::ListContext;
use crate::import::{
    ImportDone, ImportJob, ImportMismatch, ImportPhase, ImportWrite, ImportedBook, PendingImports,
};
use crate::open::OpenOutcome;
use crate::ports::{BookFiles, BookStore, FileKind, StoreRead};
use crate::price_run::PriceEnv;
use crate::rewrite::{RewriteDone, RewriteJob, RewriteKind, RewritePhase};
use crate::secret::{BookKey, NewEncryption, Passphrase, RawKey};
use crate::session::BookSession;
use crate::{AppError, Clock, IdSource, Origin, summary};

/// A caller's claim on an open book. It carries no key; it stays valid until it is
/// released or the book is closed for everyone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookHandle {
    pub path: PathBuf,
    generation: u64,
}

/// A book just created by `Library::create`, already open.
#[derive(Debug)]
pub struct CreatedBook {
    pub handle: BookHandle,
    pub file_name: String,
}

/// A `.kuducash` file in a books folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookFileEntry {
    pub file_name: String,
    pub kind: FileKind,
}

/// The result of `migrate`: the book opened (or why not), or the migration failed and
/// left the book unchanged, with the backup it wrote first (DOM-BOOK rule 17).
#[derive(Debug)]
pub enum MigrateOutcome<B> {
    Done(OpenOutcome<B>),
    Failed { backup: PathBuf },
}

struct Entry<S: BookStore> {
    /// `None` while a rewrite swaps the file; callers wait on `Library::swapped`.
    session: Option<Arc<BookSession<S>>>,
    generation: u64,
    handles: usize,
}

/// The process's open books, keyed by canonical path.
pub struct Library<F: BookFiles> {
    files: F,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdSource>,
    open: Mutex<HashMap<PathBuf, Entry<F::Store>>>,
    /// One lock per path, held while that book is being opened, so two callers can't open
    /// the same file twice. Other books, and calls on open books, aren't blocked.
    opening: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
    /// Signalled when a rewrite has put a session back into `open`.
    swapped: Condvar,
    /// The rewrite running on each book, if any (FEAT-BOOK-ENCRYPTION 7).
    jobs: Mutex<HashMap<PathBuf, Arc<RewriteJob>>>,
    next_generation: AtomicU64,
    /// Handed to every session this library opens.
    price_env: Option<Arc<PriceEnv>>,
}

/// How long a rewrite waits between checks for calls still in flight.
const SWAP_POLL: Duration = Duration::from_millis(5);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<F: BookFiles> Library<F> {
    pub fn new(files: F, clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>) -> Library<F> {
        Library {
            files,
            clock,
            ids,
            open: Mutex::new(HashMap::new()),
            opening: Mutex::new(HashMap::new()),
            swapped: Condvar::new(),
            jobs: Mutex::new(HashMap::new()),
            next_generation: AtomicU64::new(1),
            price_env: None,
        }
    }

    /// The library whose sessions use `env` for price providers.
    #[must_use]
    pub fn with_price_env(mut self, env: Arc<PriceEnv>) -> Library<F> {
        self.price_env = Some(env);
        self
    }

    fn new_session(&self, store: F::Store) -> BookSession<F::Store> {
        let session = BookSession::new(store, self.clock.clone(), self.ids.clone());
        match &self.price_env {
            Some(env) => session.with_price_env(env.clone()),
            None => session,
        }
    }

    /// Opens the book at `path`, or hands out another handle on it if it is already open
    /// (DOM-BOOK rule 13). An open encrypted book is handed out only with its key.
    pub fn open(
        &self,
        path: &Path,
        key: Option<BookKey>,
    ) -> Result<OpenOutcome<BookHandle>, AppError> {
        let canonical = match fs::canonicalize(path) {
            Ok(p) => p,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(OpenOutcome::NotFound),
            Err(_) => return Err(AppError::Store { code: "storage.io" }),
        };
        let path_lock = lock(&self.opening)
            .entry(canonical.clone())
            .or_default()
            .clone();
        let _opening = lock(&path_lock);

        let existing = self.live_session(&canonical, None);
        if let Some((session, generation)) = existing {
            if self.files.raw_key(session.store()).is_some() {
                let Some(key) = key else {
                    return Ok(OpenOutcome::NeedsKey);
                };
                // Derivation can take a second; no other lock is held meanwhile.
                if !self.files.key_matches(session.store(), key)? {
                    return Ok(OpenOutcome::WrongKey);
                }
            }
            drop(session);
            let mut open = lock(&self.open);
            // Only an opener can remove the entry, and we hold the path's opening lock.
            let entry = open.get_mut(&canonical).ok_or(AppError::BookClosed)?;
            entry.handles += 1;
            return Ok(OpenOutcome::Opened(BookHandle {
                path: canonical,
                generation,
            }));
        }

        Ok(self
            .files
            .open(&canonical, key)?
            .map(|store| self.insert_new(canonical, store)))
    }

    /// Registers a book just opened or created, with one handle.
    fn insert_new(&self, path: PathBuf, store: F::Store) -> BookHandle {
        let generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
        let session = self.new_session(store);
        lock(&self.open).insert(
            path.clone(),
            Entry {
                session: Some(Arc::new(session)),
                generation,
                handles: 1,
            },
        );
        BookHandle { path, generation }
    }

    /// The open book's session and generation, waiting while a rewrite swaps it. With a
    /// generation, only a session of that generation counts.
    fn live_session(
        &self,
        path: &Path,
        generation: Option<u64>,
    ) -> Option<(Arc<BookSession<F::Store>>, u64)> {
        let mut open = lock(&self.open);
        loop {
            let entry = open
                .get(path)
                .filter(|e| generation.is_none_or(|g| g == e.generation))?;
            if let Some(session) = &entry.session {
                return Some((session.clone(), entry.generation));
            }
            open = self
                .swapped
                .wait(open)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Creates a book called `name` in `folder` (FEAT-BOOK-CREATE 2, DOM-BOOK rules 8–10)
    /// and opens it. The file name comes from the book name; an existing file is never
    /// touched, the new one gets the next free number.
    pub fn create(
        &self,
        folder: &Path,
        name: BookName,
        default_currency: &str,
        encryption: NewEncryption,
        origin: Origin,
    ) -> Result<CreatedBook, AppError> {
        if !folder.is_dir() {
            return Err(AppError::Store {
                code: "storage.folder_not_writable",
            });
        }
        let folder = fs::canonicalize(folder).map_err(|_| AppError::Store {
            code: "storage.folder_not_writable",
        })?;
        let stem = book_file_stem(name.as_str());
        let path = free_book_path(&folder, &stem);
        // A creator racing for the same name loses with `storage.already_exists`: the
        // passphrase was moved into the attempt, and creation never overwrites.
        let store = self
            .files
            .create(&path, name, default_currency, encryption, origin)?;
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        Ok(CreatedBook {
            handle: self.insert_new(path, store),
            file_name,
        })
    }

    fn session(&self, h: &BookHandle) -> Result<Arc<BookSession<F::Store>>, AppError> {
        self.live_session(&h.path, Some(h.generation))
            .map(|(s, _)| s)
            .ok_or(AppError::BookClosed)
    }

    /// Runs `f` on the handle's book. The book can't be closed while `f` runs.
    pub fn with_session<T>(
        &self,
        h: &BookHandle,
        f: impl FnOnce(&BookSession<F::Store>) -> T,
    ) -> Result<T, AppError> {
        let session = self.session(h)?;
        Ok(f(&session))
    }

    /// Gives back a handle. The last one closes the book cleanly.
    pub fn release(&self, h: BookHandle) -> Result<(), AppError> {
        let removed = {
            let mut open = lock(&self.open);
            match open.get_mut(&h.path) {
                Some(e) if e.generation == h.generation => {
                    e.handles = e.handles.saturating_sub(1);
                    if e.handles == 0 {
                        open.remove(&h.path)
                    } else {
                        None
                    }
                }
                // Already closed for everyone.
                _ => None,
            }
        };
        match removed {
            Some(entry) => self.close_entry(entry),
            None => Ok(()),
        }
    }

    /// Closes the book for every handle on it (lock everywhere, desktop Lock book).
    pub fn close_all(&self, path: &Path) -> Result<(), AppError> {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let removed = lock(&self.open).remove(&canonical);
        match removed {
            Some(entry) => self.close_entry(entry),
            None => Ok(()),
        }
    }

    /// Closes every open book for every handle, as when the process stops (DOM-BOOK rule
    /// 23). Each book waits for its calls in flight. A book that fails to close doesn't
    /// keep the others open; the first error is returned.
    pub fn close_every(&self) -> Result<(), AppError> {
        let entries: Vec<_> = lock(&self.open).drain().map(|(_, e)| e).collect();
        let mut result = Ok(());
        for entry in entries {
            let closed = self.close_entry(entry);
            if result.is_ok() {
                result = closed;
            }
        }
        result
    }

    /// Waits until calls in flight have returned (they hold clones of the session), then
    /// closes the book.
    fn close_entry(&self, entry: Entry<F::Store>) -> Result<(), AppError> {
        // During a swap the rewrite holds the book; it closes it when it finds the entry gone.
        match entry.session {
            Some(session) => self
                .files
                .close(self.cancel_runs_until_idle(session).into_store()),
            None => Ok(()),
        }
    }

    /// Like `unwrap_when_idle`, but first ends the book's price runs, running or waiting,
    /// with no result (DOM-PRICE-PROVIDER 4.4). A run that registers while the book
    /// waits to close is cancelled on the next round, so none keeps it open.
    fn cancel_runs_until_idle(
        &self,
        mut session: Arc<BookSession<F::Store>>,
    ) -> BookSession<F::Store> {
        let runs = self.price_env.as_ref().map(|env| &env.runs);
        let book = runs.and_then(|_| self.files.book_id(session.store()).ok());
        loop {
            if let (Some(runs), Some(book)) = (runs, book) {
                runs.cancel_book(book);
            }
            match Arc::try_unwrap(session) {
                Ok(s) => return s,
                Err(shared) => {
                    session = shared;
                    std::thread::sleep(SWAP_POLL);
                }
            }
        }
    }

    /// A copy of the book's raw key, for the OS keychain only (NFR-SECURITY 8.1).
    pub fn raw_key_of(&self, h: &BookHandle) -> Result<Option<RawKey>, AppError> {
        self.with_session(h, |s| {
            self.files
                .raw_key(s.store())
                .map(|k| RawKey::from_bytes(*k.as_bytes()))
        })
    }

    pub fn book_id_of(&self, h: &BookHandle) -> Result<BookId, AppError> {
        self.with_session(h, |s| self.files.book_id(s.store()))?
    }

    /// Whether the book at `path` is open in this process.
    #[must_use]
    pub fn is_open(&self, path: &Path) -> bool {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        lock(&self.open).contains_key(&canonical)
    }

    /// The `.kuducash` files directly in `folder`, by file name, without opening any of them
    /// (DOM-BOOK rule 22).
    pub fn list_folder(&self, folder: &Path) -> Result<Vec<BookFileEntry>, AppError> {
        let io = |_| AppError::Store { code: "storage.io" };
        let mut books = Vec::new();
        for entry in fs::read_dir(folder).map_err(io)? {
            let entry = entry.map_err(io)?;
            if !entry.file_type().map_err(io)?.is_file() {
                continue;
            }
            let Ok(file_name) = entry.file_name().into_string() else {
                continue;
            };
            if !is_book_file_name(&file_name) {
                continue;
            }
            if let Some(kind) = self.files.probe(&entry.path())? {
                books.push(BookFileEntry { file_name, kind });
            }
        }
        books.sort_by(|a, b| a.file_name.cmp(&b.file_name));
        Ok(books)
    }
}

/// What a rewrite needs once its checks have passed.
struct Plan {
    target: NewEncryption,
    /// Backups to delete after a successful Protect (FEAT-BOOK-ENCRYPTION 3).
    delete: Vec<PathBuf>,
    command: &'static str,
    summary: &'static str,
}

impl<F: BookFiles> Library<F> {
    /// Fails with `app.wrong_key` unless `key` opens the handle's book.
    pub fn verify_key(&self, h: &BookHandle, key: BookKey) -> Result<(), AppError> {
        let session = self.session(h)?;
        if self.files.raw_key(session.store()).is_none() {
            return Err(AppError::NotProtected);
        }
        // Derivation can take a second; no library lock is held meanwhile.
        if self.files.key_matches(session.store(), key)? {
            Ok(())
        } else {
            Err(AppError::WrongKey)
        }
    }

    /// The book's recovery key, after its passphrase was entered again; recorded as an
    /// audit entry (FEAT-BOOK-ENCRYPTION 6, ADR 0011). Only the passphrase is accepted:
    /// a recovery key typed into the passphrase field is a wrong key.
    pub fn recovery_key(
        &self,
        h: &BookHandle,
        passphrase: Passphrase,
        origin: Origin,
    ) -> Result<RawKey, AppError> {
        self.verify_key(h, BookKey::Passphrase(passphrase))?;
        let session = self.session(h)?;
        session.record_audit(
            origin,
            "show_recovery_key",
            Summary::new(summary::SHOW_RECOVERY_KEY),
        )?;
        self.files
            .raw_key(session.store())
            .map(|k| RawKey::from_bytes(*k.as_bytes()))
            .ok_or(AppError::NotProtected)
    }

    /// How many unprotected backups KuduCash wrote for this book; 0 for a protected book.
    pub fn unprotected_backups(&self, h: &BookHandle) -> Result<u32, AppError> {
        let session = self.session(h)?;
        if self.files.raw_key(session.store()).is_some() {
            return Ok(0);
        }
        let n = self.files.own_backups(session.store())?.len();
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// The phase of the rewrite running on the handle's book, if any.
    pub fn rewrite_progress(&self, h: &BookHandle) -> Result<Option<RewritePhase>, AppError> {
        self.session(h)?;
        Ok(lock(&self.jobs).get(&h.path).map(|j| j.phase()))
    }

    /// Asks the running rewrite to stop. Fine when none runs; refused once it replaces
    /// the file (FEAT-BOOK-ENCRYPTION 7.2).
    pub fn cancel_rewrite(&self, h: &BookHandle) -> Result<(), AppError> {
        self.session(h)?;
        let job = lock(&self.jobs).get(&h.path).cloned();
        match job {
            Some(job) => job.cancel(),
            None => Ok(()),
        }
    }

    /// Protects the book, changes its passphrase or removes protection by writing a new
    /// file and replacing the old one (FEAT-BOOK-ENCRYPTION 7.1). Meanwhile the book can
    /// be read but not changed. On any failure the original book stays open, unchanged.
    pub fn rewrite(
        &self,
        h: &BookHandle,
        kind: RewriteKind,
        origin: Origin,
    ) -> Result<RewriteDone, AppError> {
        let session = self.session(h)?;
        let plan = self.check_rewrite(&session, kind)?;
        let job = Arc::new(RewriteJob::default());
        {
            let mut jobs = lock(&self.jobs);
            if jobs.contains_key(&h.path) {
                return Err(AppError::BookBusy);
            }
            jobs.insert(h.path.clone(), job.clone());
        }
        session.set_read_only(true);
        let result = self.export_checked(&session, &h.path, &plan, &job);
        drop(session);
        let result = result.and_then(|temp| {
            job.set_phase(RewritePhase::Replacing)
                .inspect_err(|_| {
                    let _ = self.files.delete_files(std::slice::from_ref(&temp));
                })
                .and_then(|()| self.swap(h, &temp, plan.target))
        });
        lock(&self.jobs).remove(&h.path);
        let session = match result {
            Ok(session) => session,
            Err(e) => {
                if let Ok(s) = self.session(h) {
                    s.set_read_only(false);
                }
                return Err(e);
            }
        };
        session.record_audit(origin, plan.command, Summary::new(plan.summary))?;
        if !plan.delete.is_empty() {
            self.files.delete_files(&plan.delete)?;
        }
        Ok(RewriteDone {
            recovery_key: self
                .files
                .raw_key(session.store())
                .map(|k| RawKey::from_bytes(*k.as_bytes())),
        })
    }

    /// Step 1: the book's state and the current key.
    fn check_rewrite(
        &self,
        session: &BookSession<F::Store>,
        kind: RewriteKind,
    ) -> Result<Plan, AppError> {
        let encrypted = self.files.raw_key(session.store()).is_some();
        let check_current = |current: BookKey| {
            if !encrypted {
                return Err(AppError::NotProtected);
            }
            if self.files.key_matches(session.store(), current)? {
                Ok(())
            } else {
                Err(AppError::WrongKey)
            }
        };
        match kind {
            RewriteKind::Protect {
                passphrase,
                delete_backups,
            } => {
                if encrypted {
                    return Err(AppError::AlreadyProtected);
                }
                // Listed now: once encrypted, the plain backups no longer count as the book's.
                let delete = if delete_backups {
                    self.files.own_backups(session.store())?
                } else {
                    Vec::new()
                };
                Ok(Plan {
                    target: NewEncryption::Passphrase(passphrase),
                    delete,
                    command: "protect_book",
                    summary: summary::PROTECT_BOOK,
                })
            }
            RewriteKind::ChangePassphrase {
                current,
                passphrase,
            } => {
                check_current(current)?;
                Ok(Plan {
                    target: NewEncryption::Passphrase(passphrase),
                    delete: Vec::new(),
                    command: "change_passphrase",
                    summary: summary::CHANGE_PASSPHRASE,
                })
            }
            RewriteKind::RemoveProtection { current } => {
                check_current(current)?;
                Ok(Plan {
                    target: NewEncryption::None,
                    delete: Vec::new(),
                    command: "remove_protection",
                    summary: summary::REMOVE_PROTECTION,
                })
            }
        }
    }

    /// Steps 3–4: enough free space (the book's size plus 10 %), then the verified copy.
    fn export_checked(
        &self,
        session: &BookSession<F::Store>,
        book_path: &Path,
        plan: &Plan,
        job: &RewriteJob,
    ) -> Result<PathBuf, AppError> {
        let size = self.files.file_size(session.store())?;
        let folder = book_path.parent().unwrap_or(Path::new("."));
        let needed = size.saturating_add(size / 10);
        let free = self.files.free_space(folder)?;
        if free < needed {
            return Err(AppError::NotEnoughSpace {
                missing: needed - free,
            });
        }
        job.set_phase(RewritePhase::Writing)?;
        self.files
            .export_to(session.store(), &plan.target, job.flag())
    }

    /// Step 5: waits for calls in flight, replaces the file and puts a new session under
    /// the same generation, so every handle keeps working. Callers wait meanwhile.
    fn swap(
        &self,
        h: &BookHandle,
        temp: &Path,
        target: NewEncryption,
    ) -> Result<Arc<BookSession<F::Store>>, AppError> {
        let taken = {
            let mut open = lock(&self.open);
            match open.get_mut(&h.path) {
                Some(e) if e.generation == h.generation => e.session.take(),
                _ => None,
            }
        };
        let Some(session) = taken else {
            let _ = self.files.delete_files(&[temp.to_owned()]);
            return Err(AppError::BookClosed);
        };
        let store = unwrap_when_idle(session).into_store();
        let key = match target {
            NewEncryption::Passphrase(p) => Some(BookKey::Passphrase(p)),
            NewEncryption::None => None,
        };
        let (store, error) = match self.files.replace(store, temp, key) {
            Ok(store) => (Some(store), None),
            Err((back, e)) => (back, Some(e)),
        };
        let session = store.map(|s| {
            let session = self.new_session(s);
            if error.is_some() {
                // The original came back read-only; `rewrite` turns that off.
                session.set_read_only(true);
            }
            Arc::new(session)
        });
        let leftover = {
            let mut open = lock(&self.open);
            let leftover = match (open.get_mut(&h.path), session.clone()) {
                (Some(e), Some(s)) if e.generation == h.generation => {
                    e.session = Some(s);
                    None
                }
                // Released by everyone meanwhile, or the book couldn't be opened again.
                (Some(e), None) if e.generation == h.generation => {
                    open.remove(&h.path);
                    None
                }
                (_, s) => s,
            };
            self.swapped.notify_all();
            leftover
        };
        if let Some(s) = leftover {
            self.files.close(unwrap_when_idle(s).into_store())?;
            return Err(error.unwrap_or(AppError::BookClosed));
        }
        match (error, session) {
            (None, Some(s)) => Ok(s),
            (Some(e), _) => Err(e),
            (None, None) => Err(AppError::BookClosed),
        }
    }

    /// Upgrades an older book after the user agreed (DOM-BOOK rule 17) and opens it.
    pub fn migrate(
        &self,
        path: &Path,
        key: Option<BookKey>,
        origin: Origin,
        planned_at: Timestamp,
    ) -> Result<MigrateOutcome<BookHandle>, AppError> {
        let canonical = match fs::canonicalize(path) {
            Ok(p) => p,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Ok(MigrateOutcome::Done(OpenOutcome::NotFound));
            }
            Err(_) => return Err(AppError::Store { code: "storage.io" }),
        };
        if self.is_open(&canonical) {
            // An open book is current already.
            return self.open(&canonical, key).map(MigrateOutcome::Done);
        }
        let path_lock = lock(&self.opening)
            .entry(canonical.clone())
            .or_default()
            .clone();
        let _opening = lock(&path_lock);
        Ok(
            match self.files.migrate(&canonical, key, origin, planned_at)? {
                MigrateOutcome::Done(outcome) => {
                    MigrateOutcome::Done(outcome.map(|store| self.insert_new(canonical, store)))
                }
                MigrateOutcome::Failed { backup } => MigrateOutcome::Failed { backup },
            },
        )
    }
}

/// Waits until calls in flight have returned (they hold clones), then takes the session.
fn unwrap_when_idle<S: BookStore>(mut session: Arc<BookSession<S>>) -> BookSession<S> {
    loop {
        match Arc::try_unwrap(session) {
            Ok(s) => return s,
            Err(shared) => {
                session = shared;
                std::thread::sleep(SWAP_POLL);
            }
        }
    }
}

/// A single path component that ends in `.kuducash` and has a stem.
fn is_book_file_name(name: &str) -> bool {
    name.len() > ".kuducash".len()
        && name.ends_with(".kuducash")
        && !name.contains(['/', '\\', '\0'])
        && matches!(
            Path::new(name).components().collect::<Vec<_>>().as_slice(),
            [Component::Normal(_)]
        )
}

/// The path of the book file `file_name` in `folder`. Anything that could reach outside
/// the folder (separators, `..`, NUL, a symlink pointing elsewhere) is refused.
pub fn resolve_in_folder(folder: &Path, file_name: &str) -> Result<PathBuf, AppError> {
    if !is_book_file_name(file_name) {
        return Err(AppError::BadFileName);
    }
    let folder = fs::canonicalize(folder).map_err(|_| AppError::Store { code: "storage.io" })?;
    let candidate = folder.join(file_name);
    match fs::canonicalize(&candidate) {
        Ok(real) if real.parent() == Some(folder.as_path()) => Ok(real),
        Ok(_) => Err(AppError::BadFileName),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            // A dangling symlink would also be NotFound; refuse it.
            if fs::symlink_metadata(&candidate).is_ok() {
                Err(AppError::BadFileName)
            } else {
                Ok(candidate)
            }
        }
        Err(_) => Err(AppError::BadFileName),
    }
}

impl<F: BookFiles> Library<F> {
    fn new_id(&self) -> Result<uuid::Uuid, AppError> {
        self.ids.new_uuid(self.clock.now())
    }

    /// Writes a checked foreign book as a new book called `name` in `folder`, proves it
    /// against the file and opens it (FEAT-IMPORT-GNUCASH 12). The default currency is
    /// the imported currency with that code, or a new one. Nothing is left in `folder`
    /// unless the result is `Ok`.
    #[allow(clippy::too_many_arguments)]
    pub fn import_book(
        &self,
        folder: &Path,
        name: BookName,
        default_currency: &str,
        encryption: NewEncryption,
        origin: Origin,
        book: ImportedBook,
        job: &ImportJob,
        pending: &PendingImports,
    ) -> Result<ImportDone, AppError> {
        if !folder.is_dir() {
            return Err(AppError::Store {
                code: "storage.folder_not_writable",
            });
        }
        let folder = fs::canonicalize(folder).map_err(|_| AppError::Store {
            code: "storage.folder_not_writable",
        })?;
        let ImportedBook {
            mut commodities,
            accounts,
            transactions,
            mut prices,
            expected,
            mut report,
        } = book;
        let settings_currency = match commodities
            .iter()
            .find(|c| c.is_currency() && c.symbol() == default_currency)
        {
            Some(c) => c.id(),
            None => {
                let c =
                    Commodity::currency(CommodityId::from_uuid(self.new_id()?), default_currency)?;
                let id = c.id();
                commodities.push(c);
                id
            }
        };
        // Decision 6 of the M8 plan: the prices the transactions imply, as if each had
        // been entered in KuduCash (DOM-PRICE rule 4).
        let ctx = ListContext::new(&commodities, &accounts);
        for t in &transactions {
            for tp in transaction_prices(t, &ctx).map_err(|e| AppError::Price(vec![e]))? {
                prices.push(Price::from_transaction(
                    PriceId::from_uuid(self.new_id()?),
                    t,
                    &tp,
                ));
            }
        }
        drop(ctx);

        report.imported_at = Some(self.clock.now());
        report.balances_checked = Some(accounts.len() as u64);
        let counts = report.counts;
        let audit = NewEntry {
            id: self.new_id()?,
            recorded_at: self.clock.now(),
            kind: HistoryKind::Audit,
            command: "import_gnucash".to_owned(),
            origin: origin.clone(),
            summary: Summary::new(summary::IMPORT_GNUCASH)
                .with(
                    "accounts",
                    (counts.accounts + counts.categories).to_string(),
                )
                .with("transactions", counts.transactions.to_string())
                .with("prices", counts.prices.to_string()),
            target: None,
            details: Some(EntryDetails::ImportReport(report.clone())),
        };
        let write = ImportWrite {
            commodities: &commodities,
            accounts: &accounts,
            transactions: &transactions,
            prices: &prices,
            audit,
        };

        let paths = account_paths(&accounts);
        let account_ids: Vec<AccountId> = accounts.iter().map(|a| a.id).collect();
        let verify = |r: &dyn StoreRead| -> Result<(), AppError> {
            job.set_phase(ImportPhase::CheckingBalances)?;
            job.set_total(expected.balances.len() as u64);
            let balances = r.own_balances_as_of(LAST_DATE)?;
            let mut wrong = Vec::new();
            for (id, want) in &expected.balances {
                let got = balances.get(id).copied().unwrap_or(Decimal::ZERO);
                if got != *want {
                    wrong.push(paths.get(id).cloned().unwrap_or_default());
                }
            }
            job.advance(expected.balances.len() as u64);
            let found = r.transactions_with_splits_in(&account_ids)?.len() as u64;
            if wrong.is_empty() && found == expected.transactions {
                return job.check();
            }
            wrong.sort();
            Err(AppError::ImportMismatch(Box::new(ImportMismatch {
                accounts: wrong,
                transactions: (expected.transactions, found),
            })))
        };

        job.set_phase(ImportPhase::Writing)?;
        let path = free_book_path(&folder, &book_file_stem(name.as_str()));
        let store = self.files.create_imported(
            &path,
            name,
            settings_currency,
            encryption,
            origin,
            &write,
            job,
            pending,
            &verify,
        )?;
        job.set_phase(ImportPhase::Done)?;
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        Ok(ImportDone {
            created: CreatedBook {
                handle: self.insert_new(path, store),
                file_name,
            },
            report,
        })
    }
}

/// The date every balance is taken at: the last post date there is.
const LAST_DATE: jiff::civil::Date = jiff::civil::date(9999, 12, 31);

/// Each account's path of names from the top level down.
fn account_paths(accounts: &[Account]) -> HashMap<AccountId, Vec<String>> {
    let by_id: HashMap<AccountId, &Account> = accounts.iter().map(|a| (a.id, a)).collect();
    accounts
        .iter()
        .map(|a| {
            let mut path = vec![a.name.as_str().to_owned()];
            let mut parent = a.parent;
            // Bounded by the number of accounts, so a cycle can't loop forever.
            for _ in 0..accounts.len() {
                let Some(p) = parent.and_then(|id| by_id.get(&id)) else {
                    break;
                };
                path.push(p.name.as_str().to_owned());
                parent = p.parent;
            }
            path.reverse();
            (a.id, path)
        })
        .collect()
}
