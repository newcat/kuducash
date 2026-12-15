//! The result of a full integrity check (DOM-BOOK rule 20, DOM-DATA-MODEL §3.4).

use kuducash_domain::ids::AccountId;

use crate::history::EntityType;

/// One problem the check found. Messages name pages, tables, ids and codes, never user
/// data (NFR-SECURITY 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrityProblem {
    /// A line of SQLite's `PRAGMA integrity_check` other than `ok`.
    Sqlite(String),
    /// A row whose foreign key points nowhere.
    ForeignKey { table: String, rowid: i64 },
    /// The book metadata or a valid format version is missing.
    MissingBookMeta,
    /// An entity breaks a domain invariant (DOM-TRANSACTION-AC15), or doesn't decode.
    Invariant {
        entity: EntityType,
        id: String,
        code: &'static str,
    },
}

/// Derived data the check found wrong and rebuilt; a repair doesn't make a book damaged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repair {
    /// Splits whose ordering copies differed from their transaction.
    OrderingCopies { splits: u64 },
    /// An account whose balance checkpoints were wrong.
    Checkpoints { account: AccountId },
    /// The text index of search and suggestions was wrong.
    TextIndex,
}

/// What the check found and what it repaired.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IntegrityReport {
    pub problems: Vec<IntegrityProblem>,
    pub repairs: Vec<Repair>,
}
