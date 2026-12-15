use kuducash_domain::text::search_key;

#[test]
fn search_key_folds_case_and_accents() {
    assert_eq!(search_key("Café"), search_key("cafe"));
    assert_eq!(search_key("CAFE\u{301}"), "cafe");
    assert_eq!(search_key("Straße"), "strasse");
    assert_eq!(search_key("REWE Markt"), "rewe markt");
}
