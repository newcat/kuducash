//! The securities queries: the list, usage and decimal places (FEAT-COMMODITIES 6.1, 6.2).

use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::queries::securities::{SecuritiesPage, SecuritiesQuery};
use kuducash_app::session::{AccountDraft, CommodityChoice, PriceDraft, SecurityInput};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId, TransactionId};
use kuducash_domain::price::PriceSource;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn add(f: &Fixture, name: &str, symbol: &str) -> CommodityId {
    f.session
        .add_security(
            Origin::Desktop,
            SecurityInput {
                name: name.into(),
                isin: None,
                symbol: Some(symbol.into()),
                exchange: None,
                scale: 4,
            },
            None,
        )
        .unwrap()
        .value
        .security
        .id()
}

fn account(f: &Fixture, name: &str, commodity: CommodityId, hidden: bool) -> AccountId {
    f.session
        .create_account(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse(name).unwrap(),
                class: AccountClass::Asset,
                kind: Some(AccountKind::Investment),
                commodity: CommodityChoice::Existing(commodity),
                parent: None,
                placeholder: false,
                hidden,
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

/// Moves `quantity` of a security into `account` for no money, so no price derives from it.
fn hold(
    f: &Fixture,
    account: AccountId,
    date: jiff::civil::Date,
    description: &str,
    quantity: Decimal,
) -> TransactionId {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                date,
                description,
                &[(account, dec!(0), quantity), (f.checking, dec!(0), dec!(0))],
            ),
        )
        .unwrap()
        .value
        .id
}

fn price(f: &Fixture, commodity: CommodityId, date: jiff::civil::Date) {
    f.session
        .set_price(
            Origin::Desktop,
            PriceDraft {
                commodity,
                currency: f.eur,
                date,
                value: dec!(98.41),
                source: PriceSource::User,
            },
            None,
        )
        .unwrap();
}

fn page(f: &Fixture, language: &str, offset: u64, limit: u32) -> SecuritiesPage {
    f.session
        .securities_page(
            &SecuritiesQuery {
                date: d(2026, 12, 23),
                language: language.into(),
            },
            offset,
            limit,
        )
        .unwrap()
}

fn symbols(f: &Fixture, page: &SecuritiesPage) -> Vec<String> {
    let all = f.book().read(|r| r.commodities()).unwrap();
    page.rows
        .iter()
        .map(|row| {
            all.iter()
                .find(|c| c.id() == row.price.commodity)
                .unwrap()
                .symbol()
                .to_owned()
        })
        .collect()
}

#[test]
fn feat_commodities_ac1_held_first_then_by_name() {
    let f = Fixture::new();
    let vwce = add(&f, "Vanguard FTSE All-World", "VWCE");
    let oldf = add(&f, "Old Fund", "OLDF");
    let vwce_account = account(&f, "World", vwce, false);
    let oldf_account = account(&f, "Old", oldf, false);
    hold(&f, vwce_account, d(2026, 10, 1), "Gift", dec!(12.375));
    hold(&f, f.acme_shares, d(2026, 10, 1), "Gift", dec!(40));
    hold(&f, oldf_account, d(2026, 9, 1), "Gift", dec!(5));
    hold(&f, oldf_account, d(2026, 9, 2), "Sold", dec!(-5));
    price(&f, vwce, d(2026, 12, 23));

    let page = page(&f, "en", 0, 100);
    assert_eq!(symbols(&f, &page), ["ACME", "VWCE", "OLDF"]);
    assert_eq!((page.total, page.held_total, page.offset), (3, 2, 0));
    let [acme, world, old] = &page.rows[..] else {
        panic!("three rows");
    };
    assert!(acme.price.last.is_none());
    assert_eq!((acme.price.quantity, acme.accounts), (dec!(40), 1));
    assert_eq!(world.price.quantity, dec!(12.375));
    assert_eq!(world.price.last.as_ref().unwrap().rate, dec!(98.41));
    assert!(!old.price.held);
}

#[test]
fn names_sort_by_the_language() {
    let f = Fixture::new();
    for (name, symbol) in [("Zeta", "Z"), ("Ärzte Fonds", "AE"), ("Beta", "B")] {
        let id = add(&f, name, symbol);
        let a = account(&f, name, id, false);
        hold(&f, a, d(2026, 10, 1), "Gift", dec!(1));
    }
    // The fixture's ACME isn't held, so it comes last.
    assert_eq!(
        symbols(&f, &page(&f, "de", 0, 100)),
        ["AE", "B", "Z", "ACME"]
    );
}

#[test]
fn equal_names_sort_by_symbol() {
    let f = Fixture::new();
    for symbol in ["ZZZ", "AAA", "MMM"] {
        add(&f, "Same Fund", symbol);
    }
    // The fixture's "Acme" sorts before them.
    assert_eq!(
        symbols(&f, &page(&f, "en", 0, 100)),
        ["ACME", "AAA", "MMM", "ZZZ"]
    );
}

#[test]
fn a_security_without_an_account_is_not_held() {
    let f = Fixture::new();
    let new = add(&f, "New Fund", "NEW");
    let page = page(&f, "en", 0, 100);
    let row = page.rows.iter().find(|r| r.price.commodity == new).unwrap();
    assert_eq!((row.accounts, row.price.held), (0, false));
    assert_eq!(page.held_total, 0);
}

#[test]
fn pages_join_without_gaps() {
    let f = Fixture::new();
    for symbol in ["B", "C", "D", "E"] {
        add(&f, symbol, symbol);
    }
    let pages: Vec<SecuritiesPage> = [0, 2, 4].map(|o| page(&f, "en", o, 2)).into();
    assert!(pages.iter().all(|p| p.total == 5));
    assert_eq!(
        pages.iter().map(|p| p.offset).collect::<Vec<_>>(),
        [0, 2, 4]
    );
    let all: Vec<String> = pages.iter().flat_map(|p| symbols(&f, p)).collect();
    assert_eq!(all, ["ACME", "B", "C", "D", "E"]);
    assert!(page(&f, "en", 10, 2).rows.is_empty());
    let q = SecuritiesQuery {
        date: d(2026, 12, 23),
        language: "en".into(),
    };
    let err = f.session.securities_page(&q, 0, 0).unwrap_err();
    assert_eq!(err.code(), "app.page_size");
}

#[test]
fn feat_commodities_ac19_usage_lists_every_account() {
    let f = Fixture::new();
    let vwce = add(&f, "Vanguard FTSE All-World", "VWCE");
    let open = account(&f, "Broker", vwce, false);
    let hidden = account(&f, "Old broker", vwce, true);
    hold(&f, open, d(2026, 10, 1), "Gift", dec!(10));
    hold(&f, hidden, d(2026, 10, 1), "Gift", dec!(2.375));
    // Later than "today": not part of the balance.
    hold(&f, open, d(2027, 1, 1), "Later", dec!(1));
    price(&f, vwce, d(2026, 12, 1));
    price(&f, vwce, d(2026, 12, 2));
    price(&f, f.acme, d(2026, 12, 2));

    let usage = f.session.security_usage(vwce, d(2026, 12, 23)).unwrap();
    let mut balances: Vec<_> = usage
        .accounts
        .iter()
        .map(|(a, m)| (*a, m.commodity(), m.amount().to_string()))
        .collect();
    balances.sort();
    let mut expected = vec![
        (open, vwce, "10.0000".to_owned()),
        (hidden, vwce, "2.3750".to_owned()),
    ];
    expected.sort();
    assert_eq!(balances, expected);
    assert_eq!(usage.prices, 2);
}

#[test]
fn the_scale_check_names_the_first_five() {
    let f = Fixture::new();
    // Entered newest first, so the order comes from the post date.
    let ids: Vec<TransactionId> = (1..=7)
        .rev()
        .map(|day| {
            hold(
                &f,
                f.acme_shares,
                d(2026, 3, day),
                &format!("Buy {day}"),
                dec!(1.1250),
            )
        })
        .collect();
    hold(&f, f.acme_shares, d(2026, 2, 1), "Fits", dec!(1.12));
    // A voided transaction still counts, once.
    f.session
        .void_transaction(Origin::Desktop, ids[6], "twice")
        .unwrap();

    let check = f.session.security_scale_check(f.acme, 2).unwrap();
    assert_eq!(check.transactions, 7);
    let expected: Vec<_> = (1..=5)
        .map(|day| (d(2026, 3, day), format!("Buy {day}")))
        .collect();
    assert_eq!(check.first, expected);
    assert!(!format!("{check:?}").contains("Buy"));

    let fits = f.session.security_scale_check(f.acme, 4).unwrap();
    assert_eq!((fits.transactions, fits.first), (0, vec![]));
    let err = f.session.security_scale_check(f.acme, 19).unwrap_err();
    assert_eq!(err.code(), "money.invalid_scale");
}

#[test]
fn security_queries_refuse_currencies_and_unknown_ids() {
    let f = Fixture::new();
    let unknown = CommodityId::from_uuid(Uuid::from_u128(999));
    for (id, code) in [
        (f.eur, "security.not_a_security"),
        (unknown, "app.not_found"),
    ] {
        let usage = f.session.security_usage(id, d(2026, 12, 23)).unwrap_err();
        assert_eq!(usage.code(), code);
        let check = f.session.security_scale_check(id, 2).unwrap_err();
        assert_eq!(check.code(), code);
    }
}
