//! Wire formats and errors of the API contract (ADR 0003, ADR 0005, NFR-SECURITY 9).

use kuducash_api::dto::transaction::{ReconcileDto, SplitDto, TransactionDraftDto};
use kuducash_api::error::ApiError;
use kuducash_api::security::CONTENT_SECURITY_POLICY;
use kuducash_api::wire::{DateText, DecimalText, IdText, SecretText};
use kuducash_app::AppError;
use kuducash_app::session::TransactionDraft;
use kuducash_domain::transaction::TransactionError;
use rust_decimal_macros::dec;

fn split() -> SplitDto {
    SplitDto {
        id: IdText("0190a000-0000-7000-8000-000000000001".into()),
        account: IdText("0190a000-0000-7000-8000-000000000002".into()),
        value: DecimalText::from(dec!(12.50)),
        amount: DecimalText::from(dec!(12.50)),
        memo: String::new(),
        action: None,
        reconcile: ReconcileDto::Reconciled {
            on: DateText("2026-03-01".into()),
        },
        bank_ref: None,
    }
}

#[test]
fn decimals_are_strings_on_the_wire() {
    let json = serde_json::to_value(split()).unwrap();
    assert_eq!(json["value"], serde_json::json!("12.50"));
    assert_eq!(
        json["reconcile"],
        serde_json::json!({"kind": "reconciled", "on": "2026-03-01"})
    );
}

fn draft_json(value: &str) -> serde_json::Value {
    serde_json::json!({
        "currency": "0190a000-0000-7000-8000-000000000003",
        "post_date": "2026-03-01",
        "number": null,
        "description": "x",
        "notes": null,
        "splits": [{
            "id": null,
            "account": "0190a000-0000-7000-8000-000000000002",
            "value": value,
            "amount": "1",
            "memo": "",
            "action": null,
            "reconcile": {"kind": "not_reconciled"}
        }]
    })
}

#[test]
fn bad_decimal_names_the_field() {
    for bad in ["12,5", "1e5", "+1", "", ".5", "1.", "NaN", "--1"] {
        let dto: TransactionDraftDto = serde_json::from_value(draft_json(bad)).unwrap();
        let err = TransactionDraft::try_from(dto).expect_err(bad);
        assert_eq!(err.code, "api.bad_request", "{bad}");
        assert_eq!(err.params["field"], "splits.value", "{bad}");
    }
    let dto: TransactionDraftDto = serde_json::from_value(draft_json("-12.50")).unwrap();
    assert_eq!(
        TransactionDraft::try_from(dto).unwrap().splits[0].value,
        dec!(-12.50)
    );
}

#[test]
fn requests_reject_unknown_fields() {
    let mut json = draft_json("1");
    json["extra"] = serde_json::json!(1);
    assert!(serde_json::from_value::<TransactionDraftDto>(json).is_err());
}

#[test]
fn secret_text_debug_is_redacted() {
    let secret = SecretText::new("correct horse");
    assert_eq!(format!("{secret:?}"), "[redacted]");
    assert_eq!(
        format!("{:?}", DecimalText::from(dec!(47.11))),
        "[redacted]"
    );
}

#[test]
fn app_errors_map_to_codes_without_user_data() {
    let err = ApiError::from(AppError::Transaction(vec![
        TransactionError::TooFewSplits,
        TransactionError::Unbalanced {
            imbalance: dec!(47.11),
        },
        TransactionError::PlaceholderAccount { split: 1 },
    ]));
    assert_eq!(err.code, "transaction.invalid");
    assert_eq!(err.details.len(), 3);
    assert_eq!(err.details[2].params["split"], "1");
    assert!(!serde_json::to_string(&err).unwrap().contains("47.11"));

    let batch = ApiError::from(AppError::Batch {
        index: 3,
        error: Box::new(AppError::NothingToUndo),
    });
    assert_eq!(batch.params["index"], "3");
    assert_eq!(batch.details[0].code, "app.nothing_to_undo");
}

#[test]
fn csp_matches_the_spec_text() {
    assert_eq!(
        CONTENT_SECURITY_POLICY,
        "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
    );
}

#[test]
fn recovery_key_typo_names_its_group() {
    let err =
        SecretText::new("000G-40R4-0MU0-E209-185G-R38E-1W81-24GK-2GAH-C5RR-34D1-P70X-3RFG-CC6W")
            .into_recovery_key()
            .err()
            .unwrap();
    assert_eq!(err.code, "recovery_key.invalid_char");
    assert_eq!(err.params["group"], "3");
}
