//! Writing an imported book (FEAT-IMPORT-GNUCASH 12.2): one SQL transaction in a
//! temporary file listed in the pending-imports journal, opened and verified before it
//! is renamed into place.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

use kuducash_app::import::{ImportJob, ImportWrite, PendingImports};
use kuducash_app::ports::BookStore;
use kuducash_app::ports::StoreRead;
use kuducash_app::{AppError, Clock, IdSource, Origin};
use kuducash_domain::book::{BookName, BookSettings};
use kuducash_domain::ids::CommodityId;
use rusqlite::Connection;

use crate::book::{Book, Build, Encryption, build_book, insert_settings, open_book};
use crate::history::{self};
use crate::history_json::Scales;
use crate::key::{BookKey, RawKey};
use crate::{OpenOutcome, StorageError, repo};

/// Rows between progress reports and cancellation checks.
const CHUNK: u64 = 1000;

/// Creates the file `p` for the owner only (NFR-SECURITY 10).
fn create_private(p: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(p)
}

/// Counts rows, reporting progress and stopping on cancellation every `CHUNK` rows.
struct Rows<'a> {
    job: &'a ImportJob,
    since: u64,
}

impl Rows<'_> {
    fn add(&mut self, n: u64) -> Result<(), AppError> {
        self.since += n;
        if self.since >= CHUNK {
            self.flush()?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), AppError> {
        self.job.advance(self.since);
        self.since = 0;
        self.job.check()
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn create_imported(
    path: &Path,
    name: BookName,
    settings_currency: CommodityId,
    encryption: Encryption,
    origin: &Origin,
    book: &ImportWrite<'_>,
    job: &ImportJob,
    pending: &PendingImports,
    verify: &dyn Fn(&dyn StoreRead) -> Result<(), AppError>,
    clock: &dyn Clock,
    ids: &dyn IdSource,
) -> Result<Book, AppError> {
    if std::fs::symlink_metadata(path).is_ok() {
        return Err(StorageError::AlreadyExists {
            path: path.to_owned(),
        }
        .into());
    }
    let folder = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    // Listed before it exists, so a crash at any point leaves it in the journal.
    let temp = tempfile::Builder::new()
        .prefix(".kuducash-import-")
        .suffix(".tmp")
        .make_in(folder, |p| {
            pending.begin(p)?;
            create_private(p).inspect_err(|_| {
                let _ = pending.end(p);
            })
        })
        .map_err(StorageError::from)?
        .into_temp_path();
    let listed = temp.to_path_buf();
    job.set_total(book.rows());
    let result = write(
        Build {
            path,
            temp,
            name,
            encryption,
            origin,
            clock,
            ids,
        },
        settings_currency,
        book,
        job,
        verify,
    );
    // The temporary file is renamed or removed by now.
    let unlisted = pending.end(&listed).map_err(StorageError::from);
    let book = result?;
    unlisted?;
    Ok(book)
}

fn write(
    build: Build<'_>,
    settings_currency: CommodityId,
    book: &ImportWrite<'_>,
    job: &ImportJob,
    verify: &dyn Fn(&dyn StoreRead) -> Result<(), AppError>,
) -> Result<Book, AppError> {
    let rows = std::cell::RefCell::new(Rows { job, since: 0 });
    build_book(
        build,
        |conn: &Connection| -> Result<(), AppError> {
            for c in book.commodities {
                repo::commodity::insert(conn, c)?;
                rows.borrow_mut().add(1)?;
            }
            insert_settings(conn, &BookSettings::new(settings_currency))?;
            Ok(())
        },
        |conn: &Connection| -> Result<(), AppError> {
            let writer = crate::book::writer(conn);
            let mut rows = rows.borrow_mut();
            for a in book.accounts {
                writer.insert_account(a)?;
                rows.add(1)?;
            }
            for t in book.transactions {
                writer.insert_transaction(t)?;
                rows.add(1 + t.splits.len() as u64)?;
            }
            for p in book.prices {
                writer.insert_price(p)?;
                rows.add(1)?;
            }
            history::append(conn, &book.audit, &[], &Scales::default())?;
            rows.flush()
        },
        |temp: &Path, key: Option<&RawKey>| -> Result<(), AppError> {
            let key = key.map(|k| BookKey::Raw(RawKey::from_bytes(*k.as_bytes())));
            let opened = match open_book(temp, key)? {
                OpenOutcome::Opened(b) => b,
                _ => return Err(StorageError::WrongState.into()),
            };
            let checked = BookStore::read(&opened, |r| verify(r));
            opened.close()?;
            checked?;
            job.check()
        },
    )
}
