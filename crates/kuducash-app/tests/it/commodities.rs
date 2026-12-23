use crate::common;

use common::*;
use kuducash_app::price_run::FetchedResult;
use kuducash_app::session::{
    AccountDraft, CommodityChoice, LookupDraft, PriceDraft, ProviderDraft, SecurityAccountDraft,
    SecurityDraft, SecurityInput,
};
use kuducash_app::{AppError, Origin};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName, Statement};
use kuducash_domain::ids::{AccountId, CommodityId, TransactionId};
use kuducash_domain::money::{Commodity, MoneyError};
use kuducash_domain::price::{Price, PriceSource};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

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
        .delete_commodity(Origin::Desktop, f.eur, 0)
        .unwrap_err();
    assert_eq!(err.code(), "app.commodity_in_use");
    let err = f
        .session
        .delete_commodity(Origin::Desktop, f.acme, 0)
        .unwrap_err();
    assert_eq!(err.code(), "app.commodity_in_use");
}

#[test]
fn a_price_quoted_in_a_currency_keeps_it_in_use() {
    let f = Fixture::new();
    let chf = Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(202)), "CHF").unwrap();
    f.book().write(|w| w.insert_commodity(&chf)).unwrap();
    set_price(&f, f.acme, chf.id(), d(2026, 1, 1), PriceSource::User);
    let err = delete(&f, chf.id(), 0).unwrap_err();
    assert_eq!(err.code(), "app.commodity_in_use");
    assert!(commodities(&f).contains(&chf));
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
        .delete_commodity(Origin::Desktop, vwce.id(), 0)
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
    // Too long is refused, never truncated.
    let before = commodities(&f);
    let long = "X".repeat(33);
    let err = add(&f, input("ACME", None, Some("ACO"), Some(&long))).unwrap_err();
    assert_eq!(err.code(), "money.invalid_namespace");
    assert_eq!(commodities(&f), before);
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
fn feat_commodities_ac9_without_an_account_only_the_security_is_created() {
    let f = Fixture::new();
    let before = (f.history_count(), accounts(&f));
    let c = add(&f, input("ACME", None, Some("ACM"), None)).unwrap();
    assert!(commodities(&f).contains(&c));
    assert_eq!((f.history_count(), accounts(&f)), (before.0 + 1, before.1));
}

#[test]
fn names_and_symbols_are_trimmed() {
    let f = Fixture::new();
    let c = add(&f, input(" ACME ", None, Some(" ACM "), None)).unwrap();
    assert_eq!((c.name(), c.symbol()), ("ACME", "ACM"));
}

fn commodity(f: &Fixture, id: CommodityId) -> Commodity {
    commodities(f).into_iter().find(|c| c.id() == id).unwrap()
}

/// The current values of a security, as its edit form would send them.
fn current(c: &Commodity) -> SecurityInput {
    SecurityInput {
        name: c.name().to_owned(),
        isin: c.lookup().isin.as_ref().map(|i| i.as_str().to_owned()),
        symbol: Some(c.symbol().to_owned()),
        exchange: Some(c.namespace().as_str().to_owned()),
        scale: c.scale().get(),
    }
}

/// Books `amount` shares into the ACME account.
fn buy(f: &Fixture, amount: Decimal) -> TransactionId {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 1),
                "Buy",
                &[
                    (f.acme_shares, dec!(100.00), amount),
                    (f.checking, dec!(-100.00), dec!(-100.00)),
                ],
            ),
        )
        .unwrap()
        .value
        .id
}

fn update(f: &Fixture, id: CommodityId, input: SecurityInput) -> Result<Commodity, AppError> {
    f.session
        .update_security(Origin::Desktop, id, input)
        .map(|(_, c)| c)
}

#[test]
fn feat_commodities_ac12_everything_can_be_corrected_in_use() {
    let f = Fixture::new();
    buy(&f, dec!(5.5000));
    let old = commodity(&f, f.acme);
    let before = f.history_count();
    let (seq, new) = f
        .session
        .update_security(
            Origin::Desktop,
            f.acme,
            input(
                "Acme Corporation",
                Some("IE00BK5BQT80"),
                Some("ACM"),
                Some("NYSE Arca"),
            ),
        )
        .unwrap();
    assert_eq!(commodity(&f, f.acme), new);
    assert_eq!(
        (new.name(), new.symbol(), new.namespace().as_str()),
        ("Acme Corporation", "ACM", "NYSE_ARCA")
    );
    assert_eq!(new.lookup().isin.as_ref().unwrap().as_str(), "IE00BK5BQT80");
    assert_eq!(f.own_balance(f.acme_shares), dec!(5.5));
    assert_eq!(f.history_count(), before + 1);
    let entry = f.entry(seq.unwrap());
    assert_eq!(entry.summary.key, "history.update_security");
    assert_eq!(
        entry.summary.params.get("symbol").map(String::as_str),
        Some("ACM")
    );
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(commodity(&f, f.acme), old);
}

#[test]
fn an_update_keeps_provider_and_params() {
    let f = Fixture::new();
    let provider = f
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
            f.acme,
            LookupDraft {
                provider: Some(provider.id),
                isin: None,
                params: vec![("pair".into(), "x".into())],
            },
        )
        .unwrap();
    let old = commodity(&f, f.acme);
    let new = update(
        &f,
        f.acme,
        input(
            "Renamed",
            Some("IE00BK5BQT80"),
            Some("ACME"),
            Some("NASDAQ"),
        ),
    )
    .unwrap();
    assert_eq!(new.lookup().provider, Some(provider.id));
    assert_eq!(new.lookup().params, old.lookup().params);
    assert_eq!(commodity(&f, f.acme), new);
}

#[test]
fn an_unchanged_update_writes_nothing() {
    let f = Fixture::new();
    add(&f, input("Other", None, Some("OTH"), None)).unwrap();
    f.session.undo(Origin::Desktop).unwrap();
    let old = commodity(&f, f.acme);
    let before = f.history_count();
    let (seq, same) = f
        .session
        .update_security(Origin::Desktop, f.acme, current(&old))
        .unwrap();
    assert_eq!((seq, same), (None, old));
    assert_eq!(f.history_count(), before);
    f.session.redo(Origin::Desktop).unwrap();
}

#[test]
fn feat_commodities_ac14_places_go_up_and_only_down_if_they_fit() {
    let f = Fixture::new();
    let bought = buy(&f, dec!(1.1250));
    let with_scale = |scale| {
        let mut input = current(&commodity(&f, f.acme));
        input.scale = scale;
        update(&f, f.acme, input)
    };
    assert_eq!(with_scale(6).unwrap().scale().get(), 6);
    assert_eq!(with_scale(4).unwrap().scale().get(), 4);
    let err = with_scale(2).unwrap_err();
    assert_eq!(err.code(), "money.scale_decrease_blocked");
    assert!(matches!(
        err,
        AppError::Money(MoneyError::ScaleDecreaseBlocked { transactions })
            if transactions == [bought]
    ));
    assert_eq!(commodity(&f, f.acme).scale().get(), 4);
    assert_eq!(f.own_balance(f.acme_shares), dec!(1.1250));
}

#[test]
fn feat_commodities_ac22_a_statement_balance_blocks_fewer_places() {
    for pending in [true, false] {
        let f = Fixture::new();
        buy(&f, dec!(1.00));
        // Written directly: a security account can't be reconciled here, but its book
        // may hold statements all the same.
        let statement = Some(Statement {
            date: d(2026, 2, 28),
            ending_balance: dec!(1.1250),
        });
        record_account_change(&f, f.acme_shares, |a| {
            if pending {
                a.pending_statement = statement;
            } else {
                a.last_statement = statement;
            }
        });
        let old = commodity(&f, f.acme);
        let before = f.history_count();
        let mut input = current(&old);
        input.scale = 2;
        let errors = [
            update(&f, f.acme, input).unwrap_err(),
            f.session
                .set_commodity_scale(Origin::Desktop, f.acme, 2)
                .unwrap_err(),
        ];
        for err in errors {
            assert_eq!(err.code(), "security.statement_needs_places");
            assert!(matches!(
                err,
                AppError::StatementNeedsPlaces { account } if account == f.acme_shares
            ));
        }
        assert_eq!(commodity(&f, f.acme), old);
        assert_eq!(f.history_count(), before);
    }
}

#[test]
fn feat_commodities_ac22_a_statement_balance_that_fits_does_not_block() {
    let f = Fixture::new();
    buy(&f, dec!(1.00));
    record_account_change(&f, f.acme_shares, |a| {
        a.last_statement = Some(Statement {
            date: d(2026, 2, 28),
            ending_balance: dec!(1.1200),
        });
    });
    let mut input = current(&commodity(&f, f.acme));
    input.scale = 2;
    assert_eq!(update(&f, f.acme, input).unwrap().scale().get(), 2);
    let account = accounts(&f)
        .into_iter()
        .find(|a| a.id == f.acme_shares)
        .unwrap();
    assert_eq!(account.last_statement.unwrap().ending_balance, dec!(1.12));
}

#[test]
fn feat_commodities_ac17_a_currency_cannot_be_updated() {
    let f = Fixture::new();
    let old = commodity(&f, f.eur);
    let err = update(&f, f.eur, input("Euro", None, Some("EUR"), None)).unwrap_err();
    assert_eq!(err.code(), "security.not_a_security");
    assert_eq!(commodity(&f, f.eur), old);
}

#[test]
fn an_update_to_a_taken_symbol_is_refused() {
    let f = Fixture::new();
    add(&f, input("Other", None, Some("OTH"), Some("NASDAQ"))).unwrap();
    let old = commodity(&f, f.acme);
    let err = update(&f, f.acme, input("Acme", None, Some("oth"), Some("NASDAQ"))).unwrap_err();
    assert_eq!(err.code(), "money.duplicate_commodity");
    assert_eq!(commodity(&f, f.acme), old);
}

fn set_price(
    f: &Fixture,
    commodity: CommodityId,
    currency: CommodityId,
    date: jiff::civil::Date,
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
                value: dec!(98.41),
                source,
            },
            None,
        )
        .unwrap();
}

/// `count` prices of `commodity` in EUR, entered by the user on the days of 2026.
fn user_prices(f: &Fixture, commodity: CommodityId, count: i8) {
    for day in 1..=count {
        set_price(f, commodity, f.eur, d(2026, 1, day), PriceSource::User);
    }
}

fn prices(f: &Fixture) -> Vec<Price> {
    f.book().read(|r| r.prices()).unwrap()
}

fn delete(f: &Fixture, id: CommodityId, count: u64) -> Result<(), AppError> {
    f.session
        .delete_commodity(Origin::Desktop, id, count)
        .map(|_| ())
}

fn unused_security(f: &Fixture) -> Commodity {
    add(f, input("All-World", None, Some("VWCE"), Some("XETRA"))).unwrap()
}

#[test]
fn feat_commodities_ac15_a_security_with_an_account_stays() {
    let f = Fixture::new();
    user_prices(&f, f.acme, 2);
    let before = (f.history_count(), commodities(&f), prices(&f));
    for count in [0, 2] {
        let err = delete(&f, f.acme, count).unwrap_err();
        assert_eq!(err.code(), "app.commodity_in_use");
    }
    assert_eq!((f.history_count(), commodities(&f), prices(&f)), before);
}

#[test]
fn feat_commodities_ac16_prices_go_with_their_security() {
    let f = Fixture::new();
    let security = unused_security(&f);
    user_prices(&f, security.id(), 22);
    set_price(&f, security.id(), f.eur, d(2026, 2, 1), PriceSource::Import);
    f.session
        .save_fetched_prices(
            Origin::Desktop,
            vec![FetchedResult {
                commodity: security.id(),
                value: "99.10".into(),
                currency: "EUR".into(),
                date: d(2026, 2, 2),
                request_date: d(2026, 2, 2),
            }],
        )
        .unwrap();
    // A price of another security stays.
    user_prices(&f, f.acme, 1);
    let before = prices(&f);
    assert_eq!(before.len(), 25);
    for source in [PriceSource::Import, PriceSource::Online] {
        assert_eq!(before.iter().filter(|p| p.source == source).count(), 1);
    }
    let history = f.history_count();

    delete(&f, security.id(), 24).unwrap();
    assert!(!commodities(&f).contains(&security));
    assert!(prices(&f).iter().all(|p| p.commodity == f.acme));
    assert_eq!(prices(&f).len(), 1);
    assert_eq!(f.history_count(), history + 1);

    f.session.undo(Origin::Desktop).unwrap();
    assert!(commodities(&f).contains(&security));
    // Every field, `entered_at` included.
    assert_eq!(prices(&f), before);

    f.session.redo(Origin::Desktop).unwrap();
    assert!(!commodities(&f).contains(&security));
    assert_eq!(prices(&f).len(), 1);
}

#[test]
fn feat_commodities_ac16_a_changed_count_deletes_nothing() {
    for (actual, agreed) in [(25, 24), (1, 0), (0, 1)] {
        let f = Fixture::new();
        let security = unused_security(&f);
        user_prices(&f, security.id(), actual);
        let before = (f.history_count(), commodities(&f), prices(&f));
        let err = delete(&f, security.id(), agreed).unwrap_err();
        assert_eq!(err.code(), "security.price_count_changed");
        assert!(matches!(
            err,
            AppError::PriceCountChanged { count } if count == u64::try_from(actual).unwrap()
        ));
        assert_eq!((f.history_count(), commodities(&f), prices(&f)), before);
    }
}

#[test]
fn undoing_a_deletion_works_after_its_provider_is_deleted() {
    let f = Fixture::new();
    let security = unused_security(&f);
    let provider = f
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
            security.id(),
            LookupDraft {
                provider: Some(provider.id),
                isin: None,
                params: Vec::new(),
            },
        )
        .unwrap();
    user_prices(&f, security.id(), 1);
    let before = prices(&f);
    delete(&f, security.id(), 1).unwrap();
    f.session.delete_price_provider(provider.id).unwrap();

    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(
        commodity(&f, security.id()).lookup().provider,
        Some(provider.id)
    );
    assert_eq!(prices(&f), before);
}

#[test]
fn a_currency_with_prices_still_cannot_be_deleted() {
    let f = Fixture::new();
    let gbp = Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(300)), "GBP").unwrap();
    f.book().write(|w| w.insert_commodity(&gbp)).unwrap();
    set_price(&f, gbp.id(), f.eur, d(2026, 1, 1), PriceSource::User);
    let before = (commodities(&f), prices(&f));
    for count in [0, 1] {
        let err = delete(&f, gbp.id(), count).unwrap_err();
        assert_eq!(err.code(), "app.commodity_in_use");
    }
    assert_eq!((commodities(&f), prices(&f)), before);
}
