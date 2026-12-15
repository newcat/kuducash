//! The change history (DOM-HISTORY): entries, the entities they touch, and the states
//! before and after each change.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use kuducash_domain::account::Account;
use kuducash_domain::book::{BookName, BookSettings};
use kuducash_domain::ids::{AccountId, BookId, CommodityId, PriceId, SplitId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::Price;
use kuducash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::Origin;

/// The position of an entry in the history: strictly increasing, independent of the
/// clock (DOM-HISTORY rule 2).
pub type Seq = i64;

/// The kinds of entity a change can touch (DOM-DATA-MODEL 2.9).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EntityType {
    Account,
    Commodity,
    Transaction,
    Price,
    BookSettings,
    BookMeta,
}

impl EntityType {
    #[must_use]
    pub fn as_text(self) -> &'static str {
        match self {
            EntityType::Account => "account",
            EntityType::Commodity => "commodity",
            EntityType::Transaction => "transaction",
            EntityType::Price => "price",
            EntityType::BookSettings => "book_settings",
            EntityType::BookMeta => "book_meta",
        }
    }

    #[must_use]
    pub fn from_text(text: &str) -> Option<EntityType> {
        Some(match text {
            "account" => EntityType::Account,
            "commodity" => EntityType::Commodity,
            "transaction" => EntityType::Transaction,
            "price" => EntityType::Price,
            "book_settings" => EntityType::BookSettings,
            "book_meta" => EntityType::BookMeta,
            _ => return None,
        })
    }
}

/// One entity, by type and id.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum EntityRef {
    Account(AccountId),
    Commodity(CommodityId),
    Transaction(TransactionId),
    Price(PriceId),
    BookSettings,
    BookMeta,
}

impl EntityRef {
    #[must_use]
    pub fn entity_type(&self) -> EntityType {
        match self {
            EntityRef::Account(_) => EntityType::Account,
            EntityRef::Commodity(_) => EntityType::Commodity,
            EntityRef::Transaction(_) => EntityType::Transaction,
            EntityRef::Price(_) => EntityType::Price,
            EntityRef::BookSettings => EntityType::BookSettings,
            EntityRef::BookMeta => EntityType::BookMeta,
        }
    }

    /// The stored id: the UUID, or `1` for the two single-row entities.
    #[must_use]
    pub fn id_text(&self) -> String {
        match self {
            EntityRef::Account(id) => id.to_string(),
            EntityRef::Commodity(id) => id.to_string(),
            EntityRef::Transaction(id) => id.to_string(),
            EntityRef::Price(id) => id.to_string(),
            EntityRef::BookSettings | EntityRef::BookMeta => "1".to_owned(),
        }
    }
}

/// The book's identity as recorded in the history. `clean_close` and
/// `history_floor_seq` describe the file, not book data, and aren't part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookMetaState {
    pub book_id: BookId,
    pub name: BookName,
    pub created_at: Timestamp,
    pub created_with: String,
}

/// The full state of one entity (a transaction includes its splits).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityState {
    Account(Account),
    Commodity(Commodity),
    Transaction(Transaction),
    Price(Price),
    BookSettings(BookSettings),
    BookMeta(BookMetaState),
}

impl EntityState {
    #[must_use]
    pub fn entity_ref(&self) -> EntityRef {
        match self {
            EntityState::Account(a) => EntityRef::Account(a.id),
            EntityState::Commodity(c) => EntityRef::Commodity(c.id()),
            EntityState::Transaction(t) => EntityRef::Transaction(t.id),
            EntityState::Price(p) => EntityRef::Price(p.id),
            EntityState::BookSettings(_) => EntityRef::BookSettings,
            EntityState::BookMeta(_) => EntityRef::BookMeta,
        }
    }
}

/// One affected entity with its state before and after (`None` for a creation or a
/// deletion).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub entity: EntityRef,
    pub before: Option<EntityState>,
    pub after: Option<EntityState>,
}

impl Change {
    #[must_use]
    pub fn create(state: EntityState) -> Change {
        Change {
            entity: state.entity_ref(),
            before: None,
            after: Some(state),
        }
    }

    #[must_use]
    pub fn update(before: EntityState, after: EntityState) -> Change {
        Change {
            entity: after.entity_ref(),
            before: Some(before),
            after: Some(after),
        }
    }

    #[must_use]
    pub fn delete(state: EntityState) -> Change {
        Change {
            entity: state.entity_ref(),
            before: Some(state),
            after: None,
        }
    }

    /// The change that undoes this one.
    #[must_use]
    pub fn inverse(&self) -> Change {
        Change {
            entity: self.entity,
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }
}

/// The changes that undo `changes`: in reverse order, each one inverted, so that
/// foreign keys hold at every step.
#[must_use]
pub fn inverse_all(changes: &[Change]) -> Vec<Change> {
    changes.iter().rev().map(Change::inverse).collect()
}

/// An account that a history entry touched (FEAT-HISTORY 3.2 and 6.2): the account
/// changed itself, or a transaction had a split in it before or after the change.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TouchedAccount {
    pub account: AccountId,
    /// A split of this account was `Reconciled` before or after a transaction change.
    pub reconciled: bool,
}

/// The accounts `changes` touched, one per account, sorted by account. Undoing an entry
/// touches the same accounts, because its states are the same ones swapped.
#[must_use]
pub fn touched_accounts(changes: &[Change]) -> Vec<TouchedAccount> {
    let mut touched: BTreeMap<AccountId, bool> = BTreeMap::new();
    for change in changes {
        for state in change.before.iter().chain(change.after.iter()) {
            match state {
                EntityState::Account(a) => {
                    touched.entry(a.id).or_insert(false);
                }
                EntityState::Transaction(t) => {
                    for s in &t.splits {
                        let reconciled = matches!(s.reconcile, ReconcileState::Reconciled { .. });
                        *touched.entry(s.account).or_insert(false) |= reconciled;
                    }
                }
                _ => {}
            }
        }
    }
    touched
        .into_iter()
        .map(|(account, reconciled)| TouchedAccount {
            account,
            reconciled,
        })
        .collect()
}

/// The kind of a history entry (DOM-HISTORY rule 2).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum HistoryKind {
    Command,
    Undo,
    Redo,
    Audit,
}

impl HistoryKind {
    #[must_use]
    pub fn as_text(self) -> &'static str {
        match self {
            HistoryKind::Command => "command",
            HistoryKind::Undo => "undo",
            HistoryKind::Redo => "redo",
            HistoryKind::Audit => "audit",
        }
    }

    #[must_use]
    pub fn from_text(text: &str) -> Option<HistoryKind> {
        Some(match text {
            "command" => HistoryKind::Command,
            "undo" => HistoryKind::Undo,
            "redo" => HistoryKind::Redo,
            "audit" => HistoryKind::Audit,
            _ => return None,
        })
    }
}

/// A localisable message key and its parameters (NFR-I18N 7). The parameters are user
/// data, so `Debug` shows only their names.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Summary {
    pub key: String,
    pub params: BTreeMap<String, String>,
}

impl Summary {
    #[must_use]
    pub fn new(key: &str) -> Summary {
        Summary {
            key: key.to_owned(),
            params: BTreeMap::new(),
        }
    }

    /// Adds one parameter.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<String>) -> Summary {
        self.params.insert(name.to_owned(), value.into());
        self
    }
}

impl fmt::Debug for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Summary")
            .field("key", &self.key)
            .field("params", &self.params.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// An entry about to be appended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    pub id: Uuid,
    pub recorded_at: Timestamp,
    pub kind: HistoryKind,
    pub command: String,
    pub origin: Origin,
    pub summary: Summary,
    pub target: Option<Seq>,
    /// A record kept with the entry, such as an import's report (FEAT-IMPORT-GNUCASH 12.4).
    pub details: Option<EntryDetails>,
}

/// What an entry can keep beyond its summary and changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryDetails {
    /// The report of an imported book, as shown at the end of the import.
    ImportReport(crate::import::ImportReport),
}

/// An entry as stored. `changes` is empty in paged listings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub seq: Seq,
    pub id: Uuid,
    pub recorded_at: Timestamp,
    pub kind: HistoryKind,
    pub command: String,
    pub origin: Origin,
    pub summary: Summary,
    pub target: Option<Seq>,
    /// Whether the entry keeps `EntryDetails`; `StoreRead::entry_details` reads them.
    pub has_details: bool,
    pub changes: Vec<Change>,
}

/// The types of the book-wide history's Type filter (FEAT-HISTORY 3.2).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum HistoryType {
    Transactions,
    Accounts,
    Prices,
    /// Book settings, the book itself, commodities, and every `Audit` entry.
    Book,
}

impl HistoryType {
    /// The stored entity types this type covers.
    #[must_use]
    pub fn entity_types(self) -> &'static [EntityType] {
        match self {
            HistoryType::Transactions => &[EntityType::Transaction],
            HistoryType::Accounts => &[EntityType::Account],
            HistoryType::Prices => &[EntityType::Price],
            HistoryType::Book => &[
                EntityType::BookSettings,
                EntityType::BookMeta,
                EntityType::Commodity,
            ],
        }
    }
}

/// Filters of the book-wide history; they combine with AND. `from` is inclusive, `to`
/// exclusive.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HistoryFilter {
    pub from: Option<Timestamp>,
    pub to: Option<Timestamp>,
    pub origin: Option<Origin>,
    pub command: Option<String>,
    pub entity_type: Option<HistoryType>,
    /// Entries that touched this account (FEAT-HISTORY 3.2).
    pub account: Option<AccountId>,
    /// Entries after this one in which a split of `account` was Reconciled before or
    /// after the change (FEAT-HISTORY 6.2). Requires `account`.
    pub reconciled_since: Option<Seq>,
}

/// A page of the book-wide history (DOM-HISTORY rule 14): newest first, entries older
/// than `before_seq`, filtered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryQuery {
    pub before_seq: Option<Seq>,
    pub limit: u32,
    pub filter: HistoryFilter,
}

/// One row of the book-wide history: an entry without its states (FEAT-HISTORY 8.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    pub seq: Seq,
    pub recorded_at: Timestamp,
    pub kind: HistoryKind,
    pub command: String,
    pub origin: Origin,
    pub summary: Summary,
    pub target: Option<Seq>,
    pub change_count: u64,
    /// A `Command` entry that is currently undone and not redone (DOM-HISTORY rule 6).
    pub undone: bool,
    /// Whether the entry keeps `EntryDetails` (an import's report).
    pub has_details: bool,
}

/// How many entities of one type an entry added, changed and removed (FEAT-HISTORY 4.4).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct ChangeCount {
    pub entity: EntityType,
    pub added: u64,
    pub changed: u64,
    pub removed: u64,
}

/// The header of one entry's view (FEAT-HISTORY 4.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryHeader {
    pub row: HistoryRow,
    /// For undo and redo entries: whether the entry they target still exists.
    pub target_exists: bool,
    pub counts: Vec<ChangeCount>,
}

/// A split's amount with the sign of its account's register (FEAT-REGISTER 4.2) under
/// the requested sign mode.
#[derive(Clone, PartialEq, Eq)]
pub struct ShownLine {
    pub split: SplitId,
    pub amount: Decimal,
}

// Amounts are financial data (NFR-SECURITY 9).
impl fmt::Debug for ShownLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShownLine")
            .field("split", &self.split)
            .finish_non_exhaustive()
    }
}

/// One change as the history views show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeView {
    pub change: Change,
    /// A transaction price saved from a transaction that the same entry changed
    /// (FEAT-HISTORY 4.3).
    pub derived_from: Option<TransactionId>,
    /// For transaction states: each split's shown amount. Empty otherwise.
    pub before_shown: Vec<ShownLine>,
    pub after_shown: Vec<ShownLine>,
}

/// An item referenced by a state that no longer exists, with its name in its most recent
/// recorded state (FEAT-HISTORY 5.4).
#[derive(Clone, PartialEq, Eq)]
pub struct DeletedRef {
    pub entity: EntityRef,
    pub name: String,
    /// For an account, its last recorded state: the views need its commodity and class
    /// to show its lines' currency and direction.
    pub account: Option<Account>,
}

impl fmt::Debug for DeletedRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeletedRef")
            .field("entity", &self.entity)
            .finish_non_exhaustive()
    }
}

/// A page of one entry's changes (FEAT-HISTORY 4.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangePage {
    pub total: u64,
    pub offset: u64,
    pub changes: Vec<ChangeView>,
    pub deleted: Vec<DeletedRef>,
}

/// One entry in the history of one item, with only that item's changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemEntry {
    pub row: HistoryRow,
    pub changes: Vec<ChangeView>,
}

/// The history of one transaction, account or price (FEAT-HISTORY 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemHistory {
    /// The current state, or the last recorded one if the item was deleted.
    pub state: EntityState,
    /// When the item was deleted, if it doesn't exist now.
    pub deleted_at: Option<Timestamp>,
    /// Newest first.
    pub entries: Vec<ItemEntry>,
    /// The page reaches the item's creation.
    pub complete: bool,
    /// Older entries exist beyond this page.
    pub more: bool,
    pub deleted: Vec<DeletedRef>,
}

/// When the history was last shortened, and before which date (FEAT-HISTORY 3.7).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct HistoryFloor {
    pub before: jiff::civil::Date,
    pub removed_at: Timestamp,
}

/// Where the changes since an account's last reconciliation start (FEAT-HISTORY 6.1).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct ReconciliationPoint {
    /// The entry that finished the last reconciliation; with `shortened`, the one before
    /// the oldest remaining entry.
    pub since: Seq,
    pub statement_date: jiff::civil::Date,
    /// The entry was removed by shortening (FEAT-HISTORY 6.4).
    pub shortened: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuducash_domain::transaction::Split;
    use proptest::prelude::*;

    fn acc(n: u128) -> AccountId {
        AccountId::from_uuid(Uuid::from_u128(n))
    }

    fn split(n: u128, account: AccountId, reconcile: ReconcileState) -> Split {
        Split {
            id: SplitId::from_uuid(Uuid::from_u128(1000 + n)),
            account,
            value: Decimal::ONE,
            amount: Decimal::ONE,
            memo: String::new(),
            action: None,
            reconcile,
            bank_ref: None,
        }
    }

    fn txn(splits: Vec<Split>) -> EntityState {
        EntityState::Transaction(Transaction {
            id: TransactionId::from_uuid(Uuid::from_u128(77)),
            currency: CommodityId::from_uuid(Uuid::from_u128(5)),
            post_date: jiff::civil::date(2026, 11, 28),
            entered_at: "2026-11-28T10:00:00Z".parse().unwrap(),
            number: None,
            description: "REWE Markt".into(),
            notes: None,
            splits,
            void: None,
        })
    }

    fn touched(account: AccountId, reconciled: bool) -> TouchedAccount {
        TouchedAccount {
            account,
            reconciled,
        }
    }

    const NOT: ReconcileState = ReconcileState::NotReconciled;

    #[test]
    fn touched_accounts_of_a_transaction_move() {
        let (checking, savings, groceries) = (acc(1), acc(2), acc(3));
        let change = Change::update(
            txn(vec![split(1, checking, NOT), split(2, groceries, NOT)]),
            txn(vec![split(1, savings, NOT), split(2, groceries, NOT)]),
        );
        let mut want = vec![
            touched(checking, false),
            touched(savings, false),
            touched(groceries, false),
        ];
        want.sort_by_key(|t| t.account);
        assert_eq!(touched_accounts(&[change]), want);
    }

    #[test]
    fn touched_accounts_marks_reconciled_before_or_after() {
        let (checking, groceries) = (acc(1), acc(3));
        let reconciled = ReconcileState::Reconciled {
            on: jiff::civil::date(2026, 11, 30),
        };
        let change = Change::update(
            txn(vec![
                split(1, checking, reconciled),
                split(2, groceries, NOT),
            ]),
            txn(vec![split(1, checking, NOT), split(2, groceries, NOT)]),
        );
        assert_eq!(
            touched_accounts(&[change]),
            vec![touched(checking, true), touched(groceries, false)]
        );
    }

    #[test]
    fn touched_accounts_of_an_account_change() {
        let state = EntityState::Account(test_account(acc(9)));
        assert_eq!(
            touched_accounts(&[Change::create(state)]),
            vec![touched(acc(9), false)]
        );
    }

    #[test]
    fn touched_accounts_ignore_prices_and_settings() {
        let eur = Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(5)), "EUR").unwrap();
        let change = Change::create(EntityState::Commodity(eur));
        assert!(touched_accounts(&[change]).is_empty());
    }

    fn test_account(id: AccountId) -> Account {
        let eur = Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(5)), "EUR").unwrap();
        Account::new(
            id,
            kuducash_domain::account::AccountName::parse("Checking").unwrap(),
            kuducash_domain::account::AccountClass::Asset,
            None,
            &eur,
            None,
        )
        .unwrap()
    }

    fn state_strategy() -> impl Strategy<Value = ReconcileState> {
        prop_oneof![
            Just(ReconcileState::NotReconciled),
            Just(ReconcileState::Cleared),
            Just(ReconcileState::Reconciled {
                on: jiff::civil::date(2026, 1, 31)
            }),
        ]
    }

    fn splits_strategy() -> impl Strategy<Value = Vec<Split>> {
        proptest::collection::vec((0u128..5, state_strategy()), 1..5).prop_map(|v| {
            v.into_iter()
                .enumerate()
                .map(|(i, (a, s))| split(i as u128, acc(a), s))
                .collect()
        })
    }

    proptest! {
        #[test]
        fn touched_accounts_of_an_undo_equal_the_original(
            before in proptest::option::of(splits_strategy()),
            after in proptest::option::of(splits_strategy()),
        ) {
            prop_assume!(before.is_some() || after.is_some());
            let change = Change {
                entity: EntityRef::Transaction(TransactionId::from_uuid(Uuid::from_u128(77))),
                before: before.map(txn),
                after: after.map(txn),
            };
            let changes = vec![change];
            prop_assert_eq!(touched_accounts(&changes), touched_accounts(&inverse_all(&changes)));
        }
    }
}
