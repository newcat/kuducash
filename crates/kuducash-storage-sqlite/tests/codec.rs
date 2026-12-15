use jiff::Timestamp;
use jiff::civil::date;
use kuducash_domain::account::{AccountClass, AccountKind};
use kuducash_domain::book::PricePolicy;
use kuducash_domain::price::PriceSource;
use kuducash_domain::transaction::ReconcileState;
use kuducash_storage_sqlite::codec;
use kuducash_storage_sqlite::{Clock, SystemClock};

#[test]
fn timestamps_are_utc_millis_and_sort_as_text() {
    let t: Timestamp = "2026-11-28T13:05:00.120Z".parse().unwrap();
    assert_eq!(
        codec::format_timestamp(t).unwrap(),
        "2026-11-28T13:05:00.120Z"
    );
    assert_eq!(codec::parse_timestamp("2026-11-28T13:05:00.120Z"), Some(t));
    assert_eq!(
        codec::format_timestamp(Timestamp::from_second(0).unwrap()).unwrap(),
        "1970-01-01T00:00:00.000Z"
    );
    let earlier = codec::format_timestamp("2026-11-28T09:59:59.999Z".parse().unwrap()).unwrap();
    let later = codec::format_timestamp("2026-11-28T10:00:00.000Z".parse().unwrap()).unwrap();
    assert!(earlier < later);
}

#[test]
fn only_the_exact_stored_shape_parses() {
    for bad in [
        "2026-11-28T13:05:00Z",
        "2026-11-28T13:05:00.12Z",
        "2026-11-28T13:05:00.120+00:00",
        "2026-11-28 13:05:00.120Z",
        "",
    ] {
        assert_eq!(codec::parse_timestamp(bad), None, "{bad}");
    }
}

#[test]
fn sub_millisecond_timestamps_are_rejected() {
    let t = Timestamp::new(0, 1_500).unwrap();
    assert_eq!(
        codec::format_timestamp(t).unwrap_err().code(),
        "storage.timestamp_precision"
    );
}

#[test]
fn system_clock_has_millisecond_precision() {
    assert_eq!(SystemClock.now().subsec_nanosecond() % 1_000_000, 0);
}

#[test]
fn enums_round_trip_as_snake_case() {
    for k in [
        AccountKind::Bank,
        AccountKind::Cash,
        AccountKind::Investment,
        AccountKind::Receivable,
        AccountKind::CreditCard,
        AccountKind::Loan,
        AccountKind::Payable,
        AccountKind::OpeningBalance,
        AccountKind::Category,
        AccountKind::Other,
    ] {
        assert_eq!(codec::kind_from_text(codec::kind_to_text(k)), Some(k));
    }
    assert_eq!(codec::kind_to_text(AccountKind::CreditCard), "credit_card");
    for c in [
        AccountClass::Asset,
        AccountClass::Liability,
        AccountClass::Equity,
        AccountClass::Income,
        AccountClass::Expense,
    ] {
        assert_eq!(codec::class_from_text(codec::class_to_text(c)), Some(c));
    }
    assert_eq!(codec::class_to_text(AccountClass::Liability), "liability");
    for s in [
        PriceSource::User,
        PriceSource::Transaction,
        PriceSource::Import,
        PriceSource::Online,
    ] {
        assert_eq!(
            codec::price_source_from_text(codec::price_source_to_text(s)),
            Some(s)
        );
    }
    assert_eq!(
        codec::reconcile_state_to_text(&ReconcileState::NotReconciled),
        "not_reconciled"
    );
    assert_eq!(
        codec::reconcile_state_to_text(&ReconcileState::Reconciled {
            on: date(2026, 1, 1)
        }),
        "reconciled"
    );
    assert_eq!(
        codec::price_policy_to_text(PricePolicy::LatestOnOrBefore),
        "latest_on_or_before"
    );
    assert_eq!(
        codec::price_policy_from_text("nearest_in_time"),
        Some(PricePolicy::NearestInTime)
    );
    assert_eq!(codec::kind_from_text("done"), None);
    assert_eq!(codec::kind_from_text("CreditCard"), None);
}

#[test]
fn dates_round_trip() {
    assert_eq!(codec::format_date(date(1900, 1, 1)), "1900-01-01");
    assert_eq!(codec::parse_date("9999-12-31"), Some(date(9999, 12, 31)));
    assert_eq!(codec::parse_date("2026-2-1"), None);
    assert_eq!(codec::parse_date("2026-02-30"), None);
}

#[test]
fn decimal_columns_must_be_canonical() {
    use kuducash_domain::money::Scale;
    let two = Scale::new(2).unwrap();
    assert_eq!(
        codec::parse_amount_column("0.10", two, "split", "value")
            .unwrap()
            .to_string(),
        "0.10"
    );
    let err = codec::parse_amount_column("0.1", two, "split", "value").unwrap_err();
    assert_eq!(err.code(), "storage.corrupt_row");
    assert_eq!(
        codec::parse_price_column("0.92", "price", "value")
            .unwrap()
            .to_string(),
        "0.92"
    );
    assert!(codec::parse_price_column("0.920", "price", "value").is_err());
}

#[test]
fn errors_have_stable_codes() {
    use kuducash_storage_sqlite::StorageError;
    assert_eq!(StorageError::NotFound.code(), "storage.not_found");
    assert_eq!(StorageError::Constraint.code(), "storage.constraint");
    assert_eq!(StorageError::WrongState.code(), "storage.wrong_state");
}
