use kuducash_domain::ids::{CommodityId, PriceId, TransactionId};
use kuducash_domain::price::Price;
use rusqlite::{Row, params};

use super::{corrupt, expect_one, parse_id};
use crate::StorageError;
use crate::book::{BookReader, BookWriter};
use crate::codec;
use crate::sql::queries;

type PriceRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    String,
);

fn price_row(r: &Row<'_>) -> rusqlite::Result<PriceRow> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
        r.get(7)?,
    ))
}

fn decode(
    (id, commodity, currency, date, value, source, txn, entered_at): PriceRow,
) -> Result<Price, StorageError> {
    Ok(Price {
        id: parse_id(&id, PriceId::parse, "price", "id")?,
        commodity: parse_id(&commodity, CommodityId::parse, "price", "commodity_id")?,
        currency: parse_id(&currency, CommodityId::parse, "price", "currency_id")?,
        date: codec::parse_date(&date).ok_or_else(|| corrupt("price", "date"))?,
        value: codec::parse_price_column(&value, "price", "value")?,
        source: codec::price_source_from_text(&source).ok_or_else(|| corrupt("price", "source"))?,
        transaction: txn
            .map(|t| parse_id(&t, TransactionId::parse, "price", "txn_id"))
            .transpose()?,
        entered_at: codec::parse_timestamp(&entered_at)
            .ok_or_else(|| corrupt("price", "entered_at"))?,
    })
}

impl BookReader<'_> {
    fn query_prices(
        &self,
        sql: &str,
        params: impl rusqlite::Params,
    ) -> Result<Vec<Price>, StorageError> {
        let mut stmt = self.conn().prepare(sql)?;
        let rows = stmt.query_map(params, price_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(decode(row?)?);
        }
        Ok(out)
    }

    /// Every price of the book.
    pub fn prices(&self) -> Result<Vec<Price>, StorageError> {
        self.query_prices(queries::SELECT_PRICES, [])
    }

    /// One price, if it exists.
    pub fn price(&self, id: PriceId) -> Result<Option<Price>, StorageError> {
        Ok(self
            .query_prices(queries::SELECT_PRICE, [id.to_string()])?
            .pop())
    }

    /// The price with this pair, date and source; for `Transaction` prices, which may
    /// repeat, the first by id.
    pub fn price_by_key(
        &self,
        commodity: CommodityId,
        currency: CommodityId,
        date: jiff::civil::Date,
        source: kuducash_domain::price::PriceSource,
    ) -> Result<Option<Price>, StorageError> {
        Ok(self
            .query_prices(
                queries::SELECT_PRICE_BY_KEY,
                params![
                    commodity.to_string(),
                    currency.to_string(),
                    codec::format_date(date),
                    codec::price_source_to_text(source),
                ],
            )?
            .into_iter()
            .next())
    }

    /// The number of prices on a commodity's list (FEAT-PRICES 4.3).
    pub fn commodity_prices_len(
        &self,
        commodity: CommodityId,
        user_only: bool,
    ) -> Result<u64, StorageError> {
        let n: i64 = self.conn().query_row(
            queries::COUNT_COMMODITY_PRICES,
            params![commodity.to_string(), i64::from(user_only)],
            |r| r.get(0),
        )?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    /// A page of a commodity's list, in list order.
    pub fn commodity_prices(
        &self,
        commodity: CommodityId,
        user_only: bool,
        offset: u64,
        limit: u32,
    ) -> Result<Vec<Price>, StorageError> {
        self.query_prices(
            queries::SELECT_COMMODITY_PRICES,
            params![
                commodity.to_string(),
                i64::from(user_only),
                i64::from(limit),
                i64::try_from(offset).unwrap_or(i64::MAX),
            ],
        )
    }

    /// The prices of a commodity's list dated on any of `dates`, all sources.
    pub fn commodity_prices_on(
        &self,
        commodity: CommodityId,
        dates: &[jiff::civil::Date],
    ) -> Result<Vec<Price>, StorageError> {
        let mut out = Vec::new();
        for date in dates {
            out.extend(self.query_prices(
                queries::SELECT_COMMODITY_PRICES_ON,
                params![commodity.to_string(), codec::format_date(*date)],
            )?);
        }
        Ok(out)
    }

    /// The prices derived from one transaction.
    pub fn prices_for_transaction(&self, id: TransactionId) -> Result<Vec<Price>, StorageError> {
        self.query_prices(queries::SELECT_PRICES_FOR_TXN, [id.to_string()])
    }
}

impl BookWriter<'_> {
    /// Stores a price. A second `User`, `Import` or `Online` price for the same pair, date
    /// and source is a constraint error (DOM-PRICE rule 2 decides what replaces what).
    pub fn insert_price(&self, p: &Price) -> Result<(), StorageError> {
        self.write_price(queries::INSERT_PRICE, p)?;
        Ok(())
    }

    /// Replaces a stored price, keeping its id.
    pub fn update_price(&self, p: &Price) -> Result<(), StorageError> {
        expect_one(self.write_price(queries::UPDATE_PRICE, p)?)
    }

    fn write_price(&self, sql: &str, p: &Price) -> Result<usize, StorageError> {
        Ok(self.conn().execute(
            sql,
            params![
                p.id.to_string(),
                p.commodity.to_string(),
                p.currency.to_string(),
                codec::format_date(p.date),
                codec::format_price_column(p.value),
                codec::price_source_to_text(p.source),
                p.transaction.map(|t| t.to_string()),
                codec::format_timestamp(p.entered_at)?,
            ],
        )?)
    }

    pub fn delete_price(&self, id: PriceId) -> Result<(), StorageError> {
        expect_one(
            self.conn()
                .execute(queries::DELETE_PRICE, [id.to_string()])?,
        )
    }
}
