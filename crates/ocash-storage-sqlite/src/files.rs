//! `SqliteBookFiles`: the `BookFiles` port over SQLite book files.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;

use ocash_app::open::OpenOutcome;
use ocash_app::ports::{BookFiles, FileKind};
use ocash_app::secret::NewEncryption;
use ocash_app::secret::{BookKey, RawKey};
use ocash_app::{AppError, Origin, SystemClock};
use ocash_domain::book::BookName;
use ocash_domain::ids::BookId;

use crate::StorageError;
use crate::book::{Book, Encryption, NewBook, create_book, open_book};
use crate::connection::PLAIN_HEADER;
use crate::schema::APPLICATION_ID;

/// Opens and closes SQLite book files for the application's `Library`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SqliteBookFiles;

impl BookFiles for SqliteBookFiles {
    type Store = Book;

    fn open(&self, path: &Path, key: Option<BookKey>) -> Result<OpenOutcome<Book>, AppError> {
        Ok(open_book(path, key)?)
    }

    fn key_matches(&self, store: &Book, key: BookKey) -> Result<bool, AppError> {
        Ok(store.key_matches(key)?)
    }

    fn raw_key<'a>(&self, store: &'a Book) -> Option<&'a RawKey> {
        store.raw_key()
    }

    fn book_id(&self, store: &Book) -> Result<BookId, AppError> {
        Ok(store.book_id()?)
    }

    fn close(&self, store: Book) -> Result<(), AppError> {
        Ok(store.close()?)
    }

    fn create(
        &self,
        path: &Path,
        name: BookName,
        default_currency: &str,
        encryption: NewEncryption,
        origin: Origin,
    ) -> Result<Book, AppError> {
        let encryption = match encryption {
            NewEncryption::None => Encryption::None,
            NewEncryption::Passphrase(p) => Encryption::Passphrase(p),
        };
        let new = NewBook {
            path,
            name: Some(name),
            default_currency,
            encryption,
            origin,
        };
        create_book(new, &SystemClock).map_err(|e| match e {
            StorageError::Io(io)
                if matches!(
                    io.kind(),
                    ErrorKind::NotFound
                        | ErrorKind::PermissionDenied
                        | ErrorKind::ReadOnlyFilesystem
                ) =>
            {
                AppError::Store {
                    code: "storage.folder_not_writable",
                }
            }
            other => AppError::from(other),
        })
    }

    /// Reads only the header: a plain SQLite file carries its `application_id` at byte 68
    /// (big-endian); anything else is taken for an encrypted book.
    fn probe(&self, path: &Path) -> Result<Option<FileKind>, AppError> {
        let io = |e: std::io::Error| AppError::from(crate::StorageError::Io(e));
        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(io(e)),
        };
        let mut header = Vec::with_capacity(72);
        file.by_ref()
            .take(72)
            .read_to_end(&mut header)
            .map_err(io)?;
        if !header.starts_with(PLAIN_HEADER) {
            return Ok(Some(FileKind::Encrypted));
        }
        let id = header
            .get(68..72)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map(i32::from_be_bytes);
        Ok(Some(if id == Some(APPLICATION_ID) {
            FileKind::Plain
        } else {
            FileKind::NotAnOcashBook
        }))
    }
}
