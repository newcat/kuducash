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
