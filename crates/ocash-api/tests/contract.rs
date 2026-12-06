//! The contract's own rules: page sizes (NFR-PERFORMANCE-AC3) and operation names.

mod common;

use std::collections::HashSet;

use common::Fixture;
use ocash_api::OPERATIONS;
use ocash_app::Origin;
use serde_json::{Value, json};

/// The smallest valid request of each list operation, with page size `limit`.
fn list_request(name: &str, account: &str, limit: u32) -> Value {
    match name {
        "register_page" => {
            json!({"account": account, "order": "newest_first", "offset": 0, "limit": limit})
        }
        "history" => {
            json!({"before_seq": null, "limit": limit, "from": null, "to": null, "origin": null, "command": null})
        }
        "history_for" => {
            json!({"entity": {"kind": "account", "id": account}, "before_seq": null, "limit": limit})
        }
        "sidebar_balances" => {
            json!({"today": "2026-03-01", "period": "this_month", "sign_mode": "plain", "offset": 0, "limit": limit})
        }
        "list_accounts" | "list_commodities" => json!({"offset": 0, "limit": limit}),
        other => panic!("add a request for the list operation {other}"),
    }
}

#[test]
fn nfr_performance_ac3_every_list_operation_takes_a_page_size() {
    let f = Fixture::new();
    let account = f.account("Checking", "asset");
    for op in OPERATIONS.iter().filter(|o| o.list) {
        for limit in [0, 501] {
            let err = f
                .call(
                    Origin::Desktop,
                    op.name,
                    list_request(op.name, &account, limit),
                )
                .unwrap_err();
            assert_eq!(err.code, "app.page_size", "{} limit {limit}", op.name);
        }
        f.call(
            Origin::Desktop,
            op.name,
            list_request(op.name, &account, 500),
        )
        .unwrap_or_else(|e| panic!("{}: {e:?}", op.name));
    }
    assert_eq!(OPERATIONS.iter().filter(|o| o.list).count(), 6);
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
