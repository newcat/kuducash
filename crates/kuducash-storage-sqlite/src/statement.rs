//! The reads behind statement matching (FEAT-IMPORT-BANK 6).

use std::collections::HashSet;

use jiff::civil::Date;
use kuducash_app::statement::ExistingSplit;
use kuducash_domain::ids::{AccountId, SplitId, TransactionId};
use rusqlite::{Connection, params};

use crate::StorageError;
use crate::codec;
use crate::repo::{corrupt, parse_id, scale_from_column};
use crate::sql::queries;

/// How many references one query looks up.
const REF_CHUNK: usize = 500;

pub(crate) fn match_splits(
    conn: &Connection,
    account: AccountId,
    from: Date,
    to: Date,
) -> Result<Vec<ExistingSplit>, StorageError> {
    let mut stmt = conn.prepare_cached(queries::MATCH_SPLITS)?;
    let rows = stmt.query_map(
        params![
            account.to_string(),
            codec::format_date(from),
            codec::format_date(to)
        ],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, u8>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, bool>(9)?,
                r.get::<_, bool>(10)?,
            ))
        },
    )?;
    let mut out = Vec::new();
    for row in rows {
        let (
            split,
            txn,
            post_date,
            entered_at,
            amount,
            scale,
            description,
            number,
            bank_ref,
            voided,
            reconciled,
        ) = row?;
        let scale = scale_from_column(scale, "commodity")?;
        out.push(ExistingSplit {
            split: parse_id(&split, SplitId::parse, "split", "id")?,
            txn: parse_id(&txn, TransactionId::parse, "split", "txn_id")?,
            post_date: codec::parse_date(&post_date).ok_or_else(|| corrupt("txn", "post_date"))?,
            entered_at: codec::parse_timestamp(&entered_at)
                .ok_or_else(|| corrupt("txn", "entered_at"))?,
            amount: codec::parse_amount_column(&amount, scale, "split", "amount")?,
            description,
            number,
            bank_ref,
            voided,
            reconciled,
        });
    }
    Ok(out)
}

pub(crate) fn bank_refs_in(
    conn: &Connection,
    account: AccountId,
    refs: &[String],
) -> Result<HashSet<String>, StorageError> {
    let mut found = HashSet::new();
    let mut stmt = conn.prepare_cached(queries::BANK_REFS_IN)?;
    for chunk in refs.chunks(REF_CHUNK) {
        let json = json_array(chunk);
        let rows = stmt.query_map(params![account.to_string(), json], |r| {
            r.get::<_, String>(0)
        })?;
        for row in rows {
            found.insert(row?);
        }
    }
    Ok(found)
}

/// `refs` as a JSON array of strings, for `json_each`.
fn json_array(refs: &[String]) -> String {
    let mut out = String::from("[");
    for (i, r) in refs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        for c in r.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                c if c.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(c))),
                c => out.push(c),
            }
        }
        out.push('"');
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::SCHEMA_V1;

    #[test]
    fn the_json_array_escapes_quotes_backslashes_and_controls() {
        let json = json_array(&["a\"b".into(), "c\\d".into(), "e\nf".into()]);
        assert_eq!(json, r#"["a\"b","c\\d","e\u000af"]"#);
        let conn = Connection::open_in_memory().unwrap();
        let back: Vec<String> = conn
            .prepare("SELECT value FROM json_each(?1)")
            .unwrap()
            .query_map([json], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(back, ["a\"b", "c\\d", "e\nf"]);
    }

    #[test]
    fn bank_refs_in_uses_the_index() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA_V1).unwrap();
        let plan: Vec<String> = conn
            .prepare(&format!("EXPLAIN QUERY PLAN {}", queries::BANK_REFS_IN))
            .unwrap()
            .query_map(params!["a", "[]"], |r| r.get::<_, String>(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(
            plan.iter().any(|d| d.contains("split_bank_ref_idx")),
            "{plan:?}"
        );
    }
}
