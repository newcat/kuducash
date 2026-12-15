use crate::common;
use common::*;
use kuducash_domain::book::PricePolicy::*;
use kuducash_domain::money::{Commodity, Money, format_amount};
use kuducash_domain::price::PriceSource::*;
use kuducash_domain::price::*;
use rust_decimal_macros::dec;

#[test]
fn exact_valuation_needs_no_price() {
    let v = table(vec![])
        .value_of(
            Money::new(dec!(12.34), eur().id()),
            eur().id(),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap();
    assert_eq!(v.status, ValuationStatus::Exact);
    assert_eq!(v.amount.unwrap().amount(), dec!(12.34));
    assert!(v.prices_used.is_empty());
}

#[test]
fn dom_price_ac9_converted_through_usd() {
    let t = table(vec![
        price(1, &acme(), &usd(), date(2026, 3, 1), dec!(50), User),
        price(2, &usd(), &eur(), date(2026, 3, 1), dec!(0.92), User),
    ]);
    let v = t
        .value_of(
            Money::new(dec!(10.0000), acme().id()),
            eur().id(),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap();
    assert_eq!(v.status, ValuationStatus::Converted);
    let amount = v.amount.unwrap();
    assert_eq!(amount.commodity(), eur().id());
    assert_eq!(
        format_amount(amount.amount(), eur().scale()).unwrap(),
        "460.00"
    );
    assert_eq!(
        v.prices_used.iter().map(|u| u.id).collect::<Vec<_>>(),
        vec![pid(1), pid(2)]
    );
}

#[test]
fn converted_amounts_round_half_even_to_the_target_scale() {
    let t = table(vec![price(
        1,
        &usd(),
        &eur(),
        date(2026, 3, 1),
        dec!(0.5),
        User,
    )]);
    let v = t
        .value_of(
            Money::new(dec!(0.05), usd().id()),
            eur().id(),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap();
    assert_eq!(v.amount.unwrap().amount(), dec!(0.02)); // 0.025 → 0.02
}

#[test]
fn dom_price_ac10_missing_has_no_amount() {
    let v = table(vec![])
        .value_of(
            Money::new(dec!(10.0000), acme().id()),
            eur().id(),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap();
    assert_eq!((v.status, v.amount), (ValuationStatus::Missing, None));
}

#[test]
fn dom_price_ac11_stale_still_computed() {
    let t = table(vec![price(
        1,
        &acme(),
        &eur(),
        date(2026, 3, 1),
        dec!(100),
        User,
    )]);
    let v = t
        .value_of(
            Money::new(dec!(1.0000), acme().id()),
            eur().id(),
            date(2026, 3, 31),
            NearestInTime,
        )
        .unwrap();
    assert_eq!(v.status, ValuationStatus::Stale);
    assert_eq!(v.amount.unwrap().amount(), dec!(100.00));
    assert_eq!(v.prices_used[0].date, date(2026, 3, 1));
}

#[test]
fn dom_price_ac12_incomplete_aggregate() {
    let xyz = Commodity::security(cid(11), "OTC", "XYZ", "Xyz", 4).unwrap();
    let t = table_with(
        vec![price(1, &usd(), &eur(), date(2026, 3, 1), dec!(0.9), User)],
        std::slice::from_ref(&xyz),
    );
    let a = t
        .value_total(
            [
                Money::new(dec!(100.00), eur().id()),
                Money::new(dec!(50.00), usd().id()),
                Money::new(dec!(10.0000), xyz.id()),
            ],
            eur().id(),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap();
    assert!(a.is_incomplete());
    assert_eq!(a.status, ValuationStatus::Missing);
    assert_eq!(
        format_amount(a.known.amount(), eur().scale()).unwrap(),
        "145.00"
    );
    assert_eq!(a.unconverted, vec![Money::new(dec!(10.0000), xyz.id())]);
    assert_eq!(
        a.prices_used.iter().map(|u| u.id).collect::<Vec<_>>(),
        vec![pid(1)]
    );
}

#[test]
fn dom_price_ac13_group_then_convert_then_round() {
    let t = table(vec![price(
        1,
        &bhd(),
        &eur(),
        date(2026, 3, 1),
        dec!(1),
        User,
    )]);
    let a = t
        .value_total(
            [
                Money::new(dec!(0.005), bhd().id()),
                Money::new(dec!(0.005), bhd().id()),
            ],
            eur().id(),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap();
    assert_eq!(
        format_amount(a.known.amount(), eur().scale()).unwrap(),
        "0.01"
    );
    assert_eq!(a.status, ValuationStatus::Converted);
    assert!(!a.is_incomplete());
}

#[test]
fn aggregate_status_is_the_worst_part_and_prices_are_listed_once() {
    let t = table(vec![
        price(1, &usd(), &eur(), date(2026, 3, 1), dec!(0.9), User),
        price(2, &acme(), &eur(), date(2026, 2, 1), dec!(100), User),
    ]);
    let a = t
        .value_total(
            [
                Money::new(dec!(1.00), usd().id()),
                Money::new(dec!(2.00), usd().id()),
                Money::new(dec!(1.0000), acme().id()),
                Money::new(dec!(5.00), eur().id()),
            ],
            eur().id(),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap();
    assert_eq!(a.status, ValuationStatus::Stale); // ACME's price is 28 days away
    assert_eq!(a.known.amount(), dec!(107.70));
    assert_eq!(a.prices_used.len(), 2);
}

#[test]
fn empty_aggregate_is_exact_zero() {
    let a = table(vec![])
        .value_total([], eur().id(), date(2026, 3, 1), NearestInTime)
        .unwrap();
    assert_eq!(
        (a.status, a.known.amount().is_zero()),
        (ValuationStatus::Exact, true)
    );
}

#[test]
fn target_must_be_a_known_currency() {
    let e = table(vec![])
        .value_of(
            Money::new(dec!(1.00), eur().id()),
            acme().id(),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap_err();
    assert_eq!(e.code(), "price.currency_not_a_currency");
    let e = table(vec![])
        .value_of(
            Money::new(dec!(1.00), eur().id()),
            cid(99),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap_err();
    assert_eq!(e.code(), "price.unknown_commodity");
}

#[test]
fn status_order_worst_is_max() {
    use ValuationStatus::*;
    assert!(Exact < Converted && Converted < Stale && Stale < Missing);
}

#[test]
fn dom_price_ac16_zero_holding_without_a_price_keeps_the_total_complete() {
    // ACME bought in 2022, nothing held on 2021-12-31, and no price on or before it
    let t = table(vec![price(
        1,
        &acme(),
        &eur(),
        date(2022, 3, 1),
        dec!(100),
        Transaction,
    )]);
    let a = t
        .value_total(
            [
                Money::new(dec!(5000.00), eur().id()),
                Money::new(dec!(0.0000), acme().id()),
            ],
            eur().id(),
            date(2021, 12, 31),
            LatestOnOrBefore,
        )
        .unwrap();
    assert_eq!(a.status, ValuationStatus::Exact);
    assert!(!a.is_incomplete());
    assert!(a.unconverted.is_empty());
    assert_eq!(
        format_amount(a.known.amount(), eur().scale()).unwrap(),
        "5000.00"
    );
}

#[test]
fn dom_price_ac16_zero_holding_with_an_old_price_doesnt_make_the_total_stale() {
    // all ACME sold on 2023-06-01; net worth on 2026-12-05
    let t = table(vec![price(
        1,
        &acme(),
        &eur(),
        date(2023, 6, 1),
        dec!(120),
        Transaction,
    )]);
    let a = t
        .value_total(
            [
                Money::new(dec!(5000.00), eur().id()),
                Money::new(dec!(0.0000), acme().id()),
            ],
            eur().id(),
            date(2026, 12, 5),
            NearestInTime,
        )
        .unwrap();
    assert_eq!(a.status, ValuationStatus::Exact);
    assert!(a.prices_used.is_empty());
}

#[test]
fn amounts_that_cancel_to_zero_count_as_a_zero_holding() {
    let a = table(vec![])
        .value_total(
            [
                Money::new(dec!(3.0000), acme().id()),
                Money::new(dec!(-3.0000), acme().id()),
            ],
            eur().id(),
            date(2026, 3, 1),
            NearestInTime,
        )
        .unwrap();
    assert_eq!(
        (a.status, a.is_incomplete()),
        (ValuationStatus::Exact, false)
    );
}

fn flow(d: jiff::civil::Date, amount: Money, value: Money) -> FlowItem {
    FlowItem {
        date: d,
        amount,
        value,
    }
}

fn eur_usd_items() -> Vec<FlowItem> {
    let d = date(2026, 3, 1);
    vec![
        flow(
            d,
            Money::new(dec!(100.00), eur().id()),
            Money::new(dec!(100.00), eur().id()),
        ),
        flow(
            d,
            Money::new(dec!(50.00), usd().id()),
            Money::new(dec!(50.00), usd().id()),
        ),
    ]
}

#[test]
fn feat_search_ac6_flows_convert_at_post_date() {
    let t = table(vec![price(
        1,
        &usd(),
        &eur(),
        date(2026, 3, 1),
        dec!(0.90),
        User,
    )]);
    let total = t
        .flow_total(eur_usd_items(), eur().id(), NearestInTime)
        .unwrap();
    assert_eq!(total.known, Money::new(dec!(145.00), eur().id()));
    assert!(!total.is_incomplete());
    assert_eq!(total.status, ValuationStatus::Converted);
}

#[test]
fn feat_search_ac6_missing_rate_leaves_the_part_unconverted() {
    let total = table(vec![])
        .flow_total(eur_usd_items(), eur().id(), NearestInTime)
        .unwrap();
    assert_eq!(total.known, Money::new(dec!(100.00), eur().id()));
    assert_eq!(total.unconverted, vec![Money::new(dec!(50.00), usd().id())]);
    assert!(total.is_incomplete());
}

fn usd_flow(d: jiff::civil::Date, amount: rust_decimal::Decimal) -> FlowItem {
    flow(
        d,
        Money::new(amount, usd().id()),
        Money::new(amount, usd().id()),
    )
}

#[test]
fn feat_search_ac6_unconverted_parts_are_summed_per_commodity_across_dates() {
    let items = vec![
        usd_flow(date(2026, 3, 1), dec!(50.00)),
        usd_flow(date(2026, 4, 1), dec!(20.00)),
    ];
    let total = table(vec![])
        .flow_total(items, eur().id(), NearestInTime)
        .unwrap();
    assert_eq!(total.unconverted, vec![Money::new(dec!(70.00), usd().id())]);
}

#[test]
fn feat_search_ac6_unconverted_parts_netting_to_zero_across_dates_stay_incomplete() {
    let items = vec![
        usd_flow(date(2026, 3, 1), dec!(50.00)),
        usd_flow(date(2026, 4, 1), dec!(-50.00)),
    ];
    let total = table(vec![])
        .flow_total(items, eur().id(), NearestInTime)
        .unwrap();
    assert_eq!(total.unconverted, vec![Money::new(dec!(0.00), usd().id())]);
    assert!(total.is_incomplete());
}

#[test]
fn feat_search_ac6_a_part_zero_on_its_own_date_is_skipped_and_leaves_the_total_complete() {
    let items = vec![
        usd_flow(date(2026, 3, 1), dec!(50.00)),
        usd_flow(date(2026, 3, 1), dec!(-50.00)),
    ];
    let total = table(vec![])
        .flow_total(items, eur().id(), NearestInTime)
        .unwrap();
    assert!(total.unconverted.is_empty());
    assert!(!total.is_incomplete());
}

#[test]
fn the_transaction_value_is_used_when_its_currency_is_the_target() {
    let items = vec![flow(
        date(2026, 3, 1),
        Money::new(dec!(50.00), usd().id()),
        Money::new(dec!(46.00), eur().id()),
    )];
    let total = table(vec![])
        .flow_total(items, eur().id(), NearestInTime)
        .unwrap();
    assert_eq!(total.known, Money::new(dec!(46.00), eur().id()));
    assert_eq!(total.status, ValuationStatus::Exact);
    assert!(total.prices_used.is_empty());
}

#[test]
fn the_amount_wins_when_its_commodity_is_the_target() {
    let items = vec![flow(
        date(2026, 3, 1),
        Money::new(dec!(10.00), eur().id()),
        Money::new(dec!(99.00), usd().id()),
    )];
    let total = table(vec![])
        .flow_total(items, eur().id(), NearestInTime)
        .unwrap();
    assert_eq!(total.known, Money::new(dec!(10.00), eur().id()));
    assert!(total.unconverted.is_empty());
}

#[test]
fn same_commodity_and_date_convert_once() {
    let t = table(vec![price(
        1,
        &usd(),
        &eur(),
        date(2026, 3, 1),
        dec!(1),
        User,
    )]);
    let d = date(2026, 3, 1);
    let item = || {
        flow(
            d,
            Money::new(dec!(0.005), usd().id()),
            Money::new(dec!(0.005), usd().id()),
        )
    };
    let total = t
        .flow_total(vec![item(), item()], eur().id(), NearestInTime)
        .unwrap();
    // 0.010 rounded once; converting each item would give 0.00 + 0.00.
    assert_eq!(total.known, Money::new(dec!(0.01), eur().id()));
}

#[test]
fn different_dates_convert_at_their_own_rates() {
    let t = table(vec![
        price(1, &usd(), &eur(), date(2026, 3, 1), dec!(0.90), User),
        price(2, &usd(), &eur(), date(2026, 4, 1), dec!(0.80), User),
    ]);
    let u = |d| {
        flow(
            d,
            Money::new(dec!(100.00), usd().id()),
            Money::new(dec!(100.00), usd().id()),
        )
    };
    let total = t
        .flow_total(
            vec![u(date(2026, 3, 1)), u(date(2026, 4, 1))],
            eur().id(),
            NearestInTime,
        )
        .unwrap();
    assert_eq!(total.known, Money::new(dec!(170.00), eur().id()));
}
