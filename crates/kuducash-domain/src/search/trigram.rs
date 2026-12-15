//! Words, trigrams and text similarity (FEAT-IMPORT-RULES 2), the base of the shared text
//! index and of category suggestions.

use std::collections::BTreeSet;
use std::fmt;

use super::field_words;
use crate::fraction::Fraction;
use crate::text::search_key;

/// The words of a text as the text index stores them: folded, split at every char that
/// isn't alphanumeric, non-empty. Digits stay.
#[must_use]
pub fn index_words(text: &str) -> Vec<String> {
    field_words(&search_key(text)).map(String::from).collect()
}

fn padded_trigrams(word: &str, out: &mut BTreeSet<String>) {
    let chars: Vec<char> = "  "
        .chars()
        .chain(word.chars())
        .chain(std::iter::once(' '))
        .collect();
    for window in chars.windows(3) {
        out.insert(window.iter().collect());
    }
}

/// The padded trigrams (2.3) of an index word and of each maximal letter run in it that
/// differs from the word ("rewe4711" also gets those of "rewe").
#[must_use]
pub fn word_trigrams(word: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    padded_trigrams(word, &mut out);
    for run in word.split(|c: char| !c.is_alphabetic()) {
        if !run.is_empty() && run != word {
            padded_trigrams(run, &mut out);
        }
    }
    out
}

/// The comparable text of a past transaction or an import line: the trigram set of its
/// normalised words (2.2, 2.3). Letters only, so no letter-run extension is needed.
#[derive(Clone, PartialEq, Eq)]
pub struct SuggestionText {
    pub trigrams: BTreeSet<String>,
}

impl SuggestionText {
    /// Joins the parts with a space, folds, turns every non-letter into a space and takes
    /// the padded trigrams of each word.
    #[must_use]
    pub fn new(parts: &[&str]) -> SuggestionText {
        let folded = search_key(&parts.join(" "));
        let letters: String = folded
            .chars()
            .map(|c| if c.is_alphabetic() { c } else { ' ' })
            .collect();
        let mut trigrams = BTreeSet::new();
        for word in letters.split_whitespace() {
            padded_trigrams(word, &mut trigrams);
        }
        SuggestionText { trigrams }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.trigrams.is_empty()
    }
}

// The trigrams reveal the text (NFR-SECURITY 9): print only their count.
impl fmt::Debug for SuggestionText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SuggestionText({} trigrams)", self.trigrams.len())
    }
}

/// Jaccard similarity (2.4): shared trigrams over distinct trigrams of either; 0 when
/// either text is empty.
#[must_use]
pub fn similarity(a: &SuggestionText, b: &SuggestionText) -> Fraction {
    if a.is_empty() || b.is_empty() {
        return Fraction::ZERO;
    }
    let shared = a.trigrams.intersection(&b.trigrams).count() as u128;
    let union = (a.trigrams.len() + b.trigrams.len()) as u128 - shared;
    Fraction::new(shared, union).unwrap_or(Fraction::ZERO)
}
