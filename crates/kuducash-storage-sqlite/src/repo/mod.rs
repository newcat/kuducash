//! Reading and writing domain entities (DOM-DATA-MODEL §2). Storage stores what the
//! application layer has validated; it only refuses values it can't store faithfully.

pub(crate) mod account;
pub(crate) mod commodity;
pub(crate) mod price;
pub(crate) mod price_provider;
pub(crate) mod report;
pub(crate) mod transaction;

use kuducash_domain::money::Scale;
use rusqlite::{Connection, OptionalExtension};

use crate::StorageError;
use crate::sql::queries;

pub(crate) fn corrupt(table: &'static str, column: &'static str) -> StorageError {
    StorageError::CorruptRow { table, column }
}

/// An id column, parsed with the id type's own parser.
pub(crate) fn parse_id<T, E>(
    text: &str,
    parse: impl FnOnce(&str) -> Result<T, E>,
    table: &'static str,
    column: &'static str,
) -> Result<T, StorageError> {
    parse(text).map_err(|_| corrupt(table, column))
}

pub(crate) fn scale_from_column(scale: u8, table: &'static str) -> Result<Scale, StorageError> {
    Scale::new(scale).map_err(|_| corrupt(table, "scale"))
}

/// The scale of a commodity; a missing one is a constraint error, as its FK would be.
pub(crate) fn commodity_scale(conn: &Connection, id: &str) -> Result<Scale, StorageError> {
    let scale: Option<u8> = conn
        .query_row(queries::SELECT_COMMODITY_SCALE, [id], |r| r.get(0))
        .optional()?;
    let scale = scale.ok_or(StorageError::Constraint)?;
    scale_from_column(scale, "commodity")
}

/// The scale of an account's commodity.
pub(crate) fn account_scale(conn: &Connection, id: &str) -> Result<Scale, StorageError> {
    let scale: Option<u8> = conn
        .query_row(queries::SELECT_ACCOUNT_SCALE, [id], |r| r.get(0))
        .optional()?;
    let scale = scale.ok_or(StorageError::Constraint)?;
    scale_from_column(scale, "commodity")
}

/// `NotFound` when an update or delete touched no row.
pub(crate) fn expect_one(changed: usize) -> Result<(), StorageError> {
    if changed == 0 {
        Err(StorageError::NotFound)
    } else {
        Ok(())
    }
}
