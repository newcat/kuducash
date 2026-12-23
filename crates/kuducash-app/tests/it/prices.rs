use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::session::PriceDraft;
use kuducash_domain::price::{Price, PriceSource};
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
        .set_price(Origin::Desktop, user_price(&f, dec!(100)), None)
        .unwrap()
        .value
        .price;
    let second = f
        .session
        .set_price(Origin::Desktop, user_price(&f, dec!(105)), None)
        .unwrap()
        .value
        .price;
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
        .set_price(Origin::Desktop, user_price(&f, dec!(100)), None)
        .unwrap()
        .value
        .price;
    let mut import = user_price(&f, dec!(101));
    import.source = PriceSource::Import;
    f.session
        .set_price(Origin::Import("csv".into()), import, None)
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
        .set_price(Origin::Desktop, user_price(&f, dec!(0)), None)
        .unwrap_err();
    assert_eq!(err.code(), "price.invalid");
}

#[test]
fn a_transaction_price_cannot_be_set_or_deleted_directly() {
    let f = Fixture::new();
    let mut p = user_price(&f, dec!(100));
    p.source = PriceSource::Transaction;
    let err = f.session.set_price(Origin::Desktop, p, None).unwrap_err();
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

use kuducash_app::queries::prices::PriceListQuery;
use kuducash_domain::ids::CommodityId;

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
            None,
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
) -> kuducash_app::queries::prices::PriceListPage {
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

// --- the update rows (FEAT-PRICES 3) ---

use kuducash_app::queries::prices::{PriceUpdateQuery, RowGroup};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::AccountId;
use kuducash_domain::money::Commodity;
use uuid::Uuid;

/// A security with its own account; returns both ids.
fn add_security(f: &Fixture, n: u128, symbol: &str) -> (CommodityId, AccountId) {
    let c = Commodity::security(
        CommodityId::from_uuid(Uuid::from_u128(300 + n)),
        "XETRA",
        symbol,
        symbol,
        3,
    )
    .unwrap();
    let a = Account::new(
        AccountId::from_uuid(Uuid::from_u128(300 + n)),
        AccountName::parse(symbol).unwrap(),
        AccountClass::Asset,
        Some(AccountKind::Investment),
        &c,
        None,
    )
    .unwrap();
    f.book()
        .write(|w| {
            w.insert_commodity(&c)?;
            w.insert_account(&a)
        })
        .unwrap();
    (c.id(), a.id)
}

fn add_currency(f: &Fixture, n: u128, code: &str) -> (CommodityId, AccountId) {
    let c = Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(300 + n)), code).unwrap();
    let a = Account::new(
        AccountId::from_uuid(Uuid::from_u128(300 + n)),
        AccountName::parse(code).unwrap(),
        AccountClass::Asset,
        Some(AccountKind::Bank),
        &c,
        None,
    )
    .unwrap();
    f.book()
        .write(|w| {
            w.insert_commodity(&c)?;
            w.insert_account(&a)
        })
        .unwrap();
    (c.id(), a.id)
}

/// Moves `quantity` of a security into `account` for no money, so no price derives from it.
fn hold(f: &Fixture, account: AccountId, date: jiff::civil::Date, quantity: rust_decimal::Decimal) {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                date,
                "Gift",
                &[(account, dec!(0), quantity), (f.checking, dec!(0), dec!(0))],
            ),
        )
        .unwrap();
}

fn q(date: jiff::civil::Date, show_all: bool) -> PriceUpdateQuery {
    PriceUpdateQuery { date, show_all }
}

/// The AC1 book: 12.375 VWCE (95.20 EUR on 2026-11-01), 40 ACME, USD 1,250.00 (0.92 on
/// 2026-12-07), and OLDF bought and sold.
struct Ac1 {
    f: Fixture,
    vwce: CommodityId,
    oldf: CommodityId,
}

fn ac1_book() -> Ac1 {
    let f = Fixture::new();
    let (vwce, vwce_acct) = add_security(&f, 1, "VWCE");
    let (oldf, oldf_acct) = add_security(&f, 2, "OLDF");
    hold(&f, vwce_acct, d(2026, 10, 1), dec!(12.375));
    hold(&f, f.acme_shares, d(2026, 10, 1), dec!(40));
    hold(&f, oldf_acct, d(2026, 9, 1), dec!(5));
    hold(&f, oldf_acct, d(2026, 9, 2), dec!(-5));
    put(
        &f,
        vwce,
        f.eur,
        d(2026, 11, 1),
        dec!(95.20),
        PriceSource::User,
    );
    usd_transfer(&f, d(2026, 12, 7), dec!(0.92));
    // USD 1,250.00 in total
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 12, 7),
                "More USD",
                &[
                    (f.savings_us, dec!(1058.00), dec!(1150.00)),
                    (f.checking, dec!(-1058.00), dec!(-1058.00)),
                ],
            ),
        )
        .unwrap();
    Ac1 { f, vwce, oldf }
}

fn update(
    f: &Fixture,
    date: jiff::civil::Date,
    show_all: bool,
) -> kuducash_app::queries::prices::PriceUpdatePage {
    f.session
        .price_update_page(&q(date, show_all), 0, 100)
        .unwrap()
}

#[test]
fn feat_prices_ac1_rows_and_last_prices() {
    let Ac1 { f, vwce, .. } = ac1_book();
    let page = update(&f, d(2026, 12, 9), false);
    let order: Vec<_> = page.rows.iter().map(|r| r.commodity).collect();
    assert_eq!(order, vec![f.acme, vwce, f.usd]);
    assert_eq!(page.rows[0].group, RowGroup::Security);
    assert_eq!(page.rows[2].group, RowGroup::Currency);
    let acme = &page.rows[0];
    assert!(acme.last.is_none() && acme.value.is_none());
    assert_eq!(acme.currency, f.eur);
    let v = page.rows[1].last.as_ref().unwrap();
    assert_eq!(
        (v.rate, v.date, v.age_days, v.stale),
        (dec!(95.2), d(2026, 11, 1), Some(38), true)
    );
    assert_eq!(page.rows[1].quantity, dec!(12.375));
    let u = page.rows[2].last.as_ref().unwrap();
    assert_eq!((u.rate, u.stale), (dec!(0.92), false));
}

#[test]
fn feat_prices_ac5_as_of_date() {
    let Ac1 { f, vwce, .. } = ac1_book();
    put(
        &f,
        vwce,
        f.eur,
        d(2026, 10, 14),
        dec!(90),
        PriceSource::User,
    );
    let page = update(&f, d(2026, 10, 15), false);
    let row = page.rows.iter().find(|r| r.commodity == vwce).unwrap();
    assert_eq!(row.last.as_ref().unwrap().rate, dec!(90));
}

#[test]
fn feat_prices_ac2_row_after_save_and_undo() {
    let Ac1 { f, vwce, .. } = ac1_book();
    let today = d(2026, 12, 9);
    f.session
        .set_price(
            Origin::Desktop,
            PriceDraft {
                commodity: vwce,
                currency: f.eur,
                date: today,
                value: dec!(98.41),
                source: PriceSource::User,
            },
            Some(today),
        )
        .unwrap();
    let page = update(&f, today, false);
    let row = page.rows.iter().find(|r| r.commodity == vwce).unwrap();
    let last = row.last.as_ref().unwrap();
    assert_eq!(
        (last.rate, last.date, last.age_days, last.stale),
        (dec!(98.41), today, Some(0), false)
    );
    // 12.375 × 98.41 = 1,217.82375, rounded to EUR's scale.
    let value = row.value.clone().unwrap();
    assert_eq!((value.commodity(), value.amount()), (f.eur, dec!(1217.82)));
    f.session.undo(Origin::Desktop).unwrap();
    let page = update(&f, today, false);
    let row = page.rows.iter().find(|r| r.commodity == vwce).unwrap();
    let last = row.last.as_ref().unwrap();
    assert_eq!((last.rate, last.stale), (dec!(95.2), true));
}

#[test]
fn a_later_price_has_no_age() {
    // NearestInTime (the default policy) uses VWCE's 2026-11-01 price on 2026-10-15: it
    // lies after the chosen date, so it isn't "days old", though it is stale.
    let Ac1 { f, vwce, .. } = ac1_book();
    let page = update(&f, d(2026, 10, 15), false);
    let row = page.rows.iter().find(|r| r.commodity == vwce).unwrap();
    let last = row.last.as_ref().unwrap();
    assert_eq!(
        (last.date, last.age_days, last.stale),
        (d(2026, 11, 1), None, true)
    );
}

#[test]
fn feat_commodities_ac18_show_all_lists_every_security() {
    let f = Fixture::new();
    let new = Commodity::security(
        CommodityId::from_uuid(Uuid::from_u128(350)),
        "XETRA",
        "NEW",
        "New Fund",
        4,
    )
    .unwrap();
    let chf = Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(351)), "CHF").unwrap();
    f.book()
        .write(|w| {
            w.insert_commodity(&new)?;
            w.insert_commodity(&chf)
        })
        .unwrap();
    let today = d(2026, 12, 9);
    let page = update(&f, today, true);
    let row = page.rows.iter().find(|r| r.commodity == new.id()).unwrap();
    assert!(!row.held);
    assert!(page.rows.iter().all(|r| r.commodity != chf.id()));
    let page = update(&f, today, false);
    assert!(page.rows.iter().all(|r| r.commodity != new.id()));
}

#[test]
fn feat_prices_ac7_show_all_lists_oldf_not_held() {
    let Ac1 { f, oldf, .. } = ac1_book();
    let page = update(&f, d(2026, 12, 9), true);
    assert_eq!((page.held_total, page.total), (3, 4));
    let last = page.rows.last().unwrap();
    assert_eq!((last.commodity, last.held), (oldf, false));
    assert!(page.rows[..3].iter().all(|r| r.held));
}

#[test]
fn feat_prices_ac7_empty_book() {
    let f = Fixture::new();
    // the fixture has USD and ACME; use a book with neither held and none priceable
    let page = update(&f, d(2026, 12, 9), false);
    assert_eq!(page.total, 0);
    assert!(page.has_priceable);
    let bare = {
        let dir = tempfile::tempdir().unwrap();
        let clock = std::sync::Arc::new(common::TestClock::new("2026-03-01T08:00:00Z"));
        let book = kuducash_storage_sqlite::create_book(
            kuducash_storage_sqlite::NewBook {
                path: &dir.path().join("Bare.kuducash"),
                name: None,
                default_currency: "EUR",
                encryption: kuducash_storage_sqlite::Encryption::None,
                origin: Origin::Desktop,
            },
            clock.as_ref(),
        )
        .unwrap();
        let s = kuducash_app::session::BookSession::new(
            book,
            clock,
            std::sync::Arc::new(kuducash_app::RandomIds),
        );
        s.price_update_page(&q(d(2026, 12, 9), true), 0, 10)
            .unwrap()
    };
    assert_eq!((bare.total, bare.has_priceable), (0, false));
}

#[test]
fn feat_prices_ac16_row_currency_from_latest_price() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE");
    hold(&f, acct, d(2026, 10, 1), dec!(12.375));
    hold(&f, f.acme_shares, d(2026, 10, 1), dec!(1));
    put(
        &f,
        vwce,
        f.usd,
        d(2026, 12, 1),
        dec!(105),
        PriceSource::User,
    );
    put(
        &f,
        f.usd,
        f.eur,
        d(2026, 12, 1),
        dec!(0.92),
        PriceSource::User,
    );
    let page = update(&f, d(2026, 12, 9), false);
    let row = page.rows.iter().find(|r| r.commodity == vwce).unwrap();
    assert_eq!(row.currency, f.usd);
    let value = row.value.clone().unwrap();
    assert_eq!((value.commodity(), value.amount()), (f.usd, dec!(1299.38)));
    let acme = page.rows.iter().find(|r| r.commodity == f.acme).unwrap();
    assert_eq!(acme.currency, f.eur);
}

#[test]
fn intermediate_currency_lists_both_prices() {
    let f = Fixture::new();
    let (gbp, _) = add_currency(&f, 3, "GBP");
    hold(&f, f.savings_us, d(2026, 12, 1), dec!(100.00));
    put(
        &f,
        f.usd,
        gbp,
        d(2026, 12, 9),
        dec!(0.79),
        PriceSource::User,
    );
    put(
        &f,
        gbp,
        f.eur,
        d(2026, 12, 9),
        dec!(1.17),
        PriceSource::User,
    );
    let page = update(&f, d(2026, 12, 9), true);
    let row = page.rows.iter().find(|r| r.commodity == f.usd).unwrap();
    let last = row.last.as_ref().unwrap();
    assert_eq!(last.used.len(), 2);
    assert_eq!(last.rate, dec!(0.9243));
}

#[test]
fn held_follows_the_chosen_date() {
    let f = Fixture::new();
    let (_, acct) = add_security(&f, 1, "VWCE");
    hold(&f, acct, d(2026, 6, 1), dec!(10));
    hold(&f, acct, d(2026, 7, 1), dec!(-10));
    hold(&f, acct, d(2026, 8, 1), dec!(3));
    assert_eq!(update(&f, d(2026, 6, 15), false).total, 1);
    assert_eq!(update(&f, d(2026, 7, 15), false).total, 0);
    assert_eq!(update(&f, d(2026, 8, 15), false).total, 1);
}

#[test]
fn negative_quantity_is_held() {
    let f = Fixture::new();
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 12, 1),
                "Overdraft",
                &[
                    (f.savings_us, dec!(-92.00), dec!(-100.00)),
                    (f.checking, dec!(92.00), dec!(92.00)),
                ],
            ),
        )
        .unwrap();
    let page = update(&f, d(2026, 12, 9), false);
    let row = &page.rows[0];
    assert!(row.held && row.quantity < dec!(0));
    assert!(row.value.clone().unwrap().amount() < dec!(0));
}

#[test]
fn default_currency_is_never_a_row() {
    let f = Fixture::new();
    let page = update(&f, d(2026, 12, 9), true);
    assert!(page.rows.iter().all(|r| r.commodity != f.eur));
}

#[test]
fn position_of_not_held_commodity() {
    let Ac1 { f, oldf, .. } = ac1_book();
    let pos = f
        .session
        .price_update_position(&q(d(2026, 12, 9), true), oldf)
        .unwrap();
    assert_eq!(
        pos,
        Some(kuducash_app::queries::prices::RowPosition {
            position: 3,
            held: false
        })
    );
    assert_eq!(
        f.session
            .price_update_position(&q(d(2026, 12, 9), true), f.eur)
            .unwrap(),
        None
    );
    let unknown = CommodityId::from_uuid(Uuid::from_u128(999));
    assert_eq!(
        f.session
            .price_update_position(&q(d(2026, 12, 9), true), unknown)
            .unwrap(),
        None
    );
}

#[test]
fn price_update_row_of_not_held_commodity() {
    let Ac1 { f, oldf, .. } = ac1_book();
    let row = f.session.price_update_row(oldf, d(2026, 12, 9)).unwrap();
    assert_eq!((row.quantity, row.held), (dec!(0), false));
    let unknown = CommodityId::from_uuid(Uuid::from_u128(999));
    assert_eq!(
        f.session
            .price_update_row(unknown, d(2026, 12, 9))
            .unwrap_err()
            .code(),
        "app.not_found"
    );
}

// --- commands (FEAT-PRICES 5, 6) ---

use kuducash_app::session::PriceEdit;

fn vwce_draft(f: &Fixture, date: jiff::civil::Date, value: rust_decimal::Decimal) -> PriceDraft {
    PriceDraft {
        commodity: f.acme,
        currency: f.eur,
        date,
        value,
        source: PriceSource::User,
    }
}

fn user_prices(f: &Fixture) -> Vec<Price> {
    f.book()
        .read(|r| r.prices())
        .unwrap()
        .into_iter()
        .filter(|p| p.source == PriceSource::User)
        .collect()
}

#[test]
fn feat_prices_ac2_user_price_and_undo() {
    let f = Fixture::new();
    let today = d(2026, 12, 9);
    let set = f
        .session
        .set_price(
            Origin::Desktop,
            vwce_draft(&f, today, dec!(98.41)),
            Some(today),
        )
        .unwrap()
        .value;
    assert_eq!(set.replaced, None);
    assert_eq!(user_prices(&f), vec![set.price]);
    f.session.undo(Origin::Desktop).unwrap();
    assert!(user_prices(&f).is_empty());
}

#[test]
fn feat_prices_ac3_set_price_reports_replaced_price() {
    let f = Fixture::new();
    let today = d(2026, 12, 9);
    let first = f
        .session
        .set_price(
            Origin::Desktop,
            vwce_draft(&f, today, dec!(98.41)),
            Some(today),
        )
        .unwrap()
        .value
        .price;
    let second = f
        .session
        .set_price(
            Origin::Desktop,
            vwce_draft(&f, today, dec!(98.50)),
            Some(today),
        )
        .unwrap()
        .value;
    assert_eq!(second.replaced.as_ref().unwrap().value, dec!(98.41));
    assert_eq!(second.price.id, first.id);
    assert_eq!(user_prices(&f).len(), 1);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(user_prices(&f), vec![first]);
}

#[test]
fn feat_prices_ac4_future_date_refused() {
    let f = Fixture::new();
    let err = f
        .session
        .set_price(
            Origin::Desktop,
            vwce_draft(&f, d(2026, 12, 10), dec!(98.41)),
            Some(d(2026, 12, 9)),
        )
        .unwrap_err();
    assert_eq!(err.code(), "price.future_date");
    assert!(f.book().read(|r| r.prices()).unwrap().is_empty());
    f.session
        .set_price(
            Origin::Import("csv".into()),
            vwce_draft(&f, d(2026, 12, 10), dec!(98.41)),
            None,
        )
        .unwrap();
}

#[test]
fn feat_prices_ac10_edit_import_becomes_user() {
    let f = Fixture::new();
    let mut import = vwce_draft(&f, d(2026, 12, 1), dec!(101.00));
    import.source = PriceSource::Import;
    let old = f
        .session
        .set_price(Origin::Import("csv".into()), import, None)
        .unwrap()
        .value
        .price;
    let edit = PriceEdit {
        currency: f.eur,
        date: d(2026, 12, 1),
        value: dec!(100.00),
    };
    let done = f
        .session
        .edit_price(Origin::Desktop, old.id, edit, Some(d(2026, 12, 9)))
        .unwrap();
    assert_eq!(done.value.price.id, old.id);
    assert_eq!(done.value.price.source, PriceSource::User);
    assert_eq!(done.value.price.value, dec!(100.00));
    assert_eq!(done.value.replaced, None);
    assert_eq!(f.entry(done.seq).summary.key, "history.edit_price");
}

#[test]
fn edit_onto_existing_user_price_replaces_it_and_undo_restores_both() {
    let f = Fixture::new();
    let user = f
        .session
        .set_price(
            Origin::Desktop,
            vwce_draft(&f, d(2026, 12, 2), dec!(98.00)),
            None,
        )
        .unwrap()
        .value
        .price;
    let mut import = vwce_draft(&f, d(2026, 12, 1), dec!(101.00));
    import.source = PriceSource::Import;
    let imported = f
        .session
        .set_price(Origin::Import("csv".into()), import, None)
        .unwrap()
        .value
        .price;
    let before = f.book().read(|r| r.prices()).unwrap();
    let edit = PriceEdit {
        currency: f.eur,
        date: d(2026, 12, 2),
        value: dec!(99.00),
    };
    let set = f
        .session
        .edit_price(Origin::Desktop, imported.id, edit, None)
        .unwrap()
        .value;
    assert_eq!(set.replaced.as_ref().unwrap().id, user.id);
    let users = user_prices(&f);
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].id, imported.id);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(f.book().read(|r| r.prices()).unwrap(), before);
}

#[test]
fn edit_transaction_price_is_refused() {
    let f = Fixture::new();
    usd_transfer(&f, d(2026, 12, 5), dec!(0.92));
    let derived = f.book().read(|r| r.prices()).unwrap().remove(0);
    let edit = PriceEdit {
        currency: f.eur,
        date: d(2026, 12, 5),
        value: dec!(1),
    };
    let err = f
        .session
        .edit_price(Origin::Desktop, derived.id, edit, None)
        .unwrap_err();
    assert_eq!(err.code(), "app.derived_price");
}

#[test]
fn edit_online_price_is_refused() {
    let f = Fixture::new();
    let mut online = vwce_draft(&f, d(2026, 12, 1), dec!(101));
    online.source = PriceSource::Online;
    let p = f
        .session
        .set_price(Origin::Desktop, online, None)
        .unwrap()
        .value
        .price;
    let edit = PriceEdit {
        currency: f.eur,
        date: d(2026, 12, 1),
        value: dec!(1),
    };
    let err = f
        .session
        .edit_price(Origin::Desktop, p.id, edit, None)
        .unwrap_err();
    assert_eq!(err.code(), "price.not_editable");
}

#[test]
fn feat_prices_ac12_core_refusals() {
    let f = Fixture::new();
    let today = Some(d(2026, 12, 9));
    let mut same = vwce_draft(&f, d(2026, 12, 1), dec!(1));
    same.currency = f.acme;
    let err = f
        .session
        .set_price(Origin::Desktop, same, today)
        .unwrap_err();
    assert!(matches!(
        err,
        kuducash_app::AppError::Price(ref e)
            if e.contains(&kuducash_domain::price::PriceError::SameCommodity)
    ));
    let err = f
        .session
        .set_price(
            Origin::Desktop,
            vwce_draft(&f, d(2026, 12, 1), dec!(0)),
            today,
        )
        .unwrap_err();
    assert!(matches!(
        err,
        kuducash_app::AppError::Price(ref e) if e == &[kuducash_domain::price::PriceError::NotPositive]
    ));
    let err = f
        .session
        .set_price(
            Origin::Desktop,
            vwce_draft(&f, d(2026, 12, 10), dec!(1)),
            today,
        )
        .unwrap_err();
    assert_eq!(err.code(), "price.future_date");
}

#[test]
fn feat_prices_ac11_delete_and_undo_keeps_id() {
    let f = Fixture::new();
    let p = f
        .session
        .set_price(
            Origin::Desktop,
            vwce_draft(&f, d(2026, 12, 1), dec!(98)),
            None,
        )
        .unwrap()
        .value
        .price;
    f.session.delete_price(Origin::Desktop, p.id).unwrap();
    assert!(user_prices(&f).is_empty());
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(user_prices(&f), vec![p]);
}

#[test]
fn user_price_on_ignores_except() {
    let f = Fixture::new();
    let date = d(2026, 12, 1);
    let p = f
        .session
        .set_price(Origin::Desktop, vwce_draft(&f, date, dec!(98)), None)
        .unwrap()
        .value
        .price;
    assert_eq!(
        f.session.user_price_on(f.acme, f.eur, date, None).unwrap(),
        Some(p.clone())
    );
    assert_eq!(
        f.session
            .user_price_on(f.acme, f.eur, date, Some(p.id))
            .unwrap(),
        None
    );
}

// --- online prices and the row currency (FEAT-PRICE-PROVIDERS-AC9) ---

#[test]
fn feat_price_providers_ac9_online_price_keeps_row_currency() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE");
    hold(&f, acct, d(2026, 10, 1), dec!(10));
    put(
        &f,
        vwce,
        f.eur,
        d(2026, 12, 1),
        dec!(95.00),
        PriceSource::User,
    );
    put(
        &f,
        vwce,
        f.usd,
        d(2026, 12, 21),
        dec!(105.20),
        PriceSource::Online,
    );
    let today = d(2026, 12, 21);
    let page = update(&f, today, false);
    let row = page.rows.iter().find(|r| r.commodity == vwce).unwrap();
    assert_eq!(row.currency, f.eur);
    let last = row.last.as_ref().unwrap();
    assert_eq!((last.rate, last.stale), (dec!(95.00), true));
}

#[test]
fn feat_price_providers_ac9_online_price_converts_through_usd() {
    // No direct EUR price: rule 10 goes through USD, the currency of the Online price.
    // (With a direct EUR price, DOM-PRICE rule 10 never applies; rule 9 keeps the direct one.)
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE");
    hold(&f, acct, d(2026, 10, 1), dec!(10));
    let today = d(2026, 12, 21);
    put(&f, vwce, f.usd, today, dec!(105.20), PriceSource::Online);
    let page = update(&f, today, false);
    let row = page.rows.iter().find(|r| r.commodity == vwce).unwrap();
    assert_eq!((row.currency, row.last.is_none()), (f.eur, true));

    put(&f, f.usd, f.eur, today, dec!(0.92), PriceSource::User);
    let page = update(&f, today, false);
    let row = page.rows.iter().find(|r| r.commodity == vwce).unwrap();
    assert_eq!(row.currency, f.eur);
    assert_eq!(row.last.as_ref().unwrap().rate, dec!(96.784));
}

#[test]
fn feat_price_providers_ac9_only_online_prices_fall_back_to_default_currency() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE");
    hold(&f, acct, d(2026, 10, 1), dec!(10));
    put(
        &f,
        vwce,
        f.usd,
        d(2026, 12, 21),
        dec!(105.20),
        PriceSource::Online,
    );
    let page = update(&f, d(2026, 12, 21), false);
    let row = page.rows.iter().find(|r| r.commodity == vwce).unwrap();
    assert_eq!(row.currency, f.eur);
}

#[test]
fn has_provider_reference_flag() {
    use kuducash_app::session::{LookupDraft, ProviderDraft};
    let Ac1 { f, vwce, .. } = ac1_book();
    let flags = |f: &Fixture| {
        update(f, d(2026, 12, 9), false)
            .rows
            .iter()
            .map(|r| (r.commodity, r.has_provider_reference))
            .collect::<Vec<_>>()
    };
    assert!(flags(&f).iter().all(|(_, has)| !has));
    let p = f
        .session
        .create_price_provider(ProviderDraft {
            name: "Bank".into(),
            source: "return 1".into(),
            allowed_hosts: vec!["api.example.com".into()],
        })
        .unwrap();
    f.session
        .set_price_lookup(
            Origin::Desktop,
            vwce,
            LookupDraft {
                provider: Some(p.id),
                isin: None,
                params: vec![],
            },
        )
        .unwrap();
    // A reference to a provider counts, whichever row it is on; the others stay false.
    assert_eq!(
        flags(&f)
            .into_iter()
            .filter(|(_, has)| *has)
            .map(|(c, _)| c)
            .collect::<Vec<_>>(),
        vec![vwce]
    );
}
