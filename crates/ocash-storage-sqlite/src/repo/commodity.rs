use ocash_domain::money::Commodity;
use rusqlite::{Connection, params};

use crate::StorageError;
use crate::sql::queries;

/// Stores a commodity with its normalised symbol key (DOM-DATA-MODEL 1.7).
pub(crate) fn insert(conn: &Connection, c: &Commodity) -> Result<(), StorageError> {
    conn.execute(
        queries::INSERT_COMMODITY,
        params![
            c.id().to_string(),
            c.namespace().as_str(),
            c.symbol(),
            c.symbol_key(),
            c.name(),
            c.scale().get(),
        ],
    )?;
    Ok(())
}
