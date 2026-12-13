//! FEAT-OVERVIEW: the Overview queries in the core.
mod common;

use common::*;
use jiff::civil::Date;
use ocash_app::queries::search::{SearchCriteria, SearchSort, SearchSortKey};
use ocash_app::queries::sidebar::SignMode;
use ocash_app::{AppError, Origin};
use rust_decimal_macros::dec;

fn today() -> Date {
    d(2026, 12, 11)
}

fn add(f: &Fixture, day: Date, description: &str) -> ocash_domain::ids::TransactionId {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                day,
                description,
                &[
                    (f.checking, dec!(-5), dec!(-5)),
                    (f.groceries, dec!(5), dec!(5)),
                ],
            ),
        )
        .unwrap()
        .value
        .id
}

fn default_criteria() -> SearchCriteria {
    SearchCriteria {
        terms: Vec::new(),
        close_matches: false,
        from: None,
        to: None,
        account: None,
        amount_from: None,
        amount_to: None,
        status: None,
        sort: SearchSort {
            key: SearchSortKey::Date,
            descending: true,
        },
        language: "en".into(),
        sign: SignMode::Plain,
    }
}

#[test]
fn feat_overview_ac9_recently_added_lists_ten_newest_entered() {
    let f = Fixture::new();
    for i in 0..11 {
        f.clock.set(&format!("2026-03-01T08:{:02}:00Z", i));
        add(&f, d(2026, 12, 1 + i as i8), &format!("T{i}"));
    }
    f.clock.set("2026-03-01T09:00:00Z");
    let last = add(&f, d(2025, 1, 5), "Old date");
    let rows = f.session.recent_transactions(today(), 10).unwrap();
    assert_eq!(rows.len(), 10);
    assert_eq!(rows[0].transaction, last);
    // FEAT-SEARCH 4.7: the first asset or liability account of the transaction.
    assert_eq!(rows[0].open_account, f.checking);
    assert_eq!(rows[1].description[0].text, "T10");
}

#[test]
fn recent_rows_match_search_rows() {
    let f = Fixture::new();
    for i in 0..4 {
        f.clock.set(&format!("2026-03-01T08:{:02}:00Z", i));
        add(&f, d(2026, 12, 10 + i as i8), &format!("T{i}"));
    }
    let recent = f.session.recent_transactions(today(), 10).unwrap();
    let all = f
        .session
        .search_page(&default_criteria(), today(), 0, 500)
        .unwrap();
    assert_eq!(recent.len(), 4);
    for row in &recent {
        let same = all
            .rows
            .iter()
            .find(|r| r.transaction == row.transaction)
            .unwrap();
        assert_eq!(row, same);
    }
}

#[test]
fn voided_transaction_is_listed_as_voided() {
    let f = Fixture::new();
    let id = add(&f, d(2026, 12, 1), "Oops");
    f.session
        .void_transaction(Origin::Desktop, id, "oops")
        .unwrap();
    let rows = f.session.recent_transactions(today(), 10).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].voided);
}

#[test]
fn limit_51_is_refused() {
    let f = Fixture::new();
    for limit in [0, 51] {
        assert!(matches!(
            f.session.recent_transactions(today(), limit),
            Err(AppError::InvalidRequest {
                code: "overview.limit"
            })
        ));
    }
    assert!(f.session.recent_transactions(today(), 50).is_ok());
}
