//! Close matches (FEAT-SEARCH 3.8): optimal string alignment distance and word limits.

use super::terms::SearchTerm;
use crate::text::fold;

/// The optimal string alignment distance of two texts in chars (insert, delete, replace,
/// swap of neighbours), or `None` when it exceeds `limit`.
#[must_use]
pub fn osa_distance(a: &str, b: &str, limit: usize) -> Option<usize> {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    // Rows i-2, i-1 and i of the distance matrix.
    let mut before: Vec<usize> = vec![0; b.len() + 1];
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current: Vec<usize> = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        current[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (previous[j] + 1)
                .min(current[j - 1] + 1)
                .min(previous[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(before[j - 2] + 1);
            }
            current[j] = best;
        }
        std::mem::swap(&mut before, &mut previous);
        std::mem::swap(&mut previous, &mut current);
    }
    let distance = previous[b.len()];
    (distance <= limit).then_some(distance)
}

/// How far a term may be from a field word to match closely, or `None` when it must
/// match exactly: phrases, words with an amount, words with a digit and words under 4
/// chars (after folding). 4–7 chars allow 1, 8 or more allow 2.
#[must_use]
pub fn close_limit(term: &SearchTerm) -> Option<usize> {
    let SearchTerm::Word { text, amount: None } = term else {
        return None;
    };
    let folded = fold(text);
    if folded.chars().any(char::is_numeric) {
        return None;
    }
    match folded.chars().count() {
        0..=3 => None,
        4..=7 => Some(1),
        _ => Some(2),
    }
}

/// The words of a folded field: split at every char that isn't alphanumeric.
pub fn field_words(folded: &str) -> impl Iterator<Item = &str> {
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}
