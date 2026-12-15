//! `SqliteBookFiles`: the `BookFiles` port over SQLite book files.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use kuducash_app::import::{ImportJob, ImportWrite, PendingImports};
use kuducash_app::library::MigrateOutcome;
use kuducash_app::open::OpenOutcome;
use kuducash_app::ports::{BookFiles, FileKind, StoreRead};
use kuducash_app::rewrite::CancelFlag;
use kuducash_app::secret::NewEncryption;
use kuducash_app::secret::{BookKey, RawKey};
use kuducash_app::{AppError, Clock, Origin, RandomIds, SystemClock};
use kuducash_domain::book::BookName;
use kuducash_domain::ids::{BookId, CommodityId};

use crate::book::{Book, Encryption, NewBook, create_book, open_book};
use crate::connection::PLAIN_HEADER;
use crate::schema::APPLICATION_ID;
use crate::{StorageError, rewrite};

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

    fn create_imported(
        &self,
        path: &Path,
        name: BookName,
        settings_currency: CommodityId,
        encryption: NewEncryption,
        origin: Origin,
        book: &ImportWrite<'_>,
        job: &ImportJob,
        pending: &PendingImports,
        verify: &dyn Fn(&dyn StoreRead) -> Result<(), AppError>,
    ) -> Result<Book, AppError> {
        let encryption = match encryption {
            NewEncryption::None => Encryption::None,
            NewEncryption::Passphrase(p) => Encryption::Passphrase(p),
        };
        crate::import::create_imported(
            path,
            name,
            settings_currency,
            encryption,
            &origin,
            book,
            job,
            pending,
            verify,
            &SystemClock,
            &RandomIds,
        )
        .map_err(|e| match e {
            AppError::Store { code: "storage.io" } if !path.parent().is_some_and(Path::is_dir) => {
                AppError::Store {
                    code: "storage.folder_not_writable",
                }
            }
            other => other,
        })
    }

    fn export_to(
        &self,
        store: &Book,
        target: &NewEncryption,
        cancel: &CancelFlag,
    ) -> Result<PathBuf, AppError> {
        Ok(rewrite::export(store, target, cancel, |_| ())?)
    }

    fn replace(
        &self,
        store: Book,
        temp: &Path,
        key: Option<BookKey>,
    ) -> Result<Book, (Option<Book>, AppError)> {
        rewrite::replace(store, temp, key).map_err(|(b, e)| (b, AppError::from(e)))
    }

    fn free_space(&self, folder: &Path) -> Result<u64, AppError> {
        Ok(rewrite::free_space(folder)?)
    }

    fn file_size(&self, store: &Book) -> Result<u64, AppError> {
        Ok(rewrite::file_size(store)?)
    }

    fn own_backups(&self, store: &Book) -> Result<Vec<PathBuf>, AppError> {
        Ok(store.own_backups()?)
    }

    fn migrate(
        &self,
        path: &Path,
        key: Option<BookKey>,
        origin: Origin,
        planned_at: Timestamp,
    ) -> Result<MigrateOutcome<Book>, AppError> {
        match crate::migrate_book(path, key, &PlannedAt(planned_at), origin) {
            Ok(outcome) => Ok(MigrateOutcome::Done(outcome)),
            Err(StorageError::MigrationFailed { backup }) => Ok(MigrateOutcome::Failed { backup }),
            Err(e) => Err(e.into()),
        }
    }

    fn delete_files(&self, paths: &[PathBuf]) -> Result<(), AppError> {
        for p in paths {
            std::fs::remove_file(p).map_err(|e| AppError::from(StorageError::Io(e)))?;
        }
        Ok(())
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
            FileKind::NotAKuduCashBook
        }))
    }
}

/// The clock of a migration: the backup is stamped with the time the user was shown.
struct PlannedAt(Timestamp);

impl Clock for PlannedAt {
    fn now(&self) -> Timestamp {
        self.0
    }
}
