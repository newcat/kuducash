//! Matching statement lines to existing splits (FEAT-IMPORT-BANK 6).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Range;

use jiff::Timestamp;
use jiff::civil::Date;
use kuducash_domain::ids::{SplitId, TransactionId};
use kuducash_domain::text::search_key;
use rust_decimal::Decimal;

use super::MATCH_WINDOW_DAYS;
use super::candidate::{ImportCandidate, LineId};

/// The shortest word, in letters, that counts as a shared description word (6.3).
const MIN_WORD_LETTERS: usize = 3;

/// A split of the target account a line may match, with what matching looks at.
#[derive(Clone, PartialEq, Eq)]
pub struct ExistingSplit {
    pub split: SplitId,
    pub txn: TransactionId,
    pub post_date: Date,
    pub entered_at: Timestamp,
    pub amount: Decimal,
    pub description: String,
    pub number: Option<String>,
    pub bank_ref: Option<String>,
    pub voided: bool,
    pub reconciled: bool,
}

impl fmt::Debug for ExistingSplit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExistingSplit")
            .field("split", &self.split)
            .field("txn", &self.txn)
            .finish_non_exhaustive()
    }
}

/// What a line is compared on (6.3), in the order of [`Comparison::verdicts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Criterion {
    Amount,
    Date,
    Description,
    Number,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Matches,
    DoesNotMatch,
    /// One side can't provide it; it is listed but doesn't count.
    NotAvailable,
}

/// "{matching} of {available}".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    pub matching: u8,
    pub available: u8,
}

impl Score {
    /// Orders scores, better last (6.4): by the share of matching criteria, compared
    /// exactly (no division), then by the number of matching criteria.
    fn cmp_best(self, other: Score) -> Ordering {
        (u16::from(self.matching) * u16::from(other.available))
            .cmp(&(u16::from(other.matching) * u16::from(self.available)))
            .then(self.matching.cmp(&other.matching))
    }
}

/// One line compared with one existing split.
#[derive(Clone, PartialEq, Eq)]
pub struct Comparison {
    pub split: SplitId,
    pub score: Score,
    /// Amount, date, description, number.
    pub verdicts: [Verdict; 4],
    /// The line's date minus the split's: negative when the file is earlier.
    pub days_apart: i32,
    /// The shared description word as character ranges in the file's text and in
    /// KuduCash's, for highlighting.
    pub shared: Option<(Range<usize>, Range<usize>)>,
}

impl fmt::Debug for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Comparison")
            .field("split", &self.split)
            .field("score", &self.score)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchStatus {
    New,
    Match,
    AlreadyImported,
    /// The same bank reference as an earlier line of the file.
    DuplicateRef {
        first: LineId,
    },
    Problem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineMatch {
    pub status: MatchStatus,
    pub proposed: Option<SplitId>,
    /// Every candidate split, best first.
    pub ranked: Vec<Comparison>,
}

/// A text as its search key, with where each key character came from.
struct Keyed {
    key: Vec<char>,
    /// The index in the original text of the character each key character came from.
    origin: Vec<usize>,
    /// Whether an original character vanishes from the key (combining marks).
    vanishes: Vec<bool>,
}

impl Keyed {
    fn new(text: &str) -> Keyed {
        let mut k = Keyed {
            key: Vec::new(),
            origin: Vec::new(),
            vanishes: Vec::new(),
        };
        for (i, c) in text.chars().enumerate() {
            let mut any = false;
            for part in search_key(&c.to_string()).chars() {
                k.key.push(part);
                k.origin.push(i);
                any = true;
            }
            k.vanishes.push(!any);
        }
        k
    }

    /// The words: runs of letters. Digits and punctuation separate them.
    fn words(&self) -> Vec<Range<usize>> {
        let mut words = Vec::new();
        let mut start = None;
        for (i, c) in self.key.iter().enumerate() {
            match (c.is_alphabetic(), start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    words.push(s..i);
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(s) = start {
            words.push(s..self.key.len());
        }
        words
    }

    /// The original character range of the key characters `range`.
    fn original(&self, range: Range<usize>) -> Range<usize> {
        let start = self.origin[range.start];
        let mut end = self.origin[range.end - 1] + 1;
        while end < self.vanishes.len() && self.vanishes[end] {
            end += 1;
        }
        start..end
    }
}

type Shared = Option<(Range<usize>, Range<usize>)>;

/// The description criterion (6.3): a shared word of at least 3 letters, or one key
/// containing the other. `None` when either text is empty.
fn description_verdict(file: &str, ours: &str) -> (Verdict, Shared) {
    let (a, b) = (Keyed::new(file), Keyed::new(ours));
    if a.key.is_empty() || b.key.is_empty() {
        return (Verdict::NotAvailable, None);
    }
    let b_words = b.words();
    for wa in a.words() {
        if wa.len() < MIN_WORD_LETTERS {
            continue;
        }
        if let Some(wb) = b_words
            .iter()
            .find(|wb| b.key[(*wb).clone()] == a.key[wa.clone()])
        {
            return (
                Verdict::Matches,
                Some((a.original(wa), b.original(wb.clone()))),
            );
        }
    }
    let contains =
        |long: &[char], short: &[char]| long.windows(short.len()).position(|w| w == short);
    if let Some(at) = contains(&b.key, &a.key) {
        let inside = b.original(at..at + a.key.len());
        return (Verdict::Matches, Some((a.original(0..a.key.len()), inside)));
    }
    if let Some(at) = contains(&a.key, &b.key) {
        let inside = a.original(at..at + b.key.len());
        return (Verdict::Matches, Some((inside, b.original(0..b.key.len()))));
    }
    (Verdict::DoesNotMatch, None)
}

/// Compares a line with an existing split on the four criteria.
#[must_use]
pub fn compare(line: &ImportCandidate, s: &ExistingSplit) -> Comparison {
    match line.dated() {
        Some((date, amount)) => compare_at(line, date, amount, s),
        // A line without a date or amount matches nothing.
        None => Comparison {
            split: s.split,
            score: Score {
                matching: 0,
                available: 4,
            },
            verdicts: [Verdict::DoesNotMatch; 4],
            days_apart: i32::MAX,
            shared: None,
        },
    }
}

fn compare_at(
    line: &ImportCandidate,
    line_date: Date,
    line_amount: Decimal,
    s: &ExistingSplit,
) -> Comparison {
    let days_apart = (line_date - s.post_date).get_days();
    let amount = if line_amount == s.amount {
        Verdict::Matches
    } else {
        Verdict::DoesNotMatch
    };
    let date = if days_apart == 0 {
        Verdict::Matches
    } else {
        Verdict::DoesNotMatch
    };
    let (description, shared) = description_verdict(&line.description, &s.description);
    let number = match (&line.number, &s.number) {
        (Some(a), Some(b)) if a.trim() == b.trim() => Verdict::Matches,
        (Some(_), Some(_)) => Verdict::DoesNotMatch,
        _ => Verdict::NotAvailable,
    };
    let verdicts = [amount, date, description, number];
    let count = |f: fn(&Verdict) -> bool| {
        u8::try_from(verdicts.iter().filter(|v| f(v)).count()).unwrap_or(4)
    };
    Comparison {
        split: s.split,
        score: Score {
            matching: count(|v| *v == Verdict::Matches),
            available: count(|v| *v != Verdict::NotAvailable),
        },
        verdicts,
        days_apart,
        shared,
    }
}

/// Matches every line, indexed like `lines` (6.1–6.5). `refs_in_book` are the bank
/// references already in the account; `ignore` are splits that must not be proposed
/// (the ones this review created).
///
/// With `csv_range`, the first and last date of a CSV file's lines, a split whose
/// reference starts with `csv:` is a candidate too, if it lies within that range and its
/// reference is not one this file's lines bring (FEAT-IMPORT-CSV 6.4): a line whose text
/// the bank changed gets a new derived reference, but a line of an overlapping export
/// that is simply the same again has the same one.
#[must_use]
pub fn match_lines(
    lines: &[ImportCandidate],
    refs_in_book: &HashSet<String>,
    existing: &[ExistingSplit],
    ignore: &HashSet<SplitId>,
    csv_range: Option<(Date, Date)>,
) -> Vec<LineMatch> {
    let file_refs: HashSet<&str> = lines.iter().filter_map(|l| l.bank_ref.as_deref()).collect();
    let csv_candidate = |s: &ExistingSplit| {
        csv_range.is_some_and(|(first, last)| {
            s.bank_ref
                .as_deref()
                .is_some_and(|r| r.starts_with("csv:") && !file_refs.contains(r))
                && (first..=last).contains(&s.post_date)
        })
    };
    let mut out: Vec<LineMatch> = lines
        .iter()
        .map(|_| LineMatch {
            status: MatchStatus::New,
            proposed: None,
            ranked: Vec::new(),
        })
        .collect();
    let mut first_seen: HashMap<&str, LineId> = HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        let (false, Some((line_date, line_amount))) = (line.problem.is_some(), line.dated()) else {
            out[i].status = MatchStatus::Problem;
            continue;
        };
        if let Some(r) = line.bank_ref.as_deref() {
            if refs_in_book.contains(r) {
                out[i].status = MatchStatus::AlreadyImported;
                continue;
            }
            if let Some(&first) = first_seen.get(r) {
                out[i].status = MatchStatus::DuplicateRef { first };
                continue;
            }
            first_seen.insert(r, line.id);
        }
        let mut candidates: Vec<(Comparison, &ExistingSplit)> = existing
            .iter()
            .filter(|s| {
                s.amount == line_amount
                    && !s.voided
                    && (s.bank_ref.is_none() || csv_candidate(s))
                    && !ignore.contains(&s.split)
                    && (line_date - s.post_date).get_days().abs() <= MATCH_WINDOW_DAYS
            })
            .map(|s| (compare_at(line, line_date, line_amount, s), s))
            .collect();
        candidates.sort_by(|(a, sa), (b, sb)| {
            b.score
                .cmp_best(a.score)
                .then(a.days_apart.abs().cmp(&b.days_apart.abs()))
                .then((sa.post_date, sa.entered_at, sa.txn).cmp(&(
                    sb.post_date,
                    sb.entered_at,
                    sb.txn,
                )))
        });
        out[i].ranked = candidates.into_iter().map(|(c, _)| c).collect();
    }

    // One to one: the lines with the best scores choose first.
    let mut order: Vec<usize> = (0..lines.len())
        .filter(|&i| !out[i].ranked.is_empty())
        .collect();
    order.sort_by(|&x, &y| {
        let (a, b) = (&out[x].ranked[0], &out[y].ranked[0]);
        b.score
            .cmp_best(a.score)
            .then(a.days_apart.abs().cmp(&b.days_apart.abs()))
            .then(x.cmp(&y))
    });
    let mut taken: HashSet<SplitId> = HashSet::new();
    for i in order {
        if let Some(best) = out[i].ranked.iter().find(|c| !taken.contains(&c.split)) {
            let split = best.split;
            taken.insert(split);
            out[i].proposed = Some(split);
            out[i].status = MatchStatus::Match;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    fn line(id: u32, d: Date, amount: Decimal, description: &str) -> ImportCandidate {
        ImportCandidate {
            id: LineId(id),
            date: Some(d),
            amount: Some(amount),
            description: description.into(),
            payment_text: String::new(),
            number: None,
            bank_ref: None,
            notes: None,
            problem: None,
        }
    }

    fn split(n: u128, d: Date, amount: Decimal, description: &str) -> ExistingSplit {
        ExistingSplit {
            split: SplitId::from_uuid(Uuid::from_u128(n)),
            txn: TransactionId::from_uuid(Uuid::from_u128(1000 + n)),
            post_date: d,
            entered_at: Timestamp::from_second(i64::try_from(n).unwrap()).unwrap(),
            amount,
            description: description.into(),
            number: None,
            bank_ref: None,
            voided: false,
            reconciled: false,
        }
    }

    fn sid(n: u128) -> SplitId {
        SplitId::from_uuid(Uuid::from_u128(n))
    }

    fn run(lines: &[ImportCandidate], existing: &[ExistingSplit]) -> Vec<LineMatch> {
        match_lines(lines, &HashSet::new(), existing, &HashSet::new(), None)
    }

    #[test]
    fn feat_import_bank_ac15_three_of_four_with_details() {
        let mut l = line(0, date(2026, 11, 3), dec!(-42.50), "REWE SAGT DANKE 4711");
        l.number = Some("1043".into());
        let mut s = split(1, date(2026, 11, 5), dec!(-42.50), "REWE Markt");
        s.number = Some("1043".into());
        let c = compare(&l, &s);
        assert_eq!(
            c.score,
            Score {
                matching: 3,
                available: 4
            }
        );
        assert_eq!(c.verdicts[1], Verdict::DoesNotMatch);
        assert_eq!(c.days_apart, -2);
        assert_eq!(c.shared, Some((0..4, 0..4)));

        l.number = None;
        let c = compare(&l, &s);
        assert_eq!(
            c.score,
            Score {
                matching: 2,
                available: 3
            }
        );
        assert_eq!(c.verdicts[3], Verdict::NotAvailable);
    }

    #[test]
    fn scores_compare_by_share_then_by_matching_criteria() {
        let two_of_two = Score {
            matching: 2,
            available: 2,
        };
        let three_of_four = Score {
            matching: 3,
            available: 4,
        };
        let three_of_three = Score {
            matching: 3,
            available: 3,
        };
        assert_eq!(two_of_two.cmp_best(three_of_four), Ordering::Greater);
        // The same share: more matching criteria are better.
        assert_eq!(three_of_three.cmp_best(two_of_two), Ordering::Greater);
        assert_eq!(two_of_two.cmp_best(two_of_two), Ordering::Equal);
    }

    #[test]
    fn same_share_more_criteria_is_proposed() {
        // "2 of 2": no description in KuduCash, same date. "3 of 3": description too, same date.
        let l = line(0, date(2026, 11, 3), dec!(-5.00), "Shop");
        let existing = [
            split(1, date(2026, 11, 3), dec!(-5.00), ""),
            split(2, date(2026, 11, 3), dec!(-5.00), "Shop"),
        ];
        assert_eq!(run(&[l], &existing)[0].proposed, Some(sid(2)));
    }

    #[test]
    fn different_numbers_do_not_match() {
        let mut l = line(0, date(2026, 11, 3), dec!(-1.00), "A");
        l.number = Some("1043".into());
        let mut s = split(1, date(2026, 11, 3), dec!(-1.00), "A");
        s.number = Some("1044".into());
        assert_eq!(compare(&l, &s).verdicts[3], Verdict::DoesNotMatch);
    }

    #[test]
    fn feat_import_bank_ac16_not_candidates() {
        let l = line(0, date(2026, 11, 10), dec!(-42.50), "REWE");
        let mut voided = split(3, date(2026, 11, 10), dec!(-42.50), "REWE");
        voided.voided = true;
        let mut referenced = split(4, date(2026, 11, 10), dec!(-42.50), "REWE");
        referenced.bank_ref = Some("F-1".into());
        for s in [
            split(1, date(2026, 11, 2), dec!(-42.50), "REWE"), // 8 days apart
            split(2, date(2026, 11, 10), dec!(-42.51), "REWE"), // other amount
            voided,
            referenced,
        ] {
            let m = run(std::slice::from_ref(&l), &[s]);
            assert_eq!(m[0].status, MatchStatus::New);
            assert_eq!(m[0].proposed, None);
        }
        // Seven days apart still counts.
        let m = run(&[l], &[split(1, date(2026, 11, 3), dec!(-42.50), "REWE")]);
        assert_eq!(m[0].status, MatchStatus::Match);
    }

    #[test]
    fn feat_import_bank_ac17_closer_date_wins_and_lines_get_their_own_dates() {
        let l = line(0, date(2026, 11, 3), dec!(-5.00), "Shop");
        let existing = [
            split(1, date(2026, 11, 1), dec!(-5.00), "Shop"),
            split(2, date(2026, 11, 4), dec!(-5.00), "Shop"),
        ];
        let m = run(&[l], &existing);
        assert_eq!(m[0].proposed, Some(sid(2)));
        assert_eq!(m[0].ranked.len(), 2);

        let lines = [
            line(0, date(2026, 11, 1), dec!(-5.00), "Shop"),
            line(1, date(2026, 11, 4), dec!(-5.00), "Shop"),
        ];
        let m = run(&lines, &existing);
        assert_eq!(m[0].proposed, Some(sid(1)));
        assert_eq!(m[1].proposed, Some(sid(2)));
    }

    #[test]
    fn feat_import_bank_ac14_references_already_in_the_book() {
        let mut l = line(0, date(2026, 11, 3), dec!(-1.00), "A");
        l.bank_ref = Some("F-1".into());
        let refs: HashSet<String> = ["F-1".to_owned()].into();
        let m = match_lines(&[l], &refs, &[], &HashSet::new(), None);
        assert_eq!(m[0].status, MatchStatus::AlreadyImported);
        assert!(m[0].ranked.is_empty());
    }

    #[test]
    fn feat_import_bank_ac27_duplicate_reference_in_the_file() {
        let mut a = line(0, date(2026, 11, 3), dec!(-1.00), "A");
        a.bank_ref = Some("F-1".into());
        let mut b = line(1, date(2026, 11, 4), dec!(-1.00), "B");
        b.bank_ref = Some("F-1".into());
        let m = run(&[a, b], &[]);
        assert_eq!(m[0].status, MatchStatus::New);
        assert_eq!(m[1].status, MatchStatus::DuplicateRef { first: LineId(0) });
    }

    #[test]
    fn problems_stay_problems() {
        let mut l = line(0, date(2026, 11, 3), dec!(-1.00), "A");
        l.problem = Some(super::super::candidate::LineProblem::TooPrecise);
        let m = run(&[l], &[split(1, date(2026, 11, 3), dec!(-1.00), "A")]);
        assert_eq!(m[0].status, MatchStatus::Problem);
        assert_eq!(m[0].proposed, None);
    }

    #[test]
    fn feat_import_bank_ac22_a_transfer_split_matches() {
        let l = line(0, date(2026, 11, 3), dec!(500.00), "Transfer from Checking");
        let m = run(
            &[l],
            &[split(9, date(2026, 11, 5), dec!(500.00), "To savings")],
        );
        assert_eq!(m[0].status, MatchStatus::Match);
        assert_eq!(m[0].proposed, Some(sid(9)));
    }

    #[test]
    fn description_ignores_case_accents_digits() {
        let s = split(1, date(2026, 11, 3), dec!(-1.00), "CAFE");
        let l = line(0, date(2026, 11, 3), dec!(-1.00), "Café 12");
        assert_eq!(compare(&l, &s).verdicts[2], Verdict::Matches);
        // No word of 3 letters, but one text contains the other.
        let ab = split(2, date(2026, 11, 3), dec!(-1.00), "AB");
        let l = line(0, date(2026, 11, 3), dec!(-1.00), "ab");
        assert_eq!(compare(&l, &ab).verdicts[2], Verdict::Matches);
        // Digits and punctuation separate words.
        let other = split(3, date(2026, 11, 3), dec!(-1.00), "Bakery");
        let l = line(0, date(2026, 11, 3), dec!(-1.00), "REWE 4711 Markt");
        assert_eq!(compare(&l, &other).verdicts[2], Verdict::DoesNotMatch);
        let rewe = split(4, date(2026, 11, 3), dec!(-1.00), "rewe-markt");
        assert_eq!(compare(&l, &rewe).verdicts[2], Verdict::Matches);
    }

    #[test]
    fn an_empty_description_is_not_available() {
        let s = split(1, date(2026, 11, 3), dec!(-1.00), "");
        let l = line(0, date(2026, 11, 3), dec!(-1.00), "REWE");
        let c = compare(&l, &s);
        assert_eq!(c.verdicts[2], Verdict::NotAvailable);
        assert_eq!(
            c.score,
            Score {
                matching: 2,
                available: 2
            }
        );
    }

    #[test]
    fn highlight_ranges_follow_the_original_text() {
        let l = line(0, date(2026, 11, 3), dec!(-1.00), "Zahlung Café Müller 12");
        let s = split(1, date(2026, 11, 3), dec!(-1.00), "CAFÉ-Bar");
        let c = compare(&l, &s);
        let (file, ours) = c.shared.unwrap();
        assert_eq!(
            l.description
                .chars()
                .skip(file.start)
                .take(file.len())
                .collect::<String>(),
            "Café"
        );
        assert_eq!(
            s.description
                .chars()
                .skip(ours.start)
                .take(ours.len())
                .collect::<String>(),
            "CAFÉ"
        );
    }

    #[test]
    fn feat_import_bank_ignored_splits_are_never_proposed() {
        let l = line(0, date(2026, 11, 3), dec!(-5.00), "Shop");
        let existing = [split(1, date(2026, 11, 3), dec!(-5.00), "Shop")];
        let ignore: HashSet<SplitId> = [sid(1)].into();
        let m = match_lines(&[l], &HashSet::new(), &existing, &ignore, None);
        assert_eq!(m[0].status, MatchStatus::New);
        assert!(m[0].ranked.is_empty());
    }
}
