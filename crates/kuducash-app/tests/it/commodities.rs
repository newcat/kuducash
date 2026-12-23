use crate::common;

use common::*;
use kuducash_app::session::{
    AccountDraft, CommodityChoice, SecurityAccountDraft, SecurityDraft, SecurityInput,
};
use kuducash_app::{AppError, Origin};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::AccountId;
use kuducash_domain::money::Commodity;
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

fn input(
    name: &str,
    isin: Option<&str>,
    symbol: Option<&str>,
    exchange: Option<&str>,
) -> SecurityInput {
    SecurityInput {
        name: name.into(),
        isin: isin.map(Into::into),
        symbol: symbol.map(Into::into),
        exchange: exchange.map(Into::into),
        scale: 4,
    }
}

/// Adds the security without an account.
fn add(f: &Fixture, input: SecurityInput) -> Result<Commodity, AppError> {
    f.session
        .add_security(Origin::Desktop, input, None)
        .map(|c| c.value.security)
}

fn broker(f: &Fixture, name: &str, parent: Option<AccountId>) -> AccountId {
    f.session
        .create_account(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse(name).unwrap(),
                class: AccountClass::Asset,
                kind: None,
                commodity: CommodityChoice::Existing(f.eur),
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

fn inside(name: &str, parent: AccountId) -> SecurityAccountDraft {
    SecurityAccountDraft {
        name: AccountName::parse(name).unwrap(),
        parent: Some(parent),
    }
}

fn commodities(f: &Fixture) -> Vec<Commodity> {
    f.book().read(|r| r.commodities()).unwrap()
}

fn accounts(f: &Fixture) -> Vec<Account> {
    f.book().read(|r| r.accounts()).unwrap()
}

#[test]
fn feat_commodities_ac4_an_isin_alone_is_enough() {
    let f = Fixture::new();
    let c = add(
        &f,
        input(
            "Vanguard FTSE All-World",
            Some(" ie00 bk5b qt80 "),
            None,
            None,
        ),
    )
    .unwrap();
    assert_eq!(
        (c.symbol(), c.namespace().as_str(), c.scale().get()),
        ("IE00BK5BQT80", "OTHER", 4)
    );
    assert_eq!(c.lookup().isin.as_ref().unwrap().as_str(), "IE00BK5BQT80");
    assert!(commodities(&f).contains(&c));
}

#[test]
fn feat_commodities_ac5_a_code_is_required_and_checked() {
    let f = Fixture::new();
    let before = f.history_count();
    let err = add(&f, input("ACME", None, Some("  "), None)).unwrap_err();
    assert_eq!(err.code(), "security.isin_or_symbol_required");
    let err = add(&f, input("ACME", Some("IE00BK5BQT81"), None, None)).unwrap_err();
    assert_eq!(err.code(), "price_lookup.invalid_isin");
    assert_eq!(f.history_count(), before);
}

#[test]
fn feat_commodities_ac6_the_exchange_is_normalised() {
    let f = Fixture::new();
    let c = add(&f, input("ACME", None, Some("ACM"), Some("NYSE Arca"))).unwrap();
    assert_eq!(c.namespace().as_str(), "NYSE_ARCA");
    let err = add(&f, input("ACME", None, Some("ACN"), Some("currency"))).unwrap_err();
    assert_eq!(err.code(), "security.reserved_exchange");
}

#[test]
fn feat_commodities_ac7_the_same_symbol_needs_another_exchange() {
    let f = Fixture::new();
    let isin = Some("IE00BK5BQT80");
    add(&f, input("All-World", isin, Some("VWCE"), Some("XETRA"))).unwrap();
    let err = add(&f, input("Again", isin, Some("vwce"), Some("Xetra"))).unwrap_err();
    assert_eq!(err.code(), "money.duplicate_commodity");
    add(&f, input("Again", isin, Some("vwce"), Some("LSE"))).unwrap();
}

#[test]
fn feat_commodities_ac8_security_and_account_are_one_step() {
    let f = Fixture::new();
    let parent = broker(&f, "My broker", None);
    let before = f.history_count();
    let created = f
        .session
        .add_security(
            Origin::Desktop,
            input("World ETF", None, Some("WETF"), None),
            Some(inside("World ETF", parent)),
        )
        .unwrap()
        .value;
    let account = created.account.unwrap();
    assert_eq!(
        (
            account.class,
            account.kind,
            account.commodity,
            account.parent
        ),
        (
            AccountClass::Asset,
            AccountKind::Investment,
            created.security.id(),
            Some(parent)
        )
    );
    assert_eq!(f.history_count(), before + 1);
    assert!(accounts(&f).contains(&account));

    f.session.undo(Origin::Desktop).unwrap();
    assert!(!commodities(&f).contains(&created.security));
    assert!(!accounts(&f).contains(&account));

    f.session.redo(Origin::Desktop).unwrap();
    assert!(commodities(&f).contains(&created.security));
    assert!(accounts(&f).contains(&account));
}

#[test]
fn feat_commodities_ac9_an_invalid_account_creates_nothing() {
    let f = Fixture::new();
    let parent = broker(&f, "My broker", None);
    broker(&f, "World ETF", Some(parent));
    let before = (f.history_count(), commodities(&f));
    let err = f
        .session
        .add_security(
            Origin::Desktop,
            input("World ETF", None, Some("WETF"), None),
            Some(inside("World ETF", parent)),
        )
        .unwrap_err();
    assert_eq!(err.code(), "account.duplicate_name");
    assert_eq!((f.history_count(), commodities(&f)), before);
}

#[test]
fn names_and_symbols_are_trimmed() {
    let f = Fixture::new();
    let c = add(&f, input(" ACME ", None, Some(" ACM "), None)).unwrap();
    assert_eq!((c.name(), c.symbol()), ("ACME", "ACM"));
}
