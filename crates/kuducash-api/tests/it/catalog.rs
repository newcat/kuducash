//! The shell's read operations: book overview and paged account and commodity lists
//! (UX-APP-SHELL 3; NFR-PERFORMANCE 3.1).

use crate::common;

use std::collections::BTreeSet;

use common::Fixture;
use kuducash_app::Origin;
use serde_json::json;

#[test]
fn list_accounts_pages_are_stable_and_complete() {
    let f = Fixture::new();
    let mut created = BTreeSet::new();
    for (name, class) in [
        ("Checking", "asset"),
        ("Savings", "asset"),
        ("Food", "expense"),
        ("Salary", "income"),
        ("Card", "liability"),
    ] {
        created.insert(f.account(name, class));
    }
    let mut seen = Vec::new();
    for offset in [0, 2, 4] {
        let page = f.ok("list_accounts", json!({"offset": offset, "limit": 2}));
        assert_eq!(page["offset"], json!(offset));
        let total = page["total"].as_u64().unwrap();
        for row in page["rows"].as_array().unwrap() {
            seen.push(row["id"].as_str().unwrap().to_owned());
        }
        assert!(total >= 5);
    }
    let unique: BTreeSet<_> = seen.iter().cloned().collect();
    assert_eq!(unique.len(), seen.len(), "no duplicates across pages");
    assert!(created.is_subset(&unique), "every account is on some page");
    let again = f.ok("list_accounts", json!({"offset": 0, "limit": 2}));
    assert_eq!(again["rows"][0]["id"], json!(seen[0]), "pages are stable");
}

#[test]
fn list_accounts_rejects_a_page_over_500() {
    let f = Fixture::new();
    let err = f
        .call(
            Origin::Desktop,
            "list_accounts",
            json!({"offset": 0, "limit": 501}),
        )
        .unwrap_err();
    assert_eq!(err.code, "app.page_size");
}

#[test]
fn book_overview_reports_name_settings_and_encryption() {
    let f = Fixture::new();
    let o = f.ok("book_overview", json!({}));
    assert_eq!(o["book"]["encrypted"], json!(false));
    assert_eq!(o["book"]["name"], json!("Test"));
    assert!(o["book"]["format_version"].as_u64().unwrap() >= 1);
    assert_eq!(o["settings"]["default_currency"], json!(f.eur));
}

#[test]
fn list_commodities_returns_currencies_and_securities() {
    let f = Fixture::new();
    let page = f.ok("list_commodities", json!({"offset": 0, "limit": 500}));
    let eur = page["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == json!(f.eur))
        .expect("EUR is listed");
    assert_eq!(eur["is_currency"], json!(true));
    assert_eq!(eur["scale"], json!(2));
    assert_eq!(eur["symbol"], json!("EUR"));
}
