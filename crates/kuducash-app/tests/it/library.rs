//! The library of open books (DOM-BOOK rules 13, 21 and 22) over the `BookFiles` port.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};
use std::time::Duration;

use kuducash_app::history::EntityRef;
use kuducash_app::library::{Library, resolve_in_folder};
use kuducash_app::ports::FileKind;
use kuducash_app::secret::{BookKey, Passphrase, RawKey};
use kuducash_app::{AppError, Origin, RandomIds, SystemClock};
use kuducash_domain::book::BookName;
use kuducash_storage_sqlite::{Encryption, NewBook, OpenOutcome, SqliteBookFiles, create_book};
use tempfile::TempDir;

type Lib = Library<SqliteBookFiles>;

fn library() -> Lib {
    Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds))
}

/// Creates a book in `dir` and returns its path and, for an encrypted one, its raw key.
fn make_book(dir: &Path, file: &str, passphrase: Option<&str>) -> (PathBuf, Option<RawKey>) {
    let path = dir.join(file);
    let book = create_book(
        NewBook {
            path: &path,
            name: None,
            default_currency: "EUR",
            encryption: match passphrase {
                Some(p) => Encryption::Passphrase(Passphrase::new(p).unwrap()),
                None => Encryption::None,
            },
            origin: Origin::Desktop,
        },
        &SystemClock,
    )
    .unwrap();
    let key = book.raw_key().map(|k| RawKey::from_bytes(*k.as_bytes()));
    book.close().unwrap();
    (path, key)
}

fn raw(key: &RawKey) -> Option<BookKey> {
    Some(BookKey::Raw(RawKey::from_bytes(*key.as_bytes())))
}

fn opened<T: std::fmt::Debug>(o: OpenOutcome<T>) -> T {
    match o {
        OpenOutcome::Opened(h) => h,
        other => panic!("expected Opened, got {other:?}"),
    }
}

fn rename(lib: &Lib, h: &kuducash_app::library::BookHandle, name: &str) {
    lib.with_session(h, |s| {
        s.rename_book(Origin::Web, BookName::parse(name).unwrap())
    })
    .unwrap()
    .unwrap();
}

fn name_of(lib: &Lib, h: &kuducash_app::library::BookHandle) -> String {
    lib.with_session(h, |s| {
        s.store()
            .read(|r| r.meta())
            .unwrap()
            .name
            .as_str()
            .to_owned()
    })
    .unwrap()
}

#[test]
fn dom_book_ac17_second_open_returns_the_same_book() {
    let dir = TempDir::new().unwrap();
    let (path, _) = make_book(dir.path(), "a.kuducash", None);
    let lib = library();
    let h1 = opened(lib.open(&path, None).unwrap());
    let h2 = opened(lib.open(&path, None).unwrap());
    rename(&lib, &h1, "Renamed");
    lib.with_session(&h2, |s| s.undo(Origin::Web))
        .unwrap()
        .unwrap();
    assert_eq!(name_of(&lib, &h1), "a");
}

#[test]
fn open_encrypted_book_again_needs_its_key() {
    let dir = TempDir::new().unwrap();
    let (path, key) = make_book(dir.path(), "e.kuducash", Some("x"));
    let (_, other) = make_book(dir.path(), "f.kuducash", Some("y"));
    let key = key.unwrap();
    let lib = library();
    let _h1 = opened(lib.open(&path, raw(&key)).unwrap());
    assert!(matches!(
        lib.open(&path, None).unwrap(),
        OpenOutcome::NeedsKey
    ));
    assert!(matches!(
        lib.open(&path, raw(other.as_ref().unwrap())).unwrap(),
        OpenOutcome::WrongKey
    ));
    opened(lib.open(&path, raw(&key)).unwrap());
}

#[test]
fn last_release_closes_cleanly_and_drops_the_key() {
    let dir = TempDir::new().unwrap();
    let (path, key) = make_book(dir.path(), "e.kuducash", Some("x"));
    let (_, other) = make_book(dir.path(), "f.kuducash", Some("y"));
    let key = key.unwrap();
    let lib = library();
    let h1 = opened(lib.open(&path, raw(&key)).unwrap());
    let h2 = opened(lib.open(&path, raw(&key)).unwrap());
    lib.release(h1).unwrap();
    assert!(lib.is_open(&path));
    lib.release(h2).unwrap();
    assert!(!lib.is_open(&path));
    assert!(
        !dir.path().join("e.kuducash-wal").exists(),
        "closed cleanly"
    );
    // Not a stale open book: a wrong key is checked against the file again.
    assert!(matches!(
        lib.open(&path, raw(other.as_ref().unwrap())).unwrap(),
        OpenOutcome::WrongKey
    ));
}

#[test]
fn close_all_waits_for_a_call_in_flight() {
    let dir = TempDir::new().unwrap();
    let (path, _) = make_book(dir.path(), "a.kuducash", None);
    let lib = Arc::new(library());
    let h1 = opened(lib.open(&path, None).unwrap());
    let h2 = opened(lib.open(&path, None).unwrap());
    let barrier = Arc::new(Barrier::new(2));
    let worker = {
        let (lib, barrier) = (lib.clone(), barrier.clone());
        std::thread::spawn(move || {
            lib.with_session(&h1, |s| {
                barrier.wait();
                std::thread::sleep(Duration::from_millis(100));
                s.rename_book(Origin::Web, BookName::parse("During").unwrap())
            })
        })
    };
    barrier.wait();
    lib.close_all(&path).unwrap();
    assert!(
        worker.join().unwrap().unwrap().is_ok(),
        "the command committed"
    );
    assert!(matches!(
        lib.with_session(&h2, |_| ()),
        Err(AppError::BookClosed)
    ));
    assert!(!lib.is_open(&path));
    assert!(
        !dir.path().join("a.kuducash-wal").exists(),
        "closed cleanly"
    );
    let h3 = opened(lib.open(&path, None).unwrap());
    assert_eq!(name_of(&lib, &h3), "During");
}

#[test]
fn close_every_closes_all_books_cleanly() {
    let dir = TempDir::new().unwrap();
    let (a, _) = make_book(dir.path(), "a.kuducash", None);
    let (b, key) = make_book(dir.path(), "b.kuducash", Some("x"));
    let lib = library();
    let ha = opened(lib.open(&a, None).unwrap());
    let _ha2 = opened(lib.open(&a, None).unwrap());
    let _hb = opened(lib.open(&b, raw(key.as_ref().unwrap())).unwrap());
    rename(&lib, &ha, "Before stop");
    lib.close_every().unwrap();
    assert!(!lib.is_open(&a) && !lib.is_open(&b));
    assert!(matches!(
        lib.with_session(&ha, |_| ()),
        Err(AppError::BookClosed)
    ));
    for wal in ["a.kuducash-wal", "b.kuducash-wal"] {
        assert!(!dir.path().join(wal).exists(), "{wal}: closed cleanly");
    }
    let ha3 = opened(lib.open(&a, None).unwrap());
    assert_eq!(name_of(&lib, &ha3), "Before stop");
    lib.close_every().unwrap();
    lib.close_every().unwrap();
}

#[test]
fn dom_book_ac16_list_folder_marks_encrypted_and_plain() {
    let dir = TempDir::new().unwrap();
    make_book(dir.path(), "a.kuducash", Some("x"));
    make_book(dir.path(), "b.kuducash", None);
    std::fs::write(dir.path().join("notes.txt"), "hello").unwrap();
    // Another application's SQLite file.
    let mut other = std::fs::read(dir.path().join("b.kuducash")).unwrap();
    other[68..72].copy_from_slice(&[0, 0, 0, 1]);
    std::fs::write(dir.path().join("c.kuducash"), other).unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    make_book(&dir.path().join("sub"), "d.kuducash", None);
    std::fs::create_dir(dir.path().join("dir.kuducash")).unwrap();

    let lib = library();
    let listed: Vec<(String, FileKind)> = lib
        .list_folder(dir.path())
        .unwrap()
        .into_iter()
        .map(|e| (e.file_name, e.kind))
        .collect();
    assert_eq!(
        listed,
        vec![
            ("a.kuducash".to_owned(), FileKind::Encrypted),
            ("b.kuducash".to_owned(), FileKind::Plain),
            ("c.kuducash".to_owned(), FileKind::NotAKuduCashBook),
        ]
    );
    for f in ["a.kuducash", "b.kuducash", "c.kuducash"] {
        assert!(!lib.is_open(&dir.path().join(f)));
    }
}

#[test]
fn resolve_in_folder_rejects_escapes() {
    let outer = TempDir::new().unwrap();
    let dir = outer.path().join("books");
    std::fs::create_dir(&dir).unwrap();
    make_book(outer.path(), "outside.kuducash", None);
    make_book(&dir, "inside.kuducash", None);
    for bad in [
        "../outside.kuducash",
        "sub/x.kuducash",
        "/etc/x.kuducash",
        "x.kuducash\0",
        "x.txt",
        "..",
        "",
        ".kuducash",
        "sub\\x.kuducash",
    ] {
        assert!(
            matches!(resolve_in_folder(&dir, bad), Err(AppError::BadFileName)),
            "{bad:?}"
        );
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(
            outer.path().join("outside.kuducash"),
            dir.join("link.kuducash"),
        )
        .unwrap();
        assert!(matches!(
            resolve_in_folder(&dir, "link.kuducash"),
            Err(AppError::BadFileName)
        ));
    }
    let good = resolve_in_folder(&dir, "inside.kuducash").unwrap();
    assert_eq!(good, dir.canonicalize().unwrap().join("inside.kuducash"));
    // A file that doesn't exist yet still resolves (opening reports NotFound).
    assert!(resolve_in_folder(&dir, "new.kuducash").is_ok());
}

#[test]
fn history_for_pages_by_seq() {
    let dir = TempDir::new().unwrap();
    let (path, _) = make_book(dir.path(), "a.kuducash", None);
    let lib = library();
    let h = opened(lib.open(&path, None).unwrap());
    for n in ["One", "Two", "Three"] {
        rename(&lib, &h, n);
    }
    let all = lib
        .with_session(&h, |s| s.history_for(&EntityRef::BookMeta, None, 500))
        .unwrap()
        .unwrap();
    assert!(all.len() >= 3);
    let newest = lib
        .with_session(&h, |s| s.history_for(&EntityRef::BookMeta, None, 2))
        .unwrap()
        .unwrap();
    assert_eq!(newest.len(), 2);
    assert_eq!(
        newest[1].seq,
        all[all.len() - 1].seq,
        "oldest first, newest last"
    );
    let older = lib
        .with_session(&h, |s| {
            s.history_for(&EntityRef::BookMeta, Some(newest[0].seq), 500)
        })
        .unwrap()
        .unwrap();
    assert_eq!(older.len(), all.len() - 2);
    assert!(matches!(
        lib.with_session(&h, |s| s.history_for(&EntityRef::BookMeta, None, 501))
            .unwrap(),
        Err(AppError::PageSize)
    ));
}
