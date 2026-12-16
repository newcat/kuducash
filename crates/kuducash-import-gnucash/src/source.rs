//! Recognising a GnuCash file from its content and opening it safely
//! (FEAT-IMPORT-GNUCASH 3.1, 11.1, 11.3). The file is only ever read.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Cursor, Read};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use kuducash_app::import::{ForeignFormat, ImportError};
use rusqlite::{Connection, OpenFlags};

/// The largest file accepted (FEAT-IMPORT-GNUCASH 11.3).
pub const MAX_FILE_BYTES: u64 = 512 << 20;
/// The most bytes read from a compressed file after decompression.
pub const MAX_DECOMPRESSED_BYTES: u64 = 2 << 30;

/// How many bytes of the start of a file are examined to recognise XML.
const SNIFF_BYTES: usize = 64 * 1024;
const GZIP_MAGIC: &[u8] = &[0x1f, 0x8b];
const SQLITE_MAGIC: &[u8] = b"SQLite format 3\0";

/// The size limits of one import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub file: u64,
    pub decompressed: u64,
}

impl Limits {
    pub const DEFAULT: Limits = Limits {
        file: MAX_FILE_BYTES,
        decompressed: MAX_DECOMPRESSED_BYTES,
    };
}

/// A recognised GnuCash file: an XML stream (decompressed if needed) from its first byte,
/// or the path of an SQLite book.
pub enum Detected {
    Xml(Box<dyn BufRead + Send>),
    Sqlite(PathBuf),
}

/// Recognises the file at `path` by its content, never by its extension.
pub fn detect(path: &Path, limits: Limits) -> Result<(Detected, ForeignFormat), ImportError> {
    let file = File::open(path).map_err(|_| ImportError::Unreadable)?;
    let size = file.metadata().map_err(|_| ImportError::Unreadable)?.len();
    if size > limits.file {
        return Err(ImportError::TooLarge);
    }
    let mut raw = BufReader::new(file);
    let head = raw.fill_buf().map_err(|e| ImportError::from_io(&e))?;
    if head.starts_with(GZIP_MAGIC) {
        let decoded = Limited::new(GzDecoder::new(raw), limits.decompressed);
        let reader = sniff_xml(Box::new(decoded))?;
        return Ok((
            Detected::Xml(reader),
            ForeignFormat::GnucashXml { compressed: true },
        ));
    }
    if head.starts_with(SQLITE_MAGIC) {
        drop(raw);
        let conn = open_gnucash_sqlite(path)?;
        if !has_gnucash_tables(&conn)? {
            return Err(ImportError::NotAGnucashBook);
        }
        return Ok((
            Detected::Sqlite(path.to_owned()),
            ForeignFormat::GnucashSqlite,
        ));
    }
    let reader = sniff_xml(Box::new(raw))?;
    Ok((
        Detected::Xml(reader),
        ForeignFormat::GnucashXml { compressed: false },
    ))
}

/// Opens a GnuCash SQLite book read-only and immutable: no lock, journal or WAL file is
/// created next to it, and no key is set (FEAT-IMPORT-GNUCASH 11.1).
pub fn open_gnucash_sqlite(path: &Path) -> Result<Connection, ImportError> {
    let uri = format!("file:{}?mode=ro&immutable=1", uri_path(path));
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(uri, flags).map_err(|_| ImportError::Unreadable)?;
    conn.execute_batch("PRAGMA query_only = ON;")
        .map_err(|_| ImportError::Unreadable)?;
    Ok(conn)
}

/// Whether GnuCash may still have the XML book at `path` open: its `<file>.LCK` exists
/// (FEAT-IMPORT-GNUCASH 11.2).
#[must_use]
pub fn lock_file_exists(path: &Path) -> bool {
    let mut lock = path.as_os_str().to_owned();
    lock.push(".LCK");
    Path::new(&lock).exists()
}

fn has_gnucash_tables(conn: &Connection) -> Result<bool, ImportError> {
    let n: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' \
             AND name IN ('versions', 'gnclock')",
            [],
            |r| r.get(0),
        )
        .map_err(|_| ImportError::Unreadable)?;
    Ok(n == 2)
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

/// The path percent-encoded for an SQLite URI.
fn uri_path(path: &Path) -> String {
    let text = plain_path_text(path).replace('\\', "/");
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~:".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    // A Windows drive path needs a leading slash in a file URI.
    if !out.starts_with('/') {
        out.insert(0, '/');
    }
    // A share path (`//srv/share`) needs an empty host first, or `srv` would read as one.
    if out.starts_with("//") {
        out.insert_str(0, "//");
    }
    out
}

/// Reads the start of `reader` and accepts it only as XML whose first element is
/// `gnc-v2`. Returns a reader positioned at the start again.
fn sniff_xml(mut reader: Box<dyn Read + Send>) -> Result<Box<dyn BufRead + Send>, ImportError> {
    let mut head = Vec::with_capacity(SNIFF_BYTES);
    (&mut reader)
        .take(SNIFF_BYTES as u64)
        .read_to_end(&mut head)
        .map_err(|e| ImportError::from_io(&e))?;
    match first_element(&head) {
        Prolog::GncV2 => Ok(Box::new(BufReader::new(Cursor::new(head).chain(reader)))),
        Prolog::Doctype => Err(ImportError::Unreadable),
        Prolog::Other => Err(ImportError::NotAGnucashBook),
    }
}

enum Prolog {
    GncV2,
    /// A DTD before a `gnc-v2` element: recognised, but refused (FEAT-IMPORT-GNUCASH 11.3).
    Doctype,
    Other,
}

/// Skips the byte order mark, whitespace, the XML declaration, processing instructions
/// and comments, and looks at what comes first.
fn first_element(bytes: &[u8]) -> Prolog {
    let mut rest = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    loop {
        rest = rest.trim_ascii_start();
        if let Some(after) = rest.strip_prefix(b"<?") {
            let Some(end) = find(after, b"?>") else {
                return Prolog::Other;
            };
            rest = &after[end + 2..];
        } else if let Some(after) = rest.strip_prefix(b"<!--") {
            let Some(end) = find(after, b"-->") else {
                return Prolog::Other;
            };
            rest = &after[end + 3..];
        } else if rest.starts_with(b"<!DOCTYPE") {
            // Whatever follows, a DTD is never processed. It only decides whether the
            // file counts as a GnuCash book that is refused, or as something else.
            return if find(rest, b"<gnc-v2").is_some() {
                Prolog::Doctype
            } else {
                Prolog::Other
            };
        } else if let Some(after) = rest.strip_prefix(b"<") {
            let name_end = after
                .iter()
                .position(|b| b.is_ascii_whitespace() || b"/>".contains(b))
                .unwrap_or(after.len());
            let is_book = &after[..name_end] == b"gnc-v2" && name_end < after.len();
            return if is_book {
                Prolog::GncV2
            } else {
                Prolog::Other
            };
        } else {
            return Prolog::Other;
        }
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// A reader that fails with `TooLarge` instead of yielding more than `limit` bytes.
struct Limited<R> {
    inner: R,
    left: u64,
}

impl<R> Limited<R> {
    fn new(inner: R, limit: u64) -> Limited<R> {
        Limited { inner, left: limit }
    }
}

impl<R: Read> Read for Limited<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        // Ask for one byte more than allowed, so reaching the limit exactly is still fine.
        let want = buf
            .len()
            .min(usize::try_from(self.left.saturating_add(1)).unwrap_or(usize::MAX));
        let n = self.inner.read(&mut buf[..want])?;
        let n64 = n as u64;
        if n64 > self.left {
            return Err(ImportError::TooLarge.into_io());
        }
        self.left -= n64;
        Ok(n)
    }
}

#[cfg(test)]
mod uri_tests {
    use super::uri_path;
    use std::path::Path;

    #[test]
    fn a_unix_path_is_percent_encoded() {
        assert_eq!(
            uri_path(Path::new("/tmp/a b/x?.gnucash")),
            "/tmp/a%20b/x%3F.gnucash"
        );
    }

    // On Windows `fs::canonicalize` returns `\\?\C:\…`: the prefix must not reach the URI,
    // where `//?` would read as a host name SQLite refuses.
    #[test]
    fn a_verbatim_windows_drive_path_loses_its_prefix() {
        assert_eq!(
            uri_path(Path::new(r"\\?\C:\Users\me\b.gnucash")),
            "/C:/Users/me/b.gnucash"
        );
        assert_eq!(
            uri_path(Path::new(r"C:\Users\me\b.gnucash")),
            "/C:/Users/me/b.gnucash"
        );
    }

    #[test]
    fn a_windows_share_path_keeps_an_empty_host() {
        assert_eq!(
            uri_path(Path::new(r"\\?\UNC\srv\share\b.gnucash")),
            "////srv/share/b.gnucash"
        );
        assert_eq!(
            uri_path(Path::new(r"\\srv\share\b.gnucash")),
            "////srv/share/b.gnucash"
        );
    }
}
