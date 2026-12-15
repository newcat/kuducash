//! NFR-SECURITY §2: the recovery-key format.

use kuducash_app::recovery_key::{RecoveryKeyError, encode, parse};
use kuducash_app::secret::RawKey;
use proptest::prelude::*;

fn counting() -> [u8; 32] {
    core::array::from_fn(|i| u8::try_from(i).unwrap())
}

const COUNTING: &str = "000G-40R4-0M30-E209-185G-R38E-1W81-24GK-2GAH-C5RR-34D1-P70X-3RFG-CC6W";

#[test]
fn nfr_security_ac5_encodes_fourteen_groups_with_checksum() {
    assert_eq!(
        &*encode(&RawKey::from_bytes([0; 32])),
        "0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-CSM7"
    );
    let text = encode(&RawKey::from_bytes(counting()));
    assert_eq!(&*text, COUNTING);
    let groups: Vec<&str> = text.split('-').collect();
    assert_eq!(groups.len(), 14);
    assert!(groups.iter().all(|g| g.len() == 4));
}

#[test]
fn nfr_security_ac5_lenient_input_parses() {
    // Lower case, no hyphens, O for 0, l for 1, I for 1, spaces anywhere.
    let typed = "OOOg 4OR4OM3OE2O9l85GR38E1W8I24GK2GAHC5RR34DlP7OX3RFGCC6W";
    assert_eq!(parse(typed).unwrap().as_bytes(), &counting());
    assert_eq!(parse(COUNTING).unwrap().as_bytes(), &counting());
}

#[test]
fn nfr_security_ac5_one_changed_character_is_a_checksum_error() {
    // Group 5 "185G" becomes "185H".
    let changed = COUNTING.replacen("185G", "185H", 1);
    assert_eq!(parse(&changed).err(), Some(RecoveryKeyError::Checksum));
}

#[test]
fn u_is_invalid_and_names_its_group() {
    let bad = COUNTING.replacen("0M30", "0MU0", 1);
    assert_eq!(
        parse(&bad).err(),
        Some(RecoveryKeyError::InvalidChar { group: 3 })
    );
    assert_eq!(
        RecoveryKeyError::InvalidChar { group: 3 }.code(),
        "recovery_key.invalid_char"
    );
}

#[test]
fn wrong_length_is_rejected() {
    let plain = COUNTING.replace('-', "");
    assert_eq!(parse(&plain[..55]).err(), Some(RecoveryKeyError::Length));
    let long = format!("{}0", COUNTING.replace('-', ""));
    assert_eq!(parse(&long).err(), Some(RecoveryKeyError::Length));
    assert_eq!(RecoveryKeyError::Length.code(), "recovery_key.length");
}

#[test]
fn nonzero_padding_bits_are_a_checksum_error() {
    // The 52nd character carries the last bit of the key and 4 padding bits. "0" → "1"
    // sets a padding bit only.
    let zeros = "0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-0001-CSM7";
    assert_eq!(parse(zeros).err(), Some(RecoveryKeyError::Checksum));
    assert_eq!(RecoveryKeyError::Checksum.code(), "recovery_key.checksum");
}

proptest! {
    #[test]
    fn parse_inverts_encode(bytes in proptest::array::uniform32(any::<u8>())) {
        let text = encode(&RawKey::from_bytes(bytes));
        let parsed = parse(&text).unwrap();
        prop_assert_eq!(parsed.as_bytes(), &bytes);
    }
}
