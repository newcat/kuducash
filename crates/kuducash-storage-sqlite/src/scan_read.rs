//! The reads behind search and category suggestions: a scan of the transactions of a
//! period and scope, and the past transactions found through the text index
//! (FEAT-SEARCH 8, FEAT-IMPORT-RULES 6.2).

use std::collections::HashMap;

use kuducash_app::ports::{PastTransaction, ScanRow, ScanSplit, SearchScan};
use kuducash_domain::ids::{AccountId, CommodityId, TransactionId};
use rusqlite::{Connection, params};

use crate::repo::{corrupt, parse_id, scale_from_column};
use crate::sql::queries;
use crate::text_index::json_list;
use crate::{StorageError, codec};

fn date_column(text: &str, column: &'static str) -> Result<jiff::civil::Date, StorageError> {
    codec::parse_date(text).ok_or_else(|| corrupt("txn", column))
}

fn timestamp_column(text: &str) -> Result<jiff::Timestamp, StorageError> {
    codec::parse_timestamp(text).ok_or_else(|| corrupt("txn", "entered_at"))
}

/// The transactions with these ids, in canonical order. Ids that don't exist are skipped.
pub(crate) fn past_transactions(
    conn: &Connection,
    ids: &[TransactionId],
) -> Result<Vec<PastTransaction>, StorageError> {
    let list = json_list(&ids.iter().map(ToString::to_string).collect::<Vec<_>>());
    let mut out = Vec::new();
    let mut stmt = conn.prepare_cached(queries::PAST_TXNS)?;
    let mut rows = stmt.query([&list])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let post_date: String = r.get(1)?;
        let entered_at: String = r.get(2)?;
        out.push(PastTransaction {
            id: parse_id(&id, TransactionId::parse, "txn", "id")?,
            post_date: date_column(&post_date, "post_date")?,
            entered_at: timestamp_column(&entered_at)?,
            description: r.get(3)?,
            notes: r.get(4)?,
            voided: r.get(5)?,
            accounts: Vec::new(),
        });
    }
    drop(rows);
    let position: HashMap<TransactionId, usize> =
        out.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
    let mut stmt = conn.prepare_cached(queries::PAST_TXN_ACCOUNTS)?;
    let mut rows = stmt.query([&list])?;
    while let Some(r) = rows.next()? {
        let txn: String = r.get(0)?;
        let account: String = r.get(1)?;
        let txn = parse_id(&txn, TransactionId::parse, "split", "txn_id")?;
        let account = parse_id(&account, AccountId::parse, "split", "account_id")?;
        if let Some(&i) = position.get(&txn) {
            out[i].accounts.push(account);
        }
    }
    Ok(out)
}

/// The transactions of the scan in canonical order, with their splits. A voided
/// transaction reports the original value and amount of each split.
pub(crate) fn search_scan(
    conn: &Connection,
    scan: &SearchScan,
) -> Result<Vec<ScanRow>, StorageError> {
    let accounts = scan
        .accounts
        .as_ref()
        .map(|a| json_list(&a.iter().map(ToString::to_string).collect::<Vec<_>>()));
    let transactions = scan
        .transactions
        .as_ref()
        .map(|t| json_list(&t.iter().map(ToString::to_string).collect::<Vec<_>>()));
    let mut stmt = conn.prepare_cached(queries::SCAN_SPLITS)?;
    let mut rows = stmt.query(params![
        scan.from.map(codec::format_date),
        scan.to.map(codec::format_date),
        accounts,
        transactions
    ])?;
    let mut out: Vec<ScanRow> = Vec::new();
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let id = parse_id(&id, TransactionId::parse, "txn", "id")?;
        let void: bool = r.get(7)?;
        let memo: String = r.get(13)?;
        if out.last().is_none_or(|last| last.id != id) {
            let post_date: String = r.get(1)?;
            let entered_at: String = r.get(2)?;
            let currency: String = r.get(3)?;
            out.push(ScanRow {
                id,
                post_date: date_column(&post_date, "post_date")?,
                entered_at: timestamp_column(&entered_at)?,
                currency: parse_id(&currency, CommodityId::parse, "txn", "currency_id")?,
                description: r.get(4)?,
                number: r.get(5)?,
                notes: r.get(6)?,
                memos: Vec::new(),
                void,
                splits: Vec::new(),
            });
        }
        let row = out.last_mut().ok_or_else(|| corrupt("txn", "id"))?;
        if scan.with_texts && !memo.is_empty() {
            row.memos.push(memo);
        }
        let amount_scale = scale_from_column(r.get::<_, u8>(16)?, "commodity")?;
        let value_scale = scale_from_column(r.get::<_, u8>(17)?, "commodity")?;
        let (amount, value): (String, String) = if void {
            (
                r.get::<_, Option<String>>(11)?
                    .ok_or_else(|| corrupt("split", "void_amount"))?,
                r.get::<_, Option<String>>(12)?
                    .ok_or_else(|| corrupt("split", "void_value"))?,
            )
        } else {
            (r.get(9)?, r.get(10)?)
        };
        let account: String = r.get(8)?;
        let state: String = r.get(14)?;
        let reconciled_on = r
            .get::<_, Option<String>>(15)?
            .map(|d| codec::parse_date(&d).ok_or_else(|| corrupt("split", "reconciled_on")))
            .transpose()?;
        row.splits.push(ScanSplit {
            account: parse_id(&account, AccountId::parse, "split", "account_id")?,
            value: codec::parse_amount_column(&value, value_scale, "split", "value")?,
            amount: codec::parse_amount_column(&amount, amount_scale, "split", "amount")?,
            state: codec::reconcile_state_from_text(&state, reconciled_on)
                .ok_or_else(|| corrupt("split", "reconcile_state"))?,
        });
    }
    Ok(out)
}
