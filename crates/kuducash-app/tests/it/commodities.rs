use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::session::SecurityDraft;
use rust_decimal_macros::dec;

#[test]
fn dom_money_ac8_a_currency_in_use_cannot_change_scale_or_be_deleted() {
    let f = Fixture::new();
    let err = f
        .session
        .set_commodity_scale(Origin::Desktop, f.eur, 3)
        .unwrap_err();
    assert_eq!(err.code(), "money.currency_scale_fixed");
    let err = f
        .session
        .delete_commodity(Origin::Desktop, f.eur)
        .unwrap_err();
    assert_eq!(err.code(), "app.commodity_in_use");
    let err = f
        .session
        .delete_commodity(Origin::Desktop, f.acme)
        .unwrap_err();
    assert_eq!(err.code(), "app.commodity_in_use");
}

#[test]
fn an_unused_security_can_be_deleted_and_restored() {
    let f = Fixture::new();
    let vwce = f
        .session
        .create_security(
            Origin::Desktop,
            SecurityDraft {
                namespace: "XETRA".into(),
                symbol: "VWCE".into(),
                name: "Vanguard FTSE All-World".into(),
                scale: 4,
            },
        )
        .unwrap()
        .value;
    let dup = f.session.create_security(
        Origin::Desktop,
        SecurityDraft {
            namespace: "XETRA".into(),
            symbol: "vwce".into(),
            name: "Again".into(),
            scale: 4,
        },
    );
    assert_eq!(dup.unwrap_err().code(), "money.duplicate_commodity");
    f.session
        .delete_commodity(Origin::Desktop, vwce.id())
        .unwrap();
    assert!(!f.book().read(|r| r.commodities()).unwrap().contains(&vwce));
    f.session.undo(Origin::Desktop).unwrap();
    assert!(f.book().read(|r| r.commodities()).unwrap().contains(&vwce));
}

#[test]
fn raising_a_security_scale_keeps_its_amounts() {
    let f = Fixture::new();
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 1),
                "Buy",
                &[
                    (f.acme_shares, dec!(1100.00), dec!(5.5000)),
                    (f.checking, dec!(-1100.00), dec!(-1100.00)),
                ],
            ),
        )
        .unwrap();
    let c = f
        .session
        .set_commodity_scale(Origin::Desktop, f.acme, 6)
        .unwrap();
    assert_eq!(c.value.scale().get(), 6);
    assert_eq!(f.own_balance(f.acme_shares), dec!(5.5));
    let err = f
        .session
        .set_commodity_scale(Origin::Desktop, f.acme, 0)
        .unwrap_err();
    assert_eq!(err.code(), "money.scale_decrease_blocked");
    let err = f.session.set_commodity_scale(Origin::Desktop, f.acme, 19);
    assert_eq!(err.unwrap_err().code(), "money.invalid_scale");
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(f.own_balance(f.acme_shares), dec!(5.5000));
}
