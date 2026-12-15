//! The text index (DOM-DATA-MODEL 3 rule 5): the words of every transaction's description,
//! number, notes and split memos, with the padded trigrams of each word. Derived data: it
//! is kept in the writer's SQL transaction, never written to the history, and rebuilt and
//! compared by the integrity check. Search and category suggestions only read it to narrow
//! down candidates; Rust re-checks every row.

use std::collections::BTreeSet;
use std::fmt;

use kuducash_domain::ids::TransactionId;
use kuducash_domain::search::{index_words, word_trigrams};
use rusqlite::{Connection, OptionalExtension, params};

use crate::StorageError;
use crate::repo::{corrupt, parse_id};
use crate::sql::queries;

/// What the index holds, by text rather than row id so two indexes compare. The words are
/// financial text: `Debug` shows counts only.
#[derive(PartialEq, Eq, Default)]
pub(crate) struct TextIndex {
    words: BTreeSet<String>,
    /// (word, transaction id)
    postings: BTreeSet<(String, String)>,
    /// (trigram, word)
    trigrams: BTreeSet<(String, String)>,
}

impl fmt::Debug for TextIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextIndex")
            .field("words", &self.words.len())
            .field("postings", &self.postings.len())
            .field("trigrams", &self.trigrams.len())
            .finish()
    }
}

/// The distinct words of a stored transaction's indexed text.
fn words_of_txn(conn: &Connection, txn: &str) -> Result<BTreeSet<String>, StorageError> {
    let mut words = BTreeSet::new();
    let fields: Option<(String, Option<String>, Option<String>)> = conn
        .query_row(queries::SELECT_TXN_TEXT, [txn], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    let Some((description, number, notes)) = fields else {
        return Ok(words);
    };
    for text in [Some(description), number, notes].into_iter().flatten() {
        words.extend(index_words(&text));
    }
    let mut stmt = conn.prepare_cached(queries::SELECT_MEMOS_OF_TXN)?;
    let memos = stmt
        .query_map([txn], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for memo in memos {
        words.extend(index_words(&memo));
    }
    Ok(words)
}

/// Adds a stored transaction's words, trigrams and postings. Call after its row and
/// splits are written.
pub(crate) fn index_txn(conn: &Connection, txn: &str) -> Result<(), StorageError> {
    for word in words_of_txn(conn, txn)? {
        let new = conn
            .prepare_cached(queries::INSERT_TEXT_WORD)?
            .execute([&word])?
            == 1;
        let id: i64 = conn
            .prepare_cached(queries::SELECT_TEXT_WORD_ID)?
            .query_row([&word], |r| r.get(0))?;
        if new {
            let mut insert = conn.prepare_cached(queries::INSERT_TEXT_TRIGRAM)?;
            for trigram in word_trigrams(&word) {
                insert.execute(params![trigram, id])?;
            }
        }
        conn.prepare_cached(queries::INSERT_TEXT_POSTING)?
            .execute(params![id, txn])?;
    }
    Ok(())
}

/// Removes a transaction's postings and returns the ids of the words it posted. Call
/// before its row or splits change; then `delete_orphans` on the returned ids, after the
/// new text is indexed, so a word the new text keeps isn't deleted and re-inserted.
pub(crate) fn drop_postings(conn: &Connection, txn: &str) -> Result<Vec<i64>, StorageError> {
    let ids = conn
        .prepare_cached(queries::SELECT_POSTED_WORD_IDS)?
        .query_map([txn], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    conn.prepare_cached(queries::DELETE_TEXT_POSTINGS_OF_TXN)?
        .execute([txn])?;
    Ok(ids)
}

/// Deletes the words among `ids` that no posting uses (their trigrams go by cascade).
pub(crate) fn delete_orphans(conn: &Connection, ids: &[i64]) -> Result<(), StorageError> {
    let mut orphan = conn.prepare_cached(queries::DELETE_TEXT_WORD_IF_UNUSED)?;
    for id in ids {
        orphan.execute([id])?;
    }
    Ok(())
}

/// Removes a transaction's postings, and the words no posting uses any more.
pub(crate) fn unindex_txn(conn: &Connection, txn: &str) -> Result<(), StorageError> {
    let ids = drop_postings(conn, txn)?;
    delete_orphans(conn, &ids)
}

/// What the index must hold for the book's transactions.
pub(crate) fn expected(conn: &Connection) -> Result<TextIndex, StorageError> {
    let ids = conn
        .prepare(queries::SELECT_ALL_TXN_IDS)?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut index = TextIndex::default();
    for txn in ids {
        for word in words_of_txn(conn, &txn)? {
            if index.words.insert(word.clone()) {
                for trigram in word_trigrams(&word) {
                    index.trigrams.insert((trigram, word.clone()));
                }
            }
            index.postings.insert((word, txn.clone()));
        }
    }
    Ok(index)
}

fn pairs(conn: &Connection, sql: &str) -> Result<BTreeSet<(String, String)>, StorageError> {
    Ok(conn
        .prepare(sql)?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

/// What the index holds now.
pub(crate) fn stored(conn: &Connection) -> Result<TextIndex, StorageError> {
    Ok(TextIndex {
        words: conn
            .prepare(queries::SELECT_STORED_TEXT_WORDS)?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?,
        postings: pairs(conn, queries::SELECT_STORED_TEXT_POSTINGS)?,
        trigrams: pairs(conn, queries::SELECT_STORED_TEXT_TRIGRAMS)?,
    })
}

/// Replaces the index by `index` (as `expected` computed it).
pub(crate) fn replace(conn: &Connection, index: &TextIndex) -> Result<(), StorageError> {
    conn.execute(queries::DELETE_ALL_TEXT_POSTINGS, [])?;
    conn.execute(queries::DELETE_ALL_TEXT_TRIGRAMS, [])?;
    conn.execute(queries::DELETE_ALL_TEXT_WORDS, [])?;
    for word in &index.words {
        conn.prepare_cached(queries::INSERT_TEXT_WORD)?
            .execute([word])?;
    }
    let id = |word: &str| -> Result<i64, StorageError> {
        Ok(conn
            .prepare_cached(queries::SELECT_TEXT_WORD_ID)?
            .query_row([word], |r| r.get(0))?)
    };
    for (trigram, word) in &index.trigrams {
        conn.prepare_cached(queries::INSERT_TEXT_TRIGRAM)?
            .execute(params![trigram, id(word)?])?;
    }
    for (word, txn) in &index.postings {
        conn.prepare_cached(queries::INSERT_TEXT_POSTING)?
            .execute(params![id(word)?, txn])?;
    }
    Ok(())
}

/// A list as a JSON array for `json_each`.
pub(crate) fn json_list<T: AsRef<str>>(items: &[T]) -> String {
    serde_json::Value::from(items.iter().map(AsRef::as_ref).collect::<Vec<_>>()).to_string()
}

fn txn_ids(
    conn: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> Result<Vec<TransactionId>, StorageError> {
    let ids = conn
        .prepare_cached(sql)?
        .query_map(params, |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    ids.iter()
        .map(|id| parse_id(id, TransactionId::parse, "text_posting", "txn_id"))
        .collect()
}

/// The transactions posting a word that contains `part` (folded, alphanumeric). A part of
/// 3 or more chars goes through the words having all of its trigrams.
pub(crate) fn part_candidates(
    conn: &Connection,
    part: &str,
) -> Result<Vec<TransactionId>, StorageError> {
    let chars: Vec<char> = part.chars().collect();
    if chars.len() < 3 {
        return txn_ids(conn, queries::TEXT_SHORT_PART_CANDIDATES, [part]);
    }
    let windows: BTreeSet<String> = chars.windows(3).map(|w| w.iter().collect()).collect();
    let windows: Vec<String> = windows.into_iter().collect();
    txn_ids(
        conn,
        queries::TEXT_PART_CANDIDATES,
        params![
            json_list(&windows),
            part,
            i64::try_from(windows.len()).unwrap_or(i64::MAX)
        ],
    )
}

pub(crate) fn words_by_length(
    conn: &Connection,
    min: usize,
    max: usize,
) -> Result<Vec<String>, StorageError> {
    let clamp = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    Ok(conn
        .prepare_cached(queries::TEXT_WORDS_BY_LENGTH)?
        .query_map([clamp(min), clamp(max)], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

pub(crate) fn transactions_with_words(
    conn: &Connection,
    words: &[String],
) -> Result<Vec<TransactionId>, StorageError> {
    txn_ids(conn, queries::TEXT_TXNS_WITH_WORDS, [json_list(words)])
}

pub(crate) fn trigram_word_counts(
    conn: &Connection,
    trigrams: &[String],
) -> Result<Vec<(String, u64)>, StorageError> {
    let mut stmt = conn.prepare_cached(queries::TEXT_TRIGRAM_COUNT)?;
    trigrams
        .iter()
        .map(|t| {
            let n: i64 = stmt.query_row([t], |r| r.get(0))?;
            Ok((
                t.clone(),
                u64::try_from(n).map_err(|_| corrupt("text_trigram", "count"))?,
            ))
        })
        .collect()
}

pub(crate) fn transactions_with_trigrams(
    conn: &Connection,
    trigrams: &[String],
) -> Result<Vec<TransactionId>, StorageError> {
    txn_ids(
        conn,
        queries::TEXT_TXNS_WITH_TRIGRAMS,
        [json_list(trigrams)],
    )
}
