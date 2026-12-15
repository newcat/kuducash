//! Writing, proving and recording an imported book (FEAT-IMPORT-GNUCASH 12, 13), against
//! real SQLite. These live in the importer crate because the GnuCash builder lives here.

use crate::support;

use std::path::PathBuf;
use std::sync::Arc;

use kuducash_app::history::{EntryDetails, HistoryFilter, HistoryKind, HistoryQuery};
use kuducash_app::import::{ImportDone, ImportJob, ImportPhase, ImportedBook, PendingImports};
use kuducash_app::library::Library;
use kuducash_app::ports::BookStore;
use kuducash_app::secret::{BookKey, NewEncryption, Passphrase};
use kuducash_app::{AppError, Origin, RandomIds, SystemClock};
use kuducash_domain::book::BookName;
use kuducash_storage_sqlite::{OpenOutcome, SqliteBookFiles, open_book};
use rust_decimal_macros::dec;
use support::*;

struct Setup {
    folder: tempfile::TempDir,
    state: tempfile::TempDir,
    library: Library<SqliteBookFiles>,
}

impl Setup {
    fn new() -> Setup {
        Setup {
            folder: tempfile::tempdir().unwrap(),
            state: tempfile::tempdir().unwrap(),
            library: Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds)),
        }
    }

    fn journal(&self) -> PathBuf {
        self.state.path().join("pending-imports")
    }

    fn pending(&self) -> PendingImports {
        PendingImports::new(self.journal())
    }

    fn import_with(
        &self,
        book: Box<ImportedBook>,
        encryption: NewEncryption,
        job: &ImportJob,
    ) -> Result<ImportDone, AppError> {
        self.library.import_book(
            self.folder.path(),
            BookName::parse("Household").unwrap(),
            "EUR",
            encryption,
            Origin::Import("gnucash".into()),
            *book,
            job,
            &self.pending(),
        )
    }

    fn import(&self, book: Box<ImportedBook>) -> Result<ImportDone, AppError> {
        self.import_with(book, NewEncryption::None, &ImportJob::new())
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.folder.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn journal_is_empty(&self) -> bool {
        std::fs::read_to_string(self.journal())
            .unwrap_or_default()
            .trim()
            .is_empty()
    }
}

/// Checking, Groceries, a depot with shares, a voided transaction.
fn household() -> GncFixture {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.security("NASDAQ", "ACME", "Acme", 100);
    let checking = f.account("Checking", "BANK", "EUR");
    let groceries = f.account("Groceries", "EXPENSE", "EUR");
    let depot = f.account("Depot", "STOCK", "NASDAQ:ACME");
    f.txn(
        "2020-01-01",
        "Shop",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (groceries, "4250/100", "4250/100"),
        ],
    );
    f.txn(
        "2020-02-01",
        "Buy",
        "EUR",
        &[
            (depot, "20000/100", "200/100"),
            (checking, "-20000/100", "-20000/100"),
        ],
    );
    let v = f.txn(
        "2020-03-01",
        "Dup",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (groceries, "4250/100", "4250/100"),
        ],
    );
    f.void(v, "Duplicate");
    f.price("NASDAQ:ACME", "EUR", "2020-02-02", "101/1");
    f
}

fn own_balance(s: &Setup, done: &ImportDone, name: &str) -> rust_decimal::Decimal {
    s.library
        .with_session(&done.created.handle, |session| {
            BookStore::read(session.store(), |r| {
                let a = r
                    .accounts()?
                    .into_iter()
                    .find(|a| a.name.as_str() == name)
                    .unwrap();
                r.own_balance_as_of(a.id, jiff::civil::date(9999, 12, 31))
            })
        })
        .unwrap()
        .unwrap()
}

#[test]
fn feat_import_gnucash_ac21_balances_match() {
    let s = Setup::new();
    let book = ready(&household());
    let expected = book.expected.clone();
    let accounts = book.accounts.len() as u64;
    let done = s.import(book).unwrap();
    assert_eq!(done.report.balances_checked, Some(accounts));
    assert!(done.report.imported_at.is_some());
    let balances = s
        .library
        .with_session(&done.created.handle, |session| {
            BookStore::read(session.store(), |r| {
                r.own_balances_as_of(jiff::civil::date(9999, 12, 31))
            })
        })
        .unwrap()
        .unwrap();
    for (id, value) in &expected.balances {
        assert_eq!(balances.get(id).copied().unwrap_or_default(), *value);
    }
    assert_eq!(own_balance(&s, &done, "Checking"), dec!(-242.50));
    assert_eq!(done.created.file_name, "Household.kuducash");
    s.library.release(done.created.handle).unwrap();
    assert_eq!(s.files(), vec!["Household.kuducash".to_owned()]);
    assert!(s.journal_is_empty());
}

#[test]
fn feat_import_gnucash_ac21_forced_mismatch_keeps_nothing() {
    let s = Setup::new();
    let mut book = ready(&household());
    let checking = acct(&book, "Checking").id;
    let entry = book
        .expected
        .balances
        .iter_mut()
        .find(|(id, _)| *id == checking)
        .unwrap();
    entry.1 += dec!(0.01);
    let err = s.import(book).unwrap_err();
    let AppError::ImportMismatch(mismatch) = err else {
        panic!("expected a mismatch, got {err:?}")
    };
    assert_eq!(mismatch.accounts, vec![path(&["Checking"])]);
    assert_eq!(mismatch.transactions, (3, 3));
    assert!(s.files().is_empty(), "{:?}", s.files());
    assert!(s.journal_is_empty());
}

#[test]
fn feat_import_gnucash_ac22_cancel_while_writing() {
    let s = Setup::new();
    let job = ImportJob::with_hook(|job| {
        if job.phase() == ImportPhase::Writing {
            job.cancel();
        }
    });
    let err = s
        .import_with(ready(&household()), NewEncryption::None, &job)
        .unwrap_err();
    assert_eq!(err.code(), "import.cancelled");
    assert!(s.files().is_empty(), "{:?}", s.files());
    assert!(s.journal_is_empty());
}

#[test]
fn feat_import_gnucash_ac22_cleanup_after_crash() {
    let s = Setup::new();
    let stray = s.folder.path().join(".kuducash-import-x.tmp");
    std::fs::write(&stray, b"half a book").unwrap();
    let pending = s.pending();
    pending.begin(&stray).unwrap();
    assert!(!s.journal_is_empty());
    assert_eq!(pending.clean_up().unwrap(), 1);
    assert!(s.files().is_empty());
    assert!(s.journal_is_empty());
    assert_eq!(pending.clean_up().unwrap(), 0);
}

#[test]
fn feat_import_gnucash_ac13_ids_are_new_uuid_v7() {
    let s = Setup::new();
    let f = household();
    let guids: Vec<String> = f.txns.iter().map(|t| t.guid.clone()).collect();
    let done = s.import(ready(&f)).unwrap();
    let txns = s
        .library
        .with_session(&done.created.handle, |session| {
            BookStore::read(session.store(), |r| {
                let ids = r.transactions_with_splits_in(
                    &r.accounts()?.iter().map(|a| a.id).collect::<Vec<_>>(),
                )?;
                r.transactions(&ids)
            })
        })
        .unwrap()
        .unwrap();
    assert_eq!(txns.len(), 3);
    for t in &txns {
        assert_eq!(t.id.as_uuid().get_version_num(), 7);
        assert!(!guids.contains(&t.id.as_uuid().simple().to_string()));
        for split in &t.splits {
            assert_eq!(split.id.as_uuid().get_version_num(), 7);
        }
    }
}

#[test]
fn feat_import_gnucash_ac15_unvoid_restores() {
    let s = Setup::new();
    let done = s.import(ready(&household())).unwrap();
    assert_eq!(own_balance(&s, &done, "Checking"), dec!(-242.50));
    s.library
        .with_session(&done.created.handle, |session| {
            let id = BookStore::read(session.store(), |r| {
                let ids = r.transactions_with_splits_in(
                    &r.accounts()?.iter().map(|a| a.id).collect::<Vec<_>>(),
                )?;
                Ok(r.transactions(&ids)?
                    .into_iter()
                    .find(|t| t.void.is_some())
                    .unwrap()
                    .id)
            })
            .unwrap();
            session.unvoid_transaction(Origin::Desktop, id).unwrap();
        })
        .unwrap();
    assert_eq!(own_balance(&s, &done, "Checking"), dec!(-285.00));
    assert_eq!(own_balance(&s, &done, "Groceries"), dec!(85.00));
}

#[test]
fn feat_import_gnucash_ac26_history() {
    let s = Setup::new();
    let done = s.import(ready(&household())).unwrap();
    s.library
        .with_session(&done.created.handle, |session| {
            let rows = session
                .history(&HistoryQuery {
                    before_seq: None,
                    limit: 50,
                    filter: HistoryFilter::default(),
                })
                .unwrap();
            let commands: Vec<&str> = rows.iter().rev().map(|r| r.command.as_str()).collect();
            assert_eq!(commands, vec!["create_book", "import_gnucash"]);
            let import = &rows[0];
            assert_eq!(import.kind, HistoryKind::Audit);
            assert_eq!(import.origin, Origin::Import("gnucash".into()));
            assert_eq!(import.summary.key, "history.import_gnucash");
            let params: Vec<(&str, &str)> = import
                .summary
                .params
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            assert_eq!(
                params,
                vec![("accounts", "3"), ("prices", "1"), ("transactions", "3")]
            );
            let entry = BookStore::read(session.store(), |r| r.history_entry(import.seq))
                .unwrap()
                .unwrap();
            assert!(entry.has_details);
            let details =
                BookStore::read(session.store(), |r| r.entry_details(import.seq)).unwrap();
            assert_eq!(
                details,
                Some(EntryDetails::ImportReport(done.report.clone()))
            );
            assert!(session.peek_undo().unwrap().is_none());
        })
        .unwrap();
}

#[test]
fn feat_import_gnucash_ac25_encryption() {
    let s = Setup::new();
    let done = s
        .import_with(
            ready(&household()),
            NewEncryption::Passphrase(Passphrase::new("correct horse battery").unwrap()),
            &ImportJob::new(),
        )
        .unwrap();
    let file = s.folder.path().join(&done.created.file_name);
    s.library.release(done.created.handle).unwrap();
    assert!(matches!(
        open_book(&file, None).unwrap(),
        OpenOutcome::NeedsKey
    ));
    let key = BookKey::Passphrase(Passphrase::new("correct horse battery").unwrap());
    assert!(matches!(
        open_book(&file, Some(key)).unwrap(),
        OpenOutcome::Opened(_)
    ));

    let plain = Setup::new();
    let done = plain.import(ready(&household())).unwrap();
    let file = plain.folder.path().join(&done.created.file_name);
    plain.library.release(done.created.handle).unwrap();
    assert!(matches!(
        open_book(&file, None).unwrap(),
        OpenOutcome::Opened(_)
    ));
}

#[test]
fn feat_import_gnucash_ac24_existing_file_gets_number() {
    let s = Setup::new();
    std::fs::write(s.folder.path().join("Household.kuducash"), b"not mine").unwrap();
    let done = s.import(ready(&household())).unwrap();
    assert_eq!(done.created.file_name, "Household (2).kuducash");
    assert_eq!(
        std::fs::read(s.folder.path().join("Household.kuducash")).unwrap(),
        b"not mine"
    );
}

/// An OFX 2 statement with two lines, written next to the test's books.
fn write_statement(dir: &std::path::Path) -> PathBuf {
    let path = dir.join("statement.ofx");
    std::fs::write(
        &path,
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<?OFX OFXHEADER=\"200\" VERSION=\"220\" SECURITY=\"NONE\" OLDFILEUID=\"NONE\" NEWFILEUID=\"NONE\"?>\n",
            "<OFX><BANKMSGSRSV1><STMTTRNRS><TRNUID>1</TRNUID><STMTRS><CURDEF>EUR</CURDEF>",
            "<BANKACCTFROM><BANKID>1</BANKID><ACCTID>DE00</ACCTID><ACCTTYPE>CHECKING</ACCTTYPE></BANKACCTFROM>",
            "<BANKTRANLIST><DTSTART>20261101</DTSTART><DTEND>20261130</DTEND>",
            "<STMTTRN><TRNTYPE>DEBIT</TRNTYPE><DTPOSTED>20261103</DTPOSTED><TRNAMT>-42.50</TRNAMT><FITID>20261103-0042</FITID><NAME>REWE</NAME></STMTTRN>",
            "<STMTTRN><TRNTYPE>DEBIT</TRNTYPE><DTPOSTED>20261104</DTPOSTED><TRNAMT>-9.99</TRNAMT><FITID>20261104-0001</FITID><NAME>Streaming</NAME></STMTTRN>",
            "</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>\n"
        ),
    )
    .unwrap();
    path
}

#[test]
fn feat_import_gnucash_ac32_imported_online_id_is_already_imported() {
    use kuducash_app::statement::{
        LineFilter, LineId, LineStatus, OpenOutcome as Opened, OpenRequest, StatementSources,
        StatementTexts,
    };
    let s = Setup::new();
    let mut f = GncFixture::new();
    f.currency("EUR");
    let checking = f.account("Checking", "BANK", "EUR");
    let groceries = f.account("Groceries", "EXPENSE", "EUR");
    let t = f.txn(
        "2026-11-03",
        "REWE",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (groceries, "4250/100", "4250/100"),
        ],
    );
    f.tx(t).splits[0]
        .slots
        .push(("online_id".into(), "20261103-0042".into()));
    let done = s.import(ready(&f)).unwrap();
    let path = write_statement(s.folder.path());
    let sources = StatementSources::new(Arc::new(kuducash_import_bank::BankStatementReader));
    let rows = s
        .library
        .with_session(&done.created.handle, |session| {
            let book = BookStore::read(session.store(), |r| r.book_meta())
                .unwrap()
                .book_id;
            let account = BookStore::read(session.store(), |r| r.accounts())
                .unwrap()
                .into_iter()
                .find(|a| a.name.as_str() == "Checking")
                .unwrap()
                .id;
            let (id, _) = sources
                .add("window", book, path.clone(), "statement.ofx".into(), false)
                .unwrap();
            let req = OpenRequest {
                account,
                statement: None,
                keep_account: false,
                csv: None,
            };
            match sources
                .open("window", &id, session, req, &StatementTexts::english())
                .unwrap()
            {
                Opened::Review { summary, .. } => {
                    assert_eq!((summary.already_imported, summary.new), (1, 1))
                }
                other => panic!("{other:?}"),
            }
            let all = sources
                .lines("window", &id, LineFilter::AlreadyImported, "", 0, 10)
                .unwrap();
            all.rows
        })
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].id, rows[0].status),
        (LineId(0), LineStatus::AlreadyImported)
    );
}
