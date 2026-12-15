//! The committed TypeScript types match the Rust contract (ADR 0003 decision 5).

use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn committed(file: &str) -> String {
    std::fs::read_to_string(
        repo_root()
            .join(kuducash_api::typescript::OUTPUT_DIR)
            .join(file),
    )
    .unwrap_or_default()
}

#[test]
fn generated_types_are_up_to_date() {
    assert!(
        committed("types.ts") == kuducash_api::typescript::types_ts(),
        "ui/src/api/generated/types.ts is out of date: run `just gen`"
    );
}

#[test]
fn generated_message_keys_are_up_to_date() {
    assert!(
        committed("message-keys.json") == kuducash_api::message_keys::scan(&repo_root()).to_json(),
        "ui/src/api/generated/message-keys.json is out of date: run `just gen`"
    );
}

#[test]
fn generated_currencies_are_up_to_date() {
    assert!(
        committed("currencies.json") == kuducash_api::typescript::currencies_json(),
        "ui/src/api/generated/currencies.json is out of date: run `just gen`"
    );
}

#[test]
fn generated_types_have_no_number_for_money() {
    let ts = kuducash_api::typescript::types_ts();
    assert!(ts.contains("export type DecimalText = string;"), "{ts}");
    for field in ["value", "amount", "balance", "ending_balance"] {
        assert!(!ts.contains(&format!("{field}: number")), "{field}");
    }
}

#[test]
fn every_referenced_type_is_declared() {
    let ts = kuducash_api::typescript::types_ts();
    let declared: std::collections::BTreeSet<&str> = ts
        .lines()
        .filter_map(|l| l.strip_prefix("export type "))
        .filter_map(|l| l.split([' ', '<']).next())
        .collect();
    let builtins = ["Array", "Record", "Partial", "Operations"];
    let mut missing = std::collections::BTreeSet::new();
    for word in ts.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        let starts_upper = word.chars().next().is_some_and(|c| c.is_ascii_uppercase());
        if starts_upper && !declared.contains(word) && !builtins.contains(&word) {
            missing.insert(word.to_owned());
        }
    }
    // Doc comments contain capitalised words too; keep only names shaped like DTO types.
    missing.retain(|w| {
        ["Dto", "Request", "Text", "Input", "Error"]
            .iter()
            .any(|s| w.ends_with(s))
            || w.starts_with("KeyInput")
    });
    assert!(missing.is_empty(), "undeclared types: {missing:?}");
}
