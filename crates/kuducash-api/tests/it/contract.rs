//! The contract's own rules: page sizes (NFR-PERFORMANCE-AC3) and operation names.

use crate::common;

use std::collections::HashSet;

use common::Fixture;
use kuducash_api::{OPERATIONS, Scope};
use kuducash_app::Origin;
use serde_json::{Value, json};

/// The smallest valid request of each list operation, with page size `limit`.
fn list_request(name: &str, account: &str, commodity: &str, limit: u32) -> Value {
    match name {
        "register_page" => {
            json!({"query": {"scope": {"account": account, "include_subaccounts": false}, "order": "newest_first", "sign": "plain", "filter": null}, "offset": 0, "limit": limit})
        }
        "history" => {
            json!({"before_seq": null, "limit": limit, "filter": {}})
        }
        "history_item" => {
            json!({"entity": {"kind": "account", "id": account}, "before_seq": null, "limit": limit, "sign": "plain"})
        }
        "sidebar_balances" => {
            json!({"today": "2026-03-01", "period": "this_month", "sign_mode": "plain", "offset": 0, "limit": limit})
        }
        "reconcile_page" => {
            json!({"query": {"account": account, "sign": "plain", "include_later": false, "terms": []}, "offset": 0, "limit": limit})
        }
        "search_page" => {
            json!({"criteria": {"terms": [], "close_matches": false, "from": null, "to": null, "account": null, "amount_from": null, "amount_to": null, "status": null, "sort": {"key": "date", "descending": true}, "language": "en", "sign": "plain"}, "today": "2026-03-01", "offset": 0, "limit": limit})
        }
        "price_update_page" => {
            json!({"date": "2026-12-09", "show_all": false, "offset": 0, "limit": limit})
        }
        "price_list" => {
            json!({"commodity": commodity, "user_only": false, "offset": 0, "limit": limit})
        }
        "securities_page" => {
            json!({"date": "2026-12-09", "language": "en", "offset": 0, "limit": limit})
        }
        "list_accounts" | "list_commodities" => json!({"offset": 0, "limit": limit}),
        "description_suggestions" => {
            json!({"account": account, "query": "a", "limit": limit})
        }
        other => panic!("add a request for the list operation {other}"),
    }
}

#[test]
fn nfr_performance_ac3_every_list_operation_takes_a_page_size() {
    let f = Fixture::new();
    let account = f.account("Checking", "asset");
    // reconcile_page needs a reconciliation in progress.
    f.ok(
        "start_reconciliation",
        json!({"account": account, "input": {"date": "2026-03-31", "balance": "0", "sign": "plain"}}),
    );
    // Lifecycle and statement list operations (import_items, statement_lines) are covered by their own tests.
    for op in OPERATIONS
        .iter()
        .filter(|o| o.list && o.scope == Scope::Book)
    {
        for limit in [0, 501] {
            let err = f
                .call(
                    Origin::Desktop,
                    op.name,
                    list_request(op.name, &account, &f.eur, limit),
                )
                .unwrap_err();
            assert_eq!(err.code, "app.page_size", "{} limit {limit}", op.name);
        }
        f.call(
            Origin::Desktop,
            op.name,
            list_request(op.name, &account, &f.eur, 500),
        )
        .unwrap_or_else(|e| panic!("{}: {e:?}", op.name));
    }
    assert_eq!(OPERATIONS.iter().filter(|o| o.list).count(), 14);
}

#[test]
fn operation_names_are_unique_snake_case() {
    let mut seen = HashSet::new();
    for op in OPERATIONS {
        assert!(seen.insert(op.name), "duplicate {}", op.name);
        assert!(
            op.name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
            "{}",
            op.name
        );
    }
}

#[test]
fn sidebar_pages_carry_the_net_worth() {
    let f = Fixture::new();
    for n in 0..3 {
        f.account(&format!("A{n}"), "asset");
    }
    let page = f.ok(
        "sidebar_balances",
        json!({"today": "2026-03-01", "period": "this_month", "sign_mode": "plain", "offset": 1, "limit": 1}),
    );
    assert_eq!(page["total"], json!(3));
    assert_eq!(page["offset"], json!(1));
    assert_eq!(page["rows"].as_array().unwrap().len(), 1);
    assert!(page["net_worth"]["known"]["amount"].is_string());
}

#[test]
fn secret_flags() {
    let mut secret: Vec<&str> = kuducash_api::OPERATIONS
        .iter()
        .filter(|o| o.secret)
        .map(|o| o.name)
        .collect();
    secret.sort_unstable();
    let mut expected = vec![
        "create_book",
        "protect_book",
        "change_passphrase",
        "remove_protection",
        "verify_key",
        "show_recovery_key",
        "estimate_passphrase",
        "unlock",
        "open_book",
        "import_gnucash",
    ];
    expected.sort_unstable();
    assert_eq!(secret, expected);
}

#[test]
fn web_flags() {
    let op = |n: &str| {
        kuducash_api::OPERATIONS
            .iter()
            .find(|o| o.name == n)
            .unwrap()
    };
    assert!(!op("protect_book").web);
    assert!(!op("remove_protection").web);
    assert!(op("change_passphrase").web);
    assert!(op("create_book").web);
    assert!(op("set_up_accounts").web);
}

#[test]
fn currencies_json_lists_every_iso_currency() {
    let json: serde_json::Value =
        serde_json::from_str(&kuducash_api::typescript::currencies_json()).unwrap();
    let list = json.as_array().unwrap();
    assert_eq!(list.len(), kuducash_domain::money::ISO_CURRENCIES.len());
    assert!(list.contains(&serde_json::json!({"code": "EUR", "minor_unit": 2})));
    assert!(list.contains(&serde_json::json!({"code": "JPY", "minor_unit": 0})));
}

#[test]
fn templates_keys_cover_every_slug() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let keys = kuducash_api::message_keys::scan(&root);
    for slug in kuducash_app::templates::all_category_slugs() {
        assert!(
            keys.templates
                .contains(&format!("template.category.{slug}")),
            "{slug}"
        );
    }
}
