use crate::common;
use common::*;
use jiff::civil::Date;
use kuducash_domain::book::PricePolicy::{self, *};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::PriceSource::*;
use kuducash_domain::price::*;
use rust_decimal_macros::dec;

fn rate(t: &PriceTable, c: &Commodity, cur: &Commodity, d: Date, p: PricePolicy) -> Rate {
    match t.price_at(c.id(), cur.id(), d, p) {
        PriceLookup::Found(r) => r,
        PriceLookup::Missing => panic!("missing"),
    }
}

fn missing(t: &PriceTable, c: &Commodity, cur: &Commodity, d: Date, p: PricePolicy) -> bool {
    matches!(t.price_at(c.id(), cur.id(), d, p), PriceLookup::Missing)
}

#[test]
fn identity_rate_is_one() {
    let r = rate(
        &table(vec![]),
        &eur(),
        &eur(),
        date(2026, 3, 1),
        NearestInTime,
    );
    assert_eq!((r.value, r.prices_used.len(), r.stale), (dec!(1), 0, false));
}

#[test]
fn no_prices_is_missing() {
    assert!(missing(
        &table(vec![]),
        &acme(),
        &eur(),
        date(2026, 3, 1),
        NearestInTime
    ));
}

#[test]
fn dom_price_ac5_policies() {
    let t = table(vec![
        price(1, &acme(), &eur(), date(2026, 3, 1), dec!(100), User),
        price(2, &acme(), &eur(), date(2026, 3, 10), dec!(110), User),
    ]);
    assert_eq!(
        rate(&t, &acme(), &eur(), date(2026, 3, 4), NearestInTime).value,
        dec!(100)
    );
    assert_eq!(
        rate(&t, &acme(), &eur(), date(2026, 3, 8), NearestInTime).value,
        dec!(110)
    );
    assert_eq!(
        rate(&t, &acme(), &eur(), date(2026, 3, 8), LatestOnOrBefore).value,
        dec!(100)
    );
    assert!(missing(
        &t,
        &acme(),
        &eur(),
        date(2026, 2, 28),
        LatestOnOrBefore
    ));
}

#[test]
fn dom_price_ac6_distance_tie_takes_earlier_date() {
    let t = table(vec![
        price(1, &acme(), &eur(), date(2026, 3, 1), dec!(100), User),
        price(2, &acme(), &eur(), date(2026, 3, 7), dec!(110), User),
    ]);
    let r = rate(&t, &acme(), &eur(), date(2026, 3, 4), NearestInTime);
    assert_eq!(
        (r.value, r.prices_used[0].date),
        (dec!(100), date(2026, 3, 1))
    );
    assert_eq!(r.prices_used[0].id, pid(1));
}

#[test]
fn dom_price_ac7_inverse_price() {
    let t = table(vec![price(
        1,
        &eur(),
        &usd(),
        date(2026, 3, 1),
        dec!(1.25),
        User,
    )]);
    let r = rate(&t, &usd(), &eur(), date(2026, 3, 1), NearestInTime);
    assert_eq!((r.value, r.prices_used[0].inverse), (dec!(0.8), true));
    let t = table(vec![price(
        1,
        &eur(),
        &usd(),
        date(2026, 3, 1),
        dec!(3),
        User,
    )]);
    assert_eq!(
        rate(&t, &usd(), &eur(), date(2026, 3, 1), NearestInTime)
            .value
            .to_string(),
        "0.3333333333333333"
    );
}

#[test]
fn dom_price_ac8_user_price_beats_transaction_price() {
    let t = table(vec![
        price(1, &acme(), &eur(), date(2026, 3, 1), dec!(100), Transaction),
        price(2, &acme(), &eur(), date(2026, 3, 1), dec!(105), User),
    ]);
    assert_eq!(
        rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime).value,
        dec!(105)
    );
}

#[test]
fn source_precedence_transaction_import_online() {
    let t = table(vec![
        price(1, &acme(), &eur(), date(2026, 3, 1), dec!(1), Online),
        price(2, &acme(), &eur(), date(2026, 3, 1), dec!(2), Import),
    ]);
    assert_eq!(
        rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime).value,
        dec!(2)
    );
}

#[test]
fn direct_beats_inverse_on_the_same_date_and_later_transaction_wins() {
    let t = table(vec![
        price(1, &eur(), &usd(), date(2026, 3, 1), dec!(1.25), User),
        price(2, &usd(), &eur(), date(2026, 3, 1), dec!(0.81), Import),
    ]);
    assert_eq!(
        rate(&t, &usd(), &eur(), date(2026, 3, 1), NearestInTime).value,
        dec!(0.81)
    );
    let t = table(vec![
        price(5, &acme(), &eur(), date(2026, 3, 1), dec!(100), Transaction),
        price(6, &acme(), &eur(), date(2026, 3, 1), dec!(101), Transaction),
    ]);
    assert_eq!(
        rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime).value,
        dec!(101)
    );
}

#[test]
fn same_entered_at_transaction_prices_order_by_transaction_id() {
    let mut a = price(5, &acme(), &eur(), date(2026, 3, 1), dec!(100), Transaction);
    let mut b = price(6, &acme(), &eur(), date(2026, 3, 1), dec!(101), Transaction);
    a.entered_at = ts(1);
    b.entered_at = ts(1);
    b.transaction = Some(tid(4)); // earlier transaction id than a's tid(5)
    let t = table(vec![a, b]);
    assert_eq!(
        rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime).value,
        dec!(100)
    );
}

#[test]
fn one_intermediate_currency_only() {
    let t = table(vec![
        price(1, &acme(), &usd(), date(2026, 3, 1), dec!(50), User),
        price(2, &usd(), &eur(), date(2026, 3, 1), dec!(0.92), User),
    ]);
    let r = rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime);
    assert_eq!((r.value, r.prices_used.len()), (dec!(46.00), 2));
    assert_eq!(
        r.prices_used.iter().map(|u| u.id).collect::<Vec<_>>(),
        vec![pid(1), pid(2)]
    );
    let t = table(vec![
        price(1, &acme(), &usd(), date(2026, 3, 1), dec!(50), User),
        price(2, &usd(), &bhd(), date(2026, 3, 1), dec!(0.38), User),
        price(3, &bhd(), &eur(), date(2026, 3, 1), dec!(2.4), User),
    ]);
    assert!(missing(
        &t,
        &acme(),
        &eur(),
        date(2026, 3, 1),
        NearestInTime
    ));
}

#[test]
fn intermediate_through_an_inverse_price() {
    // EUR→USD 1.25 only on the second leg: ACME→USD 50, USD→EUR = 1/1.25 = 0.8 → 40
    let t = table(vec![
        price(1, &acme(), &usd(), date(2026, 3, 1), dec!(50), User),
        price(2, &eur(), &usd(), date(2026, 3, 1), dec!(1.25), User),
    ]);
    assert_eq!(
        rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime).value,
        dec!(40)
    );
}

#[test]
fn intermediate_currency_is_the_one_of_the_best_price() {
    // ACME has a USD price on 03-01 and a BHD price on 02-01; USD is nearer, so M = USD
    let t = table(vec![
        price(1, &acme(), &usd(), date(2026, 3, 1), dec!(50), User),
        price(2, &acme(), &bhd(), date(2026, 2, 1), dec!(19), User),
        price(3, &usd(), &eur(), date(2026, 3, 1), dec!(0.9), User),
        price(4, &bhd(), &eur(), date(2026, 3, 1), dec!(2.4), User),
    ]);
    assert_eq!(
        rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime).value,
        dec!(45)
    );
}

#[test]
fn stale_thresholds_by_kind() {
    let t = table(vec![
        price(1, &usd(), &eur(), date(2026, 3, 1), dec!(0.9), User),
        price(2, &acme(), &eur(), date(2026, 3, 1), dec!(100), User),
    ]);
    assert!(!rate(&t, &usd(), &eur(), date(2026, 3, 4), NearestInTime).stale);
    assert!(rate(&t, &usd(), &eur(), date(2026, 3, 5), NearestInTime).stale);
    assert!(!rate(&t, &acme(), &eur(), date(2026, 3, 8), NearestInTime).stale);
    assert!(rate(&t, &acme(), &eur(), date(2026, 3, 9), NearestInTime).stale);
}

#[test]
fn a_future_price_is_used_but_stale() {
    let t = table(vec![price(
        1,
        &acme(),
        &eur(),
        date(2024, 1, 1),
        dec!(100),
        User,
    )]);
    let r = rate(&t, &acme(), &eur(), date(2020, 1, 1), NearestInTime);
    assert_eq!((r.value, r.stale), (dec!(100), true));
}
