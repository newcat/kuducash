//! FEAT-SEARCH text matching in the domain (AC1, AC2, AC21–AC24).

use kuducash_domain::search::{
    SearchFields, SearchTerm, TextQuery, TextSegment, close_limit, field_words, osa_distance,
};
use kuducash_domain::text::fold_with_map;
use rust_decimal_macros::dec;

fn fields(description: &str) -> SearchFields<'_> {
    SearchFields {
        description,
        number: None,
        notes: None,
        memos: vec![],
        account_keys: vec![],
        amounts: vec![],
    }
}

fn seg(text: &str, marked: bool) -> TextSegment {
    TextSegment {
        text: text.to_owned(),
        marked,
    }
}

#[test]
fn feat_search_ac21_words_phrases_and_open_quotes() {
    let berlin = SearchFields {
        amounts: vec![dec!(12.00)],
        ..fields("REWE 42 Berlin")
    };
    let markt = SearchFields {
        amounts: vec![dec!(42.00)],
        ..fields("REWE Markt")
    };
    let words = TextQuery::new(
        vec![
            SearchTerm::word("rewe"),
            SearchTerm::amount_word("42", dec!(42)),
        ],
        false,
    );
    assert!(words.matches(&berlin) && words.matches(&markt));
    let phrase = TextQuery::new(vec![SearchTerm::phrase("rewe 42")], false);
    assert!(phrase.matches(&berlin) && !phrase.matches(&markt));
    let both = TextQuery::new(
        vec![
            SearchTerm::phrase("rewe markt"),
            SearchTerm::amount_word("42", dec!(42)),
        ],
        false,
    );
    assert!(!both.matches(&berlin) && both.matches(&markt));
}

#[test]
fn feat_search_ac1_case_and_accents_fold_and_part_of_word_matches() {
    let q = |w| TextQuery::new(vec![SearchTerm::word(w)], false);
    assert!(q("möbel").matches(&fields("IKEA Möbel")));
    assert!(q("mobel").matches(&fields("IKEA Möbel")));
    assert!(q("arkt").matches(&fields("REWE Markt")));
}

#[test]
fn feat_search_ac2_amount_words_match_exactly() {
    let ikea = SearchFields {
        amounts: vec![dec!(210.00)],
        ..fields("IKEA Möbel")
    };
    let amount = |t, a| TextQuery::new(vec![SearchTerm::amount_word(t, a)], false);
    assert!(amount("210", dec!(210)).matches(&ikea));
    assert!(!amount("21", dec!(21)).matches(&ikea));
    let half = SearchFields {
        amounts: vec![dec!(42.50)],
        ..fields("x")
    };
    assert!(amount("42.5", dec!(42.5)).matches(&half));
    assert!(!amount("42", dec!(42)).matches(&half));
}

#[test]
fn feat_search_ac23_close_limits() {
    let close = |w| TextQuery::new(vec![SearchTerm::word(w)], true);
    assert!(close("stadwerk").matches(&fields("Stadtwerke Strom")));
    assert!(close("rewa").matches(&fields("REWE Markt")));
    assert!(close("reew").matches(&fields("REWE Markt")));
    assert!(!close("riwa").matches(&fields("REWE Markt")));
    assert!(!close("rwe").matches(&fields("REWE Markt")));
}

#[test]
fn feat_search_ac23_close_off_means_exact_only() {
    let q = TextQuery::new(vec![SearchTerm::word("reew")], false);
    assert!(!q.matches(&fields("REWE Markt")));
}

#[test]
fn feat_search_ac24_phrases_amounts_and_digits_never_match_closely() {
    let markt = SearchFields {
        amounts: vec![dec!(42.50)],
        ..fields("REWE Markt")
    };
    assert!(!TextQuery::new(vec![SearchTerm::phrase("reew markt")], true).matches(&markt));
    assert!(
        !TextQuery::new(vec![SearchTerm::amount_word("42.51", dec!(42.51))], true).matches(&markt)
    );
    let ikea = SearchFields {
        amounts: vec![dec!(210.00)],
        ..fields("IKEA Möbel")
    };
    assert!(!TextQuery::new(vec![SearchTerm::word("21o")], true).matches(&ikea));
}

#[test]
fn feat_search_ac24_close_limit_per_term() {
    assert_eq!(close_limit(&SearchTerm::word("rwe")), None);
    assert_eq!(close_limit(&SearchTerm::word("reew")), Some(1));
    assert_eq!(close_limit(&SearchTerm::word("stadwerk")), Some(2));
    assert_eq!(close_limit(&SearchTerm::word("abc1def")), None);
    assert_eq!(close_limit(&SearchTerm::amount_word("abcd", dec!(1))), None);
    assert_eq!(close_limit(&SearchTerm::phrase("abcdef")), None);
}

#[test]
fn feat_search_ac22_close_match_marks_the_whole_word() {
    let q = TextQuery::new(vec![SearchTerm::word("reew")], true);
    assert_eq!(
        q.highlight("REWE Markt"),
        vec![seg("REWE", true), seg(" Markt", false)]
    );
    let exact = TextQuery::new(vec![SearchTerm::word("arkt")], false);
    assert_eq!(
        exact.highlight("REWE Markt"),
        vec![seg("REWE M", false), seg("arkt", true)]
    );
}

#[test]
fn feat_search_ac22_highlight_maps_back_through_folding() {
    let q = TextQuery::new(vec![SearchTerm::word("mobel")], false);
    assert_eq!(
        q.highlight("IKEA Möbel"),
        vec![seg("IKEA ", false), seg("Möbel", true)]
    );
    // Overlapping and adjacent hits merge into one marked segment.
    let two = TextQuery::new(vec![SearchTerm::word("ab"), SearchTerm::word("bc")], false);
    assert_eq!(
        two.highlight("xabcx"),
        vec![seg("x", false), seg("abc", true), seg("x", false)]
    );
    assert_eq!(q.highlight(""), vec![]);
}

#[test]
fn osa_counts_a_swap_as_one() {
    assert_eq!(osa_distance("reew", "rewe", 2), Some(1));
    assert_eq!(osa_distance("riwa", "rewe", 1), None);
    assert_eq!(osa_distance("kitten", "sitting", 3), Some(3));
    assert_eq!(osa_distance("abcdef", "ab", 2), None);
}

#[test]
fn fields_split_into_words_at_non_alphanumerics() {
    assert_eq!(
        field_words("rewe-markt, 42/b").collect::<Vec<_>>(),
        ["rewe", "markt", "42", "b"]
    );
}

#[test]
fn fold_with_map_points_back_to_the_original_char() {
    let (folded, map) = fold_with_map("Möb");
    assert_eq!(folded, "mob");
    assert_eq!(map, [0, 1, 2]);
    let (folded, map) = fold_with_map("Ä\u{301}x");
    assert_eq!(folded, "ax");
    assert_eq!(map, [0, 2]);
}

#[test]
fn notes_memos_numbers_and_account_names_match() {
    let q = |w| TextQuery::new(vec![SearchTerm::word(w)], false);
    let f = SearchFields {
        description: "Present",
        number: Some("INV-7"),
        notes: Some("Anna's Birthday"),
        memos: vec!["Geschenk", "Karte"],
        account_keys: vec!["expenses:groceries"],
        amounts: vec![],
    };
    assert!(q("birthday").matches(&f));
    assert!(q("geschenk").matches(&f));
    assert!(q("karte").matches(&f));
    assert!(q("inv-7").matches(&f));
    assert!(q("groceries").matches(&f));
    assert!(!q("salary").matches(&f));
    assert!(!q("birthday").matches(&fields("Present")));
}

#[test]
fn an_empty_query_matches_everything() {
    assert!(TextQuery::new(vec![], true).matches(&fields("x")));
    let blank = TextQuery::new(vec![SearchTerm::word("  "), SearchTerm::phrase("")], false);
    assert!(blank.is_empty() && blank.terms().is_empty() && blank.matches(&fields("x")));
}

#[test]
fn debug_output_redacts_text_and_amounts() {
    let q = TextQuery::new(
        vec![
            SearchTerm::amount_word("secret", dec!(1234.56)),
            SearchTerm::phrase("hidden"),
        ],
        false,
    );
    let f = SearchFields {
        amounts: vec![dec!(987.65)],
        ..fields("private")
    };
    let out = format!("{q:?} {:?} {f:?} {:?}", q.terms(), seg("leak", true));
    for secret in ["secret", "1234", "hidden", "private", "987", "leak"] {
        assert!(!out.contains(secret), "{secret} leaked: {out}");
    }
}

#[test]
fn feat_search_ac2_amount_words_compare_as_absolute_values() {
    let half = SearchFields {
        amounts: vec![dec!(42.50)],
        ..fields("x")
    };
    let q = TextQuery::new(vec![SearchTerm::amount_word("-42.5", dec!(-42.5))], false);
    assert!(q.matches(&half));
}
