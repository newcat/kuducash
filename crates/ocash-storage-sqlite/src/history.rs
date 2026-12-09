//! The history tables (DOM-HISTORY, DOM-DATA-MODEL 2.8 and 2.9): appending entries,
//! reading them back, and finding what undo and redo target.

use ocash_app::Origin;
use ocash_app::history::{
    Change, EntityRef, EntityType, HistoryEntry, HistoryFilter, HistoryKind, HistoryQuery,
    HistoryRow, HistoryType, NewEntry, Seq, Summary, touched_accounts,
};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use uuid::Uuid;

use crate::history_json::{self, Scales};
use crate::repo::corrupt;
use crate::sql::queries;
use crate::{StorageError, codec};

/// Appends one entry and its changes, encoding every state with `scales`. Returns the
/// new entry's `seq`.
pub(crate) fn append(
    conn: &Connection,
    entry: &NewEntry,
    changes: &[Change],
    scales: &Scales,
) -> Result<Seq, StorageError> {
    let mut encoded = Vec::with_capacity(changes.len());
    for change in changes {
        let before = change
            .before
            .as_ref()
            .map(|s| history_json::encode(s, scales))
            .transpose()?;
        let after = change
            .after
            .as_ref()
            .map(|s| history_json::encode(s, scales))
            .transpose()?;
        encoded.push((change.entity, before, after));
    }
    conn.execute(
        queries::INSERT_HISTORY_ENTRY,
        params![
            entry.id.to_string(),
            codec::format_timestamp(entry.recorded_at)?,
            entry.kind.as_text(),
            entry.command,
            entry.origin.as_text(),
            entry.summary.key,
            history_json::encode_params(&entry.summary.params),
            entry.target,
        ],
    )?;
    let seq = conn.last_insert_rowid();
    let mut stmt = conn.prepare_cached(queries::INSERT_HISTORY_CHANGE)?;
    for (position, (entity, before, after)) in encoded.into_iter().enumerate() {
        stmt.execute(params![
            seq,
            i64::try_from(position).map_err(|_| StorageError::InvalidInput)?,
            entity.entity_type().as_text(),
            entity.id_text(),
            before,
            after,
        ])?;
    }
    let mut stmt = conn.prepare_cached(queries::INSERT_HISTORY_ACCOUNT)?;
    for t in touched_accounts(changes) {
        stmt.execute(params![seq, t.account.to_string(), i64::from(t.reconciled)])?;
    }
    Ok(seq)
}

type EntryRow = (
    Seq,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<Seq>,
);

fn entry_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<EntryRow> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
        r.get(7)?,
        r.get(8)?,
    ))
}

/// Decodes an entry row; `changes` is left empty.
pub(crate) fn decode_entry(
    (seq, id, recorded_at, kind, command, origin, key, params, target): EntryRow,
) -> Result<HistoryEntry, StorageError> {
    let bad = |column| corrupt("history_entry", column);
    Ok(HistoryEntry {
        seq,
        id: Uuid::parse_str(&id).map_err(|_| bad("id"))?,
        recorded_at: codec::parse_timestamp(&recorded_at).ok_or_else(|| bad("recorded_at"))?,
        kind: HistoryKind::from_text(&kind).ok_or_else(|| bad("kind"))?,
        command,
        origin: Origin::parse(&origin).ok_or_else(|| bad("origin"))?,
        summary: Summary {
            key,
            params: history_json::decode_params(&params)?,
        },
        target,
        changes: Vec::new(),
    })
}

/// The changes of one entry, decoded.
pub(crate) fn changes_of(conn: &Connection, seq: Seq) -> Result<Vec<Change>, StorageError> {
    let mut stmt = conn.prepare_cached(queries::SELECT_HISTORY_CHANGES)?;
    let rows = stmt.query_map([seq], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, Option<String>>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (entity_type, before, after) = row?;
        let entity_type = EntityType::from_text(&entity_type)
            .ok_or_else(|| corrupt("history_change", "entity_type"))?;
        let before = before
            .map(|t| history_json::decode(entity_type, &t))
            .transpose()?;
        let after = after
            .map(|t| history_json::decode(entity_type, &t))
            .transpose()?;
        let entity = match (&before, &after) {
            (_, Some(s)) | (Some(s), None) => s.entity_ref(),
            (None, None) => return Err(corrupt("history_change", "after")),
        };
        out.push(Change {
            entity,
            before,
            after,
        });
    }
    Ok(out)
}

/// One entry with its changes.
pub(crate) fn entry(conn: &Connection, seq: Seq) -> Result<Option<HistoryEntry>, StorageError> {
    let row = conn
        .query_row(queries::SELECT_HISTORY_ENTRY, [seq], entry_row)
        .optional()?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut entry = decode_entry(row)?;
    entry.changes = changes_of(conn, seq)?;
    Ok(Some(entry))
}

pub(crate) fn undo_target(conn: &Connection) -> Result<Option<Seq>, StorageError> {
    Ok(conn
        .query_row(queries::SELECT_UNDO_TARGET, [], |r| r.get(0))
        .optional()?)
}

pub(crate) fn redo_target(conn: &Connection) -> Result<Option<Seq>, StorageError> {
    Ok(conn
        .query_row(queries::SELECT_REDO_TARGET, [], |r| r.get(0))
        .optional()?)
}

/// The positional parameters ?2–?12 of the history filters.
fn filter_params(f: &HistoryFilter) -> Result<Vec<Value>, StorageError> {
    let text = |t: Option<&str>| t.map_or(Value::Null, |t| Value::Text(t.to_owned()));
    let types = f.entity_type.map(HistoryType::entity_types).unwrap_or(&[]);
    let ty = |i: usize| text(types.get(i).map(|t| t.as_text()));
    Ok(vec![
        text(f.from.map(codec::format_timestamp).transpose()?.as_deref()),
        text(f.to.map(codec::format_timestamp).transpose()?.as_deref()),
        text(f.origin.as_ref().map(Origin::as_text).as_deref()),
        text(f.command.as_deref()),
        f.entity_type.map_or(Value::Null, |_| Value::Integer(1)),
        ty(0),
        ty(1),
        ty(2),
        Value::Integer(i64::from(f.entity_type == Some(HistoryType::Book))),
        text(f.account.map(|a| a.to_string()).as_deref()),
        f.reconciled_since.map_or(Value::Null, Value::Integer),
    ])
}

/// A page of the book-wide history, newest first, without states.
pub(crate) fn rows(conn: &Connection, q: &HistoryQuery) -> Result<Vec<HistoryRow>, StorageError> {
    let mut params = vec![q.before_seq.map_or(Value::Null, Value::Integer)];
    params.extend(filter_params(&q.filter)?);
    params.push(Value::Integer(i64::from(q.limit)));
    let mut stmt = conn.prepare_cached(queries::SELECT_HISTORY_ROWS)?;
    let rows = stmt
        .query_map(params_from_iter(params), |r| {
            Ok((entry_row(r)?, r.get::<_, i64>(9)?, r.get::<_, bool>(10)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(row, count, undone)| {
            let e = decode_entry(row)?;
            Ok(HistoryRow {
                seq: e.seq,
                recorded_at: e.recorded_at,
                kind: e.kind,
                command: e.command,
                origin: e.origin,
                summary: e.summary,
                target: e.target,
                change_count: u64::try_from(count).map_err(|_| StorageError::InvalidInput)?,
                undone,
            })
        })
        .collect()
}

/// The number of entries newer than `after` that match `filter`.
pub(crate) fn newer_count(
    conn: &Connection,
    after: Seq,
    filter: &HistoryFilter,
) -> Result<u64, StorageError> {
    let mut params = vec![Value::Integer(after)];
    params.extend(filter_params(filter)?);
    let count: i64 = conn.query_row(
        queries::COUNT_HISTORY_NEWER,
        params_from_iter(params),
        |r| r.get(0),
    )?;
    u64::try_from(count).map_err(|_| StorageError::InvalidInput)
}

/// Every entry that touched the entity, oldest first, with all their changes.
pub(crate) fn for_entity(
    conn: &Connection,
    entity: &EntityRef,
) -> Result<Vec<HistoryEntry>, StorageError> {
    let mut stmt = conn.prepare_cached(queries::SELECT_HISTORY_FOR_ENTITY)?;
    let rows = stmt
        .query_map(
            params![entity.entity_type().as_text(), entity.id_text()],
            entry_row,
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let mut entry = decode_entry(row)?;
        entry.changes = changes_of(conn, entry.seq)?;
        out.push(entry);
    }
    Ok(out)
}

/// Deletes the entries recorded before `cutoff` and moves the history floor.
pub(crate) fn compact_before(
    conn: &Connection,
    cutoff: jiff::Timestamp,
    keep_from: Seq,
) -> Result<(Seq, u64), StorageError> {
    let removed = conn.execute(
        queries::DELETE_HISTORY_BEFORE,
        params![codec::format_timestamp(cutoff)?, keep_from],
    )?;
    let floor: Seq = conn.query_row(queries::SELECT_LOWEST_SEQ, [], |r| r.get(0))?;
    conn.execute(queries::SET_HISTORY_FLOOR, [floor])?;
    Ok((
        floor,
        u64::try_from(removed).map_err(|_| StorageError::InvalidInput)?,
    ))
}
