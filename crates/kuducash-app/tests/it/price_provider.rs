use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::history::{HistoryFilter, HistoryQuery};
use kuducash_app::ports::BookStore;
use kuducash_app::session::{LookupDraft, ProviderDraft, SecurityDraft};
use kuducash_domain::ids::CommodityId;
use kuducash_domain::price_provider::ProviderError;

fn draft(name: &str, source: &str) -> ProviderDraft {
    ProviderDraft {
        name: name.into(),
        source: source.into(),
        allowed_hosts: vec!["api.example.com".into()],
    }
}

fn vwce(f: &Fixture) -> CommodityId {
    f.session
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
        .value
        .id()
}

fn history_rows(f: &Fixture) -> usize {
    BookStore::read(f.book(), |r| {
        r.history_rows(&HistoryQuery {
            before_seq: None,
            limit: 500,
            filter: HistoryFilter::default(),
        })
    })
    .unwrap()
    .len()
}

fn undo_target(f: &Fixture) -> Option<i64> {
    BookStore::read(f.book(), |r| r.undo_target()).unwrap()
}

fn lookup(provider: Option<kuducash_domain::ids::PriceProviderId>) -> LookupDraft {
    LookupDraft {
        provider,
        isin: Some("ie00bk5bqt80".into()),
        params: vec![("pair".into(), "x".into())],
    }
}

fn commodity(f: &Fixture, id: CommodityId) -> kuducash_domain::money::Commodity {
    f.book()
        .read(|r| r.commodities())
        .unwrap()
        .into_iter()
        .find(|c| c.id() == id)
        .unwrap()
}

#[test]
fn dom_price_provider_ac1_duplicate_name_rejected() {
    let f = Fixture::new();
    f.session
        .create_price_provider(draft("My bank", "return 1"))
        .unwrap();
    let err = f
        .session
        .create_price_provider(draft("my BANK", "return 2"))
        .unwrap_err();
    assert!(matches!(
        err,
        kuducash_app::AppError::Provider(ProviderError::DuplicateName)
    ));
    assert_eq!(err.code(), "provider.name_duplicate");
}

#[test]
fn dom_price_provider_ac1_list_is_sorted_by_name() {
    let f = Fixture::new();
    for n in ["b", "Ä", "a"] {
        f.session.create_price_provider(draft(n, "x")).unwrap();
    }
    let names: Vec<String> = f
        .session
        .price_providers()
        .unwrap()
        .iter()
        .map(|p| p.name.as_str().to_owned())
        .collect();
    assert_eq!(names, ["a", "Ä", "b"]);
}

#[test]
fn dom_price_provider_ac4_provider_changes_write_no_history() {
    let f = Fixture::new();
    let rows = history_rows(&f);
    let target = undo_target(&f);
    let p = f
        .session
        .create_price_provider(draft("Bank", "return 1"))
        .unwrap();
    let p = f
        .session
        .update_price_provider(p.id, draft("Bank 2", "return 1"))
        .unwrap();
    f.session
        .update_price_provider(p.id, draft("Bank 2", "return 2"))
        .unwrap();
    f.session.delete_price_provider(p.id).unwrap();
    assert_eq!(history_rows(&f), rows);
    assert_eq!(undo_target(&f), target);
    assert!(f.session.price_providers().unwrap().is_empty());
}

#[test]
fn dom_price_provider_ac4_lookup_is_history_recorded() {
    let f = Fixture::new();
    let id = vwce(&f);
    let p = f
        .session
        .create_price_provider(draft("Bank", "return 1"))
        .unwrap();
    let rows = history_rows(&f);
    let committed = f
        .session
        .set_price_lookup(Origin::Desktop, id, lookup(Some(p.id)))
        .unwrap();
    assert_eq!(history_rows(&f), rows + 1);
    let entry = f.entry(committed.seq);
    assert_eq!(entry.summary.key, "history.set_price_lookup");
    assert_eq!(entry.changes.len(), 1);
    assert_eq!(commodity(&f, id).lookup().provider, Some(p.id));
    assert_eq!(
        commodity(&f, id).lookup().isin.as_ref().unwrap().as_str(),
        "IE00BK5BQT80"
    );
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(
        commodity(&f, id).lookup(),
        &kuducash_domain::price_provider::PriceLookup::default()
    );
}

#[test]
fn dom_price_provider_ac3_unknown_provider_rejected_on_set() {
    let f = Fixture::new();
    let id = vwce(&f);
    let missing = kuducash_domain::ids::PriceProviderId::from_uuid(uuid::Uuid::from_u128(9));
    let err = f
        .session
        .set_price_lookup(Origin::Desktop, id, lookup(Some(missing)))
        .unwrap_err();
    assert_eq!(err.code(), "provider.lookup_provider_missing");
}

#[test]
fn dom_price_provider_ac2_isin_on_currency_rejected() {
    let f = Fixture::new();
    let err = f
        .session
        .set_price_lookup(Origin::Desktop, f.eur, lookup(None))
        .unwrap_err();
    assert_eq!(err.code(), "provider.isin_on_currency");
    // Params and provider alone are fine on a currency.
    f.session
        .set_price_lookup(
            Origin::Desktop,
            f.eur,
            LookupDraft {
                provider: None,
                isin: None,
                params: vec![("pair".into(), "x".into())],
            },
        )
        .unwrap();
}

#[test]
fn dom_price_provider_ac3_delete_keeps_reference() {
    let f = Fixture::new();
    let id = vwce(&f);
    let p = f
        .session
        .create_price_provider(draft("Bank", "return 1"))
        .unwrap();
    let e1 = f
        .session
        .set_price_lookup(Origin::Desktop, id, lookup(Some(p.id)))
        .unwrap();
    let rows = history_rows(&f);
    f.session.delete_price_provider(p.id).unwrap();
    assert_eq!(commodity(&f, id).lookup().provider, Some(p.id));
    assert_eq!(history_rows(&f), rows);
    assert_eq!(undo_target(&f), Some(e1.seq));
    f.session.undo(Origin::Desktop).unwrap();
    f.session.redo(Origin::Desktop).unwrap();
    assert_eq!(commodity(&f, id).lookup().provider, Some(p.id));
    // Leaving a dangling reference as it is stays allowed.
    f.session
        .set_price_lookup(
            Origin::Desktop,
            id,
            LookupDraft {
                provider: Some(p.id),
                isin: None,
                params: vec![],
            },
        )
        .unwrap();
}
