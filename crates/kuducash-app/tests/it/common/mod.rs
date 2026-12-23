//! A temporary book with accounts, wrapped in a session. Each test file uses only some
//! of the helpers.
#![allow(dead_code)]

pub mod statements;

use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use jiff::civil::Date;
use kuducash_app::history::{HistoryEntry, Seq};
use kuducash_app::ports::BookStore;
use kuducash_app::price_run::fake::{FakeHttp, FakeMonotonic, FakeScripts};
use kuducash_app::price_run::{MemoryApprovals, PriceEnv, PriceRuns, ScriptEnd};
use kuducash_app::session::{BookSession, SplitDraft, TransactionDraft};
use kuducash_app::{Clock, Origin, RandomIds};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName, own_balance};
use kuducash_domain::ids::{AccountId, CommodityId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::Price;
use kuducash_domain::transaction::ReconcileState;
use kuducash_storage_sqlite::{Book, Encryption, NewBook, RawChange, create_book};
use rust_decimal::Decimal;
use tempfile::TempDir;
use uuid::Uuid;

/// A settable clock; every reading advances it by 1 ms, so times are distinct.
pub struct TestClock(Mutex<Timestamp>);

impl TestClock {
    pub fn new(start: &str) -> TestClock {
        TestClock(Mutex::new(start.parse().unwrap()))
    }

    pub fn set(&self, t: &str) {
        *self.0.lock().unwrap() = t.parse().unwrap();
    }
}

impl Clock for TestClock {
    fn now(&self) -> Timestamp {
        let mut now = self.0.lock().unwrap();
        let t = *now;
        *now = t + jiff::SignedDuration::from_millis(1);
        t
    }
}

/// A price environment of fakes with its own approvals, as on a fresh device.
pub fn fake_price_env(scripts: Arc<FakeScripts>, http: Arc<FakeHttp>) -> Arc<PriceEnv> {
    Arc::new(PriceEnv {
        scripts,
        http,
        approvals: Arc::new(MemoryApprovals::default()),
        runs: PriceRuns::new(4),
        monotonic: Arc::new(FakeMonotonic::new()),
    })
}

/// Scripts whose runs time out and a network answering 404: for tests that don't run.
pub fn default_price_env() -> Arc<PriceEnv> {
    fake_price_env(
        Arc::new(FakeScripts::returning(ScriptEnd::TimedOut)),
        Arc::new(FakeHttp::new()),
    )
}

pub fn d(y: i16, m: i8, day: i8) -> Date {
    jiff::civil::date(y, m, day)
}

/// Midnight UTC at the start of `date`: the shortening cutoff of a user in UTC.
pub fn utc(date: Date) -> Timestamp {
    format!("{date}T00:00:00Z").parse().unwrap()
}

pub struct Fixture {
    pub dir: TempDir,
    pub clock: Arc<TestClock>,
    pub session: BookSession<Book>,
    pub eur: CommodityId,
    pub usd: CommodityId,
    pub acme: CommodityId,
    pub checking: AccountId,
    pub groceries: AccountId,
    pub savings_us: AccountId,
    pub acme_shares: AccountId,
    pub salary: AccountId,
    pub food: AccountId,
}

fn aid(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

impl Fixture {
    pub fn new() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(TestClock::new("2026-03-01T08:00:00Z"));
        let book = create_book(
            NewBook {
                path: &dir.path().join("Test.kuducash"),
                name: None,
                default_currency: "EUR",
                encryption: Encryption::None,
                origin: Origin::Desktop,
            },
            clock.as_ref(),
        )
        .unwrap();
        let eur = book.read(|r| r.commodities()).unwrap().remove(0);
        let usd = Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(200)), "USD").unwrap();
        let acme = Commodity::security(
            CommodityId::from_uuid(Uuid::from_u128(201)),
            "NASDAQ",
            "ACME",
            "Acme Corp.",
            4,
        )
        .unwrap();
        let acct = |n, name: &str, class, kind, c: &Commodity| {
            Account::new(
                aid(n),
                AccountName::parse(name).unwrap(),
                class,
                Some(kind),
                c,
                None,
            )
            .unwrap()
        };
        use AccountClass::*;
        use AccountKind::*;
        let mut food = acct(6, "Food", Expense, Category, &eur);
        food.placeholder = true;
        let accounts = [
            acct(1, "Checking", Asset, Bank, &eur),
            acct(2, "Groceries", Expense, Category, &eur),
            acct(3, "Savings US", Asset, Bank, &usd),
            acct(4, "ACME shares", Asset, Investment, &acme),
            acct(5, "Salary", Income, Category, &eur),
            food,
        ];
        book.write(|w| {
            w.insert_commodity(&usd)?;
            w.insert_commodity(&acme)?;
            for a in &accounts {
                w.insert_account(a)?;
            }
            Ok(())
        })
        .unwrap();
        let session = BookSession::new(book, clock.clone(), Arc::new(RandomIds))
            .with_price_env(default_price_env());
        Fixture {
            dir,
            clock,
            session,
            eur: eur.id(),
            usd: usd.id(),
            acme: acme.id(),
            checking: aid(1),
            groceries: aid(2),
            savings_us: aid(3),
            acme_shares: aid(4),
            salary: aid(5),
            food: aid(6),
        }
    }

    /// Closes the book and opens it again in a new session; ids and clock are kept.
    pub fn reopen(self) -> Fixture {
        let Fixture {
            dir,
            clock,
            session,
            eur,
            usd,
            acme,
            checking,
            groceries,
            savings_us,
            acme_shares,
            salary,
            food,
        } = self;
        session.into_store().close().unwrap();
        let book = match kuducash_storage_sqlite::open_book(&dir.path().join("Test.kuducash"), None)
            .unwrap()
        {
            kuducash_storage_sqlite::OpenOutcome::Opened(b) => b,
            _ => panic!("expected Opened"),
        };
        let session = BookSession::new(book, clock.clone(), Arc::new(RandomIds))
            .with_price_env(default_price_env());
        Fixture {
            dir,
            clock,
            session,
            eur,
            usd,
            acme,
            checking,
            groceries,
            savings_us,
            acme_shares,
            salary,
            food,
        }
    }

    /// The fixture with another price environment (and so another device's approvals).
    pub fn with_price_env(mut self, env: Arc<PriceEnv>) -> Fixture {
        self.session = self.session.with_price_env(env);
        self
    }

    pub fn book(&self) -> &Book {
        self.session.store()
    }

    pub fn own_balance(&self, account: AccountId) -> Decimal {
        let splits = self
            .book()
            .read(|r| r.account_split_amounts(account))
            .unwrap();
        own_balance(splits, d(9999, 12, 31)).unwrap()
    }

    pub fn prices_for(&self, txn: TransactionId) -> Vec<Price> {
        self.book().read(|r| r.prices_for_transaction(txn)).unwrap()
    }

    pub fn history_count(&self) -> i64 {
        self.book().history_count_for_tests().unwrap()
    }

    /// One history entry with its changes, through the ports.
    pub fn entry(&self, seq: Seq) -> HistoryEntry {
        BookStore::read(self.book(), |r| r.history_entry(seq))
            .unwrap()
            .unwrap()
    }

    pub fn change_json(&self, seq: Seq) -> Vec<RawChange> {
        self.book().history_change_json_for_tests(seq).unwrap()
    }
}

pub fn split(account: AccountId, value: Decimal, amount: Decimal) -> SplitDraft {
    SplitDraft {
        id: None,
        account,
        value,
        amount,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
    }
}

pub fn draft(
    currency: CommodityId,
    date: Date,
    description: &str,
    splits: &[(AccountId, Decimal, Decimal)],
) -> TransactionDraft {
    TransactionDraft {
        currency,
        post_date: date,
        number: None,
        description: description.to_owned(),
        notes: None,
        splits: splits.iter().map(|(a, v, am)| split(*a, *v, *am)).collect(),
    }
}

/// Records a change of `account`'s last statement as one `Command` entry, standing in for
/// FEAT-RECONCILE's finish command until M7d.
#[allow(dead_code)]
pub fn record_statement(
    f: &Fixture,
    account: AccountId,
    last: Option<kuducash_domain::account::Statement>,
) -> Seq {
    record_account_change(f, account, |a| a.last_statement = last)
}

/// Records `edit` of `account` as one `Command` entry, for states no command can reach.
pub fn record_account_change(
    f: &Fixture,
    account: AccountId,
    edit: impl FnOnce(&mut Account),
) -> Seq {
    use kuducash_app::history::{Change, EntityState, HistoryKind, NewEntry, Summary};
    let now = f.clock.now();
    let entry = NewEntry {
        id: kuducash_app::IdSource::new_uuid(&RandomIds, now).unwrap(),
        recorded_at: now,
        kind: HistoryKind::Command,
        command: "test_statement".into(),
        origin: Origin::Desktop,
        summary: Summary::new("history.update_account"),
        target: None,
        details: None,
    };
    BookStore::write(f.book(), |w| {
        let before = w.accounts_by_id(&[account])?.remove(0);
        let mut after = before.clone();
        edit(&mut after);
        w.record(
            &entry,
            &[Change::update(
                EntityState::Account(before),
                EntityState::Account(after),
            )],
        )
    })
    .unwrap()
}

/// A statement reader that returns a given file whatever the path holds.
pub struct FakeStatementReader {
    pub file: Mutex<kuducash_app::statement::RawStatementFile>,
}

impl FakeStatementReader {
    pub fn new(file: kuducash_app::statement::RawStatementFile) -> Arc<FakeStatementReader> {
        Arc::new(FakeStatementReader {
            file: Mutex::new(file),
        })
    }
}

impl kuducash_app::statement::StatementReader for FakeStatementReader {
    fn identify(
        &self,
        _path: &std::path::Path,
    ) -> Result<Option<kuducash_app::statement::StatementFormat>, kuducash_app::import::ImportError>
    {
        Ok(Some(self.file.lock().unwrap().format))
    }

    fn read(
        &self,
        _path: &std::path::Path,
        job: &kuducash_app::import::ImportJob,
    ) -> Result<kuducash_app::statement::RawStatementFile, kuducash_app::import::ImportError> {
        job.check()
            .map_err(|_| kuducash_app::import::ImportError::Cancelled)?;
        Ok(self.file.lock().unwrap().clone())
    }
}
