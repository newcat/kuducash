//! Creating, opening and closing books (DOM-BOOK rules 8–16, 20 and 21).

use kuducash_domain::ids::TransactionId;
use std::fs;
use std::io::ErrorKind;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::Timestamp;
use kuducash_domain::book::{BookName, BookSettings, FiscalYearStart, StaleThresholds};
use kuducash_domain::ids::{AccountId, BookId, CommodityId};
use kuducash_domain::money::Commodity;
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::backup;
use crate::codec;
use crate::connection::{self, PLAIN_HEADER, ProbeResult};
use crate::history;
use crate::history_json::Scales;
use crate::integrity::{self, IntegrityProblem};
use crate::key::{BookKey, Passphrase, RawKey, derive_raw_key, key_pragma};
use crate::repo;
use crate::schema::{SCHEMA, Schema, create_schema};
use crate::sql::queries;
use crate::{BackupReason, Clock, StorageError};
use kuducash_app::history::{HistoryKind, NewEntry, Summary};
pub use kuducash_app::open::{DamageReport, OpenOutcome};
use kuducash_app::{IdSource, Origin, RandomIds, summary};

/// Whether and how a new book is encrypted (DOM-BOOK rule 8).
pub enum Encryption {
    None,
    /// SQLCipher 4 with this passphrase (ADR 0010).
    Passphrase(Passphrase),
}

/// What `create_book` needs.
pub struct NewBook<'a> {
    pub path: &'a Path,
    /// Defaults to the file name without extension.
    pub name: Option<BookName>,
    /// An ISO 4217 code.
    pub default_currency: &'a str,
    pub encryption: Encryption,
    /// Who creates the book; recorded in its creation entry (DOM-HISTORY rule 13).
    pub origin: Origin,
}

/// The book's identity (DOM-BOOK rule 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookMeta {
    pub book_id: BookId,
    pub name: BookName,
    pub created_at: Timestamp,
    pub created_with: String,
    pub format_version: u32,
    pub history_floor_seq: i64,
}

/// The connection settings of DOM-DATA-MODEL §6, as SQLite reports them.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pragmas {
    pub foreign_keys: i64,
    pub journal_mode: String,
    pub synchronous: i64,
    pub locking_mode: String,
    pub temp_store: i64,
    pub secure_delete: i64,
}

/// An open book. It owns the book's one connection; reads and writes are serialised
/// through it (DOM-DATA-MODEL §6).
pub struct Book {
    path: PathBuf,
    conn: Mutex<Option<Connection>>,
    /// The raw key of an encrypted book; zeroed when the book is dropped (DOM-BOOK rule 21).
    key: Option<RawKey>,
}

/// Read access to an open book.
pub struct BookReader<'a> {
    conn: &'a Connection,
}

/// Write access inside one SQL transaction; it also reads.
pub struct BookWriter<'a> {
    reader: BookReader<'a>,
}

impl<'a> Deref for BookWriter<'a> {
    type Target = BookReader<'a>;

    fn deref(&self) -> &BookReader<'a> {
        &self.reader
    }
}

/// A new UUIDv7 from the id source, stamped with the injected clock.
pub(crate) fn new_uuid_v7(clock: &dyn Clock, ids: &dyn IdSource) -> Result<Uuid, StorageError> {
    ids.new_uuid(clock.now())
        .map_err(|_| StorageError::Io(std::io::Error::other("random source failed")))
}

/// Creates a book atomically and opens it (DOM-BOOK rules 8–10).
pub fn create_book(new: NewBook<'_>, clock: &dyn Clock) -> Result<Book, StorageError> {
    create_book_with_ids(new, clock, &RandomIds)
}

/// `create_book` with every new id taken from `ids` (used to build reproducible books).
pub fn create_book_with_ids(
    new: NewBook<'_>,
    clock: &dyn Clock,
    ids: &dyn IdSource,
) -> Result<Book, StorageError> {
    create_book_with(new, clock, ids, |_| Ok(()))
}

/// `create_book` with a hook that runs just before the finished file is renamed into
/// place; tests use it to simulate an interruption.
pub(crate) fn create_book_with(
    new: NewBook<'_>,
    clock: &dyn Clock,
    ids: &dyn IdSource,
    before_publish: impl FnOnce(&Path) -> Result<(), StorageError>,
) -> Result<Book, StorageError> {
    let path = new.path;
    if fs::symlink_metadata(path).is_ok() {
        return Err(StorageError::AlreadyExists {
            path: path.to_owned(),
        });
    }
    let name = match new.name {
        Some(name) => name,
        None => {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            BookName::parse(stem).map_err(|_| StorageError::InvalidInput)?
        }
    };
    let currency = Commodity::currency(
        CommodityId::from_uuid(new_uuid_v7(clock, ids)?),
        new.default_currency,
    )
    .map_err(|_| StorageError::InvalidInput)?;
    let folder = folder_of(path);
    // Created with mode 0600 on unix (NFR-SECURITY 10) and removed again on drop.
    let temp = tempfile::Builder::new()
        .prefix(".kuducash-create-")
        .suffix(".tmp")
        .tempfile_in(folder)?
        .into_temp_path();
    build_book(
        Build {
            path,
            temp,
            name,
            encryption: new.encryption,
            origin: &new.origin,
            clock,
            ids,
        },
        |tx| {
            repo::commodity::insert(tx, &currency)?;
            insert_settings(tx, &BookSettings::new(currency.id()))
        },
        |_| Ok(()),
        |temp, _| before_publish(temp),
    )
}

/// The folder a book file at `path` goes in.
fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// What every new book file needs.
pub(crate) struct Build<'a> {
    pub path: &'a Path,
    /// The empty temporary file the book is built in; removed unless it is published.
    pub temp: tempfile::TempPath,
    pub name: BookName,
    pub encryption: Encryption,
    pub origin: &'a Origin,
    pub clock: &'a dyn Clock,
    pub ids: &'a dyn IdSource,
}

/// Builds a book in `build.temp` in one SQL transaction and renames it to `build.path`
/// without overwriting anything (DOM-BOOK rules 8–10). Inside the transaction: the schema
/// and metadata, `base` (it inserts the default currency and the settings), the book's
/// `create_book` entry, then `rest`. `before_publish` sees the finished, closed file and
/// its raw key; an error there leaves nothing behind.
pub(crate) fn build_book<E: From<StorageError>>(
    build: Build<'_>,
    base: impl FnOnce(&Connection) -> Result<(), E>,
    rest: impl FnOnce(&Connection) -> Result<(), E>,
    before_publish: impl FnOnce(&Path, Option<&RawKey>) -> Result<(), E>,
) -> Result<Book, E> {
    let Build {
        path,
        temp,
        name,
        encryption,
        origin,
        clock,
        ids,
    } = build;
    // A new random salt and the key derived from it; SQLCipher stores the salt as the
    // file's first 16 bytes, so the passphrase alone opens the book in other tools.
    let keying = match encryption {
        Encryption::None => None,
        Encryption::Passphrase(passphrase) => {
            let mut salt = [0_u8; 16];
            getrandom::fill(&mut salt).map_err(|e| StorageError::Io(std::io::Error::other(e)))?;
            Some((derive_raw_key(&passphrase, &salt), salt))
        }
    };
    {
        let mut conn = Connection::open(&temp).map_err(StorageError::from)?;
        if let Some((key, salt)) = &keying {
            conn.execute_batch(&key_pragma(key, Some(salt)))
                .map_err(StorageError::from)?;
        }
        // An in-memory journal: no sidecar files while the book is built.
        conn.pragma_update(None, "journal_mode", "MEMORY")
            .map_err(StorageError::from)?;
        let tx = conn.transaction().map_err(StorageError::from)?;
        create_schema(&tx, &SCHEMA)?;
        tx.execute(
            queries::INSERT_BOOK_META,
            params![
                BookId::from_uuid(new_uuid_v7(clock, ids)?).to_string(),
                name.as_str(),
                codec::format_timestamp(clock.now())?,
                env!("CARGO_PKG_VERSION"),
            ],
        )
        .map_err(StorageError::from)?;
        base(&tx)?;
        history::append(
            &tx,
            &NewEntry {
                id: new_uuid_v7(clock, ids)?,
                recorded_at: clock.now(),
                kind: HistoryKind::Audit,
                command: "create_book".to_owned(),
                origin: origin.clone(),
                summary: Summary::new(summary::CREATE_BOOK).with("name", name.as_str()),
                target: None,
                details: None,
            },
            &[],
            &Scales::default(),
        )?;
        rest(&tx)?;
        tx.commit().map_err(StorageError::from)?;
        conn.close().map_err(|(_, e)| StorageError::from(e))?;
    }
    before_publish(&temp, keying.as_ref().map(|(key, _)| key))?;
    temp.persist_noclobber(path).map_err(|e| {
        if e.error.kind() == ErrorKind::AlreadyExists {
            StorageError::AlreadyExists {
                path: path.to_owned(),
            }
        } else {
            StorageError::Io(e.error)
        }
    })?;
    let key = keying.map(|(key, _)| BookKey::Raw(key));
    match open_book(path, key)? {
        OpenOutcome::Opened(book) => Ok(book),
        _ => Err(StorageError::WrongState.into()),
    }
}

pub(crate) fn insert_settings(conn: &Connection, s: &BookSettings) -> Result<(), StorageError> {
    conn.execute(
        queries::INSERT_BOOK_SETTINGS,
        params![
            s.default_currency.to_string(),
            s.fiscal_year_start.to_string(),
            codec::price_policy_to_text(s.price_policy),
            s.stale.securities_days(),
            s.stale.currencies_days(),
        ],
    )?;
    Ok(())
}

pub(crate) fn damaged<B>(problems: Vec<IntegrityProblem>) -> OpenOutcome<B> {
    OpenOutcome::Damaged(DamageReport {
        problems,
        latest_backup: None,
    })
}

/// Opens a book for reading and writing (DOM-BOOK rules 11, 12, 14, 15 and 20).
/// Nothing is written to a file unless the result is `Opened`.
pub fn open_book(path: &Path, key: Option<BookKey>) -> Result<OpenOutcome<Book>, StorageError> {
    open_book_with(&SCHEMA, path, key)
}

/// A file that was opened, keyed, locked and recognised as a KuduCash book.
pub(crate) struct Connected {
    pub conn: Connection,
    pub raw_key: Option<RawKey>,
    pub format_version: u32,
    pub wal: PathBuf,
    pub wal_existed: bool,
}

/// Either the next stage's input or a final outcome.
pub(crate) enum Stage<T> {
    Next(T),
    Done(OpenOutcome<Book>),
}

/// Opens, keys and locks the file and checks that it is a KuduCash book with metadata.
/// Writes nothing.
pub(crate) fn connect(path: &Path, key: Option<BookKey>) -> Result<Stage<Connected>, StorageError> {
    use Stage::Done;
    let metadata = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Done(OpenOutcome::NotFound)),
        Err(e) => return Err(e.into()),
    };
    if metadata.is_dir() {
        return Ok(Done(OpenOutcome::NotAKuduCashBook));
    }
    let header = connection::read_header(path)?;
    let encrypted = header.as_ref() != Some(PLAIN_HEADER);
    // A plain SQLite file is opened without a key; a supplied key isn't needed.
    let raw_key = match (encrypted, key) {
        (false, _) => None,
        (true, None) => return Ok(Done(OpenOutcome::NeedsKey)),
        (true, Some(key)) => match header {
            // Too short to hold a salt: no key can open it.
            None => return Ok(Done(OpenOutcome::WrongKey)),
            Some(salt) => Some(crate::key::into_raw(key, &salt)),
        },
    };
    let wal = wal_path(path);
    let wal_existed = wal.exists();
    let conn = connection::open_exclusive(path, raw_key.as_ref())?;
    let refuse = |conn: Connection, outcome: OpenOutcome<Book>| {
        Done(refuse(conn, &wal, wal_existed, outcome))
    };
    let probe = match connection::probe(&conn)? {
        ProbeResult::Read(p) => p,
        ProbeResult::Locked => return Ok(refuse(conn, OpenOutcome::InUse)),
        ProbeResult::NotADatabase if encrypted => return Ok(refuse(conn, OpenOutcome::WrongKey)),
        ProbeResult::NotADatabase => {
            return Ok(refuse(
                conn,
                damaged(vec![IntegrityProblem::Sqlite(
                    "file is not a database".into(),
                )]),
            ));
        }
    };
    if encrypted {
        // Decrypted, but not a KuduCash book (DOM-BOOK rule 6 asks for application_id on
        // unencrypted books only).
        if probe.user_version == 0 || !probe.has_book_meta {
            return Ok(refuse(conn, OpenOutcome::NotAKuduCashBook));
        }
    } else if !connection::is_kuducash(&probe) {
        return Ok(refuse(conn, OpenOutcome::NotAKuduCashBook));
    }
    if probe.user_version == 0 || !probe.has_book_meta {
        return Ok(refuse(
            conn,
            damaged(vec![IntegrityProblem::MissingBookMeta]),
        ));
    }
    Ok(Stage::Next(Connected {
        conn,
        raw_key,
        format_version: probe.user_version,
        wal,
        wal_existed,
    }))
}

fn wal_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push("-wal");
    PathBuf::from(name)
}

/// Closes a connection to a file that is not opened, leaving the file as it was: no
/// checkpoint on close (set in `open_exclusive`), and an empty `-wal` that only the probe
/// created is removed again.
pub(crate) fn refuse(
    conn: Connection,
    wal: &Path,
    wal_existed: bool,
    outcome: OpenOutcome<Book>,
) -> OpenOutcome<Book> {
    drop(conn);
    if !wal_existed && fs::metadata(wal).is_ok_and(|m| m.len() == 0) {
        let _ = fs::remove_file(wal);
    }
    outcome
}

/// `open_book` against a given schema (tests use schemas with extra versions).
pub(crate) fn open_book_with(
    schema: &Schema,
    path: &Path,
    key: Option<BookKey>,
) -> Result<OpenOutcome<Book>, StorageError> {
    let c = match connect(path, key)? {
        Stage::Next(c) => c,
        Stage::Done(outcome) => return Ok(outcome),
    };
    if c.format_version > schema.vmax() {
        let outcome = OpenOutcome::TooNew {
            format_version: c.format_version,
        };
        return Ok(refuse(c.conn, &c.wal, c.wal_existed, outcome));
    }
    if c.format_version < schema.vmax() {
        let outcome = OpenOutcome::NeedsMigration {
            format_version: c.format_version,
        };
        return Ok(refuse(c.conn, &c.wal, c.wal_existed, outcome));
    }
    let clean_close: Option<i64> = match c
        .conn
        .query_row(queries::SELECT_CLEAN_CLOSE, [], |r| r.get(0))
    {
        Ok(v) => Some(v),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(e) => return Err(e.into()),
    };
    let Some(clean_close) = clean_close else {
        let outcome = damaged(vec![IntegrityProblem::MissingBookMeta]);
        return Ok(refuse(c.conn, &c.wal, c.wal_existed, outcome));
    };
    finish_open(path, c.conn, clean_close == 1, c.raw_key)
}

/// Applies the remaining settings, checks an uncleanly closed book, and marks it open.
fn finish_open(
    path: &Path,
    conn: Connection,
    was_clean: bool,
    key: Option<RawKey>,
) -> Result<OpenOutcome<Book>, StorageError> {
    let steps = || -> Result<Option<Vec<IntegrityProblem>>, StorageError> {
        connection::configure(&conn)?;
        if !was_clean {
            let mut problems = integrity::check(&conn)?;
            if problems.is_empty() {
                problems = integrity::check_domain(&conn)?;
            }
            if !problems.is_empty() {
                return Ok(Some(problems));
            }
            // Only a sound book gets its derived data rebuilt; the automatic check isn't
            // recorded in the history (open_book has no clock).
            let tx = conn.unchecked_transaction()?;
            integrity::repair_derived(&tx)?;
            tx.commit()?;
        }
        conn.execute(queries::SET_CLEAN_CLOSE, [0])?;
        // Opened: a normal close checkpoints and removes the WAL again.
        conn.set_db_config(
            rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            false,
        )?;
        Ok(None)
    };
    match steps() {
        Ok(None) => Ok(OpenOutcome::Opened(Book {
            path: path.to_owned(),
            conn: Mutex::new(Some(conn)),
            key,
        })),
        Ok(Some(problems)) => {
            let latest_backup = latest_backup(&conn, path, key.as_ref());
            Ok(OpenOutcome::Damaged(DamageReport {
                problems,
                latest_backup,
            }))
        }
        Err(e) if connection::is_locked(&e) => Ok(OpenOutcome::InUse),
        Err(e) => Err(e),
    }
}

/// The newest backup of a damaged book, when its `book_id` is still readable.
fn latest_backup(conn: &Connection, path: &Path, key: Option<&RawKey>) -> Option<PathBuf> {
    let id: String = conn
        .query_row(queries::SELECT_BOOK_ID, [], |r| r.get(0))
        .ok()?;
    let id = BookId::parse(&id).ok()?;
    backup::kuducash_backups(path, id, key, None)
        .ok()?
        .into_iter()
        .next()
}

impl Book {
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The raw key of an encrypted book (for the recovery key and the keychain), or
    /// `None` for an unencrypted one.
    #[must_use]
    pub fn raw_key(&self) -> Option<&RawKey> {
        self.key.as_ref()
    }

    /// Whether `key` opens this book: the raw key, or the passphrase derived with the
    /// file's salt, compared in constant time. An unencrypted book matches nothing.
    pub fn key_matches(&self, key: BookKey) -> Result<bool, StorageError> {
        let Some(held) = self.raw_key() else {
            return Ok(false);
        };
        let Some(salt) = connection::read_header(&self.path)? else {
            return Ok(false);
        };
        Ok(crate::key::into_raw(key, &salt).matches(held))
    }

    /// The book's id (DOM-BOOK rule 1).
    pub fn book_id(&self) -> Result<BookId, StorageError> {
        Ok(self.read(|r| r.meta())?.book_id)
    }

    /// Runs `f` on the book's connection, outside any transaction.
    pub(crate) fn with_connection<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        let mut guard = self.lock();
        let conn = guard.as_mut().ok_or(StorageError::WrongState)?;
        f(conn)
    }

    fn lock(&self) -> MutexGuard<'_, Option<Connection>> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `f` with read access.
    pub fn read<T>(
        &self,
        f: impl FnOnce(&BookReader<'_>) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        self.read_with(f)
    }

    /// `read` for a closure with its own error type.
    pub fn read_with<T, E: From<StorageError>>(
        &self,
        f: impl FnOnce(&BookReader<'_>) -> Result<T, E>,
    ) -> Result<T, E> {
        let guard = self.lock();
        let conn = guard.as_ref().ok_or(StorageError::WrongState)?;
        f(&BookReader { conn })
    }

    /// Runs `f` in one SQL transaction: committed (durably, `synchronous = FULL`) when
    /// `f` returns `Ok`, rolled back when it returns `Err` (DOM-BOOK rule 16).
    pub fn write<T>(
        &self,
        f: impl FnOnce(&BookWriter<'_>) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        self.write_with(f)
    }

    /// `write` for a closure with its own error type.
    pub fn write_with<T, E: From<StorageError>>(
        &self,
        f: impl FnOnce(&BookWriter<'_>) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut guard = self.lock();
        let conn = guard.as_mut().ok_or(StorageError::WrongState)?;
        let tx = conn.transaction().map_err(StorageError::from)?;
        let value = f(&BookWriter {
            reader: BookReader { conn: &tx },
        })?;
        tx.commit().map_err(StorageError::from)?;
        Ok(value)
    }

    /// The number of history entries.
    #[doc(hidden)]
    pub fn history_count_for_tests(&self) -> Result<i64, StorageError> {
        self.read(|r| {
            Ok(r.conn()
                .query_row(queries::COUNT_HISTORY_ENTRIES, [], |row| row.get(0))?)
        })
    }

    /// The raw `before` and `after` JSON of one entry's changes, in order.
    #[doc(hidden)]
    pub fn history_change_json_for_tests(&self, seq: i64) -> Result<Vec<RawChange>, StorageError> {
        self.read(|r| {
            let mut stmt = r.conn().prepare(queries::SELECT_HISTORY_CHANGES)?;
            let rows = stmt.query_map([seq], |row| Ok((row.get(2)?, row.get(3)?)))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    /// The accounts the entry `seq` touched, with their reconciled flag, by account.
    #[doc(hidden)]
    pub fn history_accounts_for_tests(
        &self,
        seq: i64,
    ) -> Result<Vec<(AccountId, bool)>, StorageError> {
        self.read(|r| {
            let mut stmt = r
                .conn()
                .prepare(queries::SELECT_HISTORY_ACCOUNTS_FOR_TESTS)?;
            let rows = stmt.query_map([seq], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?;
            let mut out = Vec::new();
            for row in rows {
                let (id, reconciled) = row?;
                out.push((
                    AccountId::parse(&id).map_err(|_| StorageError::InvalidInput)?,
                    reconciled == 1,
                ));
            }
            Ok(out)
        })
    }

    /// The stored balance checkpoints of an account: (ordinal, balance).
    #[doc(hidden)]
    pub fn checkpoints_for_tests(
        &self,
        account: AccountId,
    ) -> Result<Vec<(i64, String)>, StorageError> {
        self.read(|r| crate::checkpoint::checkpoints(r.conn(), account))
    }

    /// The words the text index posts for a transaction, sorted.
    #[doc(hidden)]
    pub fn text_words_for_tests(&self, txn: TransactionId) -> Result<Vec<String>, StorageError> {
        self.read(|r| {
            let mut stmt = r.conn().prepare(queries::SELECT_TEXT_WORDS_OF_TXN)?;
            Ok(stmt
                .query_map([txn.to_string()], |row| row.get(0))?
                .collect::<Result<_, _>>()?)
        })
    }

    /// Every word of the text index, sorted.
    #[doc(hidden)]
    pub fn text_vocabulary_for_tests(&self) -> Result<Vec<String>, StorageError> {
        self.read(|r| {
            let mut stmt = r.conn().prepare(queries::SELECT_TEXT_VOCABULARY)?;
            Ok(stmt
                .query_map([], |row| row.get(0))?
                .collect::<Result<_, _>>()?)
        })
    }

    /// The row id of a word of the text index.
    #[doc(hidden)]
    pub fn text_word_id_for_tests(&self, word: &str) -> Result<i64, StorageError> {
        self.read(|r| {
            Ok(r.conn()
                .query_row(queries::SELECT_TEXT_WORD_ID, [word], |row| row.get(0))?)
        })
    }

    /// Whether the stored text index equals a fresh rebuild.
    #[doc(hidden)]
    pub fn text_index_is_current_for_tests(&self) -> Result<bool, StorageError> {
        self.read(|r| {
            Ok(crate::text_index::stored(r.conn())? == crate::text_index::expected(r.conn())?)
        })
    }

    /// Runs a query that returns one integer, to inspect a book in tests.
    #[doc(hidden)]
    pub fn scalar_for_tests(&self, sql: &str) -> Result<i64, StorageError> {
        self.read(|r| Ok(r.conn().query_row(sql, [], |row| row.get(0))?))
    }

    /// Runs raw SQL, to damage a book on purpose in tests.
    #[doc(hidden)]
    pub fn execute_for_tests(&self, sql: &str) -> Result<usize, StorageError> {
        self.read(|r| Ok(r.conn().execute(sql, [])?))
    }

    /// Every row of the book's tables as text, in primary-key order, one line per row.
    /// Derived data and `clean_close` are left out, so equal books dump equally.
    #[doc(hidden)]
    pub fn logical_dump_for_tests(&self, scope: DumpScope) -> Result<String, StorageError> {
        self.read(|r| {
            let mut out = String::new();
            dump_query(r.conn(), "book_meta", queries::DUMP_BOOK_META, &mut out)?;
            for (table, sql) in queries::DUMP_DATA_TABLES {
                dump_query(r.conn(), table, sql, &mut out)?;
            }
            if scope == DumpScope::All {
                for (table, sql) in queries::DUMP_HISTORY_TABLES {
                    dump_query(r.conn(), table, sql, &mut out)?;
                }
            }
            Ok(out)
        })
    }

    /// Writes a backup of the whole book next to it and keeps the newest two per reason
    /// (DOM-BOOK rules 18 and 19). Returns the backup's path.
    pub fn backup(&self, reason: BackupReason, clock: &dyn Clock) -> Result<PathBuf, StorageError> {
        let guard = self.lock();
        let conn = guard.as_ref().ok_or(StorageError::WrongState)?;
        let book_id = BookReader { conn }.meta()?.book_id;
        backup::write_backup(conn, &self.path, book_id, self.key.as_ref(), reason, clock)
    }

    /// The backups KuduCash wrote for this book, of every reason, newest first.
    pub fn own_backups(&self) -> Result<Vec<PathBuf>, StorageError> {
        let book_id = self.book_id()?;
        backup::kuducash_backups(&self.path, book_id, self.key.as_ref(), None)
    }

    /// Turns off `synchronous` for generating test books in bulk: a crash may then lose
    /// commits. Never used for real books (DOM-BOOK rule 16).
    #[doc(hidden)]
    pub fn relax_durability_for_generation(&self) -> Result<(), StorageError> {
        let guard = self.lock();
        let conn = guard.as_ref().ok_or(StorageError::WrongState)?;
        conn.pragma_update(None, "synchronous", "OFF")?;
        Ok(())
    }

    /// Rewrites the file (`VACUUM`), then folds the write-ahead log into it, so deleted
    /// data stays in neither (DOM-HISTORY rule 15, `secure_delete`).
    pub fn vacuum(&self) -> Result<(), StorageError> {
        let guard = self.lock();
        let conn = guard.as_ref().ok_or(StorageError::WrongState)?;
        conn.execute_batch("VACUUM")?;
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    /// Marks the book cleanly closed, checkpoints the WAL into the file and releases the
    /// lock (DOM-BOOK rule 21).
    pub fn close(mut self) -> Result<(), StorageError> {
        self.shutdown()
    }

    fn shutdown(&mut self) -> Result<(), StorageError> {
        let conn = self
            .conn
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(conn) = conn else {
            return Ok(());
        };
        conn.execute(queries::SET_CLEAN_CLOSE, [1])?;
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        conn.close().map_err(|(_, e)| StorageError::from(e))
    }
}

/// The raw `before` and `after` JSON of one change.
#[doc(hidden)]
pub type RawChange = (Option<String>, Option<String>);

/// What `logical_dump_for_tests` covers.
#[doc(hidden)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DumpScope {
    /// Book data: metadata, settings, commodities, accounts, transactions, prices.
    Data,
    /// Book data plus the history.
    All,
}

fn dump_query(
    conn: &Connection,
    table: &str,
    sql: &str,
    out: &mut String,
) -> Result<(), StorageError> {
    use rusqlite::types::ValueRef;
    let mut stmt = conn.prepare(sql)?;
    let columns = stmt.column_count();
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        out.push_str(table);
        for i in 0..columns {
            out.push('|');
            match row.get_ref(i)? {
                ValueRef::Null => out.push_str("NULL"),
                ValueRef::Integer(n) => out.push_str(&n.to_string()),
                ValueRef::Text(t) => out.push_str(&String::from_utf8_lossy(t)),
                ValueRef::Real(_) | ValueRef::Blob(_) => out.push('?'),
            }
        }
        out.push('\n');
    }
    Ok(())
}

impl std::fmt::Debug for Book {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Paths may be logged (NFR-SECURITY 9.2); nothing else is shown.
        f.debug_struct("Book")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Drop for Book {
    fn drop(&mut self) {
        // Best effort: an explicit close() reports errors; a dropped book still closes.
        let _ = self.shutdown();
    }
}

fn corrupt(table: &'static str, column: &'static str) -> StorageError {
    StorageError::CorruptRow { table, column }
}

impl<'a> BookReader<'a> {
    pub(crate) fn new(conn: &'a Connection) -> BookReader<'a> {
        BookReader { conn }
    }
}

/// Write access on a connection already inside a transaction (a book being built).
pub(crate) fn writer(conn: &Connection) -> BookWriter<'_> {
    BookWriter {
        reader: BookReader { conn },
    }
}

impl BookReader<'_> {
    pub(crate) fn conn(&self) -> &Connection {
        self.conn
    }

    /// The book's identity and format version.
    pub fn meta(&self) -> Result<BookMeta, StorageError> {
        let (book_id, name, created_at, created_with, history_floor_seq) =
            self.conn.query_row(queries::SELECT_BOOK_META, [], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            })?;
        Ok(BookMeta {
            book_id: BookId::parse(&book_id).map_err(|_| corrupt("book_meta", "book_id"))?,
            name: BookName::parse(&name).map_err(|_| corrupt("book_meta", "name"))?,
            created_at: codec::parse_timestamp(&created_at)
                .ok_or_else(|| corrupt("book_meta", "created_at"))?,
            created_with,
            format_version: self
                .conn
                .pragma_query_value(None, "user_version", |r| r.get(0))?,
            history_floor_seq,
        })
    }

    /// The book settings (DOM-BOOK rule 2).
    pub fn settings(&self) -> Result<BookSettings, StorageError> {
        let (currency, fiscal, policy, securities, currencies) =
            self.conn
                .query_row(queries::SELECT_BOOK_SETTINGS, [], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, u16>(3)?,
                        r.get::<_, u16>(4)?,
                    ))
                })?;
        Ok(BookSettings {
            default_currency: CommodityId::parse(&currency)
                .map_err(|_| corrupt("book_settings", "default_currency_id"))?,
            fiscal_year_start: FiscalYearStart::parse(&fiscal)
                .map_err(|_| corrupt("book_settings", "fiscal_year_start"))?,
            price_policy: codec::price_policy_from_text(&policy)
                .ok_or_else(|| corrupt("book_settings", "price_policy"))?,
            stale: StaleThresholds::new(securities, currencies)
                .map_err(|_| corrupt("book_settings", "stale_threshold_securities_days"))?,
        })
    }

    /// The connection settings, for checking DOM-DATA-MODEL §6.
    #[doc(hidden)]
    pub fn pragmas(&self) -> Result<Pragmas, StorageError> {
        let int = |name: &str| {
            self.conn
                .pragma_query_value(None, name, |r| r.get::<_, i64>(0))
        };
        let text = |name: &str| {
            self.conn
                .pragma_query_value(None, name, |r| r.get::<_, String>(0))
        };
        Ok(Pragmas {
            foreign_keys: int("foreign_keys")?,
            journal_mode: text("journal_mode")?,
            synchronous: int("synchronous")?,
            locking_mode: text("locking_mode")?,
            temp_store: int("temp_store")?,
            secure_delete: int("secure_delete")?,
        })
    }
}

impl BookWriter<'_> {
    /// Replaces the book settings. Changing the default currency changes no other data
    /// (DOM-BOOK rule 3).
    pub fn update_settings(&self, s: &BookSettings) -> Result<(), StorageError> {
        self.conn().execute(
            queries::UPDATE_BOOK_SETTINGS,
            params![
                s.default_currency.to_string(),
                s.fiscal_year_start.to_string(),
                codec::price_policy_to_text(s.price_policy),
                s.stale.securities_days(),
                s.stale.currencies_days(),
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SystemClock;

    #[test]
    fn dom_book_ac3_interrupted_creation_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Household.kuducash");
        let result = create_book_with(
            NewBook {
                path: &path,
                name: None,
                default_currency: "EUR",
                encryption: Encryption::None,
                origin: Origin::Desktop,
            },
            &SystemClock,
            &RandomIds,
            |_| Err(StorageError::Io(std::io::Error::other("simulated"))),
        );
        assert!(result.is_err());
        assert!(!path.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
