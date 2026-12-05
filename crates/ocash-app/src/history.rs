//! The change history (DOM-HISTORY): entries, the entities they touch, and the states
//! before and after each change.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use ocash_domain::account::Account;
use ocash_domain::book::{BookName, BookSettings};
use ocash_domain::ids::{AccountId, BookId, CommodityId, PriceId, TransactionId};
use ocash_domain::money::Commodity;
use ocash_domain::price::Price;
use ocash_domain::transaction::Transaction;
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
    pub changes: Vec<Change>,
}

/// A page of the book-wide history (DOM-HISTORY rule 14): newest first, entries older
/// than `before_seq`, optionally filtered. `from` is inclusive, `to` exclusive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryQuery {
    pub before_seq: Option<Seq>,
    pub limit: u32,
    pub from: Option<Timestamp>,
    pub to: Option<Timestamp>,
    pub origin: Option<Origin>,
    pub command: Option<String>,
}
