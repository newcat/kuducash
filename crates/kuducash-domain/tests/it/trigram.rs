use kuducash_domain::fraction::Fraction;
use kuducash_domain::search::{SuggestionText, index_words, similarity, word_trigrams};
use proptest::prelude::*;

fn sim(a: &str, b: &str) -> Fraction {
    similarity(&SuggestionText::new(&[a]), &SuggestionText::new(&[b]))
}

#[test]
fn feat_import_rules_section_2_table() {
    assert_eq!(
        sim("REWE Markt 4711 Berlin", "REWE MARKT 0815 BERLIN"),
        Fraction::ONE
    );
    assert_eq!(
        sim("REWE MARKT", "REWE Markt GmbH"),
        Fraction::new(11, 16).unwrap()
    );
    assert_eq!(
        sim("REWE Markt Berlin", "REWE Markt Hamburg"),
        Fraction::new(11, 26).unwrap()
    );
    assert_eq!(
        sim("REWE Markt", "REWE City"),
        Fraction::new(5, 16).unwrap()
    );
    assert_eq!(
        sim("REWE Markt", "REEW City"),
        Fraction::new(2, 19).unwrap()
    );
    assert_eq!(sim("REWE Markt", "ARAL Tankstelle"), Fraction::ZERO);
}

#[test]
fn rewe_has_the_five_padded_trigrams() {
    let t = SuggestionText::new(&["rewe"]);
    assert_eq!(
        t.trigrams.iter().cloned().collect::<Vec<_>>(),
        ["  r", " re", "ewe", "rew", "we "]
    );
}

#[test]
fn feat_import_rules_ac13_text_without_letters_is_empty() {
    assert!(SuggestionText::new(&["4711 / 0815", ""]).is_empty());
    assert_eq!(sim("4711", "4711"), Fraction::ZERO);
}

#[test]
fn feat_import_rules_ac16_parts_are_joined() {
    assert_eq!(
        SuggestionText::new(&["REWE Markt", "REWE SAGT DANKE 4711"]),
        SuggestionText::new(&["rewe markt rewe sagt danke"])
    );
}

#[test]
fn suggestion_text_debug_does_not_reveal_text() {
    let shown = format!("{:?}", SuggestionText::new(&["Secret Shop"]));
    assert!(!shown.contains("sec") && !shown.contains("Sec"));
}

#[test]
fn index_words_keep_digits_and_letter_runs_add_trigrams() {
    assert_eq!(index_words("REWE-Markt 4711"), ["rewe", "markt", "4711"]);
    assert!(word_trigrams("rewe4711").contains("we "));
    assert!(!word_trigrams("rewe").contains("e4 "));
}

#[test]
fn fraction_compares_exactly_at_the_threshold() {
    assert!(Fraction::new(85, 100).unwrap() >= Fraction::new(17, 20).unwrap());
    assert!(Fraction::new(84_999, 100_000).unwrap() < Fraction::new(85, 100).unwrap());
}

#[test]
fn fraction_is_reduced_and_rejects_zero_denominator() {
    assert!(Fraction::new(1, 0).is_none());
    assert_eq!(Fraction::new(6, 8), Fraction::new(3, 4));
    assert_eq!(format!("{:?}", Fraction::new(6, 8).unwrap()), "3/4");
    assert_eq!(Fraction::new(0, 5), Some(Fraction::ZERO));
}

#[test]
fn fraction_arithmetic_is_exact_and_checked() {
    let a = Fraction::new(1, 3).unwrap();
    let b = Fraction::new(1, 6).unwrap();
    assert_eq!(a.checked_add(b), Fraction::new(1, 2));
    assert_eq!(a.checked_div(b), Fraction::new(2, 1));
    assert_eq!(a.checked_div(Fraction::ZERO), None);
    let big = Fraction::new(u128::MAX, 1).unwrap();
    assert_eq!(big.checked_add(Fraction::ONE), None);
}

#[test]
fn fraction_orders_exactly_when_cross_multiplication_overflows() {
    let a = Fraction::new(u128::MAX - 1, u128::MAX).unwrap();
    let b = Fraction::new(u128::MAX - 2, u128::MAX - 1).unwrap();
    assert!(a > b);
    assert!(b < a);
    assert_eq!(a.cmp(&a), std::cmp::Ordering::Equal);
    assert!(Fraction::new(u128::MAX - 1, 3).unwrap() < Fraction::new(u128::MAX / 3, 1).unwrap());
    assert_eq!(Fraction::new(u128::MAX, 3), Fraction::new(u128::MAX / 3, 1));
}

proptest! {
    #[test]
    fn similarity_is_symmetric_and_within_0_and_1(a in "[a-zA-Zäöü0-9 ]{0,40}", b in "[a-zA-Zäöü0-9 ]{0,40}") {
        let s = sim(&a, &b);
        prop_assert_eq!(s, sim(&b, &a));
        prop_assert!(s <= Fraction::ONE);
    }

    #[test]
    fn fraction_order_matches_cross_multiplication(a in 0u128..1000, b in 1u128..1000, c in 0u128..1000, d in 1u128..1000) {
        let x = Fraction::new(a, b).unwrap();
        let y = Fraction::new(c, d).unwrap();
        prop_assert_eq!(x.cmp(&y), (a * d).cmp(&(c * b)));
    }
}
