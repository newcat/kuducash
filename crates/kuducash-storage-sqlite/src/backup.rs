//! Backups before risky operations, and their retention (DOM-BOOK rules 18 and 19).

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use kuducash_domain::ids::BookId;
use rusqlite::{Connection, OpenFlags};

use crate::key::{RawKey, key_pragma};
use crate::schema::APPLICATION_ID;
use crate::sql::queries;
use crate::{BackupReason, Clock, StorageError};

/// How many backups per reason KuduCash keeps (DOM-BOOK rule 19).
const KEEP_PER_REASON: usize = 2;

fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

fn stem_of(path: &Path) -> Result<&str, StorageError> {
    path.file_stem()
        .and_then(|s| s.to_str())
        .ok_or(StorageError::InvalidInput)
}

/// Copies the book's file to `<stem>.backup-<YYYYMMDD-HHMMSS>-<reason>.kuducash` next to it,
/// then removes older backups of the same reason beyond the newest two. `conn` is the
/// book's connection: it holds the exclusive lock, so nothing writes during the copy, and
/// the WAL is checkpointed first, so the file is complete. The copy has the same
/// encryption, salt, key and `book_id`.
pub(crate) fn write_backup(
    conn: &Connection,
    book_path: &Path,
    book_id: BookId,
    key: Option<&RawKey>,
    reason: BackupReason,
    clock: &dyn Clock,
) -> Result<PathBuf, StorageError> {
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    let folder = folder_of(book_path);
    stem_of(book_path)?;
    let name = kuducash_app::files::backup_file_name(book_path, clock.now(), reason);
    let target = folder.join(name);
    if fs::symlink_metadata(&target).is_ok() {
        return Err(StorageError::AlreadyExists { path: target });
    }
    // 0600 on unix (NFR-SECURITY 10), removed again if anything fails.
    let mut temp = tempfile::Builder::new()
        .prefix(".kuducash-backup-")
        .suffix(".tmp")
        .tempfile_in(folder)?;
    io::copy(&mut File::open(book_path)?, temp.as_file_mut())?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(&target).map_err(|e| {
        if e.error.kind() == io::ErrorKind::AlreadyExists {
            StorageError::AlreadyExists {
                path: target.clone(),
            }
        } else {
            StorageError::Io(e.error)
        }
    })?;
    // The new backup always stays, even if its name sorts older (a clock set back);
    // of the others, only the newest ones up to the limit are kept.
    for old in kuducash_backups(book_path, book_id, key, Some(reason))?
        .into_iter()
        .filter(|p| *p != target)
        .skip(KEEP_PER_REASON - 1)
    {
        fs::remove_file(old)?;
    }
    Ok(target)
}

/// The timestamp and reason in a backup file name of this book, if it is one.
fn parse_backup_name<'a>(name: &'a str, stem: &str) -> Option<(&'a str, BackupReason)> {
    let rest = name.strip_prefix(stem)?.strip_prefix(".backup-")?;
    let rest = rest.strip_suffix(".kuducash")?;
    let (stamp, reason) = (rest.get(..15)?, rest.get(15..)?);
    let bytes = stamp.as_bytes();
    let stamp_ok = bytes[8] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 8 || b.is_ascii_digit());
    let reason = BackupReason::from_text(reason.strip_prefix('-')?)?;
    stamp_ok.then_some((stamp, reason))
}

/// The path as text without the verbatim prefix that `fs::canonicalize` adds on Windows
/// (`\\?\C:\x` is `C:\x`, `\\?\UNC\srv\share` is `\\srv\share`): a file URI cannot carry it.
fn plain_path_text(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        text.into_owned()
    }
}

/// A URI that opens a closed file read-only and immutable: no locks, and no `-wal` or
/// `-shm` files are created next to it.
fn immutable_uri(path: &Path) -> String {
    let mut encoded = String::new();
    for c in plain_path_text(path).chars() {
        match c {
            '%' => encoded.push_str("%25"),
            '?' => encoded.push_str("%3f"),
            '#' => encoded.push_str("%23"),
            '\\' => encoded.push('/'),
            c => encoded.push(c),
        }
    }
    // A share path (`//srv/share`) needs an empty host first, or `srv` would read as one.
    let host = if encoded.starts_with("//") { "//" } else { "" };
    format!("file:{host}{encoded}?immutable=1")
}

/// Whether `path` is a copy of the book `book_id`, i.e. a backup KuduCash wrote.
fn is_own_backup(path: &Path, book_id: BookId, key: Option<&RawKey>) -> bool {
    let check = || -> Result<bool, StorageError> {
        let conn = Connection::open_with_flags(
            immutable_uri(path),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )?;
        match key {
            Some(key) => conn.execute_batch(&key_pragma(key, None))?,
            None => {
                let id: i32 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
                if id != APPLICATION_ID {
                    return Ok(false);
                }
            }
        }
        let stored: String = conn.query_row(queries::SELECT_BOOK_ID, [], |r| r.get(0))?;
        Ok(stored == book_id.to_string())
    };
    check().unwrap_or(false)
}

/// The backups KuduCash wrote for this book, newest first; `reason` narrows them. Files
/// that only look like backups are never included, so they are never deleted.
pub(crate) fn kuducash_backups(
    book_path: &Path,
    book_id: BookId,
    key: Option<&RawKey>,
    reason: Option<BackupReason>,
) -> Result<Vec<PathBuf>, StorageError> {
    let stem = stem_of(book_path)?;
    let mut found = Vec::new();
    for entry in fs::read_dir(folder_of(book_path))? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some((stamp, found_reason)) = parse_backup_name(name, stem) else {
            continue;
        };
        if reason.is_some_and(|r| r != found_reason) {
            continue;
        }
        let stamp = stamp.to_owned();
        if is_own_backup(&path, book_id, key) {
            found.push((stamp, path));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(found.into_iter().map(|(_, p)| p).collect())
}

#[cfg(test)]
mod tests {
    use super::immutable_uri;
    use std::path::Path;

    #[test]
    fn a_unix_path_becomes_a_file_uri() {
        assert_eq!(
            immutable_uri(Path::new("/tmp/a b/Book%1#?.kuducash")),
            "file:/tmp/a b/Book%251%23%3f.kuducash?immutable=1"
        );
    }

    // On Windows `fs::canonicalize` returns `\\?\C:\…`: the prefix must not reach the URI,
    // where `//?` would read as a host name SQLite refuses.
    #[test]
    fn a_verbatim_windows_drive_path_loses_its_prefix() {
        assert_eq!(
            immutable_uri(Path::new(r"\\?\C:\Users\me\Book.kuducash")),
            "file:C:/Users/me/Book.kuducash?immutable=1"
        );
        assert_eq!(
            immutable_uri(Path::new(r"C:\Users\me\Book.kuducash")),
            "file:C:/Users/me/Book.kuducash?immutable=1"
        );
    }

    #[test]
    fn a_windows_share_path_keeps_an_empty_host() {
        let want = "file:////srv/share/Book.kuducash?immutable=1";
        assert_eq!(
            immutable_uri(Path::new(r"\\?\UNC\srv\share\Book.kuducash")),
            want
        );
        assert_eq!(immutable_uri(Path::new(r"\\srv\share\Book.kuducash")), want);
    }
}
