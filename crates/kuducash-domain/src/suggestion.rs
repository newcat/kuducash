//! The nearest-neighbour vote of FEAT-IMPORT-RULES section 3: from the past transactions
//! most similar to a statement line, suggest a category and say how sure we are.
//!
//! All arithmetic is exact ([`Fraction`]); an overflow gives no suggestion.

use std::cmp::Ordering;
use std::fmt;

use jiff::Timestamp;
use jiff::civil::Date;

use crate::fraction::Fraction;
use crate::ids::{AccountId, TransactionId};

/// Minimum similarity of a candidate (3.1, section 5): 3/10.
pub const MIN_SIMILARITY: (u128, u128) = (3, 10);
/// Number of neighbours that vote (3.1).
pub const NEIGHBOURS: usize = 10;
/// The weight of "don't know" added to the total (3.5).
pub const DONT_KNOW: u128 = 1;
/// From this confidence on a suggestion is confident (4.2): 85/100.
pub const CONFIDENT: (u128, u128) = (85, 100);
/// From this confidence on a suggestion is shown to be checked (4.2): 40/100.
pub const TO_CHECK: (u128, u128) = (40, 100);

/// A past transaction that takes part, with its similarity to the line's text.
#[derive(Clone, PartialEq, Eq)]
pub struct Neighbour {
    pub similarity: Fraction,
    pub post_date: Date,
    pub entered_at: Timestamp,
    pub transaction: TransactionId,
    /// The category of the past transaction (1.2).
    pub category: AccountId,
}

impl fmt::Debug for Neighbour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Redacting (FEAT-IMPORT-RULES 6.5): ids and dates reveal the user's history.
        f.debug_struct("Neighbour").finish_non_exhaustive()
    }
}

/// How much the user may rely on a suggestion (4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionLevel {
    /// Confidence of at least 85/100: the line is ready to import.
    Confident,
    /// At least 40/100 and less than 85/100: shown, but to check.
    Check,
}

/// A suggested category with its exact confidence.
#[derive(Clone, PartialEq, Eq)]
pub struct CategorySuggestion {
    pub category: AccountId,
    pub confidence: Fraction,
    pub level: SuggestionLevel,
}

impl fmt::Debug for CategorySuggestion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Redacting: the category and the confidence derive from the user's history.
        f.debug_struct("CategorySuggestion")
            .field("level", &self.level)
            .finish()
    }
}

/// Ranking of 3.1: higher similarity first, then newer post date, later `entered_at`,
/// higher transaction id.
fn rank(a: &Neighbour, b: &Neighbour) -> Ordering {
    b.similarity
        .cmp(&a.similarity)
        .then_with(|| b.post_date.cmp(&a.post_date))
        .then_with(|| b.entered_at.cmp(&a.entered_at))
        .then_with(|| b.transaction.cmp(&a.transaction))
}

fn fraction((num, den): (u128, u128)) -> Fraction {
    Fraction::new(num, den).expect("constants have a non-zero denominator")
}

/// Votes among `candidates` (3.1 to 3.5) and suggests an offered category, or `None`
/// when there is no neighbour, no offered category, the confidence is below 40/100 or
/// the arithmetic overflows.
#[must_use]
pub fn suggest(
    candidates: Vec<Neighbour>,
    offered: impl Fn(AccountId) -> bool,
) -> Option<CategorySuggestion> {
    let min = fraction(MIN_SIMILARITY);
    let mut neighbours: Vec<Neighbour> = candidates
        .into_iter()
        .filter(|n| n.similarity >= min)
        .collect();
    neighbours.sort_by(rank);
    neighbours.truncate(NEIGHBOURS);

    // Category weights, in the rank order of each category's best neighbour.
    let mut weights: Vec<(AccountId, Fraction)> = Vec::new();
    let mut total = Fraction::ZERO;
    for n in &neighbours {
        total = total.checked_add(n.similarity)?;
        match weights.iter_mut().find(|(c, _)| *c == n.category) {
            Some((_, w)) => *w = w.checked_add(n.similarity)?,
            None => weights.push((n.category, n.similarity)),
        }
    }

    // Strictly greater only: on equal weight the earlier (higher-ranked) category stays.
    let mut best: Option<(AccountId, Fraction)> = None;
    for &(category, weight) in &weights {
        if offered(category) && best.is_none_or(|(_, w)| weight > w) {
            best = Some((category, weight));
        }
    }
    let (category, weight) = best?;

    let denominator = total.checked_add(Fraction::new(DONT_KNOW, 1)?)?;
    let confidence = weight.checked_div(denominator)?;
    let level = if confidence >= fraction(CONFIDENT) {
        SuggestionLevel::Confident
    } else if confidence >= fraction(TO_CHECK) {
        SuggestionLevel::Check
    } else {
        return None;
    };
    Some(CategorySuggestion {
        category,
        confidence,
        level,
    })
}
