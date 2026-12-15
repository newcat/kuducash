//! The history operations of FEAT-HISTORY 8, through dispatch.

use crate::common;

use common::*;
use kuducash_app::Origin;
use serde_json::json;

fn setup() -> (Fixture, String, i64, String) {
    let f = Fixture::new();
    let checking = f.account("Checking", "asset");
    let food = f.account("Food", "expense");
    let created = f.ok(
        "create_transaction",
        json!({"draft": f.draft(&checking, &food, "12.50", "-12.50")}),
    );
    let id = created["value"]["id"].as_str().unwrap().to_owned();
    (f, id, created["seq"].as_i64().unwrap(), checking)
}

#[test]
fn history_rows_carry_counts_and_undone() {
    let (f, _, seq, _) = setup();
    let rows = f.ok(
        "history",
        json!({"before_seq": null, "limit": 10, "filter": {"entity_type": "transactions"}}),
    );
    assert_eq!(rows[0]["seq"], json!(seq));
    assert_eq!(rows[0]["change_count"], json!(1));
    assert_eq!(rows[0]["undone"], json!(false));
    assert!(rows[0].get("changes").is_none());
    let newer = f.ok(
        "history_newer_count",
        json!({"after_seq": seq - 1, "filter": {}}),
    );
    assert_eq!(newer, json!(1));
}

#[test]
fn entry_and_changes() {
    let (f, id, seq, _) = setup();
    let header = f.ok("history_entry", json!({"seq": seq}));
    assert_eq!(
        header["row"]["summary"]["key"],
        json!("history.create_transaction")
    );
    assert_eq!(header["target_exists"], json!(false));
    assert_eq!(
        header["counts"][0],
        json!({"entity": "transaction", "added": 1, "changed": 0, "removed": 0})
    );
    let page = f.ok(
        "history_entry_changes",
        json!({"seq": seq, "offset": 0, "limit": 100, "sign": "plain"}),
    );
    assert_eq!(page["total"], json!(1));
    let change = &page["changes"][0];
    assert_eq!(change["entity"]["id"], json!(id));
    assert_eq!(change["before"], json!(null));
    assert_eq!(change["derived_from"], json!(null));
    let shown: Vec<&str> = change["after_shown"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["amount"].as_str().unwrap())
        .collect();
    assert_eq!(shown, ["-12.50", "12.50"]);
    assert_eq!(page["deleted"], json!([]));
}

#[test]
fn page_limits_and_not_found() {
    let (f, _, seq, _) = setup();
    let err = f
        .call(
            Origin::Desktop,
            "history_entry_changes",
            json!({"seq": seq, "offset": 0, "limit": 101, "sign": "plain"}),
        )
        .unwrap_err();
    assert_eq!(err.code, "app.page_size");
    let err = f
        .call(Origin::Desktop, "history_entry", json!({"seq": 999_999}))
        .unwrap_err();
    assert_eq!(err.code, "app.not_found");
    let err = f
        .call(
            Origin::Desktop,
            "history",
            json!({"before_seq": null, "limit": 10, "filter": {"reconciled_since": 3}}),
        )
        .unwrap_err();
    assert_eq!(err.code, "app.reconciled_needs_account");
}

#[test]
fn item_history() {
    let (f, id, seq, _) = setup();
    let item = f.ok(
        "history_item",
        json!({"entity": {"kind": "transaction", "id": id}, "before_seq": null, "limit": 100, "sign": "expert"}),
    );
    assert_eq!(item["entries"][0]["row"]["seq"], json!(seq));
    assert_eq!(item["entries"][0]["changes"].as_array().unwrap().len(), 1);
    assert_eq!(item["state"]["entity"], json!("transaction"));
    assert_eq!(item["deleted_at"], json!(null));
    assert_eq!(item["complete"], json!(true));
    assert_eq!(item["more"], json!(false));
}

#[test]
fn shortening_and_reconciliation_helpers() {
    let (f, _, _, checking) = setup();
    assert_eq!(
        f.ok(
            "history_count_before",
            json!({"before": "2000-01-01", "cutoff": "1999-12-31T23:00:00Z"})
        ),
        json!(0)
    );
    // The cutoff must be a local midnight of the date.
    let refused = f
        .call(
            Origin::Desktop,
            "history_count_before",
            json!({"before": "2000-01-01", "cutoff": "2000-01-01T18:00:00Z"}),
        )
        .unwrap_err();
    assert_eq!(refused.code, "app.cutoff_not_on_date");
    assert_eq!(f.ok("history_floor", json!({})), json!(null));
    assert_eq!(
        f.ok("last_reconciliation", json!({"account": checking})),
        json!(null)
    );
}

#[test]
fn history_for_is_replaced_by_history_item() {
    assert!(
        kuducash_api::OPERATIONS
            .iter()
            .all(|o| o.name != "history_for")
    );
    assert!(
        kuducash_api::OPERATIONS
            .iter()
            .any(|o| o.name == "history_item")
    );
}
