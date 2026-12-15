use kuducash_domain::ids::{AccountId, IdError};
use uuid::Uuid;

#[test]
fn ids_round_trip_lowercase_hyphenated() {
    let id = AccountId::from_uuid(Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0001));
    let text = id.to_string();
    assert_eq!(text, "01930000-0000-7000-8000-000000000001");
    assert_eq!(AccountId::parse(&text).unwrap(), id);
    assert_eq!(AccountId::parse(&text.to_uppercase()).unwrap(), id);
}

#[test]
fn ids_reject_garbage() {
    let err = AccountId::parse("not-an-id").unwrap_err();
    assert_eq!(err.code(), "id.invalid");
    assert!(matches!(err, IdError::Invalid));
}
