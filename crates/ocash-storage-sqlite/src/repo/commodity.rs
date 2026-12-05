use ocash_domain::ids::CommodityId;
use ocash_domain::money::{Commodity, Namespace};
use rusqlite::{Connection, params};

use super::{corrupt, expect_one, parse_id};
use crate::StorageError;
use crate::book::{BookReader, BookWriter};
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

impl BookReader<'_> {
    /// Every commodity of the book.
    pub fn commodities(&self) -> Result<Vec<Commodity>, StorageError> {
        let mut stmt = self.conn().prepare(queries::SELECT_COMMODITIES)?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, u8>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, namespace, symbol, name, scale) = row?;
            let id = parse_id(&id, CommodityId::parse, "commodity", "id")?;
            let commodity = if namespace == Namespace::Currency.as_str() {
                let c =
                    Commodity::currency(id, &symbol).map_err(|_| corrupt("commodity", "symbol"))?;
                if c.scale().get() != scale {
                    return Err(corrupt("commodity", "scale"));
                }
                c
            } else {
                Commodity::security(id, &namespace, &symbol, &name, scale)
                    .map_err(|_| corrupt("commodity", "symbol"))?
            };
            out.push(commodity);
        }
        Ok(out)
    }
}

impl BookWriter<'_> {
    pub fn insert_commodity(&self, c: &Commodity) -> Result<(), StorageError> {
        insert(self.conn(), c)
    }

    /// Replaces a commodity's attributes, keeping its id.
    pub fn update_commodity(&self, c: &Commodity) -> Result<(), StorageError> {
        expect_one(self.conn().execute(
            queries::UPDATE_COMMODITY,
            params![
                c.id().to_string(),
                c.namespace().as_str(),
                c.symbol(),
                c.symbol_key(),
                c.name(),
                c.scale().get(),
            ],
        )?)
    }

    /// Deletes an unused commodity; one still referenced is a constraint error.
    pub fn delete_commodity(&self, id: CommodityId) -> Result<(), StorageError> {
        expect_one(
            self.conn()
                .execute(queries::DELETE_COMMODITY, [id.to_string()])?,
        )
    }
}
