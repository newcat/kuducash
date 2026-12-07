//! The books open in this process (DOM-BOOK rules 13 and 21). Each open book has one
//! `BookSession`, so every window, browser tab and web session on it shares one history
//! (DOM-HISTORY rule 12). Callers hold `BookHandle`s; the last one released closes the
//! book cleanly, which drops its key.

use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ocash_domain::book::BookName;
use ocash_domain::ids::BookId;

use crate::files::{book_file_stem, free_book_path};
use crate::open::OpenOutcome;
use crate::ports::{BookFiles, FileKind};
use crate::secret::{BookKey, NewEncryption, RawKey};
use crate::session::BookSession;
use crate::{AppError, Clock, IdSource, Origin};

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

/// A `.ocash` file in a books folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookFileEntry {
    pub file_name: String,
    pub kind: FileKind,
}

struct Entry<S: crate::ports::BookStore> {
    session: Arc<BookSession<S>>,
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
    next_generation: AtomicU64,
}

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
            next_generation: AtomicU64::new(1),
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

        let existing = lock(&self.open)
            .get(&canonical)
            .map(|e| (e.session.clone(), e.generation));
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

        Ok(self.files.open(&canonical, key)?.map(|store| {
            let generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
            let session = BookSession::new(store, self.clock.clone(), self.ids.clone());
            lock(&self.open).insert(
                canonical.clone(),
                Entry {
                    session: Arc::new(session),
                    generation,
                    handles: 1,
                },
            );
            BookHandle {
                path: canonical,
                generation,
            }
        }))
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
        let generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
        let session = BookSession::new(store, self.clock.clone(), self.ids.clone());
        lock(&self.open).insert(
            path.clone(),
            Entry {
                session: Arc::new(session),
                generation,
                handles: 1,
            },
        );
        Ok(CreatedBook {
            handle: BookHandle { path, generation },
            file_name,
        })
    }

    fn session(&self, h: &BookHandle) -> Result<Arc<BookSession<F::Store>>, AppError> {
        lock(&self.open)
            .get(&h.path)
            .filter(|e| e.generation == h.generation)
            .map(|e| e.session.clone())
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

    /// Waits until calls in flight have returned (they hold clones of the session), then
    /// closes the book.
    fn close_entry(&self, entry: Entry<F::Store>) -> Result<(), AppError> {
        let mut session = entry.session;
        loop {
            match Arc::try_unwrap(session) {
                Ok(s) => return self.files.close(s.into_store()),
                Err(shared) => {
                    session = shared;
                    std::thread::sleep(Duration::from_millis(10));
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

    /// The `.ocash` files directly in `folder`, by file name, without opening any of them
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

/// A single path component that ends in `.ocash` and has a stem.
fn is_book_file_name(name: &str) -> bool {
    name.len() > ".ocash".len()
        && name.ends_with(".ocash")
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
