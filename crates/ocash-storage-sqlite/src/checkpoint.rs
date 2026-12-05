//! Balance checkpoints and register reads (DOM-DATA-MODEL §3.3, FEAT-REGISTER 11.1).
//!
//! A checkpoint with ordinal *k* holds the sum of an account's first *k* split amounts in
//! canonical order, for *k* = 1024, 2048, … A balance anywhere is the nearest checkpoint
//! plus at most 1,023 amounts, added in Rust: SQL never adds decimals (§1.3).

use std::collections::HashMap;

use jiff::civil::Date;
use ocash_domain::ids::{AccountId, TransactionId};
use ocash_domain::money::Scale;
use rusqlite::{Connection, OptionalExtension, params};
use rust_decimal::Decimal;

use crate::repo::{account_scale, corrupt, parse_id, scale_from_column};
use crate::sql::queries;
use crate::{StorageError, codec};

/// Splits between two checkpoints (DOM-DATA-MODEL 3.3).
pub(crate) const CHECKPOINT_INTERVAL: i64 = 1024;

fn add(a: Decimal, b: Decimal) -> Result<Decimal, StorageError> {
    a.checked_add(b).ok_or(StorageError::InvalidInput)
}

fn to_i64(n: u64) -> Result<i64, StorageError> {
    i64::try_from(n).map_err(|_| StorageError::InvalidInput)
}

fn to_u64(n: i64) -> Result<u64, StorageError> {
    u64::try_from(n).map_err(|_| corrupt("split", "count"))
}

/// Drops the checkpoints a change to this transaction makes wrong: for each account of
/// its splits, every checkpoint after the transaction's place. Called with the book as
/// it is before a change (old place) and after it (new place).
pub(crate) fn invalidate_txn(conn: &Connection, txn: TransactionId) -> Result<(), StorageError> {
    let mut stmt = conn.prepare_cached(queries::SELECT_TXN_PLACE)?;
    let places = stmt
        .query_map([txn.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (post_date, entered_at, account) in places {
        // Fast path: a change after the highest checkpoint (e.g. a new transaction at the
        // end) invalidates nothing, and needs no count of the account's splits.
        let checkpoints: i64 =
            conn.query_row(queries::COUNT_CHECKPOINTS, [&account], |r| r.get(0))?;
        if checkpoints == 0 {
            continue;
        }
        let top: Option<(String, String, String)> = conn
            .query_row(queries::SELECT_TOP_CHECKPOINT_PLACE, [&account], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        let changed = (post_date.clone(), entered_at.clone(), txn.to_string());
        if top.is_some_and(|top| top < changed) {
            continue;
        }
        let before: i64 = conn.query_row(
            queries::COUNT_SPLITS_BEFORE_KEY,
            params![account, post_date, entered_at, txn.to_string()],
            |r| r.get(0),
        )?;
        conn.execute(queries::DELETE_CHECKPOINTS_AFTER, params![account, before])?;
    }
    Ok(())
}

fn top(conn: &Connection, account: &str, scale: Scale) -> Result<(i64, Decimal), StorageError> {
    let row: Option<(i64, String)> = conn
        .query_row(queries::SELECT_TOP_CHECKPOINT, [account], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    match row {
        None => Ok((0, Decimal::ZERO)),
        Some((ordinal, balance)) => Ok((
            ordinal,
            codec::parse_amount_column(&balance, scale, "account_checkpoint", "balance")?,
        )),
    }
}

/// Fills in the account's missing checkpoints, continuing from the highest one. Runs in
/// a savepoint, so it works inside a write and on its own.
pub(crate) fn ensure(conn: &Connection, account: &str, scale: Scale) -> Result<(), StorageError> {
    conn.execute_batch("SAVEPOINT checkpoints")?;
    let result = fill(conn, account, scale);
    if result.is_err() {
        conn.execute_batch("ROLLBACK TO checkpoints")?;
    }
    conn.execute_batch("RELEASE checkpoints")?;
    result
}

fn fill(conn: &Connection, account: &str, scale: Scale) -> Result<(), StorageError> {
    let count: i64 = conn.query_row(queries::COUNT_ACCOUNT_SPLITS, [account], |r| r.get(0))?;
    let (mut ordinal, mut balance) = top(conn, account, scale)?;
    if ordinal > count {
        // Can't happen when every change invalidates; start over rather than trust it.
        conn.execute(queries::DELETE_CHECKPOINTS_AFTER, params![account, 0])?;
        (ordinal, balance) = (0, Decimal::ZERO);
    }
    if count - ordinal < CHECKPOINT_INTERVAL {
        return Ok(());
    }
    let mut stmt = conn.prepare_cached(queries::SELECT_ACCOUNT_SPLITS_PAGE)?;
    let rows = stmt
        .query_map(params![account, count - ordinal, ordinal], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (txn, split, amount) in rows {
        balance = add(
            balance,
            codec::parse_amount_column(&amount, scale, "split", "amount")?,
        )?;
        ordinal += 1;
        if ordinal % CHECKPOINT_INTERVAL == 0 {
            conn.execute(
                queries::INSERT_CHECKPOINT,
                params![
                    account,
                    ordinal,
                    txn,
                    split,
                    codec::format_amount_column(balance, scale)?
                ],
            )?;
        }
    }
    Ok(())
}

/// The sum of the account's first `k` split amounts.
fn balance_after(
    conn: &Connection,
    account: &str,
    scale: Scale,
    k: i64,
) -> Result<Decimal, StorageError> {
    if k == 0 {
        return Ok(Decimal::ZERO);
    }
    ensure(conn, account, scale)?;
    let row: Option<(i64, String)> = conn
        .query_row(
            queries::SELECT_CHECKPOINT_AT_OR_BELOW,
            params![account, k],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (from, mut balance) = match row {
        None => (0, Decimal::ZERO),
        Some((ordinal, text)) => (
            ordinal,
            codec::parse_amount_column(&text, scale, "account_checkpoint", "balance")?,
        ),
    };
    let mut stmt = conn.prepare_cached(queries::SELECT_ACCOUNT_SPLITS_PAGE)?;
    let amounts = stmt
        .query_map(params![account, k - from, from], |r| r.get::<_, String>(2))?
        .collect::<Result<Vec<_>, _>>()?;
    for amount in amounts {
        balance = add(
            balance,
            codec::parse_amount_column(&amount, scale, "split", "amount")?,
        )?;
    }
    Ok(balance)
}

/// One register row: a transaction with splits in the account, the sum of their amounts,
/// and the running balance after it.
pub(crate) struct Row {
    pub transaction: TransactionId,
    pub amount: Decimal,
    pub balance: Decimal,
}

pub(crate) fn register_len(conn: &Connection, account: AccountId) -> Result<u64, StorageError> {
    let n: i64 = conn.query_row(queries::REGISTER_LEN, [account.to_string()], |r| r.get(0))?;
    to_u64(n)
}

/// Rows `offset .. offset + limit` in canonical order (oldest first).
pub(crate) fn register_rows(
    conn: &Connection,
    account: AccountId,
    offset: u64,
    limit: u32,
) -> Result<Vec<Row>, StorageError> {
    let account_text = account.to_string();
    let mut stmt = conn.prepare_cached(queries::REGISTER_KEYS)?;
    let keys = stmt
        .query_map(params![account_text, limit, to_i64(offset)?], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else {
        return Ok(Vec::new());
    };
    let scale = account_scale(conn, &account_text)?;
    let before: i64 = conn.query_row(
        queries::COUNT_SPLITS_BEFORE_KEY,
        params![account_text, first.0, first.1, first.2],
        |r| r.get(0),
    )?;
    let mut balance = balance_after(conn, &account_text, scale, before)?;
    let mut stmt = conn.prepare_cached(queries::REGISTER_SPLITS_BETWEEN)?;
    let splits = stmt
        .query_map(
            params![
                account_text,
                first.0,
                first.1,
                first.2,
                last.0,
                last.1,
                last.2
            ],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut rows: Vec<(String, Decimal)> = Vec::with_capacity(keys.len());
    for (txn, amount) in splits {
        let amount = codec::parse_amount_column(&amount, scale, "split", "amount")?;
        match rows.last_mut() {
            Some((current, sum)) if *current == txn => *sum = add(*sum, amount)?,
            _ => rows.push((txn, amount)),
        }
    }
    let mut out = Vec::with_capacity(rows.len());
    for (txn, amount) in rows {
        balance = add(balance, amount)?;
        out.push(Row {
            transaction: parse_id(&txn, TransactionId::parse, "split", "txn_id")?,
            amount,
            balance,
        });
    }
    Ok(out)
}

/// The position of the last row dated on or before `date`, if any.
pub(crate) fn position_of_date(
    conn: &Connection,
    account: AccountId,
    date: Date,
) -> Result<Option<u64>, StorageError> {
    let n: i64 = conn.query_row(
        queries::COUNT_ROWS_ON_OR_BEFORE_DATE,
        params![account.to_string(), codec::format_date(date)],
        |r| r.get(0),
    )?;
    Ok(if n == 0 { None } else { Some(to_u64(n - 1)?) })
}

/// The position of a transaction's row, if it has splits in the account.
pub(crate) fn position_of_txn(
    conn: &Connection,
    account: AccountId,
    txn: TransactionId,
) -> Result<Option<u64>, StorageError> {
    let key: Option<(String, String)> = conn
        .query_row(
            queries::SELECT_TXN_KEY_IN_ACCOUNT,
            params![account.to_string(), txn.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((post_date, entered_at)) = key else {
        return Ok(None);
    };
    let n: i64 = conn.query_row(
        queries::COUNT_ROWS_BEFORE_KEY,
        params![account.to_string(), post_date, entered_at, txn.to_string()],
        |r| r.get(0),
    )?;
    Ok(Some(to_u64(n)?))
}

/// Every account's own balance as of `date` (DOM-ACCOUNT rule 15). Accounts without
/// splits up to then are left out.
pub(crate) fn own_balances_as_of(
    conn: &Connection,
    date: Date,
) -> Result<HashMap<AccountId, Decimal>, StorageError> {
    let mut stmt = conn.prepare_cached(queries::SELECT_ACCOUNT_SCALES)?;
    let accounts = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u8>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let date = codec::format_date(date);
    let mut out = HashMap::new();
    for (account, scale) in accounts {
        let k: i64 = conn.query_row(
            queries::COUNT_SPLITS_ON_OR_BEFORE_DATE,
            params![account, date],
            |r| r.get(0),
        )?;
        if k == 0 {
            continue;
        }
        let balance = balance_after(conn, &account, scale_from_column(scale, "commodity")?, k)?;
        out.insert(
            parse_id(&account, AccountId::parse, "account", "id")?,
            balance,
        );
    }
    Ok(out)
}

/// The stored checkpoints of an account, for tests.
pub(crate) fn checkpoints(
    conn: &Connection,
    account: AccountId,
) -> Result<Vec<(i64, String)>, StorageError> {
    let mut stmt = conn.prepare(queries::SELECT_CHECKPOINTS)?;
    let rows = stmt
        .query_map([account.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// One checkpoint row: ordinal, transaction id, split id, balance text.
pub(crate) type CheckpointRow = (i64, String, String, String);

/// Every checkpoint the account should have, computed from its splits.
pub(crate) fn expected(
    conn: &Connection,
    account: &str,
    scale: Scale,
) -> Result<Vec<CheckpointRow>, StorageError> {
    let mut stmt = conn.prepare_cached(queries::SELECT_ACCOUNT_SPLITS_PAGE)?;
    let rows = stmt
        .query_map(params![account, -1, 0], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    let (mut ordinal, mut balance) = (0_i64, Decimal::ZERO);
    for (txn, split, amount) in rows {
        balance = add(
            balance,
            codec::parse_amount_column(&amount, scale, "split", "amount")?,
        )?;
        ordinal += 1;
        if ordinal % CHECKPOINT_INTERVAL == 0 {
            out.push((
                ordinal,
                txn,
                split,
                codec::format_amount_column(balance, scale)?,
            ));
        }
    }
    Ok(out)
}

/// The account's stored checkpoints.
pub(crate) fn stored(conn: &Connection, account: &str) -> Result<Vec<CheckpointRow>, StorageError> {
    let mut stmt = conn.prepare_cached(queries::SELECT_CHECKPOINT_ROWS)?;
    let rows = stmt
        .query_map([account], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Replaces the account's checkpoints with `rows`.
pub(crate) fn replace(
    conn: &Connection,
    account: &str,
    rows: &[CheckpointRow],
) -> Result<(), StorageError> {
    conn.execute(queries::DELETE_CHECKPOINTS_AFTER, params![account, 0])?;
    for (ordinal, txn, split, balance) in rows {
        conn.execute(
            queries::INSERT_CHECKPOINT,
            params![account, ordinal, txn, split, balance],
        )?;
    }
    Ok(())
}
