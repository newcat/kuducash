//! Largest-first ranking, folding into "Other" and whole-percent shares
//! (FEAT-REPORTS-BASIC, decisions 6 and 11).

use rust_decimal::Decimal;

use crate::money::{RoundingRule, Scale, round};

/// Bars shown in "Where the money goes" before the rest folds into "Other".
pub const BAR_LIMIT: usize = 10;
/// Coloured categories in "Spending over time" before the rest folds into "Other".
pub const COLOURED_CATEGORIES: usize = 7;

/// The result of ranking: what is shown and what folds into "Other".
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ranked<K> {
    pub shown: Vec<K>,
    pub folded: Vec<K>,
}

/// Largest positive first, ties by `tie` key ascending; `limit` shown, the remaining
/// positives folded. Zero and negative totals are in neither list (decision 6).
#[must_use]
pub fn rank_positive<K: Clone, T: Ord>(items: &[(K, Decimal, T)], limit: usize) -> Ranked<K> {
    let mut positives: Vec<&(K, Decimal, T)> =
        items.iter().filter(|item| item.1 > Decimal::ZERO).collect();
    positives.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.cmp(&b.2)));
    let mut keys = positives.into_iter().map(|item| item.0.clone());
    let shown: Vec<K> = keys.by_ref().take(limit).collect();
    let folded: Vec<K> = keys.collect();
    Ranked { shown, folded }
}

/// A category's share of the level's net total.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Share {
    /// Whole percent, rounded half to even.
    Percent(Decimal),
    /// Non-zero, but rounds to 0 %: shown as `<1 %`.
    BelowOne { negative: bool },
}

/// `part` as a whole percent of `net_total` (half-even). `None` when the net total is
/// zero or negative, or the arithmetic would overflow.
#[must_use]
pub fn share(part: Decimal, net_total: Decimal) -> Option<Share> {
    if net_total <= Decimal::ZERO {
        return None;
    }
    let percent = part
        .checked_mul(Decimal::ONE_HUNDRED)?
        .checked_div(net_total)?;
    let rounded = round(percent, Scale::new(0).ok()?, RoundingRule::HalfEven);
    if rounded.is_zero() && !part.is_zero() {
        return Some(Share::BelowOne {
            negative: part.is_sign_negative(),
        });
    }
    Some(Share::Percent(rounded))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn d(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    fn items(totals: &[&str]) -> Vec<(usize, Decimal, usize)> {
        totals
            .iter()
            .enumerate()
            .map(|(i, t)| (i, d(t), i))
            .collect()
    }

    #[test]
    fn feat_reports_basic_ac7_ten_shown_four_folded() {
        let totals: Vec<String> = (1..=14).map(|n| format!("{n}.00")).collect();
        let refs: Vec<&str> = totals.iter().map(String::as_str).collect();
        let ranked = rank_positive(&items(&refs), BAR_LIMIT);
        assert_eq!(ranked.shown.len(), 10);
        assert_eq!(ranked.folded.len(), 4);
        assert_eq!(ranked.shown[0], 13);
        assert_eq!(ranked.shown[9], 4);
    }

    #[test]
    fn one_beyond_limit_is_still_folded() {
        let totals: Vec<String> = (1..=11).map(|n| format!("{n}.00")).collect();
        let refs: Vec<&str> = totals.iter().map(String::as_str).collect();
        let ranked = rank_positive(&items(&refs), BAR_LIMIT);
        assert_eq!((ranked.shown.len(), ranked.folded.len()), (10, 1));
    }

    #[test]
    fn feat_reports_basic_ac9_negative_total_is_neither_shown_nor_folded() {
        let ranked = rank_positive(&items(&["10.00", "-30.00"]), BAR_LIMIT);
        assert_eq!(ranked.shown, vec![0]);
        assert!(ranked.folded.is_empty());
    }

    #[test]
    fn zero_total_gets_no_bar_and_no_share_note() {
        let ranked = rank_positive(&items(&["0.00", "5.00"]), BAR_LIMIT);
        assert_eq!(ranked.shown, vec![1]);
        assert!(ranked.folded.is_empty());
        assert_eq!(share(d("0"), d("100")), Some(Share::Percent(Decimal::ZERO)));
    }

    #[test]
    fn ties_break_by_tie_key() {
        let list = vec![("b", d("5.00"), "b"), ("a", d("5.00"), "a")];
        let ranked = rank_positive(&list, 1);
        assert_eq!(ranked.shown, vec!["a"]);
        assert_eq!(ranked.folded, vec!["b"]);
    }

    #[test]
    fn share_rounds_half_even() {
        assert_eq!(share(d("125"), d("1000")), Some(Share::Percent(d("12"))));
        assert_eq!(share(d("135"), d("1000")), Some(Share::Percent(d("14"))));
        assert_eq!(
            share(d("4120.80"), d("31250.40")),
            Some(Share::Percent(d("13")))
        );
    }

    #[test]
    fn tiny_share_is_below_one() {
        assert_eq!(
            share(d("0.4"), d("100")),
            Some(Share::BelowOne { negative: false })
        );
        assert_eq!(
            share(d("-0.4"), d("100")),
            Some(Share::BelowOne { negative: true })
        );
    }

    #[test]
    fn share_is_none_for_non_positive_total() {
        assert_eq!(share(d("5"), d("0")), None);
        assert_eq!(share(d("5"), d("-10")), None);
    }

    proptest! {
        #[test]
        fn ranking_partitions_the_positives(
            cents in proptest::collection::vec(-5000i64..5000, 0..30),
            limit in 0usize..12,
        ) {
            let list: Vec<(usize, Decimal, usize)> = cents
                .iter()
                .enumerate()
                .map(|(i, c)| (i, Decimal::new(*c, 2), i))
                .collect();
            let ranked = rank_positive(&list, limit);
            let mut all: Vec<usize> = ranked.shown.iter().chain(&ranked.folded).copied().collect();
            all.sort_unstable();
            let expected: Vec<usize> =
                list.iter().filter(|x| x.1 > Decimal::ZERO).map(|x| x.0).collect();
            prop_assert_eq!(all, expected);
            prop_assert_eq!(ranked.shown.len(), limit.min(ranked.shown.len() + ranked.folded.len()));
            let total = |k: &usize| list[*k].1;
            for w in ranked.shown.windows(2) {
                prop_assert!(total(&w[0]) >= total(&w[1]));
            }
            if let (Some(min_shown), Some(max_folded)) = (
                ranked.shown.iter().map(total).min(),
                ranked.folded.iter().map(total).max(),
            ) {
                prop_assert!(min_shown >= max_folded);
            }
        }
    }
}
