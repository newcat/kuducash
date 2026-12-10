mod common;

use common::*;
use ocash_app::Origin;
use ocash_app::session::PriceDraft;
use ocash_domain::price::PriceSource;
use rust_decimal_macros::dec;

fn user_price(f: &Fixture, value: rust_decimal::Decimal) -> PriceDraft {
    PriceDraft {
        commodity: f.acme,
        currency: f.eur,
        date: d(2026, 3, 1),
        value,
        source: PriceSource::User,
    }
}

#[test]
fn dom_price_ac4_a_user_price_replacement_is_undoable() {
    let f = Fixture::new();
    let first = f
        .session
        .set_price(Origin::Desktop, user_price(&f, dec!(100)))
        .unwrap()
        .value;
    let second = f
        .session
        .set_price(Origin::Desktop, user_price(&f, dec!(105)))
        .unwrap()
        .value;
    assert_eq!(second.id, first.id);
    let prices = f.book().read(|r| r.prices()).unwrap();
    assert_eq!(prices.len(), 1);
    assert_eq!(prices[0].value, dec!(105));
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(f.book().read(|r| r.prices()).unwrap(), vec![first]);
}

#[test]
fn prices_from_different_sources_coexist_and_can_be_deleted() {
    let f = Fixture::new();
    let user = f
        .session
        .set_price(Origin::Desktop, user_price(&f, dec!(100)))
        .unwrap()
        .value;
    let mut import = user_price(&f, dec!(101));
    import.source = PriceSource::Import;
    f.session
        .set_price(Origin::Import("csv".into()), import)
        .unwrap();
    assert_eq!(f.book().read(|r| r.prices()).unwrap().len(), 2);
    f.session.delete_price(Origin::Desktop, user.id).unwrap();
    assert_eq!(f.book().read(|r| r.prices()).unwrap().len(), 1);
}

#[test]
fn an_invalid_price_is_refused() {
    let f = Fixture::new();
    let err = f
        .session
        .set_price(Origin::Desktop, user_price(&f, dec!(0)))
        .unwrap_err();
    assert_eq!(err.code(), "price.invalid");
}

#[test]
fn a_transaction_price_cannot_be_set_or_deleted_directly() {
    let f = Fixture::new();
    let mut p = user_price(&f, dec!(100));
    p.source = PriceSource::Transaction;
    let err = f.session.set_price(Origin::Desktop, p).unwrap_err();
    assert_eq!(err.code(), "app.derived_price");
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 1),
                "Buy",
                &[
                    (f.acme_shares, dec!(1000.00), dec!(5.0000)),
                    (f.checking, dec!(-1000.00), dec!(-1000.00)),
                ],
            ),
        )
        .unwrap()
        .value;
    let derived = f.prices_for(t.id).remove(0);
    let err = f
        .session
        .delete_price(Origin::Desktop, derived.id)
        .unwrap_err();
    assert_eq!(err.code(), "app.derived_price");
}

// --- the price list (FEAT-PRICES 4) ---

use ocash_app::queries::prices::PriceListQuery;
use ocash_domain::ids::CommodityId;

fn put(
    f: &Fixture,
    commodity: CommodityId,
    currency: CommodityId,
    date: jiff::civil::Date,
    value: rust_decimal::Decimal,
    source: PriceSource,
) {
    let origin = match source {
        PriceSource::Import => Origin::Import("csv".into()),
        _ => Origin::Desktop,
    };
    f.session
        .set_price(
            origin,
            PriceDraft {
                commodity,
                currency,
                date,
                value,
                source,
            },
        )
        .unwrap();
}

/// A USD→EUR transfer on `date` at `rate`, which derives a `Transaction` price.
fn usd_transfer(f: &Fixture, date: jiff::civil::Date, rate: rust_decimal::Decimal) {
    let eur = (rate * dec!(100)).round_dp(2);
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                date,
                "Transfer",
                &[(f.savings_us, eur, dec!(100.00)), (f.checking, -eur, -eur)],
            ),
        )
        .unwrap();
}

fn list(
    f: &Fixture,
    commodity: CommodityId,
    user_only: bool,
    offset: u64,
    limit: u32,
) -> ocash_app::queries::prices::PriceListPage {
    f.session
        .price_list(
            &PriceListQuery {
                commodity,
                user_only,
            },
            offset,
            limit,
        )
        .unwrap()
}

fn usd_book() -> Fixture {
    let f = Fixture::new();
    usd_transfer(&f, d(2026, 12, 5), dec!(0.92));
    put(
        &f,
        f.usd,
        f.eur,
        d(2026, 12, 5),
        dec!(0.93),
        PriceSource::User,
    );
    put(
        &f,
        f.usd,
        f.eur,
        d(2026, 12, 5),
        dec!(0.91),
        PriceSource::Import,
    );
    put(
        &f,
        f.eur,
        f.usd,
        d(2026, 12, 1),
        dec!(1.087),
        PriceSource::User,
    );
    f
}

#[test]
fn feat_prices_ac8_usd_list() {
    let f = usd_book();
    let page = list(&f, f.usd, false, 0, 100);
    assert_eq!(page.total, 4);
    let got: Vec<_> = page
        .rows
        .iter()
        .map(|r| (r.price.source, r.price.value, r.inverse, r.used))
        .collect();
    assert_eq!(
        got,
        vec![
            (PriceSource::User, dec!(0.93), false, true),
            (PriceSource::Transaction, dec!(0.92), false, false),
            (PriceSource::Import, dec!(0.91), false, false),
            (PriceSource::User, dec!(1.087), true, false),
        ]
    );
}

#[test]
fn security_priced_in_usd_is_not_on_usds_list() {
    let f = Fixture::new();
    put(
        &f,
        f.acme,
        f.usd,
        d(2026, 12, 1),
        dec!(10),
        PriceSource::User,
    );
    assert_eq!(list(&f, f.usd, false, 0, 100).total, 0);
    assert_eq!(list(&f, f.acme, false, 0, 100).total, 1);
}

#[test]
fn single_price_on_a_date_is_not_marked_used() {
    let f = Fixture::new();
    put(
        &f,
        f.acme,
        f.eur,
        d(2026, 12, 1),
        dec!(10),
        PriceSource::User,
    );
    assert!(!list(&f, f.acme, false, 0, 100).rows[0].used);
}

#[test]
fn user_only_lists_only_user_prices() {
    let f = usd_book();
    let page = list(&f, f.usd, true, 0, 100);
    assert_eq!(page.total, 2);
    assert!(
        page.rows
            .iter()
            .all(|r| r.price.source == PriceSource::User)
    );
    assert!(page.rows[0].used);
}

#[test]
fn feat_prices_ac9_go_to_account() {
    let f = Fixture::new();
    usd_transfer(&f, d(2026, 12, 5), dec!(0.92));
    let row = &list(&f, f.usd, false, 0, 100).rows[0];
    assert_eq!(row.go_to_account, Some(f.savings_us));
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 12, 6),
                "Buy",
                &[
                    (f.acme_shares, dec!(1000.00), dec!(5.0000)),
                    (f.checking, dec!(-1000.00), dec!(-1000.00)),
                ],
            ),
        )
        .unwrap();
    let row = &list(&f, f.acme, false, 0, 100).rows[0];
    assert_eq!(row.go_to_account, Some(f.acme_shares));
}

#[test]
fn used_marker_is_right_across_a_page_boundary() {
    let f = Fixture::new();
    for day in 1..=2 {
        put(
            &f,
            f.usd,
            f.eur,
            d(2026, 12, 10 - day),
            dec!(0.9),
            PriceSource::User,
        );
    }
    // newest date first: 12-09 (User), 12-08 (User); give 12-08 a second, Import price
    put(
        &f,
        f.usd,
        f.eur,
        d(2026, 12, 8),
        dec!(0.8),
        PriceSource::Import,
    );
    put(
        &f,
        f.usd,
        f.eur,
        d(2026, 12, 9),
        dec!(0.7),
        PriceSource::Import,
    );
    // rows: 12-09 User, 12-09 Import, 12-08 User, 12-08 Import; limit 3 splits 12-08's pair
    let p1 = list(&f, f.usd, false, 0, 3);
    let p2 = list(&f, f.usd, false, 3, 3);
    assert_eq!(p1.rows.len(), 3);
    assert_eq!(p2.rows.len(), 1);
    let used: Vec<_> = p1.rows.iter().chain(&p2.rows).map(|r| r.used).collect();
    assert_eq!(used, vec![true, false, true, false]);
}

#[test]
fn page_never_exceeds_limit() {
    let f = Fixture::new();
    for day in 1..=9 {
        put(
            &f,
            f.acme,
            f.eur,
            d(2026, 11, day),
            dec!(10),
            PriceSource::User,
        );
    }
    assert_eq!(list(&f, f.acme, false, 0, 4).rows.len(), 4);
    assert_eq!(list(&f, f.acme, false, 8, 4).rows.len(), 1);
}

#[test]
fn limit_501_is_refused() {
    let f = Fixture::new();
    let err = f
        .session
        .price_list(
            &PriceListQuery {
                commodity: f.usd,
                user_only: false,
            },
            0,
            501,
        )
        .unwrap_err();
    assert_eq!(err.code(), "app.page_size");
}

#[test]
fn feat_prices_ac17_unknown_commodity_is_not_found() {
    let f = Fixture::new();
    let unknown = CommodityId::from_uuid(uuid::Uuid::from_u128(999));
    let err = f
        .session
        .price_list(
            &PriceListQuery {
                commodity: unknown,
                user_only: false,
            },
            0,
            10,
        )
        .unwrap_err();
    assert_eq!(err.code(), "app.not_found");
}
