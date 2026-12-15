//! Opening a book file and configuring its connection (DOM-DATA-MODEL §6, DOM-BOOK
//! rules 6, 11, 12, 14 and 15).

use std::fs::File;
use std::io::Read;
use std::path::Path;

use rusqlite::config::DbConfig;
use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::StorageError;
use crate::key::{RawKey, key_pragma};
use crate::schema::APPLICATION_ID;
use crate::sql::queries;

/// The first 16 bytes of every unencrypted SQLite file.
pub(crate) const PLAIN_HEADER: &[u8; 16] = b"SQLite format 3\0";

/// The first 16 bytes of a file, or `None` when it is shorter.
pub(crate) fn read_header(path: &Path) -> Result<Option<[u8; 16]>, StorageError> {
    let mut header = [0_u8; 16];
    let mut file = File::open(path)?;
    let mut filled = 0;
    while filled < header.len() {
        let n = file.read(&mut header[filled..])?;
        if n == 0 {
            return Ok(None);
        }
        filled += n;
    }
    Ok(Some(header))
}

/// Opens an existing file without creating one, fails fast on locks, and takes the
/// exclusive lock mode before the first read: that way a second process is refused from
/// the first access on, and WAL never needs a `-shm` file (§6.5). This is the one change
/// to §6's order; the PRAGMA values are the same.
/// An encrypted book is keyed first (§6.1).
pub(crate) fn open_exclusive(
    path: &Path,
    key: Option<&RawKey>,
) -> Result<Connection, StorageError> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(std::time::Duration::ZERO)?;
    // A file may still be refused (TooNew, not a KuduCash book, …); closing must then not
    // checkpoint a leftover WAL into it. Re-enabled once the book is opened.
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    if let Some(key) = key {
        conn.execute_batch(&key_pragma(key, None))?;
    }
    conn.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    Ok(conn)
}

/// What the first read of a file found.
pub(crate) struct Probe {
    pub application_id: i32,
    pub user_version: u32,
    pub has_book_meta: bool,
}

/// How the first read went.
pub(crate) enum ProbeResult {
    Read(Probe),
    /// Another process holds the lock.
    Locked,
    /// The bytes aren't a database (or not with this key).
    NotADatabase,
}

/// Reads `application_id`, `user_version` and whether `book_meta` exists. Writes nothing.
pub(crate) fn probe(conn: &Connection) -> Result<ProbeResult, StorageError> {
    let read = || -> rusqlite::Result<Probe> {
        let application_id = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
        let user_version = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let tables: i64 = conn.query_row(queries::COUNT_BOOK_META_TABLE, [], |r| r.get(0))?;
        Ok(Probe {
            application_id,
            user_version,
            has_book_meta: tables == 1,
        })
    };
    match read() {
        Ok(p) => Ok(ProbeResult::Read(p)),
        Err(e) => match e.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Ok(ProbeResult::Locked),
            Some(ErrorCode::NotADatabase) => Ok(ProbeResult::NotADatabase),
            _ => Err(e.into()),
        },
    }
}

/// Whether the probed file is a KuduCash book at all (DOM-BOOK rule 6).
pub(crate) fn is_kuducash(probe: &Probe) -> bool {
    probe.application_id == APPLICATION_ID
}

/// The remaining settings of §6, applied once the file is known to be a book this build
/// can open.
pub(crate) fn configure(conn: &Connection) -> Result<(), StorageError> {
    conn.pragma_update(None, "foreign_keys", true)?;
    let mode: String = conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        return Err(StorageError::WrongState);
    }
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "secure_delete", true)?;
    Ok(())
}

/// Whether an error means another process holds the book.
pub(crate) fn is_locked(error: &StorageError) -> bool {
    matches!(
        error,
        StorageError::Sqlite(e) if matches!(
            e.sqlite_error_code(),
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
        )
    )
}
