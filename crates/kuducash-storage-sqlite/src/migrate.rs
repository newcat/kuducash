//! Upgrading a book to the newest format (DOM-BOOK rule 17, DOM-DATA-MODEL §5).

use std::path::Path;

use kuducash_domain::ids::BookId;
use rusqlite::config::DbConfig;

use crate::BackupReason;
use crate::backup;
use crate::book::new_uuid_v7;
use crate::book::{OpenOutcome, Stage, connect, open_book_with};
use crate::history;
use crate::history_json::Scales;
use crate::integrity::{DamageReport, check};
use crate::key::BookKey;
use crate::schema::{SCHEMA, Schema, run_migrations};
use crate::sql::queries;
use crate::{Book, Clock, StorageError};
use kuducash_app::history::{HistoryKind, NewEntry, Summary};
use kuducash_app::{Origin, RandomIds, summary};

/// Upgrades an older book after the user agreed (DOM-BOOK rule 17): writes a backup
/// first, runs every pending step in one SQL transaction, checks the result, and opens
/// the book. If a step fails, the book is unchanged and the backup is kept
/// (`MigrationFailed`). A book that needs no migration is simply opened.
/// The migration is recorded as an `Audit` entry with `origin` (DOM-HISTORY rule 13).
pub fn migrate_book(
    path: &Path,
    key: Option<BookKey>,
    clock: &dyn Clock,
    origin: Origin,
) -> Result<OpenOutcome<Book>, StorageError> {
    migrate_with(&SCHEMA, path, key, clock, origin)
}

pub(crate) fn migrate_with(
    schema: &Schema,
    path: &Path,
    key: Option<BookKey>,
    clock: &dyn Clock,
    origin: Origin,
) -> Result<OpenOutcome<Book>, StorageError> {
    let mut c = match connect(path, key)? {
        Stage::Next(c) => c,
        Stage::Done(outcome) => return Ok(outcome),
    };
    let raw_key = c.raw_key.take();
    if c.format_version >= schema.vmax() {
        drop(c);
        return open_book_with(schema, path, raw_key.map(BookKey::Raw));
    }
    let book_id: String = c
        .conn
        .query_row(queries::SELECT_BOOK_ID, [], |r| r.get(0))?;
    let book_id = BookId::parse(&book_id).map_err(|_| StorageError::CorruptRow {
        table: "book_meta",
        column: "book_id",
    })?;
    let backup = backup::write_backup(
        &c.conn,
        path,
        book_id,
        raw_key.as_ref(),
        BackupReason::Migration,
        clock,
    )?;
    // From here on this connection owns the book: closing it may checkpoint and remove
    // the WAL. After a rollback the WAL holds nothing committed, so the file is unchanged.
    c.conn
        .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, false)?;
    let from = c.format_version;
    let audit = |conn: &rusqlite::Connection| {
        history::append(
            conn,
            &NewEntry {
                id: new_uuid_v7(clock, &RandomIds)?,
                recorded_at: clock.now(),
                kind: HistoryKind::Audit,
                command: "migrate_book".to_owned(),
                origin,
                summary: Summary::new(summary::MIGRATE_BOOK)
                    .with("from", from.to_string())
                    .with("to", schema.vmax().to_string()),
                target: None,
                details: None,
            },
            &[],
            &Scales::default(),
        )
        .map(|_| ())
    };
    if run_migrations(&mut c.conn, schema, from, audit).is_err() {
        return Err(StorageError::MigrationFailed { backup });
    }
    let problems = check(&c.conn)?;
    if !problems.is_empty() {
        return Ok(OpenOutcome::Damaged(DamageReport {
            problems,
            latest_backup: Some(backup),
        }));
    }
    drop(c);
    open_book_with(schema, path, raw_key.map(BookKey::Raw))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use rusqlite::Transaction;

    use super::*;
    use crate::book::{Encryption, NewBook, OpenOutcome, create_book, open_book_with};
    use crate::schema::{HistoryStates, Migration, Schema};
    use crate::sql::SCHEMA_V1;
    use crate::{Clock, StorageError};

    struct At(jiff::Timestamp);
    impl Clock for At {
        fn now(&self) -> jiff::Timestamp {
            self.0
        }
    }
    fn clock() -> At {
        At("2026-12-05T10:11:12Z".parse().unwrap())
    }

    fn add_extra(tx: &Transaction<'_>) -> Result<(), StorageError> {
        tx.execute_batch("CREATE TABLE extra (id INTEGER) STRICT")?;
        Ok(())
    }

    fn fail(tx: &Transaction<'_>) -> Result<(), StorageError> {
        tx.execute_batch("CREATE TABLE half_done (id INTEGER) STRICT")?;
        Err(StorageError::InvalidInput)
    }

    const TO_V2: Schema = Schema {
        create: SCHEMA_V1,
        migrations: &[Migration {
            to: 2,
            history: HistoryStates::Unaffected,
            apply: add_extra,
        }],
    };

    const FAILING: Schema = Schema {
        create: SCHEMA_V1,
        migrations: &[Migration {
            to: 2,
            history: HistoryStates::Unaffected,
            apply: fail,
        }],
    };

    /// A copy of the frozen v1 fixture: the newest schema is v2 now, so a book made by
    /// `create_book` is no longer an old one.
    fn v1_book(dir: &std::path::Path) -> std::path::PathBuf {
        let path = dir.join("B.kuducash");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/books/v1.kuducash");
        fs::copy(fixture, &path).unwrap();
        path
    }

    fn backups_in(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".backup-"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn dom_book_ac8_migration_backs_up_first_then_upgrades() {
        let dir = tempfile::tempdir().unwrap();
        let path = v1_book(dir.path());
        let before = fs::read(&path).unwrap();
        match open_book_with(&TO_V2, &path, None).unwrap() {
            OpenOutcome::NeedsMigration { format_version: 1 } => {}
            _ => panic!("expected NeedsMigration(1)"),
        }
        assert_eq!(fs::read(&path).unwrap(), before);
        let book = match migrate_with(&TO_V2, &path, None, &clock(), Origin::Desktop).unwrap() {
            OpenOutcome::Opened(book) => book,
            _ => panic!("expected Opened"),
        };
        assert_eq!(book.read(|r| r.meta()).unwrap().format_version, 2);
        // The migration is an Audit entry after the fixture's 30 entries (DOM-HISTORY rule 13).
        let e: kuducash_app::history::HistoryEntry = book
            .read_with(|r| kuducash_app::ports::StoreRead::history_entry(r, 31))
            .unwrap()
            .unwrap();
        assert_eq!(
            (e.kind, e.command.as_str()),
            (HistoryKind::Audit, "migrate_book")
        );
        assert_eq!(
            (
                e.summary.params["from"].as_str(),
                e.summary.params["to"].as_str()
            ),
            ("1", "2")
        );
        assert!(e.changes.is_empty());
        book.close().unwrap();
        let c = rusqlite::Connection::open(&path).unwrap();
        let extra: i64 = c
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name = 'extra'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(extra, 1);
        let backups = backups_in(dir.path());
        assert_eq!(backups, vec!["B.backup-20261205-101112-migration.kuducash"]);
        // The backup is the book before the migration: format 1.
        let backup = rusqlite::Connection::open(dir.path().join(&backups[0])).unwrap();
        let version: u32 = backup
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 1);
    }

    #[test]
    fn dom_book_ac8_failed_migration_leaves_book_unchanged_and_keeps_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = v1_book(dir.path());
        let before = fs::read(&path).unwrap();
        let err = migrate_with(&FAILING, &path, None, &clock(), Origin::Desktop).unwrap_err();
        assert_eq!(err.code(), "storage.migration_failed");
        let StorageError::MigrationFailed { backup } = err else {
            unreachable!()
        };
        assert!(backup.exists());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(backups_in(dir.path()).len(), 1);
        let files: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(files.len(), 2, "only the book and its backup remain");
    }

    #[test]
    fn a_current_book_is_simply_opened() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("B.kuducash");
        create_book(
            NewBook {
                path: &path,
                name: None,
                default_currency: "EUR",
                encryption: Encryption::None,
                origin: Origin::Desktop,
            },
            &clock(),
        )
        .unwrap()
        .close()
        .unwrap();
        match migrate_book(&path, None, &clock(), Origin::Desktop).unwrap() {
            OpenOutcome::Opened(book) => book.close().unwrap(),
            _ => panic!("expected Opened"),
        }
        assert!(backups_in(dir.path()).is_empty());
    }
}
