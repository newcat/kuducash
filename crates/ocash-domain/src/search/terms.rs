//! Search terms, the fields they match and the matched segments to highlight.

use std::fmt;

use rust_decimal::Decimal;

use super::distance::{close_limit, field_words, osa_distance};
use crate::text::{fold, fold_with_map};

/// One term of a text query, already tokenized by the UI.
#[derive(Clone, PartialEq, Eq)]
pub enum SearchTerm {
    /// A word: part of a word in a field, or, with an amount, also an amount.
    Word {
        text: String,
        amount: Option<Decimal>,
    },
    /// A quoted phrase: text only, never close, never an amount.
    Phrase { text: String },
}

impl SearchTerm {
    #[must_use]
    pub fn word(text: &str) -> Self {
        Self::Word {
            text: text.to_owned(),
            amount: None,
        }
    }

    /// A word that parses as an amount (compared as an absolute value).
    #[must_use]
    pub fn amount_word(text: &str, amount: Decimal) -> Self {
        Self::Word {
            text: text.to_owned(),
            amount: Some(amount.abs()),
        }
    }

    #[must_use]
    pub fn phrase(text: &str) -> Self {
        Self::Phrase {
            text: text.to_owned(),
        }
    }

    fn text(&self) -> &str {
        match self {
            Self::Word { text, .. } | Self::Phrase { text } => text,
        }
    }

    fn amount(&self) -> Option<Decimal> {
        match self {
            Self::Word { amount, .. } => *amount,
            Self::Phrase { .. } => None,
        }
    }
}

impl fmt::Debug for SearchTerm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Search text and amounts can be financial data (NFR-SECURITY 9).
        let kind = match self {
            Self::Word { .. } => "Word",
            Self::Phrase { .. } => "Phrase",
        };
        f.debug_struct(kind)
            .field("text", &"[redacted]")
            .field("amount", &self.amount().map(|_| "[redacted]"))
            .finish()
    }
}

/// What a transaction offers to a text query. Account keys are already folded and
/// amounts already absolute.
#[derive(Clone, PartialEq, Eq)]
pub struct SearchFields<'a> {
    pub description: &'a str,
    pub number: Option<&'a str>,
    pub notes: Option<&'a str>,
    pub memos: Vec<&'a str>,
    pub account_keys: Vec<&'a str>,
    pub amounts: Vec<Decimal>,
}

impl fmt::Debug for SearchFields<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SearchFields")
            .field("fields", &"[redacted]")
            .finish()
    }
}

/// A piece of a field, marked when a term matched it.
#[derive(Clone, PartialEq, Eq)]
pub struct TextSegment {
    pub text: String,
    pub marked: bool,
}

impl fmt::Debug for TextSegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextSegment")
            .field("text", &"[redacted]")
            .field("marked", &self.marked)
            .finish()
    }
}

/// A term with its folded text, computed once.
#[derive(Clone, PartialEq, Eq)]
struct Prepared {
    term: SearchTerm,
    folded: String,
    close: Option<usize>,
}

/// A text query: every term must match (FEAT-SEARCH 3.1).
#[derive(Clone, PartialEq, Eq)]
pub struct TextQuery {
    terms: Vec<SearchTerm>,
    prepared: Vec<Prepared>,
}

impl fmt::Debug for TextQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextQuery")
            .field("terms", &self.terms.len())
            .finish_non_exhaustive()
    }
}

impl TextQuery {
    /// Blank terms are ignored; a query without terms matches everything. `close`
    /// switches on close matches (FEAT-SEARCH 3.8) for the words that allow them.
    #[must_use]
    pub fn new(terms: Vec<SearchTerm>, close: bool) -> Self {
        let terms: Vec<SearchTerm> = terms
            .into_iter()
            .filter(|t| !t.text().trim().is_empty())
            .collect();
        let prepared = terms
            .iter()
            .map(|term| Prepared {
                folded: fold(term.text()),
                close: if close { close_limit(term) } else { None },
                term: term.clone(),
            })
            .collect();
        Self { terms, prepared }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    #[must_use]
    pub fn terms(&self) -> &[SearchTerm] {
        &self.terms
    }

    /// Whether every term matches one of the fields, exactly or, if allowed, closely.
    #[must_use]
    pub fn matches(&self, f: &SearchFields) -> bool {
        if self.prepared.is_empty() {
            return true;
        }
        let texts: Vec<String> = [Some(f.description), f.number, f.notes]
            .into_iter()
            .flatten()
            .chain(f.memos.iter().copied())
            .map(fold)
            .collect();
        self.prepared.iter().all(|p| {
            if p.folded.is_empty() {
                return true;
            }
            if texts.iter().any(|t| t.contains(&p.folded))
                || f.account_keys.iter().any(|k| k.contains(&p.folded))
            {
                return true;
            }
            if p.term.amount().is_some_and(|a| f.amounts.contains(&a)) {
                return true;
            }
            p.close.is_some_and(|limit| {
                texts
                    .iter()
                    .map(String::as_str)
                    .chain(f.account_keys.iter().copied())
                    .flat_map(field_words)
                    .any(|w| osa_distance(&p.folded, w, limit).is_some())
            })
        })
    }

    /// `field` cut into segments, marking what the terms matched: the matched part for
    /// an exact match, the whole word for a close one (FEAT-SEARCH 4.5).
    #[must_use]
    pub fn highlight(&self, field: &str) -> Vec<TextSegment> {
        let chars: Vec<char> = field.chars().collect();
        let mut marked = vec![false; chars.len()];
        let (folded, map) = fold_with_map(field);
        let mut mark = |from: usize, to: usize| {
            if from < to {
                for flag in &mut marked[map[from]..=map[to - 1]] {
                    *flag = true;
                }
            }
        };
        for p in &self.prepared {
            if p.folded.is_empty() {
                continue;
            }
            for (at, hit) in folded.match_indices(&p.folded) {
                mark(at, at + hit.len());
            }
            if let Some(limit) = p.close {
                let mut offset = 0;
                for part in folded.split(|c: char| !c.is_alphanumeric()) {
                    if !part.is_empty() && osa_distance(&p.folded, part, limit).is_some() {
                        mark(offset, offset + part.len());
                    }
                    offset += part.len();
                    // The separator is one char; its byte length varies.
                    offset += folded[offset..].chars().next().map_or(0, char::len_utf8);
                }
            }
        }
        let mut segments: Vec<TextSegment> = Vec::new();
        for (c, flag) in chars.into_iter().zip(marked) {
            match segments.last_mut() {
                Some(last) if last.marked == flag => last.text.push(c),
                _ => segments.push(TextSegment {
                    text: c.to_string(),
                    marked: flag,
                }),
            }
        }
        segments
    }
}
