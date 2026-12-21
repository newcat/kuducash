//! The full integrity check (DOM-BOOK rule 20, DOM-DATA-MODEL §3.4): SQLite's own
//! checks, the domain invariants, and the derived data, which is repaired.

use std::collections::HashMap;

use kuducash_app::history::EntityType;
pub use kuducash_app::integrity::IntegrityProblem;
use kuducash_app::integrity::Repair;
use kuducash_domain::account::AccountTree;
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_domain::price::validate_price;
use kuducash_domain::transaction::{Catalog, validate};
use rusqlite::Connection;

use crate::book::BookReader;
use crate::repo::{parse_id, scale_from_column};
use crate::sql::queries;
use crate::text_index;
use crate::{StorageError, checkpoint};

pub use kuducash_app::open::DamageReport;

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

fn invariant(entity: EntityType, id: String, code: &'static str) -> IntegrityProblem {
    IntegrityProblem::Invariant { entity, id, code }
}

/// The domain invariants of every account, transaction and price (DOM-TRANSACTION-AC15).
/// A row that doesn't decode is reported as a problem too.
pub(crate) fn check_domain(conn: &Connection) -> Result<Vec<IntegrityProblem>, StorageError> {
    let r = BookReader::new(conn);
    let mut problems = Vec::new();
    // A commodity or provider row that breaks the domain rules is damage, not an error.
    let commodities: HashMap<_, _> = match r.commodities() {
        Ok(all) => all.into_iter().map(|c| (c.id(), c)).collect(),
        Err(e) => {
            problems.push(invariant(EntityType::Commodity, String::new(), e.code()));
            return Ok(problems);
        }
    };
    if let Err(e) = r.price_providers() {
        problems.push(IntegrityProblem::Sqlite(format!(
            "price_provider: {}",
            e.code()
        )));
    }
    let accounts = match r.accounts() {
        Ok(a) => a,
        Err(e) => {
            problems.push(invariant(EntityType::Account, String::new(), e.code()));
            return Ok(problems);
        }
    };
    let by_id: HashMap<AccountId, _> = accounts.iter().map(|a| (a.id, a)).collect();
    for a in &accounts {
        let result = match commodities.get(&a.commodity) {
            None => Err(kuducash_domain::account::AccountError::CommodityMustBeCurrency),
            Some(c) => a.validate_fields(c),
        };
        if let Err(e) = result {
            problems.push(invariant(EntityType::Account, a.id.to_string(), e.code()));
        }
        if let Some(parent) = a.parent {
            match by_id.get(&parent) {
                None => problems.push(invariant(
                    EntityType::Account,
                    a.id.to_string(),
                    "account.parent_not_found",
                )),
                Some(p) if p.class != a.class => problems.push(invariant(
                    EntityType::Account,
                    a.id.to_string(),
                    "account.class_mismatch",
                )),
                Some(_) => {}
            }
        }
    }
    let tree = AccountTree::new(accounts, []);
    let catalog = Catalog {
        tree: &tree,
        commodities: &commodities,
    };
    let mut stmt = conn.prepare(queries::SELECT_TXN_IDS)?;
    let ids = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for id in ids {
        let parsed = parse_id(&id, TransactionId::parse, "txn", "id")?;
        match r.transaction(parsed) {
            Ok(Some(t)) => {
                if let Err(errors) = validate(&t, &catalog) {
                    for e in errors {
                        problems.push(invariant(EntityType::Transaction, id.clone(), e.code()));
                    }
                }
            }
            Ok(None) => {}
            Err(e) => problems.push(invariant(EntityType::Transaction, id.clone(), e.code())),
        }
    }
    match r.prices() {
        Ok(prices) => {
            for p in prices {
                if let Err(errors) = validate_price(&p, &commodities) {
                    for e in errors {
                        problems.push(invariant(EntityType::Price, p.id.to_string(), e.code()));
                    }
                }
            }
        }
        Err(e) => problems.push(invariant(EntityType::Price, String::new(), e.code())),
    }
    Ok(problems)
}

/// Rebuilds the derived data (DOM-DATA-MODEL §3) and reports what was wrong. Stored
/// checkpoints may be fewer than possible (they are filled lazily); each one that exists
/// must match.
pub(crate) fn repair_derived(conn: &Connection) -> Result<Vec<Repair>, StorageError> {
    let mut repairs = Vec::new();
    let wrong: i64 = conn.query_row(queries::COUNT_ORDERING_MISMATCHES, [], |r| r.get(0))?;
    if wrong > 0 {
        conn.execute(queries::REPAIR_ORDERING_COPIES, [])?;
        repairs.push(Repair::OrderingCopies {
            splits: u64::try_from(wrong).map_err(|_| StorageError::InvalidInput)?,
        });
    }
    let mut stmt = conn.prepare(queries::SELECT_ACCOUNT_SCALES)?;
    let accounts = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u8>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (account, scale) in accounts {
        let expected =
            checkpoint::expected(conn, &account, scale_from_column(scale, "commodity")?)?;
        let stored = checkpoint::stored(conn, &account)?;
        let consistent =
            stored.len() <= expected.len() && stored.iter().zip(&expected).all(|(s, e)| s == e);
        if !consistent {
            checkpoint::replace(conn, &account, &expected)?;
            repairs.push(Repair::Checkpoints {
                account: parse_id(&account, AccountId::parse, "account", "id")?,
            });
        }
    }
    let expected = text_index::expected(conn)?;
    if text_index::stored(conn)? != expected {
        text_index::replace(conn, &expected)?;
        repairs.push(Repair::TextIndex);
    }
    Ok(repairs)
}
