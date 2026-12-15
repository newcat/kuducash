use kuducash_app::history::{Change, EntityRef, EntityState, EntityType, HistoryKind, inverse_all};
use kuducash_domain::account::{Account, AccountClass, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::Commodity;
use uuid::Uuid;

fn eur() -> Commodity {
    Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(100)), "EUR").unwrap()
}

fn acct_state(n: u128) -> EntityState {
    EntityState::Account(
        Account::new(
            AccountId::from_uuid(Uuid::from_u128(n)),
            AccountName::parse(&format!("A{n}")).unwrap(),
            AccountClass::Asset,
            None,
            &eur(),
            None,
        )
        .unwrap(),
    )
}

#[test]
fn inverse_all_reverses_and_swaps() {
    let changes = vec![Change::create(acct_state(1)), Change::delete(acct_state(2))];
    let inv = inverse_all(&changes);
    assert_eq!(inv.len(), 2);
    assert_eq!(inv[0].before, None);
    assert_eq!(inv[0].after, Some(acct_state(2)));
    assert_eq!(inv[1].before, Some(acct_state(1)));
    assert_eq!(inv[1].after, None);
    assert_eq!(
        inv[1].entity,
        EntityRef::Account(AccountId::from_uuid(Uuid::from_u128(1)))
    );
}

#[test]
fn entity_refs_name_their_type_and_id() {
    let r = acct_state(1).entity_ref();
    assert_eq!(r.entity_type(), EntityType::Account);
    assert_eq!(r.id_text(), "00000000-0000-0000-0000-000000000001");
    assert_eq!(EntityRef::BookSettings.id_text(), "1");
    assert_eq!(EntityType::BookSettings.as_text(), "book_settings");
    assert_eq!(
        EntityType::from_text("book_meta"),
        Some(EntityType::BookMeta)
    );
    assert_eq!(HistoryKind::Undo.as_text(), "undo");
    assert_eq!(HistoryKind::from_text("audit"), Some(HistoryKind::Audit));
}
