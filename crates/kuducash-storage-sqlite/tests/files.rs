//! `SqliteBookFiles`, storage's implementation of the `BookFiles` port.

use kuducash_app::Origin;
use kuducash_app::ports::{BookFiles, FileKind};
use kuducash_app::secret::{BookKey, Passphrase, RawKey};
use kuducash_storage_sqlite::{
    Encryption, NewBook, OpenOutcome, SqliteBookFiles, SystemClock, create_book,
};

#[test]
fn probe_open_key_check_and_close() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("e.kuducash");
    let book = create_book(
        NewBook {
            path: &path,
            name: None,
            default_currency: "EUR",
            encryption: Encryption::Passphrase(Passphrase::new("pw").unwrap()),
            origin: Origin::Desktop,
        },
        &SystemClock,
    )
    .unwrap();
    let key = RawKey::from_bytes(*book.raw_key().unwrap().as_bytes());
    let id = book.book_id().unwrap();
    book.close().unwrap();

    let files = SqliteBookFiles;
    assert_eq!(files.probe(&path).unwrap(), Some(FileKind::Encrypted));
    assert_eq!(
        files.probe(&dir.path().join("none.kuducash")).unwrap(),
        None
    );
    let OpenOutcome::Opened(store) = files
        .open(
            &path,
            Some(BookKey::Raw(RawKey::from_bytes(*key.as_bytes()))),
        )
        .unwrap()
    else {
        panic!("expected Opened");
    };
    assert_eq!(files.book_id(&store).unwrap(), id);
    assert!(files.raw_key(&store).unwrap().matches(&key));
    assert!(
        files
            .key_matches(&store, BookKey::Passphrase(Passphrase::new("pw").unwrap()))
            .unwrap()
    );
    assert!(
        !files
            .key_matches(
                &store,
                BookKey::Passphrase(Passphrase::new("nope").unwrap())
            )
            .unwrap()
    );
    files.close(store).unwrap();
    assert!(!dir.path().join("e.kuducash-wal").exists());
}
