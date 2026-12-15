//! The reads behind QuickFill (FEAT-REGISTER 6, M7b plan decision 6). Matching and
//! ranking happen in the application layer, because they fold accents (NFR-I18N 8.3).

use std::collections::HashSet;

use kuducash_app::ports::DescriptionStat;
use kuducash_domain::ids::{AccountId, TransactionId};
use rusqlite::{Connection, OptionalExtension, params};

use crate::StorageError;
use crate::repo::parse_id;
use crate::sql::queries;

pub(crate) fn description_stats(
    conn: &Connection,
    account: AccountId,
) -> Result<Vec<DescriptionStat>, StorageError> {
    // Two plain scans merged here: a correlated EXISTS per transaction made the one-query
    // form quadratic on the reference book (M7b ledger, Task 2).
    let mut stmt = conn.prepare_cached(queries::DESCRIPTIONS_IN_ACCOUNT)?;
    let in_account: HashSet<String> = stmt
        .query_map([account.to_string()], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut stmt = conn.prepare_cached(queries::DESCRIPTION_STATS)?;
    let rows = stmt.query_map([], |r| {
        let uses: i64 = r.get(1)?;
        let description: String = r.get(0)?;
        Ok(DescriptionStat {
            in_account: in_account.contains(&description),
            description,
            uses: u64::try_from(uses).unwrap_or(0),
            last: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(crate) fn latest_with_description(
    conn: &Connection,
    description: &str,
    account: Option<AccountId>,
) -> Result<Option<TransactionId>, StorageError> {
    let id: Option<String> = match account {
        Some(a) => conn
            .query_row(
                queries::LATEST_WITH_DESCRIPTION_IN,
                params![description, a.to_string()],
                |r| r.get(0),
            )
            .optional()?,
        None => conn
            .query_row(queries::LATEST_WITH_DESCRIPTION, [description], |r| {
                r.get(0)
            })
            .optional()?,
    };
    id.map(|id| parse_id(&id, TransactionId::parse, "txn", "id"))
        .transpose()
}
