//! FEAT-SEARCH: the search page and total in the core.
use crate::common;

use common::*;
use jiff::civil::Date;
use kuducash_app::Origin;
use kuducash_app::queries::register::{RegisterScope, RowStatus};
use kuducash_app::queries::search::{
    SearchCriteria, SearchPage, SearchSort, SearchSortKey, SearchTotal,
};
use kuducash_app::queries::sidebar::SignMode;
use kuducash_app::session::{AccountDraft, CommodityChoice, PriceDraft};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::Money;
use kuducash_domain::price::PriceSource;
use kuducash_domain::search::SearchTerm;
use kuducash_domain::transaction::ReconcileState;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn today() -> Date {
    d(2026, 12, 11)
}

fn crit(words: &[&str]) -> SearchCriteria {
    SearchCriteria {
        terms: words.iter().map(|w| SearchTerm::word(w)).collect(),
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

fn scope(account: AccountId, include: bool) -> Option<RegisterScope> {
    Some(RegisterScope {
        account,
        include_subaccounts: include,
    })
}

fn page(f: &Fixture, c: &SearchCriteria) -> SearchPage {
    f.session.search_page(c, today(), 0, 500).unwrap()
}

fn total(f: &Fixture, c: &SearchCriteria) -> SearchTotal {
    f.session.search_total(c, today()).unwrap()
}

fn spent_received(t: SearchTotal) -> (Decimal, Decimal) {
    match t {
        SearchTotal::Flows { spent, received } => (spent.known.amount(), received.known.amount()),
        SearchTotal::Account { .. } => panic!("expected flows"),
    }
}

fn descriptions(p: &SearchPage) -> Vec<String> {
    p.rows
        .iter()
        .map(|r| r.description.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

fn new_account(
    f: &Fixture,
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    commodity: CommodityId,
    parent: Option<AccountId>,
) -> AccountId {
    f.session
        .create_account(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse(name).unwrap(),
                class,
                kind: Some(kind),
                commodity: CommodityChoice::Existing(commodity),
                parent,
                placeholder: false,
                hidden: false,
                code: None,
                description: None,
                notes: None,
                statement_ref: None,
            },
        )
        .unwrap()
        .value
        .id
}

fn expense(f: &Fixture, name: &str) -> AccountId {
    new_account(
        f,
        name,
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        None,
    )
}

fn add(
    f: &Fixture,
    day: Date,
    description: &str,
    from: AccountId,
    to: AccountId,
    amount: Decimal,
) -> kuducash_domain::transaction::Transaction {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                day,
                description,
                &[(from, -amount, -amount), (to, amount, amount)],
            ),
        )
        .unwrap()
        .value
}

struct Ac1 {
    f: Fixture,
    furniture: AccountId,
    card: AccountId,
    eating_out: AccountId,
}

/// The transactions of FEAT-SEARCH-AC1.
fn ac1() -> Ac1 {
    let f = Fixture::new();
    let furniture = expense(&f, "Furniture");
    let eating_out = expense(&f, "Eating out");
    let card = new_account(
        &f,
        "Credit card",
        AccountClass::Liability,
        AccountKind::CreditCard,
        f.eur,
        None,
    );
    add(
        &f,
        d(2026, 4, 12),
        "IKEA Möbel",
        f.checking,
        furniture,
        dec!(210.00),
    );
    add(&f, d(2026, 6, 1), "Ikea food", card, eating_out, dec!(8.50));
    Ac1 {
        f,
        furniture,
        card,
        eating_out,
    }
}

#[test]
fn feat_search_ac1_ikea_finds_both_newest_first() {
    let a = ac1();
    let p = page(&a.f, &crit(&["ikea"]));
    assert_eq!(p.total, 2);
    assert_eq!(descriptions(&p), ["Ikea food", "IKEA Möbel"]);
    assert_eq!(p.rows[0].from, [a.card]);
    assert_eq!(p.rows[0].to, [a.eating_out]);
    assert_eq!(p.rows[0].amount, Money::new(dec!(8.50), a.f.eur));
    assert_eq!(p.rows[1].from, [a.f.checking]);
    assert_eq!(p.rows[1].to, [a.furniture]);
    assert_eq!(p.rows[1].amount, Money::new(dec!(210.00), a.f.eur));
    assert!(p.rows[1].post_date == d(2026, 4, 12));
    for w in ["möbel", "mobel"] {
        let p = page(&a.f, &crit(&[w]));
        assert_eq!(descriptions(&p), ["IKEA Möbel"], "{w}");
    }
}

#[test]
fn feat_search_ac2_amounts() {
    let a = ac1();
    let mut c = crit(&["ikea"]);
    c.terms.push(SearchTerm::amount_word("210", dec!(210)));
    assert_eq!(descriptions(&page(&a.f, &c)), ["IKEA Möbel"]);
    for amount in [dec!(210.00), dec!(210)] {
        let mut c = crit(&[]);
        c.terms.push(SearchTerm::amount_word("210", amount));
        assert_eq!(descriptions(&page(&a.f, &c)), ["IKEA Möbel"]);
    }
    let mut c = crit(&[]);
    c.terms.push(SearchTerm::amount_word("21", dec!(21)));
    assert_eq!(page(&a.f, &c).total, 0);
}

#[test]
fn feat_search_ac3_note_match_is_returned_and_marked() {
    let f = Fixture::new();
    let gifts = expense(&f, "Gifts");
    let mut dr = draft(
        f.eur,
        d(2026, 5, 5),
        "Amazon",
        &[
            (f.checking, dec!(-20), dec!(-20)),
            (gifts, dec!(20), dec!(20)),
        ],
    );
    dr.notes = Some("birthday present".into());
    f.session.create_transaction(Origin::Desktop, dr).unwrap();
    let p = page(&f, &crit(&["birthday"]));
    assert_eq!(p.total, 1);
    let notes = p.rows[0].notes.as_ref().unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].text, "birthday");
    assert!(notes[0].marked);
    assert!(!notes[1].marked);
    // The notes line already shows the match: nothing more beneath it.
    assert!(p.rows[0].matched_line.is_none());
    // The description explains "amazon": the notes are still shown, unmarked.
    let p = page(&f, &crit(&["amazon"]));
    assert_eq!(
        texts(p.rows[0].notes.as_ref().unwrap()),
        [("birthday present", false)]
    );
    assert!(p.rows[0].matched_line.is_none());
}

fn texts(segments: &[kuducash_domain::search::TextSegment]) -> Vec<(&str, bool)> {
    segments
        .iter()
        .map(|s| (s.text.as_str(), s.marked))
        .collect()
}

#[test]
fn feat_search_ac26_notes_are_shown_and_a_hidden_match_follows_them() {
    let f = Fixture::new();
    let mut dr = draft(
        f.eur,
        d(2026, 5, 5),
        "REWE Markt",
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    dr.notes = Some("Weekly shop\nReceipt in drawer".into());
    dr.splits[1].memo = "milk".into();
    f.session.create_transaction(Origin::Desktop, dr).unwrap();

    let p = page(&f, &crit(&["rewe"]));
    assert_eq!(
        texts(p.rows[0].notes.as_ref().unwrap()),
        [("Weekly shop\nReceipt in drawer", false)]
    );
    assert!(p.rows[0].matched_line.is_none());

    let p = page(&f, &crit(&["shop"]));
    assert_eq!(
        texts(p.rows[0].notes.as_ref().unwrap()),
        [
            ("Weekly ", false),
            ("shop", true),
            ("\nReceipt in drawer", false)
        ]
    );
    assert!(p.rows[0].matched_line.is_none());

    let p = page(&f, &crit(&["milk"]));
    assert_eq!(
        texts(p.rows[0].matched_line.as_ref().unwrap()),
        [("milk", true)]
    );

    let p = page(&f, &crit(&["drawer"]));
    assert_eq!(
        texts(p.rows[0].matched_line.as_ref().unwrap()),
        [("Receipt in ", false), ("drawer", true)]
    );
}

#[test]
fn feat_search_blank_notes_are_not_shown() {
    let f = Fixture::new();
    let mut dr = draft(
        f.eur,
        d(2026, 5, 5),
        "REWE Markt",
        &[
            (f.checking, dec!(-1), dec!(-1)),
            (f.groceries, dec!(1), dec!(1)),
        ],
    );
    dr.notes = Some(" \n ".into());
    f.session.create_transaction(Origin::Desktop, dr).unwrap();
    assert!(page(&f, &crit(&["rewe"])).rows[0].notes.is_none());
}

fn rewe(f: &Fixture) -> AccountId {
    let groceries = f.groceries;
    add(
        f,
        d(2026, 3, 2),
        "REWE Markt",
        f.checking,
        groceries,
        dec!(42.50),
    );
    add(
        f,
        d(2026, 7, 14),
        "REWE City",
        f.checking,
        groceries,
        dec!(60.00),
    );
    add(
        f,
        d(2026, 11, 28),
        "REWE Markt",
        f.checking,
        groceries,
        dec!(310.30),
    );
    groceries
}

#[test]
fn feat_search_ac4_spent_and_received_and_groceries_total() {
    let f = Fixture::new();
    let groceries = rewe(&f);
    let mut c = crit(&["rewe"]);
    c.from = Some(d(2026, 1, 1));
    c.to = Some(d(2026, 12, 31));
    assert_eq!(spent_received(total(&f, &c)), (dec!(412.80), dec!(0.00)));
    c.account = scope(groceries, false);
    match total(&f, &c) {
        SearchTotal::Account { total } => assert_eq!(total.known.amount(), dec!(412.80)),
        t => panic!("{t:?}"),
    }
    let p = page(&f, &c);
    let amounts: Vec<Decimal> = p
        .rows
        .iter()
        .map(|r| r.account_amounts[0].amount())
        .collect();
    assert_eq!(amounts, [dec!(310.30), dec!(60.00), dec!(42.50)]);
    // The Checking register shows these as money out, signed in its own direction.
    c.account = scope(f.checking, false);
    assert_eq!(
        page(&f, &c).rows[0].account_amounts,
        [Money::new(dec!(-310.30), f.eur)]
    );
    assert_eq!(page(&f, &c).rows[0].status, Some(RowStatus::NotReconciled));
}

#[test]
fn feat_search_ac5_transfers_count_in_neither() {
    let f = Fixture::new();
    let savings = new_account(
        &f,
        "Savings",
        AccountClass::Asset,
        AccountKind::Bank,
        f.eur,
        None,
    );
    add(
        &f,
        d(2026, 5, 1),
        "REWE refund transfer",
        f.checking,
        savings,
        dec!(500.00),
    );
    let c = crit(&["rewe"]);
    assert_eq!(page(&f, &c).total, 1);
    assert_eq!(spent_received(total(&f, &c)), (dec!(0), dec!(0)));
}

fn usd_expense(f: &Fixture) {
    let shop = new_account(
        f,
        "US shopping",
        AccountClass::Expense,
        AccountKind::Category,
        f.usd,
        None,
    );
    add(
        f,
        d(2026, 5, 1),
        "Shop eur",
        f.checking,
        f.groceries,
        dec!(100.00),
    );
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.usd,
                d(2026, 5, 2),
                "Shop usd",
                &[
                    (f.savings_us, dec!(-50.00), dec!(-50.00)),
                    (shop, dec!(50.00), dec!(50.00)),
                ],
            ),
        )
        .unwrap();
}

#[test]
fn feat_search_ac6_mixed_currencies_and_missing_rate() {
    let f = Fixture::new();
    usd_expense(&f);
    f.session
        .set_price(
            Origin::Desktop,
            PriceDraft {
                commodity: f.usd,
                currency: f.eur,
                date: d(2026, 4, 1),
                value: dec!(0.90),
                source: PriceSource::User,
            },
            None,
        )
        .unwrap();
    assert_eq!(
        spent_received(total(&f, &crit(&["shop"]))),
        (dec!(145.00), dec!(0))
    );

    let g = Fixture::new();
    usd_expense(&g);
    match total(&g, &crit(&["shop"])) {
        SearchTotal::Flows { spent, .. } => {
            assert!(spent.is_incomplete());
            assert_eq!(spent.known.amount(), dec!(100.00));
            assert_eq!(spent.unconverted, [Money::new(dec!(50.00), g.usd)]);
        }
        t => panic!("{t:?}"),
    }
}

#[test]
fn feat_search_ac6_missing_rate_on_two_dates_is_one_unconverted_entry() {
    let f = Fixture::new();
    usd_expense(&f);
    let more = new_account(
        &f,
        "US more",
        AccountClass::Expense,
        AccountKind::Category,
        f.usd,
        None,
    );
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.usd,
                d(2026, 6, 2),
                "Shop usd later",
                &[
                    (f.savings_us, dec!(-20.00), dec!(-20.00)),
                    (more, dec!(20.00), dec!(20.00)),
                ],
            ),
        )
        .unwrap();
    match total(&f, &crit(&["shop"])) {
        SearchTotal::Flows { spent, .. } => {
            assert!(spent.is_incomplete());
            assert_eq!(spent.unconverted, [Money::new(dec!(70.00), f.usd)]);
        }
        t => panic!("{t:?}"),
    }
}

#[test]
fn feat_search_ac7_subaccounts() {
    let f = Fixture::new();
    let household = expense(&f, "Household");
    let sub = |name| {
        new_account(
            &f,
            name,
            AccountClass::Expense,
            AccountKind::Category,
            f.eur,
            Some(household),
        )
    };
    let (market, restaurants) = (sub("Market"), sub("Restaurants"));
    add(&f, d(2026, 1, 1), "A", f.checking, market, dec!(10));
    add(&f, d(2026, 1, 2), "B", f.checking, restaurants, dec!(20));
    add(&f, d(2026, 1, 3), "C", f.checking, household, dec!(5));
    let mut c = crit(&[]);
    c.account = scope(household, true);
    assert_eq!(descriptions(&page(&f, &c)), ["C", "B", "A"]);
    c.account = scope(household, false);
    assert_eq!(descriptions(&page(&f, &c)), ["C"]);
}

#[test]
fn feat_search_ac8_amount_range() {
    let a = ac1();
    let mut c = crit(&[]);
    c.amount_from = Some(dec!(100));
    c.amount_to = Some(dec!(250));
    assert_eq!(descriptions(&page(&a.f, &c)), ["IKEA Möbel"]);
    c.amount_from = Some(dec!(300));
    let e = a.f.session.search_page(&c, today(), 0, 10).unwrap_err();
    assert_eq!(e.code(), "search.amount_range");
    let e = a.f.session.search_total(&c, today()).unwrap_err();
    assert_eq!(e.code(), "search.amount_range");
}

#[test]
fn feat_search_ac9_status_on_account_and_refused_on_category() {
    let f = Fixture::new();
    add(&f, d(2026, 2, 1), "Plain", f.checking, f.groceries, dec!(5));
    let mut dr = draft(
        f.eur,
        d(2026, 2, 2),
        "Cleared one",
        &[
            (f.checking, dec!(-7), dec!(-7)),
            (f.groceries, dec!(7), dec!(7)),
        ],
    );
    dr.splits[0].reconcile = ReconcileState::Cleared;
    f.session.create_transaction(Origin::Desktop, dr).unwrap();
    let mut c = crit(&[]);
    c.account = scope(f.checking, false);
    c.status = Some(RowStatus::Cleared);
    let p = page(&f, &c);
    assert_eq!(descriptions(&p), ["Cleared one"]);
    assert_eq!(p.rows[0].status, Some(RowStatus::Cleared));
    c.status = Some(RowStatus::NotReconciled);
    assert_eq!(descriptions(&page(&f, &c)), ["Plain"]);
    // Groceries' split is not cleared in either.
    c.account = scope(f.groceries, false);
    c.status = Some(RowStatus::Cleared);
    let e = f.session.search_page(&c, today(), 0, 10).unwrap_err();
    assert_eq!(e.code(), "search.status_category");
    let e = f.session.search_total(&c, today()).unwrap_err();
    assert_eq!(e.code(), "search.status_category");
}

#[test]
fn feat_search_ac10_sort_over_all_results() {
    let f = Fixture::new();
    let drafts: Vec<_> = (0..600i16)
        .map(|i| {
            let day = d(2025, 1, 1) + jiff::Span::new().days(i);
            let amount = Decimal::from(700 - i);
            draft(
                f.eur,
                day,
                &format!("Pay {i}"),
                &[
                    (f.checking, -amount, -amount),
                    (f.groceries, amount, amount),
                ],
            )
        })
        .collect();
    f.session
        .create_transactions(Origin::Desktop, drafts)
        .unwrap();
    let mut c = crit(&[]);
    c.sort = SearchSort {
        key: SearchSortKey::Amount,
        descending: true,
    };
    let p = f.session.search_page(&c, today(), 0, 5).unwrap();
    assert_eq!(p.total, 600);
    assert_eq!(p.rows[0].amount.amount(), dec!(700));
    assert_eq!(p.rows[1].amount.amount(), dec!(699));
    c.sort.descending = false;
    let p = f.session.search_page(&c, today(), 0, 1).unwrap();
    assert_eq!(p.rows[0].amount.amount(), dec!(101));
    let p = f.session.search_page(&c, today(), 599, 10).unwrap();
    assert_eq!(p.rows.len(), 1);
    assert_eq!(p.rows[0].amount.amount(), dec!(700));
}

#[test]
fn feat_search_ac10_description_uses_the_language_collation() {
    let f = Fixture::new();
    for (i, name) in ["Zebra", "Ärztehaus", "Apfel"].into_iter().enumerate() {
        add(
            &f,
            d(2026, 1, 1 + i as i8),
            name,
            f.checking,
            f.groceries,
            dec!(1),
        );
    }
    let mut c = crit(&[]);
    c.language = "de".into();
    c.sort = SearchSort {
        key: SearchSortKey::Description,
        descending: false,
    };
    assert_eq!(descriptions(&page(&f, &c)), ["Apfel", "Ärztehaus", "Zebra"]);
    c.sort.descending = true;
    assert_eq!(descriptions(&page(&f, &c)), ["Zebra", "Ärztehaus", "Apfel"]);
}

#[test]
fn sort_ties_keep_canonical_order_in_the_keys_direction() {
    let f = Fixture::new();
    for day in 1..=3 {
        add(
            &f,
            d(2026, 1, day),
            "Same",
            f.checking,
            f.groceries,
            dec!(1),
        );
    }
    let mut c = crit(&[]);
    c.sort = SearchSort {
        key: SearchSortKey::Description,
        descending: false,
    };
    let asc: Vec<Date> = page(&f, &c).rows.iter().map(|r| r.post_date).collect();
    assert_eq!(asc, [d(2026, 1, 1), d(2026, 1, 2), d(2026, 1, 3)]);
    c.sort.descending = true;
    let desc: Vec<Date> = page(&f, &c).rows.iter().map(|r| r.post_date).collect();
    assert_eq!(desc, [d(2026, 1, 3), d(2026, 1, 2), d(2026, 1, 1)]);
}

#[test]
fn feat_search_ac11_open_account() {
    let f = Fixture::new();
    let equity = new_account(
        &f,
        "Opening",
        AccountClass::Equity,
        AccountKind::Other,
        f.eur,
        None,
    );
    add(
        &f,
        d(2026, 1, 1),
        "REWE Markt",
        f.checking,
        f.groceries,
        dec!(42.50),
    );
    // The AC's case: Groceries is the first split, Equity the second; neither is an
    // Asset or Liability, so the first split's account opens.
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 1, 2),
                "Opening",
                &[
                    (f.groceries, dec!(30), dec!(30)),
                    (equity, dec!(-30), dec!(-30)),
                ],
            ),
        )
        .unwrap();
    let p = page(&f, &crit(&[]));
    assert_eq!(p.rows[1].open_account, f.checking);
    assert_eq!(p.rows[0].open_account, f.groceries);
    let mut c = crit(&[]);
    c.account = scope(f.groceries, false);
    let p = page(&f, &c);
    assert!(p.rows.iter().all(|r| r.open_account == f.groceries));
}

#[test]
fn feat_search_ac13_no_criteria_lists_everything_newest_first() {
    let a = ac1();
    let p = page(&a.f, &crit(&[]));
    assert_eq!(descriptions(&p), ["Ikea food", "IKEA Möbel"]);
    assert_eq!(p.total, 2);
    assert_eq!(p.offset, 0);
    assert_eq!(page(&a.f, &crit(&["xyz"])).total, 0);
}

#[test]
fn empty_book_gives_zero() {
    let f = Fixture::new();
    let p = page(&f, &crit(&[]));
    assert_eq!((p.total, p.rows.len()), (0, 0));
    assert_eq!(spent_received(total(&f, &crit(&[]))), (dec!(0), dec!(0)));
}

#[test]
fn empty_phrase_terms_list_everything() {
    let a = ac1();
    for text in ["", "  "] {
        let mut c = crit(&[]);
        c.terms.push(SearchTerm::phrase(text));
        assert_eq!(page(&a.f, &c).total, 2, "{text:?}");
    }
}

#[test]
fn strasse_finds_strasse_with_eszett() {
    let f = Fixture::new();
    add(
        &f,
        d(2026, 1, 1),
        "Hauptstraße 5",
        f.checking,
        f.groceries,
        dec!(3),
    );
    for w in ["strasse", "straße", "STRASSE"] {
        assert_eq!(page(&f, &crit(&[w])).total, 1, "{w}");
    }
}

#[test]
fn feat_search_ac17_voided_and_upcoming() {
    let f = Fixture::new();
    add(
        &f,
        d(2026, 5, 5),
        "REWE a",
        f.checking,
        f.groceries,
        dec!(10.00),
    );
    let v = add(
        &f,
        d(2026, 5, 6),
        "REWE b",
        f.checking,
        f.groceries,
        dec!(99.00),
    );
    f.session
        .void_transaction(Origin::Desktop, v.id, "oops")
        .unwrap();
    add(
        &f,
        d(2027, 1, 5),
        "REWE c",
        f.checking,
        f.groceries,
        dec!(5.00),
    );
    let c = crit(&["rewe"]);
    let p = page(&f, &c);
    assert_eq!(descriptions(&p), ["REWE c", "REWE b", "REWE a"]);
    assert_eq!(
        p.rows.iter().map(|r| r.upcoming).collect::<Vec<_>>(),
        [true, false, false]
    );
    assert_eq!(
        p.rows.iter().map(|r| r.voided).collect::<Vec<_>>(),
        [false, true, false]
    );
    assert_eq!(p.rows[1].amount.amount(), dec!(99.00));
    assert_eq!(p.rows[1].from, [f.checking]);
    assert_eq!(p.rows[1].to, [f.groceries]);
    assert_eq!(spent_received(total(&f, &c)), (dec!(15.00), dec!(0)));
}

fn close_book() -> Fixture {
    let f = Fixture::new();
    let furniture = expense(&f, "Furniture");
    add(
        &f,
        d(2026, 3, 2),
        "REWE Markt",
        f.checking,
        f.groceries,
        dec!(42.50),
    );
    add(
        &f,
        d(2026, 4, 12),
        "IKEA Möbel",
        f.checking,
        furniture,
        dec!(210.00),
    );
    f
}

#[test]
fn feat_search_ac22_close_matches_find_reew() {
    let f = close_book();
    let mut c = crit(&["reew"]);
    assert_eq!(page(&f, &c).total, 0);
    c.close_matches = true;
    let p = page(&f, &c);
    assert_eq!(descriptions(&p), ["REWE Markt"]);
    assert_eq!(p.rows[0].description[0].text, "REWE");
    assert!(p.rows[0].description[0].marked);
    assert!(!p.rows[0].description[1].marked);
    let mut c = crit(&["möbbel"]);
    c.close_matches = true;
    assert_eq!(descriptions(&page(&f, &c)), ["IKEA Möbel"]);
}

#[test]
fn feat_search_ac24_close_total_includes_close_matches() {
    let f = close_book();
    let mut c = crit(&["reew"]);
    c.close_matches = true;
    c.from = Some(d(2026, 1, 1));
    c.to = Some(d(2026, 12, 31));
    assert_eq!(spent_received(total(&f, &c)), (dec!(42.50), dec!(0)));
    let mut c = crit(&[]);
    c.close_matches = true;
    c.terms.push(SearchTerm::phrase("reew markt"));
    assert_eq!(page(&f, &c).total, 0);
    let mut c = crit(&[]);
    c.close_matches = true;
    c.terms.push(SearchTerm::amount_word("42.51", dec!(42.51)));
    assert_eq!(page(&f, &c).total, 0);
    let mut c = crit(&["21O"]);
    c.close_matches = true;
    assert_eq!(page(&f, &c).total, 0);
}

#[test]
fn account_names_match_and_close_match() {
    let f = close_book();
    let p = page(&f, &crit(&["furniture"]));
    assert_eq!(descriptions(&p), ["IKEA Möbel"]);
    let mut c = crit(&["furnitue"]);
    assert_eq!(page(&f, &c).total, 0);
    c.close_matches = true;
    assert_eq!(page(&f, &c).total, 1);
}

#[test]
fn page_size_over_500_is_refused() {
    let f = Fixture::new();
    let e = f
        .session
        .search_page(&crit(&[]), today(), 0, 501)
        .unwrap_err();
    assert!(matches!(e, kuducash_app::AppError::PageSize));
    assert!(f.session.search_page(&crit(&[]), today(), 0, 0).is_err());
    assert!(f.session.search_page(&crit(&[]), today(), 0, 500).is_ok());
}

#[test]
fn debug_output_hides_the_search_text() {
    let a = ac1();
    let mut c = crit(&["secretword"]);
    c.amount_from = Some(dec!(123.45));
    let text = format!("{c:?}");
    assert!(
        !text.contains("secretword") && !text.contains("123.45"),
        "{text}"
    );
    let p = page(&a.f, &crit(&["ikea"]));
    let text = format!("{p:?}");
    assert!(!text.contains("IKEA") && !text.contains("210"), "{text}");
}

fn account_total(f: &Fixture, c: &SearchCriteria) -> kuducash_domain::price::AggregateValuation {
    match total(f, c) {
        SearchTotal::Account { total } => total,
        t => panic!("{t:?}"),
    }
}

fn rate(f: &Fixture, date: Date, value: Decimal) {
    f.session
        .set_price(
            Origin::Desktop,
            PriceDraft {
                commodity: f.usd,
                currency: f.eur,
                date,
                value,
                source: PriceSource::User,
            },
            None,
        )
        .unwrap();
}

#[test]
fn account_total_of_an_asset_is_signed_like_its_register() {
    let f = Fixture::new();
    rewe(&f);
    let mut c = crit(&["rewe"]);
    c.from = Some(d(2026, 1, 1));
    c.to = Some(d(2026, 12, 31));
    c.account = scope(f.checking, false);
    // Checking is an Asset, never negated: its three payments are money out, -412.80, in
    // plain and expert signs alike (FEAT-REGISTER 4).
    assert_eq!(account_total(&f, &c).known.amount(), dec!(-412.80));
    c.sign = SignMode::Expert;
    assert_eq!(account_total(&f, &c).known.amount(), dec!(-412.80));
    // An Equity account is negated in plain signs only.
    let equity = new_account(
        &f,
        "Opening",
        AccountClass::Equity,
        AccountKind::OpeningBalance,
        f.eur,
        None,
    );
    add(&f, d(2026, 1, 5), "Start", equity, f.checking, dec!(100));
    let mut c = crit(&["start"]);
    c.account = scope(equity, false);
    assert_eq!(account_total(&f, &c).known.amount(), dec!(100));
    c.sign = SignMode::Expert;
    assert_eq!(account_total(&f, &c).known.amount(), dec!(-100));
}

#[test]
fn account_total_stays_in_the_accounts_commodity() {
    let f = Fixture::new();
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.usd,
                d(2026, 2, 1),
                "Dollar rent",
                &[
                    (f.savings_us, dec!(-70.00), dec!(-70.00)),
                    (
                        new_account(
                            &f,
                            "US rent",
                            AccountClass::Expense,
                            AccountKind::Category,
                            f.usd,
                            None,
                        ),
                        dec!(70.00),
                        dec!(70.00),
                    ),
                ],
            ),
        )
        .unwrap();
    let mut c = crit(&["rent"]);
    c.account = scope(f.savings_us, false);
    let t = account_total(&f, &c);
    assert_eq!(t.known, Money::new(dec!(-70.00), f.usd));
    assert!(t.unconverted.is_empty());
}

#[test]
fn account_total_converts_sub_accounts_at_todays_rate() {
    let f = Fixture::new();
    let wallet = new_account(
        &f,
        "Wallet",
        AccountClass::Asset,
        AccountKind::Cash,
        f.eur,
        None,
    );
    let dollars = new_account(
        &f,
        "Dollars",
        AccountClass::Asset,
        AccountKind::Cash,
        f.usd,
        Some(wallet),
    );
    add(
        &f,
        d(2026, 2, 1),
        "Cash eur",
        f.checking,
        wallet,
        dec!(10.00),
    );
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.usd,
                d(2026, 2, 1),
                "Cash usd",
                &[
                    (f.savings_us, dec!(-100.00), dec!(-100.00)),
                    (dollars, dec!(100.00), dec!(100.00)),
                ],
            ),
        )
        .unwrap();
    rate(&f, d(2026, 2, 1), dec!(0.80)); // the post date
    rate(&f, d(2026, 12, 1), dec!(0.90)); // before today
    let mut c = crit(&["cash"]);
    c.account = scope(wallet, true);
    // 10.00 + 100 USD at today's 0.90, not the post date's 0.80.
    assert_eq!(account_total(&f, &c).known, Money::new(dec!(100.00), f.eur));
}

#[test]
fn account_total_of_a_security_sums_shares() {
    let f = Fixture::new();
    for (day, shares) in [(1, dec!(5.0000)), (2, dec!(3.0000))] {
        f.session
            .create_transaction(
                Origin::Desktop,
                draft(
                    f.eur,
                    d(2026, 3, day),
                    "Buy acme",
                    &[
                        (f.checking, dec!(-100.00), dec!(-100.00)),
                        (f.acme_shares, dec!(100.00), shares),
                    ],
                ),
            )
            .unwrap();
    }
    let mut c = crit(&["acme"]);
    c.account = scope(f.acme_shares, false);
    let t = account_total(&f, &c);
    assert_eq!(t.known, Money::new(dec!(8.0000), f.acme));
    assert!(t.unconverted.is_empty());
}

#[test]
fn category_total_in_another_currency_converts_at_the_post_date() {
    let f = Fixture::new();
    let travel = expense(&f, "Travel");
    let shop = new_account(
        &f,
        "US shopping",
        AccountClass::Expense,
        AccountKind::Category,
        f.usd,
        Some(travel),
    );
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.usd,
                d(2026, 5, 2),
                "Shop usd",
                &[
                    (f.savings_us, dec!(-50.00), dec!(-50.00)),
                    (shop, dec!(50.00), dec!(50.00)),
                ],
            ),
        )
        .unwrap();
    rate(&f, d(2026, 5, 1), dec!(0.80));
    rate(&f, d(2026, 12, 1), dec!(0.90));
    let mut c = crit(&[]);
    c.account = scope(travel, true);
    assert_eq!(account_total(&f, &c).known, Money::new(dec!(40.00), f.eur));
}
