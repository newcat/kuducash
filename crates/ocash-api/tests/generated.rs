//! The committed TypeScript types match the Rust contract (ADR 0003 decision 5).

use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn committed(file: &str) -> String {
    std::fs::read_to_string(
        repo_root()
            .join(ocash_api::typescript::OUTPUT_DIR)
            .join(file),
    )
    .unwrap_or_default()
}

#[test]
fn generated_types_are_up_to_date() {
    assert!(
        committed("types.ts") == ocash_api::typescript::types_ts(),
        "ui/src/api/generated/types.ts is out of date: run `just gen`"
    );
}

#[test]
fn generated_types_have_no_number_for_money() {
    let ts = ocash_api::typescript::types_ts();
    assert!(ts.contains("export type DecimalText = string;"), "{ts}");
    for field in ["value", "amount", "balance", "ending_balance"] {
        assert!(!ts.contains(&format!("{field}: number")), "{field}");
    }
}
