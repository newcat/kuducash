//! Rewriting a book file safely (FEAT-BOOK-ENCRYPTION 7, NFR-SECURITY 10): the open
//! connection exports a copy with the target encryption into a temporary file next to
//! the book, the copy is verified, and only then renamed over the book.

use std::fs;
use std::path::{Path, PathBuf};

use kuducash_app::rewrite::CancelFlag;
use kuducash_app::secret::{BookKey, NewEncryption, RawKey};
use rusqlite::{Connection, OpenFlags, params};
use zeroize::Zeroizing;

use crate::StorageError;
use crate::book::{Book, OpenOutcome, open_book};
use crate::key::{derive_raw_key, key_pragma};
use crate::schema::APPLICATION_ID;
use crate::sql::queries;

/// How many SQLite steps run between checks of the cancel flag.
const CANCEL_CHECK_STEPS: i32 = 1000;

fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// `x'<key><salt>'` for a new encrypted file, or the empty key for a plain one.
fn target_keying(
    target: &NewEncryption,
) -> Result<(Zeroizing<String>, Option<RawKey>), StorageError> {
    match target {
        NewEncryption::None => Ok((Zeroizing::new(String::new()), None)),
        NewEncryption::Passphrase(passphrase) => {
            let mut salt = [0_u8; 16];
            getrandom::fill(&mut salt).map_err(|e| StorageError::Io(std::io::Error::other(e)))?;
            let raw = derive_raw_key(passphrase, &salt);
            // key_pragma gives `PRAGMA key = "x'…'";`; ATTACH takes the quoted value only.
            let pragma = key_pragma(&raw, Some(&salt));
            let start = pragma.find("x'").ok_or(StorageError::WrongState)?;
            let end = pragma.rfind('\'').ok_or(StorageError::WrongState)?;
            let value = Zeroizing::new(pragma[start..=end].to_owned());
            Ok((value, Some(raw)))
        }
    }
}

/// The row count of every table of the connection's main database, by name.
fn row_counts(conn: &Connection) -> Result<Vec<(String, i64)>, StorageError> {
    let mut stmt = conn.prepare(queries::LIST_TABLES)?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    names
        .into_iter()
        .map(|name| {
            let n: i64 = conn.query_row(&queries::count_rows(&name), [], |r| r.get(0))?;
            Ok((name, n))
        })
        .collect()
}

/// Copies the book into the attached database `rewrite` and stamps the file's version,
/// application id and clean-close flag. Returns the book's row counts.
fn export_into(
    conn: &mut Connection,
    temp: &Path,
    key: &str,
    cancel: &CancelFlag,
) -> Result<Vec<(String, i64)>, StorageError> {
    let flag = cancel.clone();
    conn.progress_handler(CANCEL_CHECK_STEPS, Some(move || flag.is_cancelled()))?;
    let temp_text = temp.to_str().ok_or(StorageError::InvalidInput)?;
    conn.execute(
        "ATTACH DATABASE ?1 AS rewrite KEY ?2",
        params![temp_text, key],
    )?;
    let copied = (|| -> Result<Vec<(String, i64)>, StorageError> {
        conn.query_row(queries::REWRITE_EXPORT, [], |_| Ok(()))?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        conn.execute_batch(&format!(
            "PRAGMA rewrite.user_version = {version}; PRAGMA rewrite.application_id = {APPLICATION_ID};"
        ))?;
        conn.execute(queries::REWRITE_MARK_CLEAN, [])?;
        row_counts(conn)
    })();
    let detached = conn.execute("DETACH DATABASE rewrite", []);
    conn.progress_handler(0, None::<fn() -> bool>)?;
    let counts = copied?;
    detached?;
    Ok(counts)
}

/// Opens the copy with the target key and checks it against the book's row counts.
fn verify(
    temp: &Path,
    raw: Option<&RawKey>,
    expected: &[(String, i64)],
) -> Result<(), StorageError> {
    let check = || -> Result<bool, StorageError> {
        let conn = Connection::open_with_flags(temp, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        if let Some(raw) = raw {
            conn.execute_batch(&key_pragma(raw, None))?;
        }
        let integrity: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        Ok(integrity == "ok" && row_counts(&conn)? == expected)
    };
    match check() {
        Ok(true) => Ok(()),
        _ => Err(StorageError::RewriteVerifyFailed),
    }
}

/// Exports and verifies; `before_verify` lets tests damage the copy.
pub(crate) fn export(
    book: &Book,
    target: &NewEncryption,
    cancel: &CancelFlag,
    before_verify: impl FnOnce(&Path),
) -> Result<PathBuf, StorageError> {
    if cancel.is_cancelled() {
        return Err(StorageError::RewriteCancelled);
    }
    let path = book.path();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or(StorageError::InvalidInput)?;
    // 0600 on unix (NFR-SECURITY 10.2); removed on drop unless kept below.
    let temp = tempfile::Builder::new()
        .prefix(&format!("{stem}.rewrite-"))
        .suffix(".tmp")
        .rand_bytes(8)
        .tempfile_in(folder_of(path))?
        .into_temp_path();
    let (key, raw) = target_keying(target)?;
    let counts = book
        .with_connection(|conn| export_into(conn, &temp, &key, cancel))
        .map_err(|e| {
            if cancel.is_cancelled() {
                StorageError::RewriteCancelled
            } else {
                e
            }
        })?;
    if cancel.is_cancelled() {
        return Err(StorageError::RewriteCancelled);
    }
    before_verify(&temp);
    verify(&temp, raw.as_ref(), &counts)?;
    // SQLite may have left a rollback journal of the attached file behind.
    let _ = fs::remove_file(format!("{}-journal", temp.display()));
    temp.keep().map_err(|e| StorageError::Io(e.error))
}

/// Closes the book, renames `temp` over it and opens the result with `key`. If the
/// rename fails, the original is opened again with its own key and handed back.
#[expect(
    clippy::result_large_err,
    reason = "the original book comes back with the error, so it stays open"
)]
pub(crate) fn replace(
    book: Book,
    temp: &Path,
    key: Option<BookKey>,
) -> Result<Book, (Option<Book>, StorageError)> {
    let path = book.path().to_owned();
    let old_key = book.raw_key().map(|k| RawKey::from_bytes(*k.as_bytes()));
    if let Err(e) = book.close() {
        return Err(reopen(&path, old_key, e));
    }
    if let Err(e) = fs::rename(temp, &path) {
        let _ = fs::remove_file(temp);
        return Err(reopen(&path, old_key, StorageError::Io(e)));
    }
    match open_book(&path, key) {
        Ok(OpenOutcome::Opened(b)) => Ok(b),
        Ok(_) => Err((None, StorageError::WrongState)),
        Err(e) => Err((None, e)),
    }
}

/// Opens the original book again after a failed replace, so it stays usable.
fn reopen(path: &Path, key: Option<RawKey>, e: StorageError) -> (Option<Book>, StorageError) {
    let back = match open_book(path, key.map(BookKey::Raw)) {
        Ok(OpenOutcome::Opened(b)) => Some(b),
        _ => None,
    };
    (back, e)
}

/// Bytes available to the user on the file system holding `folder`.
pub(crate) fn free_space(folder: &Path) -> Result<u64, StorageError> {
    Ok(fs4::available_space(folder)?)
}

/// The size of the book's file plus its write-ahead log.
pub(crate) fn file_size(book: &Book) -> Result<u64, StorageError> {
    let main = fs::metadata(book.path())?.len();
    let wal = fs::metadata(format!("{}-wal", book.path().display()))
        .map(|m| m.len())
        .unwrap_or(0);
    Ok(main + wal)
}
