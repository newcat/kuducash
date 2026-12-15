use crate::common;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use common::*;
use kuducash_domain::book::BookName;
use kuducash_storage_sqlite::{
    BookKey, BookRegistry, Encryption, NewBook, OpenOutcome, Passphrase, create_book, open_book,
};

/// A helper process: with KUDUCASH_TEST_HOLD_BOOK set, it opens that book, prints a marker
/// and blocks until it is killed. Otherwise it returns at once.
#[test]
fn lock_holder_helper() {
    let Ok(path) = std::env::var("KUDUCASH_TEST_HOLD_BOOK") else {
        return;
    };
    let book = opened(open_book(Path::new(&path), None).unwrap());
    println!("KUDUCASH_HOLDER_READY");
    std::io::stdout().flush().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(120));
    drop(book);
}

/// Kills the child on every exit path of the test.
struct Holder(Child);

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawn_holder(path: &Path) -> Holder {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "lock::lock_holder_helper",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("KUDUCASH_TEST_HOLD_BOOK", path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut holder = Holder(child);
    for line in BufReader::new(stdout).lines() {
        // libtest prints its own "test … " prefix on the same line.
        if line.unwrap().contains("KUDUCASH_HOLDER_READY") {
            return holder;
        }
    }
    let _ = holder.0.kill();
    panic!("the holder process ended without opening the book");
}

#[test]
fn dom_book_ac6_and_dom_data_model_ac15_second_process_gets_in_use_until_the_first_is_killed() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    new_book(dir.path(), "B").close().unwrap();
    let mut holder = spawn_holder(&path);
    assert_eq!(outcome_name(&open_book(&path, None).unwrap()), "InUse");
    holder.0.kill().unwrap();
    holder.0.wait().unwrap();
    // The crash left no lock behind; the book wasn't closed cleanly, so it is checked.
    opened(open_book(&path, None).unwrap()).close().unwrap();
}

#[test]
fn dom_book_ac17_same_process_reopen_returns_the_open_book() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    new_book(dir.path(), "B").close().unwrap();
    let registry = BookRegistry::default();
    let a = opened(registry.open(&path, None).unwrap());
    let b = opened(registry.open(&path, None).unwrap());
    assert!(Arc::ptr_eq(&a, &b));
    // A differently spelled path to the same file is the same book.
    let dotted = dir.path().join(".").join("B.kuducash");
    let c = opened(registry.open(&dotted, None).unwrap());
    assert!(Arc::ptr_eq(&a, &c));
}

#[test]
fn same_process_reopen_of_encrypted_book_requires_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "E");
    let pass = |s: &str| BookKey::Passphrase(Passphrase::new(s).unwrap());
    create_book(
        NewBook {
            path: &path,
            name: Some(BookName::parse("E").unwrap()),
            default_currency: "EUR",
            encryption: Encryption::Passphrase(Passphrase::new("glacier tulip").unwrap()),
            origin: kuducash_app::Origin::Desktop,
        },
        &clock(),
    )
    .unwrap()
    .close()
    .unwrap();
    let registry = BookRegistry::default();
    let a = opened(registry.open(&path, Some(pass("glacier tulip"))).unwrap());
    assert_eq!(
        outcome_name(&registry.open(&path, None).unwrap()),
        "NeedsKey"
    );
    assert_eq!(
        outcome_name(&registry.open(&path, Some(pass("wrong"))).unwrap()),
        "WrongKey"
    );
    let b = opened(registry.open(&path, Some(pass("glacier tulip"))).unwrap());
    assert!(Arc::ptr_eq(&a, &b));
}

#[test]
fn registry_close_releases_only_with_the_last_reference() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    new_book(dir.path(), "B").close().unwrap();
    let registry = BookRegistry::default();
    let a = opened(registry.open(&path, None).unwrap());
    let b = opened(registry.open(&path, None).unwrap());
    registry.close(a).unwrap();
    b.read(|r| r.meta()).unwrap();
    registry.close(b).unwrap();
    assert_eq!(files_in(dir.path()), vec!["B.kuducash"]);
    opened(open_book(&path, None).unwrap()).close().unwrap();
}

#[test]
fn a_book_dropped_without_registry_close_can_be_opened_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = book_path(dir.path(), "B");
    new_book(dir.path(), "B").close().unwrap();
    let registry = BookRegistry::default();
    drop(opened(registry.open(&path, None).unwrap()));
    match registry.open(&path, None).unwrap() {
        OpenOutcome::Opened(book) => registry.close(book).unwrap(),
        other => panic!("expected Opened, got {}", outcome_name(&other)),
    }
}
