//! The message keys the core can send, as exported for the UI's catalog check
//! (NFR-I18N 7.5, AC14).

use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_scan_finds_codes_of_every_layer() {
    let keys = kuducash_api::message_keys::scan(&workspace_root());
    for code in [
        "api.bad_request",
        "session.idle",
        "storage.sqlite",
        "unlock.too_many_attempts",
        "web.book_list_hidden",
        "app.book_closed",
        "app.page_size",
        "session.unknown",
    ] {
        assert!(keys.errors.contains(code), "{code}");
    }
    assert!(keys.history.contains("history.delete_transaction"));
    assert!(keys.history.contains("prices.fetched"));
    assert!(keys.history.contains("history.set_price_lookup"));
    assert!(
        keys.errors
            .iter()
            .all(|c| !c.starts_with("history.") && !c.starts_with("strength."))
    );
    assert!(!keys.strength.is_empty());
    assert!(keys.errors.len() >= 100, "{}", keys.errors.len());
}
