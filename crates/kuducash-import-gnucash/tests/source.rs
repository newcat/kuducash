//! Recognising and opening GnuCash files safely (FEAT-IMPORT-GNUCASH 3, 11.1, 11.3).

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use kuducash_app::import::{ForeignFormat, ImportError};
use kuducash_import_gnucash::source::{
    Detected, Limits, MAX_DECOMPRESSED_BYTES, MAX_FILE_BYTES, detect, lock_file_exists,
    open_gnucash_sqlite,
};

fn fixture_v1() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/books/v1.kuducash")
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    enc.write_all(bytes).unwrap();
    enc.finish().unwrap()
}

fn minimal_gnucash_sqlite(path: &Path) {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE versions (table_name TEXT PRIMARY KEY, table_version INTEGER NOT NULL);
         CREATE TABLE gnclock (hostname TEXT, pid INT);
         INSERT INTO versions VALUES ('Gnucash', 5000000);",
    )
    .unwrap();
    // A rollback journal, so the file is complete without sidecars once closed.
    drop(conn);
}

fn detect_err(path: &Path, limits: Limits) -> ImportError {
    match detect(path, limits) {
        Ok(_) => panic!("expected an error"),
        Err(e) => e,
    }
}

#[test]
fn feat_import_gnucash_ac3_not_a_gnucash_book() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        detect_err(&fixture_v1(), Limits::DEFAULT),
        ImportError::NotAGnucashBook
    );

    let plain = dir.path().join("plain.sqlite");
    let conn = rusqlite::Connection::open(&plain).unwrap();
    conn.execute_batch("CREATE TABLE t (x INTEGER);").unwrap();
    drop(conn);
    assert_eq!(
        detect_err(&plain, Limits::DEFAULT),
        ImportError::NotAGnucashBook
    );

    let text = dir.path().join("x.gnucash");
    fs::write(&text, "Just some notes, not a book.\n").unwrap();
    assert_eq!(
        detect_err(&text, Limits::DEFAULT),
        ImportError::NotAGnucashBook
    );

    // Gzip of something that isn't a book is still not a book.
    let gz = dir.path().join("notes.gz");
    fs::write(&gz, gzip(b"<html><body/></html>")).unwrap();
    assert_eq!(
        detect_err(&gz, Limits::DEFAULT),
        ImportError::NotAGnucashBook
    );
}

#[test]
fn xml_and_compressed_xml_are_recognised() {
    let dir = tempfile::tempdir().unwrap();
    let book = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\" ?>\n<!-- saved -->\n<gnc-v2\n xmlns:gnc=\"http://www.gnucash.org/XML/gnc\">\n</gnc-v2>\n";
    let xml = dir.path().join("a.gnucash");
    fs::write(&xml, book).unwrap();
    let (detected, format) = detect(&xml, Limits::DEFAULT).unwrap();
    assert_eq!(format, ForeignFormat::GnucashXml { compressed: false });
    let Detected::Xml(mut r) = detected else {
        panic!("expected XML")
    };
    let mut text = String::new();
    r.read_to_string(&mut text).unwrap();
    assert!(
        text.contains("<gnc-v2"),
        "the reader starts at the file's start"
    );

    let gz = dir.path().join("b.gnucash");
    fs::write(&gz, gzip(book.as_bytes())).unwrap();
    let (_, format) = detect(&gz, Limits::DEFAULT).unwrap();
    assert_eq!(format, ForeignFormat::GnucashXml { compressed: true });

    let db = dir.path().join("c.gnucash");
    minimal_gnucash_sqlite(&db);
    let (detected, format) = detect(&db, Limits::DEFAULT).unwrap();
    assert_eq!(format, ForeignFormat::GnucashSqlite);
    assert!(matches!(detected, Detected::Sqlite(p) if p == db));
}

#[test]
fn feat_import_gnucash_ac27_doctype_refused() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("evil.gnucash");
    fs::write(
        &path,
        format!(
            "<?xml version=\"1.0\"?>\n<!DOCTYPE gnc-v2 [<!ENTITY x SYSTEM \"http://127.0.0.1:{port}/x\">]><gnc-v2>&x;</gnc-v2>"
        ),
    )
    .unwrap();
    assert_eq!(detect_err(&path, Limits::DEFAULT), ImportError::Unreadable);
    std::thread::sleep(Duration::from_millis(50));
    assert!(
        listener.accept().is_err(),
        "nothing may be fetched while reading the file"
    );
}

#[test]
fn feat_import_gnucash_ac27_decompression_limit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bomb.gnucash");
    let mut content = b"<?xml version=\"1.0\"?>\n<gnc-v2>".to_vec();
    content.extend(std::iter::repeat_n(b' ', 1 << 20));
    content.extend(b"</gnc-v2>");
    fs::write(&path, gzip(&content)).unwrap();
    let limits = Limits {
        file: u64::MAX,
        decompressed: 64 * 1024,
    };
    let (detected, _) = detect(&path, limits).unwrap();
    let Detected::Xml(mut r) = detected else {
        panic!("expected XML")
    };
    let mut sink = Vec::new();
    let err = r.read_to_end(&mut sink).unwrap_err();
    assert_eq!(ImportError::from_io(&err), ImportError::TooLarge);
    assert!(
        sink.len() <= 64 * 1024 + 8 * 1024,
        "read {} bytes past the limit",
        sink.len()
    );
}

#[test]
fn file_larger_than_the_limit_is_too_large() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.gnucash");
    fs::write(&path, vec![b' '; 2048]).unwrap();
    let limits = Limits {
        file: 1024,
        decompressed: u64::MAX,
    };
    assert_eq!(detect_err(&path, limits), ImportError::TooLarge);
}

#[test]
fn feat_import_gnucash_ac27_limits_are_the_spec_values() {
    assert_eq!(MAX_FILE_BYTES, 512 << 20);
    assert_eq!(MAX_DECOMPRESSED_BYTES, 2 << 30);
    assert_eq!(Limits::DEFAULT.file, MAX_FILE_BYTES);
    assert_eq!(Limits::DEFAULT.decompressed, MAX_DECOMPRESSED_BYTES);
}

#[test]
fn feat_import_gnucash_ac23_sqlite_opened_without_sidecars() {
    let src = tempfile::tempdir().unwrap();
    let built = src.path().join("built.gnucash");
    minimal_gnucash_sqlite(&built);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.gnucash");
    fs::copy(&built, &path).unwrap();
    let before = fs::read(&path).unwrap();
    let mtime = fs::metadata(&path).unwrap().modified().unwrap();

    let (detected, _) = detect(&path, Limits::DEFAULT).unwrap();
    drop(detected);
    let conn = open_gnucash_sqlite(&path).unwrap();
    let n: i64 = conn
        .query_row("SELECT count(*) FROM versions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    drop(conn);

    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), mtime);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn lock_file_next_to_the_book_is_seen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Household.gnucash");
    fs::write(&path, "<gnc-v2/>").unwrap();
    assert!(!lock_file_exists(&path));
    fs::write(dir.path().join("Household.gnucash.LCK"), "").unwrap();
    assert!(lock_file_exists(&path));
}
