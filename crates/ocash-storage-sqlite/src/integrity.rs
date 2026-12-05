//! The integrity check after an unclean close (DOM-BOOK rule 20). The domain-invariant
//! part of the check is added with the application layer.

use std::path::PathBuf;

use rusqlite::Connection;

use crate::StorageError;

/// One problem the check found. SQLite's messages name pages and tables, not user data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrityProblem {
    /// A line of `PRAGMA integrity_check` other than `ok`.
    Sqlite(String),
    /// A row whose foreign key points nowhere.
    ForeignKey { table: String, rowid: i64 },
    /// The book metadata or a valid format version is missing.
    MissingBookMeta,
}

/// Why a book can't be opened as it is, and the newest backup to fall back on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageReport {
    pub problems: Vec<IntegrityProblem>,
    pub latest_backup: Option<PathBuf>,
}

/// SQLite's structural check plus the foreign-key check; empty when all is well.
pub(crate) fn check(conn: &Connection) -> Result<Vec<IntegrityProblem>, StorageError> {
    let mut problems = Vec::new();
    let mut stmt = conn.prepare("PRAGMA integrity_check")?;
    for line in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let line = line?;
        if line != "ok" {
            problems.push(IntegrityProblem::Sqlite(line));
        }
    }
    let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
    let rows = stmt.query_map([], |r| {
        Ok(IntegrityProblem::ForeignKey {
            table: r.get(0)?,
            rowid: r.get::<_, Option<i64>>(1)?.unwrap_or(-1),
        })
    })?;
    for row in rows {
        problems.push(row?);
    }
    Ok(problems)
}
