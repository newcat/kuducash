//! FEAT-OVERVIEW: the Overview queries in the core.
mod common;

use common::*;
use jiff::civil::Date;
use ocash_app::queries::search::{SearchCriteria, SearchSort, SearchSortKey};
use ocash_app::queries::sidebar::SignMode;
use ocash_app::session::PriceDraft;
use ocash_app::{AppError, Origin};
use ocash_domain::account::{Account, AccountClass, AccountKind, AccountName, Statement};
use ocash_domain::ids::{AccountId, CommodityId};
use ocash_domain::money::Commodity;
use ocash_domain::price::PriceSource;
use rust_decimal_macros::dec;
use uuid::Uuid;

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

// --- Needs attention (FEAT-OVERVIEW 3) ---

/// The attention tests' today; book thresholds are the defaults (7 days securities, 3
/// days currencies).
fn att_today() -> Date {
    d(2026, 12, 9)
}

fn add_security(f: &Fixture, n: u128, symbol: &str, hidden: bool) -> (CommodityId, AccountId) {
    let c = Commodity::security(
        CommodityId::from_uuid(Uuid::from_u128(300 + n)),
        "XETRA",
        symbol,
        symbol,
        3,
    )
    .unwrap();
    let mut a = Account::new(
        AccountId::from_uuid(Uuid::from_u128(300 + n)),
        AccountName::parse(symbol).unwrap(),
        AccountClass::Asset,
        Some(AccountKind::Investment),
        &c,
        None,
    )
    .unwrap();
    a.hidden = hidden;
    f.book()
        .write(|w| {
            w.insert_commodity(&c)?;
            w.insert_account(&a)
        })
        .unwrap();
    (c.id(), a.id)
}

/// Moves `quantity` into `account` for no money, so no price derives from it.
fn hold(f: &Fixture, account: AccountId, quantity: rust_decimal::Decimal) {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 10, 1),
                "Gift",
                &[(account, dec!(0), quantity), (f.checking, dec!(0), dec!(0))],
            ),
        )
        .unwrap();
}

fn put(f: &Fixture, commodity: CommodityId, date: Date, value: rust_decimal::Decimal) {
    f.session
        .set_price(
            Origin::Desktop,
            PriceDraft {
                commodity,
                currency: f.eur,
                date,
                value,
                source: PriceSource::User,
            },
            None,
        )
        .unwrap();
}

/// Holds 10 USD on `savings_us` (a held currency).
fn hold_usd(f: &Fixture) {
    hold(f, f.savings_us, dec!(10));
}

#[test]
fn feat_overview_ac4_held_security_without_price_is_missing() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE", false);
    hold(&f, acct, dec!(10.0000));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.missing_prices, vec![vwce]);
    assert!(a.stale_prices.is_empty());
}

#[test]
fn feat_overview_ac5_stale_prices_with_ages() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE", false);
    hold(&f, acct, dec!(10));
    hold_usd(&f);
    put(&f, vwce, d(2026, 11, 1), dec!(95.2));
    put(&f, f.usd, d(2026, 12, 4), dec!(0.92));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.missing_prices.is_empty());
    let got: Vec<_> = a
        .stale_prices
        .iter()
        .map(|s| (s.commodity, s.age_days))
        .collect();
    assert_eq!(got, vec![(vwce, 38), (f.usd, 5)]);
}

#[test]
fn feat_overview_ac6_pending_statement_listed() {
    let f = Fixture::new();
    f.session
        .start_reconciliation(
            Origin::Desktop,
            f.checking,
            ocash_app::reconcile::StatementInput {
                date: d(2026, 11, 30),
                balance: dec!(100.00),
                sign: SignMode::Plain,
            },
        )
        .unwrap();
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.reconciliations.len(), 1);
    assert_eq!(a.reconciliations[0].account, f.checking);
    assert_eq!(a.reconciliations[0].statement_date, d(2026, 11, 30));
}

#[test]
fn reconciliations_follow_tree_order() {
    let f = Fixture::new();
    let stmt = |date| ocash_app::reconcile::StatementInput {
        date,
        balance: dec!(1),
        sign: SignMode::Plain,
    };
    // "Checking" sorts before "Savings US" by name.
    f.session
        .start_reconciliation(Origin::Desktop, f.savings_us, stmt(d(2026, 11, 1)))
        .unwrap();
    f.session
        .start_reconciliation(Origin::Desktop, f.checking, stmt(d(2026, 11, 2)))
        .unwrap();
    let a = f.session.overview_attention(att_today()).unwrap();
    let ids: Vec<_> = a.reconciliations.iter().map(|r| r.account).collect();
    assert_eq!(ids, vec![f.checking, f.savings_us]);
}

#[test]
fn feat_overview_ac7_coming_up_counts_next_7_days() {
    let f = Fixture::new();
    for (i, day) in [16, 10, 13, 12, 19].into_iter().enumerate() {
        f.clock.set(&format!("2026-03-01T08:{:02}:00Z", i));
        add(&f, d(2026, 12, day), &format!("T{day}"));
    }
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.coming_up_total, 4);
    let dates: Vec<_> = a.coming_up.iter().map(|r| r.post_date).collect();
    assert_eq!(
        dates,
        vec![d(2026, 12, 10), d(2026, 12, 12), d(2026, 12, 13)]
    );
    let mut c = default_criteria();
    c.from = Some(d(2026, 12, 10));
    c.to = Some(d(2026, 12, 16));
    c.sort.descending = false;
    let page = f.session.search_page(&c, att_today(), 0, 3).unwrap();
    assert_eq!(page.total, 4);
    let want: Vec<_> = page.rows.iter().map(|r| r.transaction).collect();
    let got: Vec<_> = a.coming_up.iter().map(|r| r.transaction).collect();
    assert_eq!(got, want);
}

#[test]
fn coming_up_window_excludes_today_and_day_8() {
    let f = Fixture::new();
    add(&f, att_today(), "Today");
    add(&f, d(2026, 12, 17), "Day eight");
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.coming_up_total, 0);
    let day7 = add(&f, d(2026, 12, 16), "Day seven");
    let day1 = add(&f, d(2026, 12, 10), "Day one");
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.coming_up_total, 2);
    assert_eq!(
        a.coming_up
            .iter()
            .map(|r| r.transaction)
            .collect::<Vec<_>>(),
        vec![day1, day7]
    );
}

#[test]
fn coming_up_includes_voided_transactions() {
    let f = Fixture::new();
    let id = add(&f, d(2026, 12, 12), "Oops");
    f.session
        .void_transaction(Origin::Desktop, id, "oops")
        .unwrap();
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.coming_up_total, 1);
    assert!(a.coming_up[0].voided);
}

#[test]
fn feat_overview_ac8_nothing_needs_attention() {
    let f = Fixture::new();
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.missing_prices.is_empty());
    assert!(a.stale_prices.is_empty());
    assert!(a.reconciliations.is_empty());
    assert_eq!(a.coming_up_total, 0);
    assert!(a.coming_up.is_empty());
}

#[test]
fn hidden_or_negative_holding_counts_as_held() {
    let f = Fixture::new();
    let (hidden, hidden_acct) = add_security(&f, 1, "HIDD", true);
    let (short, short_acct) = add_security(&f, 2, "SHRT", false);
    hold(&f, hidden_acct, dec!(3));
    hold(&f, short_acct, dec!(-2));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.missing_prices, vec![hidden, short]);
}

#[test]
fn fresh_price_is_neither_missing_nor_stale() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE", false);
    hold(&f, acct, dec!(10));
    put(&f, vwce, d(2026, 12, 8), dec!(95.2));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.missing_prices.is_empty() && a.stale_prices.is_empty());
}

#[test]
fn a_statement_in_the_past_without_pending_is_not_listed() {
    let f = Fixture::new();
    record_statement(
        &f,
        f.checking,
        Some(Statement {
            date: d(2026, 11, 1),
            ending_balance: dec!(1),
        }),
    );
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.reconciliations.is_empty());
}

#[test]
fn a_stale_price_dated_after_today_reports_its_distance() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE", false);
    hold(&f, acct, dec!(10));
    put(&f, vwce, d(2026, 12, 20), dec!(95.2));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.missing_prices.is_empty());
    assert_eq!(a.stale_prices.len(), 1);
    assert_eq!(a.stale_prices[0].age_days, 11);
}
