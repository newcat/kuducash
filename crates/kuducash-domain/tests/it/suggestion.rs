//! FEAT-IMPORT-RULES section 3: the nearest-neighbour vote and its confidence.

use jiff::Timestamp;
use jiff::civil::Date;
use kuducash_domain::fraction::Fraction;
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_domain::suggestion::{Neighbour, SuggestionLevel, suggest};
use uuid::Uuid;

fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}
fn groceries() -> AccountId {
    account(1)
}
fn household() -> AccountId {
    account(2)
}
fn shopping() -> AccountId {
    account(3)
}
fn travel() -> AccountId {
    account(4)
}
fn f(num: u128, den: u128) -> Fraction {
    Fraction::new(num, den).unwrap()
}

/// A neighbour posted on day `day` of January 2025, entered `entered` seconds after the epoch.
fn nb(sim: Fraction, day: i8, entered: i64, id: u128, category: AccountId) -> Neighbour {
    Neighbour {
        similarity: sim,
        post_date: Date::constant(2025, 1, day),
        entered_at: Timestamp::from_second(entered).unwrap(),
        transaction: TransactionId::from_uuid(Uuid::from_u128(id)),
        category,
    }
}

/// `n` identical texts (similarity 1) for `category`, on days 1..=n.
fn same(n: u128, category: AccountId) -> Vec<Neighbour> {
    (1..=n)
        .map(|i| nb(Fraction::ONE, i as i8, 0, i, category))
        .collect()
}

fn all(_: AccountId) -> bool {
    true
}

#[test]
fn feat_import_rules_3_5_ten_identical_give_10_of_11() {
    let s = suggest(same(10, groceries()), all).unwrap();
    assert_eq!(s.category, groceries());
    assert_eq!(s.confidence, f(10, 11));
    assert_eq!(s.level, SuggestionLevel::Confident);
}

#[test]
fn feat_import_rules_3_5_three_identical_give_3_of_4_to_check() {
    let s = suggest(same(3, groceries()), all).unwrap();
    assert_eq!(s.confidence, f(3, 4));
    assert_eq!(s.level, SuggestionLevel::Check);
}

#[test]
fn feat_import_rules_ac6_six_to_four_gives_6_of_11() {
    let mut v: Vec<Neighbour> = (1..=6)
        .map(|i| nb(Fraction::ONE, i as i8, 0, i, groceries()))
        .collect();
    v.extend((7..=10).map(|i| nb(Fraction::ONE, i as i8, 0, i, household())));
    let s = suggest(v, all).unwrap();
    assert_eq!(s.category, groceries());
    assert_eq!(s.confidence, f(6, 11));
    assert_eq!(s.level, SuggestionLevel::Check);
}

#[test]
fn feat_import_rules_ac6_a_tie_goes_to_the_highest_ranked_neighbour() {
    // 5 Groceries (days 1-5), 5 Household (days 6-10): the newest post date is Household.
    let mut v = same(5, groceries());
    v.extend((6..=10).map(|i| nb(Fraction::ONE, i as i8, 0, i, household())));
    let s = suggest(v, all).unwrap();
    assert_eq!(s.category, household());
    assert_eq!(s.confidence, f(5, 11));
}

#[test]
fn feat_import_rules_ac6_a_tie_ignores_categories_that_are_not_offered() {
    // Shopping (not offered) ranks first on day 20. Groceries (days 10, 8, 6, 4) and
    // Household (days 9, 7, 5, 3) tie at weight 4; Groceries' best neighbour ranks higher.
    let mut v = vec![nb(Fraction::ONE, 20, 0, 20, shopping())];
    v.extend([10, 8, 6, 4].map(|d| nb(Fraction::ONE, d, 0, d as u128, groceries())));
    v.extend([9, 7, 5, 3].map(|d| nb(Fraction::ONE, d, 0, d as u128, household())));
    let s = suggest(v, |a| a != shopping()).unwrap();
    assert_eq!(s.category, groceries());
    // total weight 9 (Shopping counts): 4 / (9 + 1) = 2/5
    assert_eq!(s.confidence, f(2, 5));
    assert_eq!(s.level, SuggestionLevel::Check);
}

#[test]
fn feat_import_rules_ac4_ten_at_11_of_26_give_about_0_81() {
    let v: Vec<_> = (1..=10)
        .map(|i| nb(f(11, 26), i as i8, 0, i, groceries()))
        .collect();
    let s = suggest(v, all).unwrap();
    // weight 110/26 = 55/13; (55/13) / (55/13 + 1) = 110/136 = 55/68
    assert_eq!(s.confidence, f(110, 136));
    assert_eq!(s.level, SuggestionLevel::Check);
}

#[test]
fn feat_import_rules_ac5_one_at_5_of_16_gives_none() {
    // 0.3125 / 1.3125 = 5/21 < 0.4
    assert_eq!(suggest(vec![nb(f(5, 16), 1, 0, 1, groceries())], all), None);
}

#[test]
fn feat_import_rules_3_5_no_neighbours_give_no_suggestion() {
    assert_eq!(suggest(Vec::new(), all), None);
}

#[test]
fn feat_import_rules_3_1_neighbours_below_3_of_10_are_not_neighbours() {
    let v: Vec<_> = (1..=10)
        .map(|i| nb(f(2, 19), i as i8, 0, i, groceries()))
        .collect();
    assert_eq!(suggest(v, all), None);
}

#[test]
fn feat_import_rules_3_1_exactly_3_of_10_is_a_neighbour() {
    // Four at 3/10: weight 6/5, confidence (6/5) / (11/5) = 6/11 (Check).
    let v: Vec<_> = (1..=4)
        .map(|i| nb(f(3, 10), i as i8, 0, i, groceries()))
        .collect();
    let s = suggest(v, all).unwrap();
    assert_eq!(s.confidence, f(6, 11));
}

#[test]
fn feat_import_rules_ac10_unoffered_categories_count_in_the_total() {
    // 8 older Shopping (not offered), 2 newest Household: Household 2/(10+1) < 0.4.
    let mut v: Vec<_> = (1..=8)
        .map(|i| nb(Fraction::ONE, i as i8, 0, i, shopping()))
        .collect();
    v.extend((9..=10).map(|i| nb(Fraction::ONE, i as i8, 0, i, household())));
    assert_eq!(suggest(v, |a| a != shopping()), None);
}

#[test]
fn feat_import_rules_3_3_no_offered_category_gives_none() {
    assert_eq!(suggest(same(10, shopping()), |_| false), None);
}

#[test]
fn feat_import_rules_3_1_only_the_ten_best_vote_and_newer_wins_on_equal_similarity() {
    // 12 identical texts: the two oldest (days 1, 2) are Household; they don't vote.
    let mut v: Vec<_> = (1..=2)
        .map(|i| nb(Fraction::ONE, i as i8, 0, i, household()))
        .collect();
    v.extend((3..=12).map(|i| nb(Fraction::ONE, i as i8, 0, i, groceries())));
    let s = suggest(v, all).unwrap();
    assert_eq!(s.category, groceries());
    assert_eq!(s.confidence, f(10, 11));
}

#[test]
fn feat_import_rules_3_1_higher_similarity_beats_a_newer_date() {
    // 10 identical old Groceries and a newer Household at 9/10: Household is the 11th.
    let mut v = same(10, groceries());
    v.push(nb(f(9, 10), 20, 0, 99, household()));
    let s = suggest(v, all).unwrap();
    assert_eq!(s.category, groceries());
    assert_eq!(s.confidence, f(10, 11));
}

#[test]
fn feat_import_rules_3_1_equal_dates_the_later_entered_at_wins() {
    // 11 identical on the same day: the one entered first (Household) is the 11th.
    let mut v: Vec<_> = (1..=10)
        .map(|i| nb(Fraction::ONE, 5, 100 + i as i64, i, groceries()))
        .collect();
    v.push(nb(Fraction::ONE, 5, 50, 99, household()));
    assert_eq!(suggest(v, all).unwrap().confidence, f(10, 11));
}

#[test]
fn feat_import_rules_3_1_equal_dates_and_entered_at_the_higher_id_wins() {
    // 11 identical, same day and entry time: the lowest id (Household) is the 11th.
    let mut v: Vec<_> = (2..=11)
        .map(|i| nb(Fraction::ONE, 5, 0, i, groceries()))
        .collect();
    v.push(nb(Fraction::ONE, 5, 0, 1, household()));
    let s = suggest(v, all).unwrap();
    assert_eq!(s.category, groceries());
    assert_eq!(s.confidence, f(10, 11));
}

#[test]
fn feat_import_rules_3_6_exactly_85_of_100_is_confident() {
    // Ten at 17/30: weight 17/3, confidence (17/3) / (20/3) = 17/20.
    let v: Vec<_> = (1..=10)
        .map(|i| nb(f(17, 30), i as i8, 0, i, groceries()))
        .collect();
    let s = suggest(v, all).unwrap();
    assert_eq!(s.confidence, f(17, 20));
    assert_eq!(s.level, SuggestionLevel::Confident);
}

#[test]
fn feat_import_rules_3_6_just_below_85_of_100_is_check() {
    // Ten at 8/15: weight 16/3, confidence 16/19 < 17/20.
    let v: Vec<_> = (1..=10)
        .map(|i| nb(f(8, 15), i as i8, 0, i, groceries()))
        .collect();
    let s = suggest(v, all).unwrap();
    assert_eq!(s.confidence, f(16, 19));
    assert_eq!(s.level, SuggestionLevel::Check);
}

#[test]
fn feat_import_rules_3_6_exactly_40_of_100_is_check() {
    // Two at 1/3: weight 2/3, confidence (2/3) / (5/3) = 2/5.
    let v: Vec<_> = (1..=2)
        .map(|i| nb(f(1, 3), i as i8, 0, i, groceries()))
        .collect();
    // 1/3 is above 3/10, so both are neighbours.
    let s = suggest(v, all).unwrap();
    assert_eq!(s.confidence, f(2, 5));
    assert_eq!(s.level, SuggestionLevel::Check);
}

#[test]
fn feat_import_rules_3_6_just_below_40_of_100_is_none() {
    // Two at 3/10: weight 3/5, confidence (3/5) / (8/5) = 3/8 < 2/5.
    let v: Vec<_> = (1..=2)
        .map(|i| nb(f(3, 10), i as i8, 0, i, groceries()))
        .collect();
    assert_eq!(suggest(v, all), None);
}

#[test]
fn overflowing_arithmetic_gives_no_suggestion() {
    // Two similarities just below 1 with coprime denominators near 2^100: their sum has a
    // denominator near 2^200, which doesn't fit.
    let d1 = (1u128 << 100) + 1;
    let d2 = (1u128 << 100) + 3;
    let v = vec![
        nb(f(d1 - 1, d1), 1, 0, 1, groceries()),
        nb(f(d2 - 1, d2), 2, 0, 2, groceries()),
    ];
    assert_eq!(suggest(v, all), None);
}

#[test]
fn the_debug_output_shows_only_the_level() {
    let s = suggest(same(10, groceries()), all).unwrap();
    assert_eq!(format!("{s:?}"), "CategorySuggestion { level: Confident }");
}

#[test]
fn neighbours_debug_hides_everything() {
    let n = nb(Fraction::ONE, 1, 0, 1, travel());
    assert_eq!(format!("{n:?}"), "Neighbour { .. }");
}
