//! A session on one open book: every command and query goes through it (ADR 0003).

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jiff::civil::Date;
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::{Price, PriceSource};
use kuducash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::history::{Change, HistoryKind, NewEntry, Seq, Summary};
use crate::ports::{BookStore, StoreWrite};
use crate::price_run::PriceEnv;
use crate::{AppError, Clock, IdSource, Origin};

/// The application's handle on one open book. In web mode every browser tab shares one
/// session per book, so they share one history (DOM-HISTORY rule 12).
pub struct BookSession<S: BookStore> {
    store: S,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdSource>,
    /// Commands run one at a time, so a command's reads, backups and writes see no other
    /// command in between.
    serial: Mutex<()>,
    /// Set while the file is rewritten: reads work, changes fail with `app.book_busy`.
    read_only: AtomicBool,
    /// What price commands need from the process; `None` when there is none.
    price_env: Option<Arc<PriceEnv>>,
}

/// The result of a successful command and the `seq` of its history entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Committed<T> {
    pub value: T,
    pub seq: Seq,
}

/// A transaction as entered, before the system adds ids and the entry time.
#[derive(Clone, PartialEq, Eq)]
pub struct TransactionDraft {
    pub currency: CommodityId,
    pub post_date: Date,
    pub number: Option<String>,
    pub description: String,
    pub notes: Option<String>,
    pub splits: Vec<SplitDraft>,
}

/// One split as entered. `id` is `None` for a new split, or the id of a split of the
/// transaction being edited.
#[derive(Clone, PartialEq, Eq)]
pub struct SplitDraft {
    pub id: Option<SplitId>,
    pub account: AccountId,
    pub value: Decimal,
    pub amount: Decimal,
    pub memo: String,
    pub action: Option<String>,
    pub reconcile: ReconcileState,
}

impl fmt::Debug for TransactionDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransactionDraft")
            .field("currency", &self.currency)
            .field("post_date", &self.post_date)
            .field("description", &"[redacted]")
            .field("splits", &self.splits)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for SplitDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SplitDraft")
            .field("id", &self.id)
            .field("account", &self.account)
            .field("value", &"[redacted]")
            .field("amount", &"[redacted]")
            .field("reconcile", &self.reconcile)
            .finish_non_exhaustive()
    }
}

/// Which commodity a new account uses: a currency by ISO code (added to the book when
/// first used, DOM-MONEY rule 2) or a commodity the book has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommodityChoice {
    Currency(String),
    Existing(CommodityId),
}

/// A new account (DOM-ACCOUNT rule 1). `kind: None` means the class's default.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountDraft {
    pub name: AccountName,
    pub class: AccountClass,
    pub kind: Option<AccountKind>,
    pub commodity: CommodityChoice,
    pub parent: Option<AccountId>,
    pub placeholder: bool,
    pub hidden: bool,
    pub code: Option<String>,
    pub description: Option<String>,
    pub notes: Option<String>,
    pub statement_ref: Option<String>,
}

impl fmt::Debug for AccountDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountDraft")
            .field("class", &self.class)
            .field("kind", &self.kind)
            .field("commodity", &self.commodity)
            .field("parent", &self.parent)
            .finish_non_exhaustive()
    }
}

/// One account of the setup flow's step 3 (FEAT-BOOK-CREATE 2). `starting_balance` is
/// the balance in plain sign, which for Asset and Liability accounts is the raw split
/// amount (DOM-ACCOUNT rule 17): a credit card owing 312.40 is `-312.40`.
#[derive(Clone, PartialEq, Eq)]
pub struct SetUpAccountRow {
    pub name: AccountName,
    pub class: AccountClass,
    pub kind: AccountKind,
    /// An ISO 4217 code; added to the book when first used.
    pub currency: String,
    pub starting_balance: Option<Decimal>,
}

impl fmt::Debug for SetUpAccountRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SetUpAccountRow")
            .field("class", &self.class)
            .field("kind", &self.kind)
            .field("starting_balance", &"[redacted]")
            .finish_non_exhaustive()
    }
}

/// The names the core stores for starting balances, in the UI language (NFR-I18N 7):
/// the opening-balance account ("Starting balances") and the transaction description
/// ("Starting balance").
#[derive(Clone, PartialEq, Eq)]
pub struct StartingBalanceLabels {
    pub account_name: String,
    pub description: String,
}

impl fmt::Debug for StartingBalanceLabels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StartingBalanceLabels([redacted])")
    }
}

/// A starting balance entered with a new account (FEAT-ACCOUNTS 4.1): the account's
/// balance in plain sign, which is the raw split amount for Asset and Liability accounts.
#[derive(Clone, PartialEq, Eq)]
pub struct StartingBalance {
    pub amount: Decimal,
    pub as_of: Date,
    pub labels: StartingBalanceLabels,
}

impl fmt::Debug for StartingBalance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StartingBalance([redacted])")
    }
}

/// One starting-balance transaction (FEAT-ACCOUNTS 4.4). `amount` is the account's split
/// amount.
#[derive(Clone, PartialEq, Eq)]
pub struct StartingBalanceRow {
    pub account: AccountId,
    pub transaction: TransactionId,
    pub amount: Decimal,
    pub date: Date,
}

impl fmt::Debug for StartingBalanceRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StartingBalanceRow")
            .field("account", &self.account)
            .field("transaction", &self.transaction)
            .finish_non_exhaustive()
    }
}

/// Where the sub-accounts of a deleted account go (FEAT-ACCOUNTS 7.2).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ParentChoice {
    TopLevel,
    Account(AccountId),
}

/// A new security (DOM-MONEY rule 3).
#[derive(Clone, PartialEq, Eq)]
pub struct SecurityDraft {
    pub namespace: String,
    pub symbol: String,
    pub name: String,
    pub scale: u8,
}

impl fmt::Debug for SecurityDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecurityDraft")
            .field("symbol", &"[redacted]")
            .field("name", &"[redacted]")
            .field("scale", &self.scale)
            .finish_non_exhaustive()
    }
}

/// A security as entered (FEAT-COMMODITIES 2.2); the core applies the defaults of 2.3.
#[derive(Clone, PartialEq, Eq)]
pub struct SecurityInput {
    pub name: String,
    pub isin: Option<String>,
    pub symbol: Option<String>,
    pub exchange: Option<String>,
    pub scale: u8,
}

impl fmt::Debug for SecurityInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecurityInput")
            .field("name", &"[redacted]")
            .field("symbol", &"[redacted]")
            .field("scale", &self.scale)
            .finish_non_exhaustive()
    }
}

/// The account created with a security, to hold it (FEAT-COMMODITIES 2.5).
#[derive(Clone, PartialEq, Eq)]
pub struct SecurityAccountDraft {
    pub name: AccountName,
    pub parent: Option<AccountId>,
}

impl fmt::Debug for SecurityAccountDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecurityAccountDraft")
            .field("parent", &self.parent)
            .finish_non_exhaustive()
    }
}

/// A new security and, if asked for, its account.
#[derive(Clone, PartialEq, Eq)]
pub struct CreatedSecurity {
    pub security: Commodity,
    pub account: Option<Account>,
}

impl fmt::Debug for CreatedSecurity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreatedSecurity")
            .field("security", &self.security.id())
            .field("account", &self.account.as_ref().map(|a| a.id))
            .finish()
    }
}

/// A price provider as entered: validated into a `PriceProvider` by the commands.
#[derive(Clone, PartialEq, Eq)]
pub struct ProviderDraft {
    pub name: String,
    pub source: String,
    pub allowed_hosts: Vec<String>,
}

// Sources are never logged (NFR-SECURITY 9).
impl fmt::Debug for ProviderDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ProviderDraft([redacted])")
    }
}

/// A commodity's price lookup as entered (DOM-PRICE-PROVIDER 2): the provider, the ISIN
/// as typed, and the provider's parameters in order.
#[derive(Clone, PartialEq, Eq)]
pub struct LookupDraft {
    pub provider: Option<kuducash_domain::ids::PriceProviderId>,
    pub isin: Option<String>,
    pub params: Vec<(String, String)>,
}

impl fmt::Debug for LookupDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LookupDraft")
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

/// The result of `set_price` and `edit_price`: the price, and the one it overwrote
/// (FEAT-PRICES 3.6).
#[derive(Clone, PartialEq, Eq)]
pub struct PriceSet {
    pub price: Price,
    pub replaced: Option<Price>,
}

impl fmt::Debug for PriceSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PriceSet")
            .field("price", &self.price)
            .field("replaced", &self.replaced)
            .finish()
    }
}

/// What an edit may change in a price (FEAT-PRICES 6.3): the commodity stays.
#[derive(Clone, PartialEq, Eq)]
pub struct PriceEdit {
    pub currency: CommodityId,
    pub date: Date,
    pub value: Decimal,
}

impl fmt::Debug for PriceEdit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PriceEdit")
            .field("currency", &self.currency)
            .field("date", &self.date)
            .field("value", &"[redacted]")
            .finish()
    }
}

/// A price entered by the user or brought in by an import or a quote source.
#[derive(Clone, PartialEq, Eq)]
pub struct PriceDraft {
    pub commodity: CommodityId,
    pub currency: CommodityId,
    pub date: Date,
    pub value: Decimal,
    pub source: PriceSource,
}

impl fmt::Debug for PriceDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PriceDraft")
            .field("commodity", &self.commodity)
            .field("currency", &self.currency)
            .field("date", &self.date)
            .field("value", &"[redacted]")
            .field("source", &self.source)
            .finish()
    }
}

/// An edited transaction, and whether the edit touched a reconciled split
/// (DOM-TRANSACTION rule 17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionEdit {
    pub transaction: Transaction,
    pub reconciled_split_changed: bool,
}

/// What a command hands back to be recorded: its result, summary and changes.
pub(crate) struct Outcome<T> {
    pub value: T,
    pub summary: Summary,
    pub changes: Vec<Change>,
}

impl<S: BookStore> BookSession<S> {
    pub fn new(store: S, clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>) -> BookSession<S> {
        BookSession {
            store,
            clock,
            ids,
            serial: Mutex::new(()),
            read_only: AtomicBool::new(false),
            price_env: None,
        }
    }

    /// The session with the process's price environment.
    #[must_use]
    pub fn with_price_env(mut self, env: Arc<PriceEnv>) -> BookSession<S> {
        self.price_env = Some(env);
        self
    }

    /// The price environment, if the process has one.
    #[must_use]
    pub fn price_env(&self) -> Option<&Arc<PriceEnv>> {
        self.price_env.as_ref()
    }

    #[must_use]
    pub fn store(&self) -> &S {
        &self.store
    }

    #[must_use]
    pub fn into_store(self) -> S {
        self.store
    }

    pub(crate) fn clock(&self) -> &dyn Clock {
        self.clock.as_ref()
    }

    pub(crate) fn new_id(&self) -> Result<Uuid, AppError> {
        self.ids.new_uuid(self.clock.now())
    }

    /// Runs a change that is not part of the book's history, such as a price provider
    /// (DOM-PRICE-PROVIDER 4): one SQL transaction, no history entry, no undo target.
    pub(crate) fn configure<T>(
        &self,
        f: impl FnOnce(&dyn StoreWrite) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let _serial = self.serial()?;
        self.store.write(f)
    }

    /// Waits for the command running now, then refuses changes when the book is read-only.
    pub(crate) fn serial(&self) -> Result<MutexGuard<'_, ()>, AppError> {
        let guard = self.serial.lock().unwrap_or_else(PoisonError::into_inner);
        if self.read_only.load(Ordering::SeqCst) {
            return Err(AppError::BookBusy);
        }
        Ok(guard)
    }

    /// Turns read-only on or off. Turning it on waits for a running command to finish.
    pub fn set_read_only(&self, on: bool) {
        let _guard = self.serial.lock().unwrap_or_else(PoisonError::into_inner);
        self.read_only.store(on, Ordering::SeqCst);
    }

    /// Records a file-level operation that changed no rows, such as protecting the book
    /// (DOM-HISTORY rule 13).
    pub fn record_audit(
        &self,
        origin: Origin,
        command: &str,
        summary: Summary,
    ) -> Result<(), AppError> {
        self.audit(origin, command, |_| {
            Ok(Outcome {
                summary,
                value: (),
                changes: Vec::new(),
            })
        })
        .map(|_| ())
    }

    /// A new history entry stamped with the clock and a new id.
    pub(crate) fn entry(
        &self,
        kind: HistoryKind,
        command: &str,
        origin: Origin,
        summary: Summary,
        target: Option<Seq>,
    ) -> Result<NewEntry, AppError> {
        Ok(NewEntry {
            id: self.new_id()?,
            recorded_at: self.clock.now(),
            kind,
            command: command.to_owned(),
            origin,
            summary,
            target,
            details: None,
        })
    }

    /// Runs one command: `f` validates and builds its changes inside one SQL
    /// transaction, and they are recorded with one `Command` entry (DOM-HISTORY rule 1).
    /// If anything fails, nothing is stored.
    pub(crate) fn command<T>(
        &self,
        origin: Origin,
        command: &str,
        f: impl FnOnce(&dyn StoreWrite) -> Result<Outcome<T>, AppError>,
    ) -> Result<Committed<T>, AppError> {
        self.run(HistoryKind::Command, origin, command, f)
    }

    /// Runs a file-level operation recorded as an `Audit` entry, which undo skips
    /// (DOM-HISTORY rule 13).
    pub(crate) fn audit<T>(
        &self,
        origin: Origin,
        command: &str,
        f: impl FnOnce(&dyn StoreWrite) -> Result<Outcome<T>, AppError>,
    ) -> Result<Committed<T>, AppError> {
        self.run(HistoryKind::Audit, origin, command, f)
    }

    fn run<T>(
        &self,
        kind: HistoryKind,
        origin: Origin,
        command: &str,
        f: impl FnOnce(&dyn StoreWrite) -> Result<Outcome<T>, AppError>,
    ) -> Result<Committed<T>, AppError> {
        let _serial = self.serial()?;
        self.store.write(|w| {
            let outcome = f(w)?;
            let entry = self.entry(kind, command, origin, outcome.summary, None)?;
            let seq = w.record(&entry, &outcome.changes)?;
            Ok(Committed {
                value: outcome.value,
                seq,
            })
        })
    }
}
