use kuducash_domain::account::{Account, AccountName, Statement};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::Scale;
use rusqlite::{OptionalExtension, Row, params};

use super::{account_scale, commodity_scale, corrupt, expect_one, parse_id, scale_from_column};
use crate::StorageError;
use crate::book::{BookReader, BookWriter};
use crate::codec;
use crate::csv_layout_json::CsvLayoutJson;
use crate::sql::queries;

fn statement_columns(
    s: Option<&Statement>,
    scale: Scale,
) -> Result<(Option<String>, Option<String>), StorageError> {
    match s {
        None => Ok((None, None)),
        Some(s) => Ok((
            Some(codec::format_date(s.date)),
            Some(codec::format_amount_column(s.ending_balance, scale)?),
        )),
    }
}

fn read_statement(
    date: Option<String>,
    balance: Option<String>,
    scale: Scale,
    date_column: &'static str,
    balance_column: &'static str,
) -> Result<Option<Statement>, StorageError> {
    match (date, balance) {
        (None, None) => Ok(None),
        (Some(d), Some(b)) => Ok(Some(Statement {
            date: codec::parse_date(&d).ok_or_else(|| corrupt("account", date_column))?,
            ending_balance: codec::parse_amount_column(&b, scale, "account", balance_column)?,
        })),
        _ => Err(corrupt("account", balance_column)),
    }
}

fn bool_column(value: i64, column: &'static str) -> Result<bool, StorageError> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(corrupt("account", column)),
    }
}

/// The raw columns of one account row, decoded after the query.
struct AccountRow {
    id: String,
    parent: Option<String>,
    name: String,
    class: String,
    kind: String,
    commodity: String,
    placeholder: i64,
    hidden: i64,
    code: Option<String>,
    description: Option<String>,
    notes: Option<String>,
    last_date: Option<String>,
    last_balance: Option<String>,
    pending_date: Option<String>,
    pending_balance: Option<String>,
    scale: u8,
    statement_ref: Option<String>,
    csv_layout: Option<String>,
}

fn account_row(r: &Row<'_>) -> rusqlite::Result<AccountRow> {
    Ok(AccountRow {
        id: r.get(0)?,
        parent: r.get(1)?,
        name: r.get(2)?,
        class: r.get(3)?,
        kind: r.get(4)?,
        commodity: r.get(5)?,
        placeholder: r.get(6)?,
        hidden: r.get(7)?,
        code: r.get(8)?,
        description: r.get(9)?,
        notes: r.get(10)?,
        last_date: r.get(11)?,
        last_balance: r.get(12)?,
        pending_date: r.get(13)?,
        pending_balance: r.get(14)?,
        scale: r.get(15)?,
        statement_ref: r.get(16)?,
        csv_layout: r.get(17)?,
    })
}

fn decode(row: AccountRow) -> Result<Account, StorageError> {
    let scale = scale_from_column(row.scale, "commodity")?;
    Ok(Account {
        id: parse_id(&row.id, AccountId::parse, "account", "id")?,
        name: AccountName::parse(&row.name).map_err(|_| corrupt("account", "name"))?,
        class: codec::class_from_text(&row.class).ok_or_else(|| corrupt("account", "class"))?,
        kind: codec::kind_from_text(&row.kind).ok_or_else(|| corrupt("account", "kind"))?,
        commodity: parse_id(
            &row.commodity,
            CommodityId::parse,
            "account",
            "commodity_id",
        )?,
        parent: row
            .parent
            .map(|p| parse_id(&p, AccountId::parse, "account", "parent_id"))
            .transpose()?,
        placeholder: bool_column(row.placeholder, "placeholder")?,
        hidden: bool_column(row.hidden, "hidden")?,
        code: row.code,
        description: row.description,
        notes: row.notes,
        statement_ref: row.statement_ref,
        csv_layout: row
            .csv_layout
            .as_deref()
            .map(CsvLayoutJson::decode)
            .transpose()?,
        last_statement: read_statement(
            row.last_date,
            row.last_balance,
            scale,
            "last_statement_date",
            "last_statement_balance",
        )?,
        pending_statement: read_statement(
            row.pending_date,
            row.pending_balance,
            scale,
            "pending_statement_date",
            "pending_statement_balance",
        )?,
    })
}

impl BookReader<'_> {
    /// Every account of the book.
    pub fn accounts(&self) -> Result<Vec<Account>, StorageError> {
        let mut stmt = self.conn().prepare(queries::SELECT_ACCOUNTS)?;
        let rows = stmt.query_map([], account_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(decode(row?)?);
        }
        Ok(out)
    }
}

impl BookReader<'_> {
    /// One account, if it exists.
    pub fn account(&self, id: AccountId) -> Result<Option<Account>, StorageError> {
        let row = self
            .conn()
            .query_row(queries::SELECT_ACCOUNT, [id.to_string()], account_row)
            .optional()?;
        row.map(decode).transpose()
    }

    /// The accounts that have at least one split.
    pub fn accounts_with_splits(&self) -> Result<Vec<AccountId>, StorageError> {
        let mut stmt = self.conn().prepare(queries::SELECT_ACCOUNTS_WITH_SPLITS)?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(parse_id(&row?, AccountId::parse, "split", "account_id")?);
        }
        Ok(out)
    }
}

impl BookWriter<'_> {
    pub fn insert_account(&self, a: &Account) -> Result<(), StorageError> {
        self.write_account(queries::INSERT_ACCOUNT, a)?;
        Ok(())
    }

    pub fn update_account(&self, a: &Account) -> Result<(), StorageError> {
        expect_one(self.write_account(queries::UPDATE_ACCOUNT, a)?)
    }

    pub fn delete_account(&self, id: AccountId) -> Result<(), StorageError> {
        expect_one(
            self.conn()
                .execute(queries::DELETE_ACCOUNT, [id.to_string()])?,
        )
    }

    fn write_account(&self, sql: &str, a: &Account) -> Result<usize, StorageError> {
        let scale = commodity_scale(self.conn(), &a.commodity.to_string())?;
        let (last_date, last_balance) = statement_columns(a.last_statement.as_ref(), scale)?;
        let (pending_date, pending_balance) =
            statement_columns(a.pending_statement.as_ref(), scale)?;
        let csv_layout = a
            .csv_layout
            .as_ref()
            .map(CsvLayoutJson::encode)
            .transpose()?;
        Ok(self.conn().execute(
            sql,
            params![
                a.id.to_string(),
                a.parent.map(|p| p.to_string()),
                a.name.as_str(),
                a.name.key(),
                codec::class_to_text(a.class),
                codec::kind_to_text(a.kind),
                a.commodity.to_string(),
                a.placeholder,
                a.hidden,
                a.code,
                a.description,
                a.notes,
                last_date,
                last_balance,
                pending_date,
                pending_balance,
                a.statement_ref,
                csv_layout,
            ],
        )?)
    }
}

/// Used by the transaction module: the scale of a split's account.
pub(crate) fn scale_of(conn: &rusqlite::Connection, id: AccountId) -> Result<Scale, StorageError> {
    account_scale(conn, &id.to_string())
}
