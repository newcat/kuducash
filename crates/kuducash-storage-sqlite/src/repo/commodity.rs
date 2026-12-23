use kuducash_domain::ids::{CommodityId, TransactionId};
use kuducash_domain::money::{Commodity, Namespace, Scale};
use rusqlite::{Connection, params};
use rust_decimal::Decimal;

use super::{commodity_scale, corrupt, expect_one, parse_id};
use crate::StorageError;
use crate::book::{BookReader, BookWriter};
use crate::codec;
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
            c.lookup().isin.as_ref().map(|i| i.as_str()),
            c.lookup().provider.map(|p| p.to_string()),
            params_column(c),
        ],
    )?;
    Ok(())
}

/// The lookup's parameters as the JSON text of the `provider_params` column.
fn params_column(c: &Commodity) -> String {
    serde_json::to_string(&codec::params_to_pairs(&c.lookup().params))
        .expect("pairs of strings always serialize")
}

impl BookReader<'_> {
    /// Whether an account, transaction, price or the book's settings refer to the
    /// commodity (DOM-MONEY rule 5). Prices in it always count; its own prices only with
    /// `own_prices`.
    pub fn commodity_in_use(
        &self,
        id: CommodityId,
        own_prices: bool,
    ) -> Result<bool, StorageError> {
        Ok(self.conn().query_row(
            queries::COMMODITY_IN_USE,
            params![id.to_string(), own_prices],
            |r| r.get(0),
        )?)
    }

    /// Every amount and value stored in the commodity, with its transaction.
    pub fn commodity_amounts(
        &self,
        id: CommodityId,
    ) -> Result<Vec<(TransactionId, Decimal)>, StorageError> {
        let scale = commodity_scale(self.conn(), &id.to_string())?;
        let mut stmt = self.conn().prepare(queries::SELECT_AMOUNTS_IN_COMMODITY)?;
        let rows = stmt.query_map([id.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (txn, value, original) = row?;
            let txn = parse_id(&txn, TransactionId::parse, "split", "txn_id")?;
            out.push((
                txn,
                codec::parse_amount_column(&value, scale, "split", "amount")?,
            ));
            if let Some(o) = original {
                out.push((
                    txn,
                    codec::parse_amount_column(&o, scale, "split", "void_amount")?,
                ));
            }
        }
        Ok(out)
    }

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
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, String>(7)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, namespace, symbol, name, scale, isin, provider, params) = row?;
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
            let params: Vec<[String; 2]> = serde_json::from_str(&params)
                .map_err(|_| corrupt("commodity", "provider_params"))?;
            let lookup = codec::lookup_from_parts(isin.as_deref(), provider.as_deref(), params)
                .ok_or_else(|| corrupt("commodity", "isin"))?;
            out.push(
                commodity
                    .with_lookup(lookup)
                    .map_err(|_| corrupt("commodity", "isin"))?,
            );
        }
        Ok(out)
    }
}

impl BookWriter<'_> {
    pub fn insert_commodity(&self, c: &Commodity) -> Result<(), StorageError> {
        insert(self.conn(), c)
    }

    /// Replaces a commodity's attributes, keeping its id. A new scale rewrites every
    /// amount stored in it, so each keeps exactly the new number of places (DOM-MONEY
    /// rule 4); the application has checked that they fit.
    pub fn update_commodity(&self, c: &Commodity) -> Result<(), StorageError> {
        let old = commodity_scale(self.conn(), &c.id().to_string())?;
        if old != c.scale() {
            self.rescale(c.id(), old, c.scale())?;
        }
        expect_one(self.conn().execute(
            queries::UPDATE_COMMODITY,
            params![
                c.id().to_string(),
                c.namespace().as_str(),
                c.symbol(),
                c.symbol_key(),
                c.name(),
                c.scale().get(),
                c.lookup().isin.as_ref().map(|i| i.as_str()),
                c.lookup().provider.map(|p| p.to_string()),
                params_column(c),
            ],
        )?)
    }

    fn rescale(&self, id: CommodityId, old: Scale, new: Scale) -> Result<(), StorageError> {
        let conn = self.conn();
        let id = id.to_string();
        let convert =
            |text: Option<String>, table, column| -> Result<Option<String>, StorageError> {
                text.map(|t| {
                    let value = codec::parse_amount_column(&t, old, table, column)?;
                    codec::format_amount_column(value, new)
                })
                .transpose()
            };
        let mut stmt = conn.prepare(queries::SELECT_SPLIT_AMOUNTS_IN_COMMODITY)?;
        let rows = stmt
            .query_map([&id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?))
            })?
            .collect::<Result<Vec<(String, String, Option<String>)>, _>>()?;
        for (split, amount, void_amount) in rows {
            conn.execute(
                queries::UPDATE_SPLIT_AMOUNT,
                params![
                    split,
                    convert(Some(amount), "split", "amount")?,
                    convert(void_amount, "split", "void_amount")?,
                ],
            )?;
        }
        let mut stmt = conn.prepare(queries::SELECT_STATEMENTS_IN_COMMODITY)?;
        let rows = stmt
            .query_map([&id], |r| {
                Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<Result<Vec<(String, Option<String>, Option<String>)>, _>>()?;
        for (account, last, pending) in rows {
            conn.execute(
                queries::UPDATE_STATEMENT_BALANCES,
                params![
                    account,
                    convert(last, "account", "last_statement_balance")?,
                    convert(pending, "account", "pending_statement_balance")?,
                ],
            )?;
        }
        conn.execute(queries::DELETE_CHECKPOINTS_IN_COMMODITY, [&id])?;
        Ok(())
    }

    /// Deletes an unused commodity; one still referenced is a constraint error.
    pub fn delete_commodity(&self, id: CommodityId) -> Result<(), StorageError> {
        expect_one(
            self.conn()
                .execute(queries::DELETE_COMMODITY, [id.to_string()])?,
        )
    }
}
