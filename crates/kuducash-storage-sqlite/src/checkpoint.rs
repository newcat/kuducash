//! Balance checkpoints and register reads (DOM-DATA-MODEL §3.3, FEAT-REGISTER 11.1).
//!
//! A checkpoint with ordinal *k* holds the sum of an account's first *k* split amounts in
//! canonical order, for *k* = 1024, 2048, … A balance anywhere is the nearest checkpoint
//! plus at most 1,023 amounts, added in Rust: SQL never adds decimals (§1.3).

use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_app::ports::SearchRow;
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_domain::money::Scale;
use kuducash_domain::transaction::ReconcileState;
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

/// A split's place in its account: (post date, entered at, transaction id, position).
type Place = (String, String, String, i64);

/// A checkpoint: its ordinal, its balance, and the place of the split it ends at.
struct Checkpoint {
    ordinal: i64,
    balance: Decimal,
    place: Place,
}

fn checkpoint_row(
    conn: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
    scale: Scale,
) -> Result<Option<Checkpoint>, StorageError> {
    let row: Option<(i64, String, String, String, String, i64)> = conn
        .query_row(sql, params, |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })
        .optional()?;
    row.map(|(ordinal, balance, d, e, t, p)| {
        Ok(Checkpoint {
            ordinal,
            balance: codec::parse_amount_column(&balance, scale, "account_checkpoint", "balance")?,
            place: (d, e, t, p),
        })
    })
    .transpose()
}

/// One split read in order: transaction, split id, amount text, post date, entered at.
type SplitRow = (String, String, String, String, String);

/// Up to `limit` splits after `from` (or from the start), in canonical order.
fn splits_after(
    conn: &Connection,
    account: &str,
    from: Option<&Place>,
    limit: i64,
) -> Result<Vec<SplitRow>, StorageError> {
    let map = |r: &rusqlite::Row<'_>| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?));
    let rows = match from {
        Some((d, e, t, p)) => {
            let mut stmt = conn.prepare_cached(queries::SELECT_SPLITS_AFTER_PLACE)?;
            stmt.query_map(params![account, d, e, t, p, limit], map)?
                .collect::<Result<Vec<_>, _>>()?
        }
        None => {
            let mut stmt = conn.prepare_cached(queries::SELECT_SPLITS_FROM_START)?;
            stmt.query_map(params![account, limit], map)?
                .collect::<Result<Vec<_>, _>>()?
        }
    };
    Ok(rows)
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
    let top = checkpoint_row(
        conn,
        queries::SELECT_TOP_CHECKPOINT_WITH_PLACE,
        [account],
        scale,
    )?;
    if top.is_none() {
        // No usable checkpoint (none, or one whose split is gone): start over.
        conn.execute(queries::DELETE_CHECKPOINTS_AFTER, params![account, 0])?;
    }
    // A bounded count past the highest checkpoint: fewer than an interval's worth of
    // splits means nothing is missing, without counting the whole account.
    let place = top.as_ref().map(|c| &c.place);
    let tail: i64 = match place {
        Some((d, e, t, p)) => conn.query_row(
            queries::COUNT_SPLITS_AFTER_PLACE,
            params![account, d, e, t, p, CHECKPOINT_INTERVAL],
            |r| r.get(0),
        )?,
        None => conn.query_row(
            queries::COUNT_SPLITS_LIMITED,
            params![account, CHECKPOINT_INTERVAL],
            |r| r.get(0),
        )?,
    };
    if tail < CHECKPOINT_INTERVAL {
        return Ok(());
    }
    let (mut ordinal, mut balance) = top
        .as_ref()
        .map_or((0, Decimal::ZERO), |c| (c.ordinal, c.balance));
    for (txn, split, amount, _, _) in splits_after(conn, account, place, -1)? {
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

/// A checkpoint's balance plus the amounts that `sql` selects, summed in Rust (SQL never
/// adds decimals). The checkpoints are contiguous, so the selected tail holds fewer than
/// an interval's worth of splits. Returns the balance and whether any split counted.
fn sum_tail(
    conn: &Connection,
    scale: Scale,
    checkpoint: Option<&Checkpoint>,
    sql: &str,
    params: impl rusqlite::Params,
) -> Result<(Decimal, bool), StorageError> {
    let (mut balance, mut any) = checkpoint.map_or((Decimal::ZERO, false), |c| (c.balance, true));
    let mut stmt = conn.prepare_cached(sql)?;
    let mut rows = stmt.query(params)?;
    while let Some(row) = rows.next()? {
        let amount: String = row.get(0)?;
        balance = add(
            balance,
            codec::parse_amount_column(&amount, scale, "split", "amount")?,
        )?;
        any = true;
    }
    Ok((balance, any))
}

/// The account's balance just before the transaction place `(post date, entered at, id)`.
fn balance_before(
    conn: &Connection,
    account: &str,
    scale: Scale,
    key: (&str, &str, &str),
) -> Result<Decimal, StorageError> {
    ensure(conn, account, scale)?;
    let cp = checkpoint_row(
        conn,
        queries::SELECT_CHECKPOINT_BEFORE_KEY,
        params![account, key.0, key.1, key.2],
        scale,
    )?;
    let (balance, _) = match &cp {
        Some(c) => {
            let (d, e, t, p) = &c.place;
            sum_tail(
                conn,
                scale,
                Some(c),
                queries::AMOUNTS_AFTER_PLACE_BEFORE_KEY,
                params![account, d, e, t, p, key.0, key.1, key.2],
            )?
        }
        None => sum_tail(
            conn,
            scale,
            None,
            queries::AMOUNTS_BEFORE_KEY,
            params![account, key.0, key.1, key.2],
        )?,
    };
    Ok(balance)
}

/// The account's own balance as of `date`, and whether it has splits by then.
fn balance_as_of(
    conn: &Connection,
    account: &str,
    scale: Scale,
    date: &str,
) -> Result<(Decimal, bool), StorageError> {
    ensure(conn, account, scale)?;
    let cp = checkpoint_row(
        conn,
        queries::SELECT_CHECKPOINT_ON_OR_BEFORE_DATE,
        params![account, date],
        scale,
    )?;
    match &cp {
        Some(c) => {
            let (d, e, t, p) = &c.place;
            sum_tail(
                conn,
                scale,
                Some(c),
                queries::AMOUNTS_AFTER_PLACE_ON_OR_BEFORE_DATE,
                params![account, d, e, t, p, date],
            )
        }
        None => sum_tail(
            conn,
            scale,
            None,
            queries::AMOUNTS_ON_OR_BEFORE_DATE,
            params![account, date],
        ),
    }
}

/// One register row: a transaction with splits in the account, the sum of their amounts,
/// and the running balance after it.
#[derive(Clone)]
pub(crate) struct Row {
    pub transaction: TransactionId,
    pub amount: Decimal,
    pub balance: Decimal,
}

fn register_len_one(conn: &Connection, account: AccountId) -> Result<u64, StorageError> {
    let n: i64 = conn.query_row(queries::REGISTER_LEN, [account.to_string()], |r| r.get(0))?;
    to_u64(n)
}

/// Rows `offset .. offset + limit` in canonical order (oldest first).
fn register_rows_one(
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
    let mut balance = balance_before(
        conn,
        &account_text,
        scale,
        (first.0.as_str(), first.1.as_str(), first.2.as_str()),
    )?;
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
fn position_of_date_one(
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
fn position_of_txn_one(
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

/// The ids of a set of accounts as a JSON array, for `json_each` (ids are UUIDs, so
/// they need no escaping).
fn id_list(accounts: &[AccountId]) -> String {
    let quoted: Vec<String> = accounts.iter().map(|a| format!("\"{a}\"")).collect();
    format!("[{}]", quoted.join(","))
}

/// The number of rows in the register of a set of accounts: distinct transactions with a
/// split in any of them. A set of one uses the account's own index path.
pub(crate) fn register_len(conn: &Connection, accounts: &[AccountId]) -> Result<u64, StorageError> {
    if let [one] = accounts {
        return register_len_one(conn, *one);
    }
    let n: i64 = conn.query_row(queries::SET_REGISTER_LEN, [id_list(accounts)], |r| r.get(0))?;
    to_u64(n)
}

/// Rows `offset .. offset + limit` of a set's register, oldest first. A row's amount is
/// the sum of the set's split amounts in it, and the balance the running sum over the
/// set; both are meaningful only when the accounts share a commodity.
pub(crate) fn register_rows(
    conn: &Connection,
    accounts: &[AccountId],
    offset: u64,
    limit: u32,
) -> Result<Vec<Row>, StorageError> {
    if let [one] = accounts {
        return register_rows_one(conn, *one, offset, limit);
    }
    let ids = id_list(accounts);
    let mut stmt = conn.prepare_cached(queries::SET_REGISTER_KEYS)?;
    let keys = stmt
        .query_map(params![ids, limit, to_i64(offset)?], |r| {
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
    let first = (first.0.as_str(), first.1.as_str(), first.2.as_str());
    let last = (last.0.as_str(), last.1.as_str(), last.2.as_str());
    let scales = set_scales(conn, accounts)?;
    let balance = set_balance_before(conn, &scales, first)?;
    set_rows_between(conn, &ids, &scales, balance, first, last)
}

/// Each account's commodity scale.
fn set_scales(
    conn: &Connection,
    accounts: &[AccountId],
) -> Result<HashMap<String, Scale>, StorageError> {
    accounts
        .iter()
        .map(|a| {
            let id = a.to_string();
            let scale = account_scale(conn, &id)?;
            Ok((id, scale))
        })
        .collect()
}

/// The set's summed balance just before a transaction place, from each account's
/// checkpoints.
fn set_balance_before(
    conn: &Connection,
    scales: &HashMap<String, Scale>,
    key: (&str, &str, &str),
) -> Result<Decimal, StorageError> {
    let mut balance = Decimal::ZERO;
    for (account, scale) in scales {
        balance = add(balance, balance_before(conn, account, *scale, key)?)?;
    }
    Ok(balance)
}

/// The set's rows from `first` to `last` (inclusive), with running balances starting
/// from `balance`.
fn set_rows_between(
    conn: &Connection,
    ids: &str,
    scales: &HashMap<String, Scale>,
    mut balance: Decimal,
    first: (&str, &str, &str),
    last: (&str, &str, &str),
) -> Result<Vec<Row>, StorageError> {
    let mut stmt = conn.prepare_cached(queries::SET_REGISTER_SPLITS_BETWEEN)?;
    let splits = stmt
        .query_map(
            params![ids, first.0, first.1, first.2, last.0, last.1, last.2],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut rows: Vec<(String, Decimal)> = Vec::new();
    for (txn, account, amount) in splits {
        let scale = *scales
            .get(&account)
            .ok_or_else(|| corrupt("split", "account_id"))?;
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

/// One split of a search scan, as read.
struct SearchSplit {
    txn: String,
    account: String,
    amount: Decimal,
    value: Decimal,
    memo: String,
    state: ReconcileState,
    number: Option<String>,
    description: String,
    notes: Option<String>,
    voided: bool,
}

fn search_splits(conn: &Connection, txns: &[String]) -> Result<Vec<SearchSplit>, StorageError> {
    let quoted: Vec<String> = txns.iter().map(|t| format!("\"{t}\"")).collect();
    let ids = format!("[{}]", quoted.join(","));
    let mut stmt = conn.prepare_cached(queries::SEARCH_SPLITS)?;
    let mut rows = stmt.query([ids])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let amount_scale = scale_from_column(r.get::<_, u8>(12)?, "commodity")?;
        let value_scale = scale_from_column(r.get::<_, u8>(13)?, "commodity")?;
        let voided: bool = r.get(11)?;
        // A voided split keeps its originals in the void columns.
        let (amount, value): (String, String) = if voided {
            (
                r.get::<_, Option<String>>(4)?
                    .ok_or_else(|| corrupt("split", "void_amount"))?,
                r.get::<_, Option<String>>(5)?
                    .ok_or_else(|| corrupt("split", "void_value"))?,
            )
        } else {
            (r.get(2)?, r.get(3)?)
        };
        let state: String = r.get(7)?;
        let reconciled_on = r
            .get::<_, Option<String>>(8)?
            .map(|d| codec::parse_date(&d).ok_or_else(|| corrupt("split", "reconciled_on")))
            .transpose()?;
        out.push(SearchSplit {
            txn: r.get(0)?,
            account: r.get(1)?,
            amount: codec::parse_amount_column(&amount, amount_scale, "split", "amount")?,
            value: codec::parse_amount_column(&value, value_scale, "split", "value")?,
            memo: r.get(6)?,
            state: codec::reconcile_state_from_text(&state, reconciled_on)
                .ok_or_else(|| corrupt("split", "reconcile_state"))?,
            number: r.get(9)?,
            description: r.get(10)?,
            notes: r.get(14)?,
            voided,
        });
    }
    Ok(out)
}

/// The set's rows within `from ..= to`, with what filters match (FEAT-REGISTER 9).
pub(crate) fn search_rows(
    conn: &Connection,
    accounts: &[AccountId],
    from: Option<Date>,
    to: Option<Date>,
) -> Result<Vec<SearchRow>, StorageError> {
    let ids = id_list(accounts);
    let in_scope: std::collections::HashSet<String> =
        accounts.iter().map(ToString::to_string).collect();
    let before: i64 = match from {
        Some(d) => conn.query_row(
            queries::SEARCH_COUNT_BEFORE_DATE,
            params![ids, codec::format_date(d)],
            |r| r.get(0),
        )?,
        None => 0,
    };
    let mut stmt = conn.prepare_cached(queries::SEARCH_KEYS)?;
    let keys = stmt
        .query_map(
            params![
                ids,
                from.map(codec::format_date),
                to.map(codec::format_date)
            ],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(2)?)),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::with_capacity(keys.len());
    let mut position = to_u64(before)?;
    for chunk in keys.chunks(500) {
        let txns: Vec<String> = chunk.iter().map(|(_, t)| t.clone()).collect();
        let mut by_txn: HashMap<String, Vec<SearchSplit>> = HashMap::new();
        for split in search_splits(conn, &txns)? {
            by_txn.entry(split.txn.clone()).or_default().push(split);
        }
        for (post_date, txn) in chunk {
            let splits = by_txn
                .remove(txn)
                .ok_or_else(|| corrupt("split", "txn_id"))?;
            let first = splits.first().ok_or_else(|| corrupt("split", "txn_id"))?;
            let mut row = SearchRow {
                position,
                transaction: parse_id(txn, TransactionId::parse, "split", "txn_id")?,
                post_date: codec::parse_date(post_date)
                    .ok_or_else(|| corrupt("split", "ord_post_date"))?,
                number: first.number.clone(),
                description: first.description.clone(),
                notes: first.notes.clone(),
                memos: Vec::new(),
                other_accounts: Vec::new(),
                amounts: Vec::new(),
                values: Vec::new(),
                states: Vec::new(),
                voided: first.voided,
            };
            for s in splits {
                let account = parse_id(&s.account, AccountId::parse, "split", "account_id")?;
                if in_scope.contains(&s.account) {
                    row.amounts.push((account, s.amount));
                    row.states.push(s.state);
                } else if !row.other_accounts.contains(&account) {
                    row.other_accounts.push(account);
                }
                if !s.memo.is_empty() {
                    row.memos.push(s.memo);
                }
                row.values.push(s.value);
            }
            out.push(row);
            position += 1;
        }
    }
    Ok(out)
}

/// The rows at the given canonical positions (ascending) of the set's register, with
/// running balances over the complete history: seeded from the checkpoints at the first
/// position, then one sequential scan to the last.
pub(crate) fn rows_at(
    conn: &Connection,
    accounts: &[AccountId],
    positions: &[u64],
) -> Result<Vec<Row>, StorageError> {
    let (Some(&first), Some(&last)) = (positions.first(), positions.last()) else {
        return Ok(Vec::new());
    };
    let ids = id_list(accounts);
    let key_at = |p: u64| -> Result<(String, String, String), StorageError> {
        Ok(conn.query_row(
            queries::SET_REGISTER_KEY_AT,
            params![ids, to_i64(p)?],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?)
    };
    let a = key_at(first)?;
    let b = key_at(last)?;
    let a = (a.0.as_str(), a.1.as_str(), a.2.as_str());
    let b = (b.0.as_str(), b.1.as_str(), b.2.as_str());
    let scales = set_scales(conn, accounts)?;
    let balance = set_balance_before(conn, &scales, a)?;
    let all = set_rows_between(conn, &ids, &scales, balance, a, b)?;
    let mut out = Vec::with_capacity(positions.len());
    for p in positions {
        let index = usize::try_from(p - first).map_err(|_| StorageError::InvalidInput)?;
        out.push(
            all.get(index)
                .cloned()
                .ok_or_else(|| corrupt("split", "position"))?,
        );
    }
    Ok(out)
}

/// One account's own balance as of `date`.
pub(crate) fn own_balance_as_of(
    conn: &Connection,
    account: AccountId,
    date: Date,
) -> Result<Decimal, StorageError> {
    let id = account.to_string();
    let scale = account_scale(conn, &id)?;
    Ok(balance_as_of(conn, &id, scale, &codec::format_date(date))?.0)
}

/// The account's Cleared and Reconciled amounts, summed in Rust.
pub(crate) fn state_balances(
    conn: &Connection,
    account: AccountId,
) -> Result<(Decimal, Decimal), StorageError> {
    let id = account.to_string();
    let scale = account_scale(conn, &id)?;
    let mut stmt = conn.prepare_cached(queries::STATE_AMOUNTS)?;
    let mut rows = stmt.query([&id])?;
    let (mut cleared, mut reconciled) = (Decimal::ZERO, Decimal::ZERO);
    while let Some(r) = rows.next()? {
        let amount = codec::parse_amount_column(&r.get::<_, String>(0)?, scale, "split", "amount")?;
        match r.get::<_, String>(1)?.as_str() {
            "cleared" => cleared = add(cleared, amount)?,
            "reconciled" => reconciled = add(reconciled, amount)?,
            _ => return Err(corrupt("split", "reconcile_state")),
        }
    }
    Ok((cleared, reconciled))
}

/// The account's open splits for reconciling (FEAT-RECONCILE 4.4).
pub(crate) fn reconcile_rows(
    conn: &Connection,
    account: AccountId,
) -> Result<Vec<kuducash_app::ports::ReconcileSplitRow>, StorageError> {
    let id = account.to_string();
    let scale = account_scale(conn, &id)?;
    let mut stmt = conn.prepare_cached(queries::RECONCILE_ROWS)?;
    let mut rows = stmt.query([&id])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let txn: String = r.get(0)?;
        let date: String = r.get(1)?;
        out.push(kuducash_app::ports::ReconcileSplitRow {
            transaction: parse_id(&txn, TransactionId::parse, "split", "txn_id")?,
            post_date: codec::parse_date(&date).ok_or_else(|| corrupt("split", "ord_post_date"))?,
            amount: codec::parse_amount_column(&r.get::<_, String>(2)?, scale, "split", "amount")?,
            cleared: match r.get::<_, String>(3)?.as_str() {
                "cleared" => true,
                "not_reconciled" => false,
                _ => return Err(corrupt("split", "reconcile_state")),
            },
        });
    }
    Ok(out)
}

pub(crate) fn has_rows_after(
    conn: &Connection,
    accounts: &[AccountId],
    date: Date,
) -> Result<bool, StorageError> {
    Ok(conn.query_row(
        queries::SET_HAS_ROWS_AFTER,
        params![id_list(accounts), codec::format_date(date)],
        |r| r.get(0),
    )?)
}

pub(crate) fn has_numbers(conn: &Connection, accounts: &[AccountId]) -> Result<bool, StorageError> {
    Ok(conn.query_row(queries::SET_HAS_NUMBERS, [id_list(accounts)], |r| r.get(0))?)
}

/// The position of the set's last row dated on or before `date`, if any.
pub(crate) fn position_of_date(
    conn: &Connection,
    accounts: &[AccountId],
    date: Date,
) -> Result<Option<u64>, StorageError> {
    if let [one] = accounts {
        return position_of_date_one(conn, *one, date);
    }
    let n: i64 = conn.query_row(
        queries::SET_COUNT_ROWS_ON_OR_BEFORE_DATE,
        params![id_list(accounts), codec::format_date(date)],
        |r| r.get(0),
    )?;
    Ok(if n == 0 { None } else { Some(to_u64(n - 1)?) })
}

/// The position of a transaction's row in the set's register, if it has one.
pub(crate) fn position_of_txn(
    conn: &Connection,
    accounts: &[AccountId],
    txn: TransactionId,
) -> Result<Option<u64>, StorageError> {
    if let [one] = accounts {
        return position_of_txn_one(conn, *one, txn);
    }
    let ids = id_list(accounts);
    let key: Option<(String, String)> = conn
        .query_row(
            queries::SET_SELECT_TXN_KEY,
            params![ids, txn.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((post_date, entered_at)) = key else {
        return Ok(None);
    };
    let n: i64 = conn.query_row(
        queries::SET_COUNT_ROWS_BEFORE_KEY,
        params![ids, post_date, entered_at, txn.to_string()],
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
        let (balance, any) = balance_as_of(
            conn,
            &account,
            scale_from_column(scale, "commodity")?,
            &date,
        )?;
        if any {
            out.insert(
                parse_id(&account, AccountId::parse, "account", "id")?,
                balance,
            );
        }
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
