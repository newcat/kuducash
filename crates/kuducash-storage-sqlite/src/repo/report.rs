//! The reads behind reports (FEAT-REPORTS-BASIC). Decimal columns are text, so the
//! sums are made here with checked adds, never in SQL (decision 8).

use jiff::civil::Date;
use kuducash_app::ports::FlowSum;
use kuducash_domain::ids::{AccountId, CommodityId};
use rusqlite::Connection;

use super::{corrupt, parse_id, scale_from_column};
use crate::sql::queries;
use crate::{StorageError, codec};

fn date_column(text: &str) -> Result<Date, StorageError> {
    codec::parse_date(text).ok_or_else(|| corrupt("txn", "post_date"))
}

/// Income and expense splits of non-voided transactions in `from..=to`, summed per
/// (account, post date, transaction currency) in that order.
pub(crate) fn category_flows(
    conn: &Connection,
    from: Date,
    to: Date,
) -> Result<Vec<FlowSum>, StorageError> {
    let mut stmt = conn.prepare_cached(queries::REPORT_FLOWS)?;
    let mut rows = stmt.query([codec::format_date(from), codec::format_date(to)])?;
    let mut out: Vec<FlowSum> = Vec::new();
    while let Some(r) = rows.next()? {
        let account: String = r.get(0)?;
        let date: String = r.get(1)?;
        let currency: String = r.get(2)?;
        let amount: String = r.get(3)?;
        let value: String = r.get(4)?;
        let account = parse_id(&account, AccountId::parse, "split", "account_id")?;
        let date = date_column(&date)?;
        let currency = parse_id(&currency, CommodityId::parse, "txn", "currency_id")?;
        let amount = codec::parse_amount_column(
            &amount,
            scale_from_column(r.get(5)?, "commodity")?,
            "split",
            "amount",
        )?;
        let value = codec::parse_amount_column(
            &value,
            scale_from_column(r.get(6)?, "commodity")?,
            "split",
            "value",
        )?;
        match out.last_mut() {
            Some(last)
                if last.account == account && last.date == date && last.currency == currency =>
            {
                last.amount = last
                    .amount
                    .checked_add(amount)
                    .ok_or_else(|| corrupt("split", "amount"))?;
                last.value = last
                    .value
                    .checked_add(value)
                    .ok_or_else(|| corrupt("split", "value"))?;
            }
            _ => out.push(FlowSum {
                account,
                date,
                currency,
                amount,
                value,
            }),
        }
    }
    Ok(out)
}

/// The oldest post date of any transaction, voided ones included.
pub(crate) fn oldest_post_date(conn: &Connection) -> Result<Option<Date>, StorageError> {
    let text: Option<String> =
        conn.query_row(queries::REPORT_OLDEST_POST_DATE, [], |r| r.get(0))?;
    text.map(|t| date_column(&t)).transpose()
}

/// The transactions posted in `from..=to` (no lower bound when `from` is `None`).
pub(crate) fn transaction_count_between(
    conn: &Connection,
    from: Option<Date>,
    to: Date,
) -> Result<u64, StorageError> {
    let n: i64 = conn.query_row(
        queries::REPORT_TXN_COUNT,
        rusqlite::params![from.map(codec::format_date), codec::format_date(to)],
        |r| r.get(0),
    )?;
    u64::try_from(n).map_err(|_| corrupt("txn", "id"))
}
