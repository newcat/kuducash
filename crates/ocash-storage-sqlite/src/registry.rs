//! Books open in this process (DOM-BOOK rule 13): a second window gets the book that is
//! already open instead of `InUse`.

use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use crate::StorageError;
use crate::book::{Book, OpenOutcome, open_book};
use crate::connection;
use crate::key::BookKey;

/// The process's open books, keyed by canonical path.
#[derive(Default)]
pub struct BookRegistry {
    open: Mutex<HashMap<PathBuf, Weak<Book>>>,
}

impl BookRegistry {
    /// Returns the book already open in this process, or opens it.
    ///
    /// An already open **encrypted** book is handed out only with its key: without one
    /// the result is `NeedsKey`, with a wrong one `WrongKey`. In web mode one process
    /// serves every session, so anything else would let a session skip unlocking.
    pub fn open(
        &self,
        path: &Path,
        key: Option<BookKey>,
    ) -> Result<OpenOutcome<Arc<Book>>, StorageError> {
        let canonical = match fs::canonicalize(path) {
            Ok(p) => p,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(OpenOutcome::NotFound),
            Err(e) => return Err(e.into()),
        };
        // Held while opening, so two threads can't open the same file twice.
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(book) = open.get(&canonical).and_then(Weak::upgrade) {
            let Some(held) = book.raw_key() else {
                return Ok(OpenOutcome::Opened(book));
            };
            let Some(key) = key else {
                return Ok(OpenOutcome::NeedsKey);
            };
            let Some(salt) = connection::read_header(&canonical)? else {
                return Ok(OpenOutcome::WrongKey);
            };
            return Ok(if crate::key::into_raw(key, &salt).matches(held) {
                OpenOutcome::Opened(book)
            } else {
                OpenOutcome::WrongKey
            });
        }
        let outcome = open_book(&canonical, key)?.map(Arc::new);
        if let OpenOutcome::Opened(book) = &outcome {
            open.retain(|_, weak| weak.strong_count() > 0);
            open.insert(canonical, Arc::downgrade(book));
        }
        Ok(outcome)
    }

    /// Gives back one reference. The last one closes the book cleanly.
    pub fn close(&self, book: Arc<Book>) -> Result<(), StorageError> {
        let path = book.path().to_owned();
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        match Arc::into_inner(book) {
            Some(book) => {
                open.remove(&path);
                book.close()
            }
            None => Ok(()),
        }
    }
}
