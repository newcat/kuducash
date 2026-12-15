//! Protect, change the passphrase, remove protection, show the recovery key and migrate,
//! through the library (FEAT-BOOK-ENCRYPTION 3–8, FEAT-BOOK-CREATE 5).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use kuducash_app::files::backup_file_name;
use kuducash_app::history::{HistoryFilter, HistoryQuery};
use kuducash_app::import::{ImportJob, ImportWrite, PendingImports};
use kuducash_app::library::{BookHandle, Library, MigrateOutcome};
use kuducash_app::open::OpenOutcome;
use kuducash_app::ports::{BookFiles, BookStore, FileKind, StoreRead};
use kuducash_app::rewrite::{CancelFlag, RewriteKind, RewritePhase};
use kuducash_app::secret::{BookKey, NewEncryption, Passphrase, RawKey};
use kuducash_app::{AppError, BackupReason, Origin, RandomIds, SystemClock, summary};
use kuducash_domain::book::BookName;
use kuducash_domain::ids::{BookId, CommodityId};
use kuducash_storage_sqlite::{Book, SqliteBookFiles};

/// The real files, with knobs: a fixed free space, an export that waits for a signal,
/// and a scripted migration result.
#[derive(Default)]
struct Knobs {
    free_space: Mutex<Option<u64>>,
    /// While set, `export_to` reports that it started and waits for a message.
    gate: Mutex<Option<(Sender<()>, Receiver<()>)>>,
    migrate_fails: AtomicBool,
}

#[derive(Clone, Default)]
struct Files(Arc<Knobs>);

impl BookFiles for Files {
    type Store = Book;
    fn open(&self, path: &Path, key: Option<BookKey>) -> Result<OpenOutcome<Book>, AppError> {
        SqliteBookFiles.open(path, key)
    }
    fn key_matches(&self, store: &Book, key: BookKey) -> Result<bool, AppError> {
        SqliteBookFiles.key_matches(store, key)
    }
    fn raw_key<'a>(&self, store: &'a Book) -> Option<&'a RawKey> {
        SqliteBookFiles.raw_key(store)
    }
    fn book_id(&self, store: &Book) -> Result<BookId, AppError> {
        SqliteBookFiles.book_id(store)
    }
    fn close(&self, store: Book) -> Result<(), AppError> {
        SqliteBookFiles.close(store)
    }
    fn probe(&self, path: &Path) -> Result<Option<FileKind>, AppError> {
        SqliteBookFiles.probe(path)
    }
    fn create(
        &self,
        path: &Path,
        name: BookName,
        currency: &str,
        encryption: NewEncryption,
        origin: Origin,
    ) -> Result<Book, AppError> {
        SqliteBookFiles.create(path, name, currency, encryption, origin)
    }
    fn create_imported(
        &self,
        path: &Path,
        name: BookName,
        settings_currency: CommodityId,
        encryption: NewEncryption,
        origin: Origin,
        book: &ImportWrite<'_>,
        job: &ImportJob,
        pending: &PendingImports,
        verify: &dyn Fn(&dyn StoreRead) -> Result<(), AppError>,
    ) -> Result<Book, AppError> {
        SqliteBookFiles.create_imported(
            path,
            name,
            settings_currency,
            encryption,
            origin,
            book,
            job,
            pending,
            verify,
        )
    }
    fn export_to(
        &self,
        store: &Book,
        target: &NewEncryption,
        cancel: &CancelFlag,
    ) -> Result<PathBuf, AppError> {
        if let Some((started, go)) = self.0.gate.lock().unwrap().take() {
            started.send(()).unwrap();
            go.recv().unwrap();
        }
        SqliteBookFiles.export_to(store, target, cancel)
    }
    fn replace(
        &self,
        store: Book,
        temp: &Path,
        key: Option<BookKey>,
    ) -> Result<Book, (Option<Book>, AppError)> {
        SqliteBookFiles.replace(store, temp, key)
    }
    fn free_space(&self, folder: &Path) -> Result<u64, AppError> {
        match *self.0.free_space.lock().unwrap() {
            Some(n) => Ok(n),
            None => SqliteBookFiles.free_space(folder),
        }
    }
    fn file_size(&self, store: &Book) -> Result<u64, AppError> {
        SqliteBookFiles.file_size(store)
    }
    fn own_backups(&self, store: &Book) -> Result<Vec<PathBuf>, AppError> {
        SqliteBookFiles.own_backups(store)
    }
    fn delete_files(&self, paths: &[PathBuf]) -> Result<(), AppError> {
        SqliteBookFiles.delete_files(paths)
    }
    fn migrate(
        &self,
        path: &Path,
        key: Option<BookKey>,
        origin: Origin,
        planned_at: Timestamp,
    ) -> Result<MigrateOutcome<Book>, AppError> {
        if self.0.migrate_fails.load(Ordering::SeqCst) {
            return Ok(MigrateOutcome::Failed {
                backup: path.with_file_name(backup_file_name(
                    path,
                    planned_at,
                    BackupReason::Migration,
                )),
            });
        }
        SqliteBookFiles.migrate(path, key, origin, planned_at)
    }
}

fn pass(p: &str) -> Passphrase {
    Passphrase::new(p).unwrap()
}

struct Setup {
    dir: tempfile::TempDir,
    files: Files,
    lib: Arc<Library<Files>>,
    h: BookHandle,
}

fn setup(passphrase: Option<&str>) -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let files = Files::default();
    let lib = Arc::new(Library::new(
        files.clone(),
        Arc::new(SystemClock),
        Arc::new(RandomIds),
    ));
    let enc = match passphrase {
        Some(p) => NewEncryption::Passphrase(pass(p)),
        None => NewEncryption::None,
    };
    let created = lib
        .create(
            dir.path(),
            BookName::parse("Book").unwrap(),
            "EUR",
            enc,
            Origin::Desktop,
        )
        .unwrap();
    Setup {
        dir,
        files,
        lib,
        h: created.handle,
    }
}

impl Setup {
    fn audits(&self) -> Vec<String> {
        self.lib
            .with_session(&self.h, |s| {
                BookStore::read(s.store(), |r| {
                    r.history_rows(&HistoryQuery {
                        before_seq: None,
                        limit: 50,
                        filter: HistoryFilter::default(),
                    })
                })
            })
            .unwrap()
            .unwrap()
            .into_iter()
            .map(|e| e.summary.key)
            .collect()
    }
    fn encrypted(&self) -> bool {
        self.lib
            .with_session(&self.h, |s| s.store().encrypted())
            .unwrap()
    }
    fn path(&self) -> PathBuf {
        self.h.path.clone()
    }
    fn reopen_name(&self, key: Option<BookKey>) -> String {
        let path = self.path();
        self.lib.release(self.h.clone()).unwrap();
        match self.lib.open(&path, key).unwrap() {
            OpenOutcome::Opened(_) => "Opened".into(),
            OpenOutcome::NeedsKey => "NeedsKey".into(),
            OpenOutcome::WrongKey => "WrongKey".into(),
            _ => "other".into(),
        }
    }
    fn temps(&self) -> Vec<String> {
        std::fs::read_dir(self.dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.ends_with(".tmp"))
            .collect()
    }
    fn create_account(&self) -> Result<(), AppError> {
        use kuducash_app::session::{AccountDraft, CommodityChoice};
        use kuducash_domain::account::{AccountClass, AccountName};
        self.lib
            .with_session(&self.h, |s| {
                s.create_account(
                    Origin::Desktop,
                    AccountDraft {
                        name: AccountName::parse(&format!("A{}", rand_suffix())).unwrap(),
                        class: AccountClass::Asset,
                        kind: None,
                        commodity: CommodityChoice::Currency("EUR".into()),
                        parent: None,
                        placeholder: false,
                        hidden: false,
                        code: None,
                        description: None,
                        notes: None,
                        statement_ref: None,
                    },
                )
                .map(|_| ())
            })
            .unwrap()
    }
}

fn rand_suffix() -> u128 {
    use std::sync::atomic::AtomicU64;
    static N: AtomicU64 = AtomicU64::new(0);
    u128::from(N.fetch_add(1, Ordering::SeqCst))
}

#[test]
fn feat_book_encryption_ac1_protect_records_audit_and_returns_recovery_key() {
    let s = setup(None);
    let done = s
        .lib
        .rewrite(
            &s.h,
            RewriteKind::Protect {
                passphrase: pass("glacier tulip"),
                delete_backups: false,
            },
            Origin::Desktop,
        )
        .unwrap();
    let key = done.recovery_key.expect("a recovery key");
    assert!(s.encrypted());
    assert_eq!(s.audits()[0], summary::PROTECT_BOOK);
    assert!(s.temps().is_empty());
    assert_eq!(s.reopen_name(None), "NeedsKey");
    assert!(
        s.lib
            .open(&s.path(), Some(BookKey::Raw(key)))
            .unwrap()
            .map(|_| ())
            .is_opened()
    );
}

#[test]
fn feat_book_encryption_ac2_protect_deletes_selected_backups_only_when_asked() {
    for delete in [true, false] {
        let s = setup(None);
        let backups: Vec<PathBuf> = s
            .lib
            .with_session(&s.h, |sess| {
                let clock_a = Fixed("2026-01-01T10:00:00Z");
                let clock_b = Fixed("2026-01-02T10:00:00Z");
                vec![
                    sess.store()
                        .backup(BackupReason::Migration, &clock_a)
                        .unwrap(),
                    sess.store()
                        .backup(BackupReason::Migration, &clock_b)
                        .unwrap(),
                ]
            })
            .unwrap();
        assert_eq!(s.lib.unprotected_backups(&s.h).unwrap(), 2);
        s.lib
            .rewrite(
                &s.h,
                RewriteKind::Protect {
                    passphrase: pass("p"),
                    delete_backups: delete,
                },
                Origin::Desktop,
            )
            .unwrap();
        assert_eq!(
            backups.iter().all(|b| !b.exists()),
            delete,
            "delete = {delete}"
        );
        assert_eq!(backups.iter().all(|b| b.exists()), !delete);
        assert_eq!(
            s.lib.unprotected_backups(&s.h).unwrap(),
            0,
            "a protected book has none"
        );
    }
}

#[test]
fn feat_book_encryption_ac4_not_enough_space_stops_before_writing() {
    let s = setup(None);
    let size = s
        .lib
        .with_session(&s.h, |sess| SqliteBookFiles.file_size(sess.store()))
        .unwrap()
        .unwrap();
    *s.files.0.free_space.lock().unwrap() = Some(size + size / 10 - 1);
    let before = s.audits().len();
    let err = s
        .lib
        .rewrite(
            &s.h,
            RewriteKind::Protect {
                passphrase: pass("p"),
                delete_backups: false,
            },
            Origin::Desktop,
        )
        .unwrap_err();
    assert_eq!(err.code(), "app.not_enough_space");
    assert!(
        matches!(err, AppError::NotEnoughSpace { missing: 1 }),
        "{err:?}"
    );
    assert!(s.temps().is_empty());
    assert_eq!(s.audits().len(), before);
    assert!(!s.encrypted());
    s.create_account().expect("writable again");
    let size = s
        .lib
        .with_session(&s.h, |sess| SqliteBookFiles.file_size(sess.store()))
        .unwrap()
        .unwrap();
    *s.files.0.free_space.lock().unwrap() = Some(size + size / 10);
    s.lib
        .rewrite(
            &s.h,
            RewriteKind::Protect {
                passphrase: pass("p"),
                delete_backups: false,
            },
            Origin::Desktop,
        )
        .expect("exactly size + 10 % is enough");
}

#[test]
fn feat_book_encryption_ac7_wrong_current_passphrase_changes_nothing() {
    let s = setup(Some("old pass"));
    let before = s.audits().len();
    let err = s
        .lib
        .rewrite(
            &s.h,
            RewriteKind::ChangePassphrase {
                current: BookKey::Passphrase(pass("nope")),
                passphrase: pass("new"),
            },
            Origin::Desktop,
        )
        .unwrap_err();
    assert_eq!(err.code(), "app.wrong_key");
    assert_eq!(s.audits().len(), before);
    assert!(
        s.lib
            .verify_key(&s.h, BookKey::Passphrase(pass("nope")))
            .is_err()
    );
    s.lib
        .verify_key(&s.h, BookKey::Passphrase(pass("old pass")))
        .unwrap();
    assert_eq!(
        s.reopen_name(Some(BookKey::Passphrase(pass("old pass")))),
        "Opened"
    );
}

#[test]
fn feat_book_encryption_ac7_change_records_audit_and_new_keys_work() {
    let s = setup(Some("old pass"));
    let old_raw = s.lib.raw_key_of(&s.h).unwrap().unwrap();
    let done = s
        .lib
        .rewrite(
            &s.h,
            RewriteKind::ChangePassphrase {
                current: BookKey::Passphrase(pass("old pass")),
                passphrase: pass("new pass"),
            },
            Origin::Desktop,
        )
        .unwrap();
    let new_raw = done.recovery_key.unwrap();
    assert!(!new_raw.matches(&old_raw));
    assert_eq!(s.audits()[0], summary::CHANGE_PASSPHRASE);
    let path = s.path();
    s.lib.release(s.h.clone()).unwrap();
    let name = |k| match s.lib.open(&path, Some(k)).unwrap() {
        OpenOutcome::Opened(h) => {
            s.lib.release(h).unwrap();
            "Opened"
        }
        OpenOutcome::WrongKey => "WrongKey",
        _ => "other",
    };
    assert_eq!(name(BookKey::Passphrase(pass("old pass"))), "WrongKey");
    assert_eq!(name(BookKey::Raw(old_raw)), "WrongKey");
    assert_eq!(name(BookKey::Passphrase(pass("new pass"))), "Opened");
    assert_eq!(name(BookKey::Raw(new_raw)), "Opened");
}

#[test]
fn feat_book_encryption_ac8_recovery_key_counts_as_current_passphrase() {
    let s = setup(Some("old pass"));
    let raw = s.lib.raw_key_of(&s.h).unwrap().unwrap();
    s.lib
        .rewrite(
            &s.h,
            RewriteKind::ChangePassphrase {
                current: BookKey::Raw(raw),
                passphrase: pass("new pass"),
            },
            Origin::Desktop,
        )
        .unwrap();
    assert_eq!(
        s.reopen_name(Some(BookKey::Passphrase(pass("new pass")))),
        "Opened"
    );
}

#[test]
fn feat_book_encryption_ac11_show_recovery_key_matches_last_change_and_audits() {
    let s = setup(Some("old pass"));
    let done = s
        .lib
        .rewrite(
            &s.h,
            RewriteKind::ChangePassphrase {
                current: BookKey::Passphrase(pass("old pass")),
                passphrase: pass("new pass"),
            },
            Origin::Desktop,
        )
        .unwrap();
    let shown = s
        .lib
        .recovery_key(&s.h, pass("new pass"), Origin::Desktop)
        .unwrap();
    assert!(shown.matches(&done.recovery_key.unwrap()));
    assert_eq!(s.audits()[0], summary::SHOW_RECOVERY_KEY);
}

#[test]
fn feat_book_encryption_ac11_recovery_key_as_passphrase_is_refused() {
    let s = setup(Some("old pass"));
    let raw = s.lib.raw_key_of(&s.h).unwrap().unwrap();
    let typed = kuducash_app::recovery_key::encode(&raw);
    let err = s
        .lib
        .recovery_key(&s.h, pass(&typed), Origin::Desktop)
        .unwrap_err();
    assert_eq!(err.code(), "app.wrong_key");
}

#[test]
fn feat_book_encryption_ac12_remove_records_audit() {
    let s = setup(Some("old pass"));
    let done = s
        .lib
        .rewrite(
            &s.h,
            RewriteKind::RemoveProtection {
                current: BookKey::Passphrase(pass("old pass")),
            },
            Origin::Desktop,
        )
        .unwrap();
    assert!(done.recovery_key.is_none());
    assert!(!s.encrypted());
    assert_eq!(s.audits()[0], summary::REMOVE_PROTECTION);
    assert_eq!(s.reopen_name(None), "Opened");
}

#[test]
fn protect_on_protected_and_remove_on_plain_are_refused() {
    let s = setup(Some("p"));
    let err = s
        .lib
        .rewrite(
            &s.h,
            RewriteKind::Protect {
                passphrase: pass("q"),
                delete_backups: false,
            },
            Origin::Desktop,
        )
        .unwrap_err();
    assert_eq!(err.code(), "app.already_protected");
    let s = setup(None);
    let err = s
        .lib
        .rewrite(
            &s.h,
            RewriteKind::RemoveProtection {
                current: BookKey::Passphrase(pass("p")),
            },
            Origin::Desktop,
        )
        .unwrap_err();
    assert_eq!(err.code(), "app.not_protected");
}

#[test]
fn feat_book_encryption_ac14_book_is_read_only_while_rewriting_and_cancel_leaves_nothing() {
    let s = setup(None);
    let bytes_before = std::fs::read(s.path()).unwrap();
    let (started_tx, started_rx) = channel();
    let (go_tx, go_rx) = channel();
    *s.files.0.gate.lock().unwrap() = Some((started_tx, go_rx));
    let lib = s.lib.clone();
    let h = s.h.clone();
    let worker = std::thread::spawn(move || {
        lib.rewrite(
            &h,
            RewriteKind::Protect {
                passphrase: pass("p"),
                delete_backups: false,
            },
            Origin::Desktop,
        )
    });
    started_rx.recv().unwrap();
    assert_eq!(
        s.lib.rewrite_progress(&s.h).unwrap(),
        Some(RewritePhase::Writing)
    );
    assert_eq!(s.create_account().unwrap_err().code(), "app.book_busy");
    assert!(!s.audits().is_empty(), "reads work");
    s.lib.cancel_rewrite(&s.h).unwrap();
    go_tx.send(()).unwrap();
    let err = worker.join().unwrap().unwrap_err();
    assert_eq!(err.code(), "storage.rewrite_cancelled");
    assert!(s.temps().is_empty());
    assert_eq!(s.lib.rewrite_progress(&s.h).unwrap(), None);
    s.create_account().expect("writable again");
    assert!(!s.encrypted());
    assert_eq!(
        std::fs::read(s.path()).unwrap(),
        bytes_before,
        "the file is unchanged"
    );
}

#[test]
fn rewrite_keeps_other_handles_working_across_the_swap() {
    let s = setup(None);
    let other = match s.lib.open(&s.path(), None).unwrap() {
        OpenOutcome::Opened(h) => h,
        _ => panic!(),
    };
    let stop = Arc::new(AtomicBool::new(false));
    let failures = Arc::new(Mutex::new(Vec::<String>::new()));
    let reader = {
        let (lib, stop, failures, other) =
            (s.lib.clone(), stop.clone(), failures.clone(), other.clone());
        std::thread::spawn(move || {
            let mut calls = 0;
            while !stop.load(Ordering::SeqCst) {
                match lib.with_session(&other, |sess| {
                    sess.store().read(|r| r.accounts()).map(|_| ())
                }) {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => failures.lock().unwrap().push(e.code().to_owned()),
                    Err(e) => failures.lock().unwrap().push(e.code().to_owned()),
                }
                calls += 1;
            }
            calls
        })
    };
    std::thread::sleep(Duration::from_millis(20));
    s.lib
        .rewrite(
            &s.h,
            RewriteKind::Protect {
                passphrase: pass("p"),
                delete_backups: false,
            },
            Origin::Desktop,
        )
        .unwrap();
    std::thread::sleep(Duration::from_millis(20));
    stop.store(true, Ordering::SeqCst);
    assert!(reader.join().unwrap() > 0);
    assert!(
        failures.lock().unwrap().is_empty(),
        "{:?}",
        failures.lock().unwrap()
    );
    let encrypted = s
        .lib
        .with_session(&other, |sess| sess.store().encrypted())
        .unwrap();
    assert!(encrypted, "the other handle sees the rewritten book");
}

#[test]
fn cancel_after_replacing_started_is_refused_and_idle_cancel_is_ok() {
    let s = setup(None);
    s.lib.cancel_rewrite(&s.h).expect("nothing running is fine");
    // The phase can't be held at Replacing from outside; the rule is checked on the job.
    let job = kuducash_app::rewrite::RewriteJob::default();
    job.set_phase(RewritePhase::Replacing).unwrap();
    assert_eq!(
        job.cancel().unwrap_err().code(),
        "app.rewrite_not_cancellable"
    );
    let job = kuducash_app::rewrite::RewriteJob::default();
    job.cancel().unwrap();
    assert!(job.flag().is_cancelled());
}

#[test]
fn migrate_opens_and_failed_migration_reports_backup() {
    let s = setup(None);
    let path = s.path();
    s.lib.release(s.h.clone()).unwrap();
    let at: Timestamp = "2026-12-05T14:30:00Z".parse().unwrap();
    match s.lib.migrate(&path, None, Origin::Desktop, at).unwrap() {
        MigrateOutcome::Done(OpenOutcome::Opened(h)) => s.lib.release(h).unwrap(),
        _ => panic!("a current book simply opens"),
    }
    s.files.0.migrate_fails.store(true, Ordering::SeqCst);
    match s.lib.migrate(&path, None, Origin::Desktop, at).unwrap() {
        MigrateOutcome::Failed { backup } => assert_eq!(
            backup.file_name().unwrap(),
            "Book.backup-20261205-143000-migration.kuducash"
        ),
        _ => panic!("expected Failed"),
    }
    assert!(!s.lib.is_open(&path));
}

#[test]
fn backup_file_name_matches_dom_book_rule_18() {
    let at: Timestamp = "2026-12-05T14:30:00Z".parse().unwrap();
    assert_eq!(
        backup_file_name(
            Path::new("/x/My finances.kuducash"),
            at,
            BackupReason::Migration
        ),
        "My finances.backup-20261205-143000-migration.kuducash"
    );
}

struct Fixed(&'static str);

impl kuducash_app::Clock for Fixed {
    fn now(&self) -> Timestamp {
        self.0.parse().unwrap()
    }
}

trait IsOpened {
    fn is_opened(&self) -> bool;
}

impl IsOpened for OpenOutcome<()> {
    fn is_opened(&self) -> bool {
        matches!(self, OpenOutcome::Opened(()))
    }
}
