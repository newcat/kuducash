//! Category suggestions for the New lines of a statement (FEAT-IMPORT-RULES 3, 4, 6.2):
//! the lines' texts are compared with the texts of past transactions found through the
//! text index, and the vote of `kuducash_domain::suggestion` picks the category.
//!
//! Texts, categories and similarities never reach logs (FEAT-IMPORT-RULES 6.5): nothing
//! here logs.

use std::collections::{BTreeSet, HashMap, HashSet};

use jiff::Timestamp;
use jiff::civil::Date;
use kuducash_domain::account::{Account, AccountClass};
use kuducash_domain::fraction::Fraction;
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_domain::search::{SuggestionText, similarity};
use kuducash_domain::suggestion::{CategorySuggestion, Neighbour, suggest};

use crate::AppError;
use crate::import::ImportJob;
use crate::ports::{PastTransaction, StoreRead};

/// Whether `candidate` is one of the Category field's options for a statement of `target`
/// (FEAT-IMPORT-BANK 5.3): in the target's commodity, not a placeholder, not the target.
pub(super) fn offers_category(target: &Account, candidate: &Account) -> bool {
    candidate.id != target.id && !candidate.placeholder && candidate.commodity == target.commodity
}

/// What the suggestions read from the book. A seam so that unit tests can count the reads.
pub(super) trait HistoryRead {
    fn accounts(&self) -> Result<Vec<Account>, AppError>;
    fn trigram_word_counts(&self, trigrams: &[String]) -> Result<Vec<(String, u64)>, AppError>;
    fn transactions_with_trigrams(
        &self,
        trigrams: &[String],
    ) -> Result<Vec<TransactionId>, AppError>;
    fn past_transactions(&self, ids: &[TransactionId]) -> Result<Vec<PastTransaction>, AppError>;
}

impl HistoryRead for &dyn StoreRead {
    fn accounts(&self) -> Result<Vec<Account>, AppError> {
        StoreRead::accounts(*self)
    }
    fn trigram_word_counts(&self, trigrams: &[String]) -> Result<Vec<(String, u64)>, AppError> {
        StoreRead::trigram_word_counts(*self, trigrams)
    }
    fn transactions_with_trigrams(
        &self,
        trigrams: &[String],
    ) -> Result<Vec<TransactionId>, AppError> {
        StoreRead::transactions_with_trigrams(*self, trigrams)
    }
    fn past_transactions(&self, ids: &[TransactionId]) -> Result<Vec<PastTransaction>, AppError> {
        StoreRead::past_transactions(*self, ids)
    }
}

/// A past transaction that takes part (1.1, 1.2).
struct Past {
    text: SuggestionText,
    post_date: Date,
    entered_at: Timestamp,
    category: AccountId,
}

/// The category of a past transaction for `target` (1.2), when it takes part.
fn category_of(
    t: &PastTransaction,
    target: AccountId,
    classes: &HashMap<AccountId, AccountClass>,
) -> Option<AccountId> {
    if t.voided {
        return None;
    }
    let [a, b] = t.accounts.as_slice() else {
        return None;
    };
    if *a == target {
        return Some(*b);
    }
    if *b == target {
        return Some(*a);
    }
    let in_category = |id: &AccountId| {
        matches!(
            classes.get(id),
            Some(AccountClass::Income | AccountClass::Expense)
        )
    };
    match (in_category(a), in_category(b)) {
        (true, false) => Some(*a),
        (false, true) => Some(*b),
        _ => None,
    }
}

/// The text of a past transaction: its description and the first line of its notes (2.1).
fn past_text(t: &PastTransaction) -> SuggestionText {
    let first_line = t.notes.as_deref().and_then(|n| n.split('\n').next());
    match first_line {
        Some(note) => SuggestionText::new(&[&t.description, note]),
        None => SuggestionText::new(&[&t.description]),
    }
}

/// The probe of plan decision 8: any text with similarity of at least 3/10 to a text of
/// `a` trigrams shares at least `alpha = ceil(3a/10)` of them, so the `a - alpha + 1`
/// trigrams found in the fewest words reach every such text.
fn probe(text: &SuggestionText, counts: Vec<(String, u64)>) -> Vec<String> {
    let a = text.trigrams.len();
    let alpha = (3 * a).div_ceil(10);
    let counts: HashMap<String, u64> = counts.into_iter().collect();
    let mut ranked: Vec<(u64, &String)> = text
        .trigrams
        .iter()
        .map(|t| (counts.get(t).copied().unwrap_or(0), t))
        .collect();
    ranked.sort();
    ranked
        .into_iter()
        .take(a - alpha + 1)
        .map(|(_, t)| t.clone())
        .collect()
}

/// The suggestion for each of `lines` (description and payment text), importing into
/// `target`. Lines with the same trigrams are computed once. Stops at the next line once
/// `job` is cancelled.
pub(super) fn suggest_lines(
    book: &impl HistoryRead,
    job: &ImportJob,
    target: AccountId,
    lines: &[(&str, &str)],
) -> Result<Vec<Option<CategorySuggestion>>, AppError> {
    let accounts = book.accounts()?;
    let classes: HashMap<AccountId, AccountClass> =
        accounts.iter().map(|a| (a.id, a.class)).collect();
    let offered: HashSet<AccountId> = match accounts.iter().find(|a| a.id == target) {
        Some(t) => accounts
            .iter()
            .filter(|a| offers_category(t, a))
            .map(|a| a.id)
            .collect(),
        None => HashSet::new(),
    };
    let mut past: HashMap<TransactionId, Option<Past>> = HashMap::new();
    let mut memo: HashMap<BTreeSet<String>, Option<CategorySuggestion>> = HashMap::new();
    job.set_total(lines.len() as u64);
    let mut out = Vec::with_capacity(lines.len());
    for (description, payment_text) in lines {
        job.check()?;
        let text = SuggestionText::new(&[description, payment_text]);
        let found = if text.is_empty() {
            None
        } else if let Some(found) = memo.get(&text.trigrams) {
            found.clone()
        } else {
            let all: Vec<String> = text.trigrams.iter().cloned().collect();
            let probe = probe(&text, book.trigram_word_counts(&all)?);
            let candidates = book.transactions_with_trigrams(&probe)?;
            let unread: Vec<TransactionId> = candidates
                .iter()
                .filter(|id| !past.contains_key(id))
                .copied()
                .collect();
            if !unread.is_empty() {
                for t in book.past_transactions(&unread)? {
                    let entry = category_of(&t, target, &classes).map(|category| Past {
                        text: past_text(&t),
                        post_date: t.post_date,
                        entered_at: t.entered_at,
                        category,
                    });
                    past.insert(t.id, entry);
                }
            }
            let neighbours: Vec<Neighbour> = candidates
                .iter()
                .filter_map(|id| Some((*id, past.get(id)?.as_ref()?)))
                .map(|(id, p)| Neighbour {
                    similarity: similarity(&text, &p.text),
                    post_date: p.post_date,
                    entered_at: p.entered_at,
                    transaction: id,
                    category: p.category,
                })
                .filter(|n| n.similarity > Fraction::ZERO)
                .collect();
            let found = suggest(neighbours, |c| offered.contains(&c));
            memo.insert(text.trigrams, found.clone());
            found
        };
        out.push(found);
        job.advance(1);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Arc;

    use uuid::Uuid;

    use super::*;

    /// A book of one account, no history; counts the reads and can cancel on the first.
    struct Counting {
        accounts: Vec<Account>,
        word_counts: Cell<u32>,
        job: Option<Arc<ImportJob>>,
    }

    impl HistoryRead for Counting {
        fn accounts(&self) -> Result<Vec<Account>, AppError> {
            Ok(self.accounts.clone())
        }
        fn trigram_word_counts(&self, _: &[String]) -> Result<Vec<(String, u64)>, AppError> {
            self.word_counts.set(self.word_counts.get() + 1);
            if let Some(job) = &self.job {
                job.cancel();
            }
            Ok(Vec::new())
        }
        fn transactions_with_trigrams(&self, _: &[String]) -> Result<Vec<TransactionId>, AppError> {
            Ok(Vec::new())
        }
        fn past_transactions(&self, _: &[TransactionId]) -> Result<Vec<PastTransaction>, AppError> {
            Ok(Vec::new())
        }
    }

    fn book(job: Option<Arc<ImportJob>>) -> (Counting, AccountId) {
        let id = AccountId::from_uuid(Uuid::from_u128(1));
        let eur = kuducash_domain::money::Commodity::currency(
            kuducash_domain::ids::CommodityId::from_uuid(Uuid::from_u128(2)),
            "EUR",
        )
        .unwrap();
        let account = Account::new(
            id,
            kuducash_domain::account::AccountName::parse("Checking").unwrap(),
            AccountClass::Asset,
            None,
            &eur,
            None,
        )
        .unwrap();
        (
            Counting {
                accounts: vec![account],
                word_counts: Cell::new(0),
                job,
            },
            id,
        )
    }

    #[test]
    fn identical_lines_share_one_suggestion() {
        let (b, target) = book(None);
        let job = ImportJob::new();
        let lines: Vec<(&str, &str)> = (0..60).map(|_| ("REWE Markt", "")).collect();
        let out = suggest_lines(&b, &job, target, &lines).unwrap();
        assert_eq!(out.len(), 60);
        assert_eq!(b.word_counts.get(), 1);
        // Digits don't count: the same text, so still one read.
        let lines = [("REWE Markt 1", ""), ("rewe markt 2", ""), ("", "4711")];
        suggest_lines(&b, &job, target, &lines).unwrap();
        assert_eq!(b.word_counts.get(), 2);
    }

    #[test]
    fn cancel_during_suggestions_stops_the_read() {
        let job = ImportJob::new();
        let (b, target) = book(Some(job.clone()));
        let lines = [("REWE Markt", ""), ("dm drogerie", ""), ("Aral", "")];
        let err = suggest_lines(&b, &job, target, &lines).unwrap_err();
        assert_eq!(err.code(), "import.cancelled");
        assert_eq!(b.word_counts.get(), 1);
    }

    #[test]
    fn the_probe_takes_the_rarest_trigrams() {
        let text = SuggestionText::new(&["rewe"]);
        assert_eq!(text.trigrams.len(), 5);
        // alpha = ceil(15/10) = 2, so 5 - 2 + 1 = 4 trigrams are probed.
        let counts = vec![("rew".to_owned(), 9), ("ewe".to_owned(), 1)];
        let p = probe(&text, counts);
        assert_eq!(p.len(), 4);
        assert!(!p.contains(&"rew".to_owned()));
    }
}
