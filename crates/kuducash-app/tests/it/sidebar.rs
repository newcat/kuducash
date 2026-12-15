use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::queries::sidebar::{CategoryPeriod, SidebarBalances, SidebarValue, SignMode};
use kuducash_app::session::{AccountDraft, CommodityChoice, PriceDraft, SecurityDraft};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::AccountId;
use kuducash_domain::money::Money;
use kuducash_domain::price::{PriceSource, ValuationStatus};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn pay(f: &Fixture, day: jiff::civil::Date, from: AccountId, to: AccountId, amount: Decimal) {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                day,
                "x",
                &[(to, amount, amount), (from, -amount, -amount)],
            ),
        )
        .unwrap();
}

fn value(b: &SidebarBalances, account: AccountId) -> &SidebarValue {
    &b.rows.iter().find(|r| r.account == account).unwrap().value
}

fn sidebar(f: &Fixture, today: jiff::civil::Date, period: CategoryPeriod) -> SidebarBalances {
    f.session
        .sidebar_balances(today, period, SignMode::Plain)
        .unwrap()
}

#[test]
fn feat_accounts_ac8_a_balance_leaves_out_upcoming_transactions() {
    let f = Fixture::new();
    pay(&f, d(2026, 3, 1), f.salary, f.checking, dec!(3180.25));
    pay(&f, d(2026, 3, 16), f.checking, f.groceries, dec!(950.00));
    let b = sidebar(&f, d(2026, 3, 15), CategoryPeriod::ThisMonth);
    assert_eq!(
        value(&b, f.checking),
        &SidebarValue::Balance(Money::new(dec!(3180.25), f.eur))
    );
}

#[test]
fn feat_accounts_ac9_a_category_shows_this_month() {
    let f = Fixture::new();
    pay(&f, d(2026, 2, 10), f.checking, f.groceries, dec!(400.00));
    pay(&f, d(2026, 3, 5), f.checking, f.groceries, dec!(412.80));
    let month = sidebar(&f, d(2026, 3, 15), CategoryPeriod::ThisMonth);
    assert_eq!(
        value(&month, f.groceries),
        &SidebarValue::Balance(Money::new(dec!(412.80), f.eur))
    );
    let year = sidebar(&f, d(2026, 3, 15), CategoryPeriod::ThisYear);
    assert_eq!(
        value(&year, f.groceries),
        &SidebarValue::Balance(Money::new(dec!(812.80), f.eur))
    );
    let none = sidebar(&f, d(2026, 3, 15), CategoryPeriod::None);
    assert_eq!(value(&none, f.groceries), &SidebarValue::NotShown);
}

#[test]
fn feat_accounts_ac10_a_holding_is_valued_with_its_price() {
    let f = Fixture::new();
    f.session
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
        .unwrap();
    let fresh = sidebar(&f, d(2026, 3, 1), CategoryPeriod::ThisMonth);
    let SidebarValue::Valued {
        valuation: v,
        holding: h,
    } = value(&fresh, f.acme_shares)
    else {
        panic!("expected a valuation");
    };
    assert_eq!(v.amount, Some(Money::new(dec!(1000.00), f.eur)));
    assert_eq!(v.status, ValuationStatus::Converted);
    assert_eq!(h.quantity, Money::new(dec!(5.0000), f.acme));
    assert_eq!(h.quantity.amount().scale(), 4, "shown as 5.0000");
    assert_eq!(h.unit_price, Some(Money::new(dec!(200), f.eur)));
    assert_eq!(h.price_date, Some(d(2026, 3, 1)));
    let old = sidebar(&f, d(2026, 3, 31), CategoryPeriod::ThisMonth);
    let SidebarValue::Valued {
        valuation: v,
        holding: h,
    } = value(&old, f.acme_shares)
    else {
        panic!("expected a valuation");
    };
    assert_eq!(v.status, ValuationStatus::Stale);
    assert_eq!(h.price_date, Some(d(2026, 3, 1)));

    // A holding without any price: shares moved in at no value.
    let vwce = f
        .session
        .create_security(
            Origin::Desktop,
            SecurityDraft {
                namespace: "XETRA".into(),
                symbol: "VWCE".into(),
                name: "Vanguard".into(),
                scale: 4,
            },
        )
        .unwrap()
        .value;
    let holding = f
        .session
        .create_account(
            Origin::Desktop,
            account(
                "VWCE",
                AccountClass::Asset,
                AccountKind::Investment,
                CommodityChoice::Existing(vwce.id()),
                None,
            ),
        )
        .unwrap()
        .value
        .id;
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 1),
                "Transfer in",
                &[
                    (holding, dec!(0.00), dec!(5.0000)),
                    (f.checking, dec!(0.00), dec!(0.00)),
                ],
            ),
        )
        .unwrap();
    let b = sidebar(&f, d(2026, 3, 1), CategoryPeriod::ThisMonth);
    let SidebarValue::Valued {
        valuation: v,
        holding: h,
    } = value(&b, holding)
    else {
        panic!("expected a valuation");
    };
    assert_eq!((v.status, &v.amount), (ValuationStatus::Missing, &None));
    assert_eq!((&h.unit_price, h.price_date), (&None, None));
    assert_eq!(h.quantity, Money::new(dec!(5.0000), vwce.id()));
}

fn account(
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    commodity: CommodityChoice,
    parent: Option<AccountId>,
) -> AccountDraft {
    AccountDraft {
        name: AccountName::parse(name).unwrap(),
        class,
        kind: Some(kind),
        commodity,
        parent,
        placeholder: false,
        hidden: false,
        code: None,
        description: None,
        notes: None,
        statement_ref: None,
    }
}

#[test]
fn a_parent_total_converts_its_children_and_shows_what_is_missing() {
    let f = Fixture::new();
    let create = |name, commodity, parent| {
        f.session
            .create_account(
                Origin::Desktop,
                account(
                    name,
                    AccountClass::Asset,
                    AccountKind::Other,
                    commodity,
                    parent,
                ),
            )
            .unwrap()
            .value
            .id
    };
    let group = create("Banks", CommodityChoice::Existing(f.eur), None);
    let eu = create("Bank EU", CommodityChoice::Existing(f.eur), Some(group));
    let us = create("Bank US", CommodityChoice::Existing(f.usd), Some(group));
    pay(&f, d(2026, 3, 1), f.salary, eu, dec!(100.00));
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.usd,
                d(2026, 3, 1),
                "US",
                &[
                    (us, dec!(50.00), dec!(50.00)),
                    (f.savings_us, dec!(-50.00), dec!(-50.00)),
                ],
            ),
        )
        .unwrap();
    let b = sidebar(&f, d(2026, 3, 1), CategoryPeriod::ThisMonth);
    let SidebarValue::Aggregate(a) = value(&b, group) else {
        panic!("expected an aggregate");
    };
    assert!(a.is_incomplete());
    assert_eq!(a.known, Money::new(dec!(100.00), f.eur));
    assert_eq!(a.unconverted, vec![Money::new(dec!(50.00), f.usd)]);
    f.session
        .set_price(
            Origin::Desktop,
            PriceDraft {
                commodity: f.usd,
                currency: f.eur,
                date: d(2026, 3, 1),
                value: dec!(0.92),
                source: PriceSource::User,
            },
            None,
        )
        .unwrap();
    let b = sidebar(&f, d(2026, 3, 1), CategoryPeriod::ThisMonth);
    let SidebarValue::Aggregate(a) = value(&b, group) else {
        panic!("expected an aggregate");
    };
    assert!(!a.is_incomplete());
    assert_eq!(a.known, Money::new(dec!(146.00), f.eur));
}

#[test]
fn net_worth_adds_assets_and_liabilities() {
    let f = Fixture::new();
    pay(&f, d(2026, 3, 1), f.salary, f.checking, dec!(100.00));
    f.session
        .set_price(
            Origin::Desktop,
            PriceDraft {
                commodity: f.usd,
                currency: f.eur,
                date: d(2026, 3, 1),
                value: dec!(0.92),
                source: PriceSource::User,
            },
            None,
        )
        .unwrap();
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 1),
                "Transfer",
                &[
                    (f.savings_us, dec!(920.00), dec!(1000.00)),
                    (f.salary, dec!(-920.00), dec!(-920.00)),
                ],
            ),
        )
        .unwrap();
    let b = sidebar(&f, d(2026, 3, 1), CategoryPeriod::ThisMonth);
    assert_eq!(b.net_worth.known, Money::new(dec!(1020.00), f.eur));
    assert!(!b.net_worth.is_incomplete());
}

#[test]
fn income_is_positive_in_plain_mode_and_negative_in_expert_mode() {
    let f = Fixture::new();
    pay(&f, d(2026, 3, 1), f.salary, f.checking, dec!(2500.00));
    let plain = sidebar(&f, d(2026, 3, 15), CategoryPeriod::ThisMonth);
    assert_eq!(
        value(&plain, f.salary),
        &SidebarValue::Balance(Money::new(dec!(2500.00), f.eur))
    );
    let expert = f
        .session
        .sidebar_balances(d(2026, 3, 15), CategoryPeriod::ThisMonth, SignMode::Expert)
        .unwrap();
    assert_eq!(
        value(&expert, f.salary),
        &SidebarValue::Balance(Money::new(dec!(-2500.00), f.eur))
    );
}

#[test]
fn feat_accounts_ac11_net_worth_converts_and_lists_what_is_missing() {
    let f = Fixture::new();
    pay(&f, d(2026, 3, 1), f.salary, f.checking, dec!(3180.25));
    let card = f
        .session
        .create_account(
            Origin::Desktop,
            account(
                "Credit card",
                AccountClass::Liability,
                AccountKind::CreditCard,
                CommodityChoice::Existing(f.eur),
                None,
            ),
        )
        .unwrap()
        .value
        .id;
    pay(&f, d(2026, 3, 1), card, f.groceries, dec!(312.40));
    let us_income = f
        .session
        .create_account(
            Origin::Desktop,
            account(
                "US salary",
                AccountClass::Income,
                AccountKind::Category,
                CommodityChoice::Existing(f.usd),
                None,
            ),
        )
        .unwrap()
        .value
        .id;
    // A transaction in USD only, so no USD price is derived.
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.usd,
                d(2026, 3, 1),
                "Pay",
                &[
                    (f.savings_us, dec!(1000.00), dec!(1000.00)),
                    (us_income, dec!(-1000.00), dec!(-1000.00)),
                ],
            ),
        )
        .unwrap();
    let b = sidebar(&f, d(2026, 3, 1), CategoryPeriod::ThisMonth);
    assert_eq!(b.net_worth.known, Money::new(dec!(2867.85), f.eur));
    assert!(b.net_worth.is_incomplete());
    assert_eq!(
        b.net_worth.unconverted,
        vec![Money::new(dec!(1000.00), f.usd)]
    );
    f.session
        .set_price(
            Origin::Desktop,
            PriceDraft {
                commodity: f.usd,
                currency: f.eur,
                date: d(2026, 3, 1),
                value: dec!(0.92),
                source: PriceSource::User,
            },
            None,
        )
        .unwrap();
    let b = sidebar(&f, d(2026, 3, 1), CategoryPeriod::ThisMonth);
    assert_eq!(b.net_worth.known, Money::new(dec!(3787.85), f.eur));
    assert!(!b.net_worth.is_incomplete());
}
