//! The text index (DOM-DATA-MODEL 3 rule 5): the words of every transaction's description,
//! number, notes and split memos, with the padded trigrams of each word. Derived data: it
//! is kept in the writer's SQL transaction, never written to the history, and rebuilt and
//! compared by the integrity check. Search and category suggestions only read it to narrow
//! down candidates; Rust re-checks every row.

use std::collections::BTreeSet;
use std::fmt;

use ocash_domain::search::{index_words, word_trigrams};
use rusqlite::{Connection, OptionalExtension, params};

use crate::StorageError;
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

/// Removes a transaction's postings, and the words no posting uses any more (their
/// trigrams go by cascade). Call before its row or splits change.
pub(crate) fn unindex_txn(conn: &Connection, txn: &str) -> Result<(), StorageError> {
    let ids = conn
        .prepare_cached(queries::SELECT_POSTED_WORD_IDS)?
        .query_map([txn], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    conn.prepare_cached(queries::DELETE_TEXT_POSTINGS_OF_TXN)?
        .execute([txn])?;
    let mut orphan = conn.prepare_cached(queries::DELETE_TEXT_WORD_IF_UNUSED)?;
    for id in ids {
        orphan.execute([id])?;
    }
    Ok(())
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
