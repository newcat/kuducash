//! Helpers shared by the storage tests. Each file uses only some of them.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};

use jiff::Timestamp;
use kuducash_storage_sqlite::{Book, Clock, Encryption, NewBook, OpenOutcome, create_book};
use rusqlite::Connection;

pub struct FixedClock(pub Timestamp);

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// Returns successive whole seconds, starting at `start`.
pub struct SteppingClock(pub AtomicI64);

impl SteppingClock {
    pub fn starting_at(t: Timestamp) -> SteppingClock {
        SteppingClock(AtomicI64::new(t.as_second()))
    }
}

impl Clock for SteppingClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_second(self.0.fetch_add(1, Ordering::SeqCst)).unwrap()
    }
}

pub fn clock() -> FixedClock {
    FixedClock("2026-12-05T10:11:12Z".parse().unwrap())
}

pub fn book_path(dir: &Path, stem: &str) -> PathBuf {
    dir.join(format!("{stem}.kuducash"))
}

/// An unencrypted EUR book at `<dir>/<stem>.kuducash`.
pub fn new_book(dir: &Path, stem: &str) -> Book {
    create_book(
        NewBook {
            path: &book_path(dir, stem),
            name: None,
            default_currency: "EUR",
            encryption: Encryption::None,
            origin: kuducash_app::Origin::Desktop,
        },
        &clock(),
    )
    .unwrap()
}

pub fn opened<B>(outcome: OpenOutcome<B>) -> B {
    match outcome {
        OpenOutcome::Opened(book) => book,
        other => panic!("expected Opened, got {}", outcome_name(&other)),
    }
}

pub fn outcome_name<B>(outcome: &OpenOutcome<B>) -> String {
    match outcome {
        OpenOutcome::Opened(_) => "Opened".into(),
        OpenOutcome::NeedsKey => "NeedsKey".into(),
        OpenOutcome::WrongKey => "WrongKey".into(),
        OpenOutcome::NotFound => "NotFound".into(),
        OpenOutcome::NotAKuduCashBook => "NotAKuduCashBook".into(),
        OpenOutcome::InUse => "InUse".into(),
        OpenOutcome::TooNew { format_version } => format!("TooNew({format_version})"),
        OpenOutcome::NeedsMigration { format_version } => {
            format!("NeedsMigration({format_version})")
        }
        OpenOutcome::Damaged(_) => "Damaged".into(),
    }
}

/// The sorted file names in `dir`.
pub fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A plain connection to a closed book, with foreign keys on.
pub fn raw(path: &Path) -> Connection {
    let c = Connection::open(path).unwrap();
    c.pragma_update(None, "foreign_keys", true).unwrap();
    c
}

pub fn count(c: &Connection, table: &str) -> i64 {
    c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
