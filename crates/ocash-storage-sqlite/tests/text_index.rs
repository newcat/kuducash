//! The text index (DOM-DATA-MODEL 3 rule 5, FEAT-SEARCH 8.3, FEAT-IMPORT-RULES 6.2).

mod common;

use common::*;
use jiff::civil::date;
use ocash_app::integrity::Repair;
use ocash_app::ports::StoreWrite;
use ocash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use ocash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use ocash_domain::transaction::{ReconcileState, Split, Transaction};
use ocash_storage_sqlite::Book;
use proptest::prelude::*;
use rust_decimal::Decimal;
use uuid::Uuid;

fn aid(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

fn tid(n: u128) -> TransactionId {
    TransactionId::from_uuid(Uuid::from_u128(n))
}

fn book(dir: &std::path::Path) -> Book {
    let book = new_book(dir, "B");
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    book.write(|w| {
        for (n, name, class, kind) in [
            (1, "Checking", AccountClass::Asset, AccountKind::Bank),
            (2, "Food", AccountClass::Expense, AccountKind::Category),
        ] {
            w.insert_account(
                &Account::new(
                    aid(n),
                    AccountName::parse(name).unwrap(),
                    class,
                    Some(kind),
                    &eur,
                    None,
                )
                .unwrap(),
            )?;
        }
        Ok(())
    })
    .unwrap();
    book
}

fn split(id: u128, account: u128, amount: i64, memo: &str) -> Split {
    let amount = Decimal::new(amount, 2);
    Split {
        id: SplitId::from_uuid(Uuid::from_u128(id)),
        account: aid(account),
        value: amount,
        amount,
        memo: memo.to_owned(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
        bank_ref: None,
    }
}

fn txn(
    id: u128,
    description: &str,
    number: Option<&str>,
    notes: Option<&str>,
    memo: &str,
) -> Transaction {
    Transaction {
        id: tid(id),
        currency: CommodityId::from_uuid(Uuid::nil()),
        post_date: date(2026, 3, 1),
        entered_at: jiff::Timestamp::from_second(1_767_225_600 + i64::try_from(id).unwrap())
            .unwrap(),
        number: number.map(str::to_owned),
        description: description.to_owned(),
        notes: notes.map(str::to_owned),
        splits: vec![
            split(id * 10, 1, -500, memo),
            split(id * 10 + 1, 2, 500, ""),
        ],
        void: None,
    }
}

fn insert(book: &Book, t: &Transaction) {
    let eur = book.read(|r| r.commodities()).unwrap().remove(0).id();
    let mut t = t.clone();
    t.currency = eur;
    book.write(|w| w.insert_transaction(&t)).unwrap();
}

fn replace(book: &Book, t: &Transaction) {
    let eur = book.read(|r| r.commodities()).unwrap().remove(0).id();
    let mut t = t.clone();
    t.currency = eur;
    book.write(|w| w.replace_transaction(&t)).unwrap();
}

#[test]
fn indexes_description_number_notes_and_memos() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(
        &book,
        &txn(
            1,
            "REWE Markt",
            Some("INV-7"),
            Some("birthday\npresent"),
            "Geschenk",
        ),
    );
    assert_eq!(
        book.text_words_for_tests(tid(1)).unwrap(),
        [
            "7", "birthday", "geschenk", "inv", "markt", "present", "rewe"
        ]
    );
}

#[test]
fn folded_words_are_indexed() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(&book, &txn(1, "Straße", None, None, ""));
    assert_eq!(book.text_words_for_tests(tid(1)).unwrap(), ["strasse"]);
}

#[test]
fn replace_drops_old_words_and_orphans() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(&book, &txn(1, "IKEA", None, None, ""));
    insert(&book, &txn(2, "IKEA Markt", None, None, ""));
    replace(&book, &txn(1, "Möbelhaus", None, None, ""));
    assert_eq!(book.text_words_for_tests(tid(1)).unwrap(), ["mobelhaus"]);
    // "ikea" is still posted by transaction 2, so it stays.
    assert!(
        book.text_vocabulary_for_tests()
            .unwrap()
            .contains(&"ikea".to_owned())
    );
    replace(&book, &txn(2, "Markt", None, None, ""));
    assert_eq!(
        book.text_vocabulary_for_tests().unwrap(),
        ["markt", "mobelhaus"]
    );
    assert!(book.text_index_is_current_for_tests().unwrap());
}

#[test]
fn delete_removes_postings() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(&book, &txn(1, "IKEA", None, None, ""));
    book.write(|w| w.delete_transaction(tid(1))).unwrap();
    assert!(book.text_vocabulary_for_tests().unwrap().is_empty());
    assert!(book.text_index_is_current_for_tests().unwrap());
}

#[test]
fn repair_rebuilds_a_damaged_index() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(&book, &txn(1, "REWE Markt", None, None, ""));
    book.execute_for_tests("DELETE FROM text_posting").unwrap();
    book.execute_for_tests("DELETE FROM text_trigram").unwrap();
    assert!(!book.text_index_is_current_for_tests().unwrap());
    let report = book
        .write(|w| {
            w.check_integrity()
                .map_err(|_| ocash_storage_sqlite::StorageError::InvalidInput)
        })
        .unwrap();
    assert!(report.repairs.contains(&Repair::TextIndex));
    assert!(book.text_index_is_current_for_tests().unwrap());
    assert_eq!(
        book.text_words_for_tests(tid(1)).unwrap(),
        ["markt", "rewe"]
    );
    let again = book
        .write(|w| {
            w.check_integrity()
                .map_err(|_| ocash_storage_sqlite::StorageError::InvalidInput)
        })
        .unwrap();
    assert!(!again.repairs.contains(&Repair::TextIndex));
}

#[derive(Debug, Clone)]
enum Op {
    Insert(u8, String, String),
    Replace(u8, String, String),
    Delete(u8),
}

fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            Just("rewe"),
            Just("Markt"),
            Just("Straße"),
            Just("INV-7"),
            Just("x9"),
            Just("café")
        ],
        0..4,
    )
    .prop_map(|w| w.join(" "))
}

fn write_ops() -> impl Strategy<Value = Vec<Op>> {
    proptest::collection::vec(
        prop_oneof![
            (0u8..4, text(), text()).prop_map(|(i, d, m)| Op::Insert(i, d, m)),
            (0u8..4, text(), text()).prop_map(|(i, d, m)| Op::Replace(i, d, m)),
            (0u8..4).prop_map(Op::Delete),
        ],
        1..20,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn the_index_equals_a_rebuild_after_any_writes(ops in write_ops()) {
        let dir = tempfile::tempdir().unwrap();
        let book = book(dir.path());
        let mut present = std::collections::BTreeSet::new();
        for op in ops {
            match op {
                Op::Insert(i, d, m) if !present.contains(&i) => {
                    insert(&book, &txn(u128::from(i) + 1, &d, None, Some(&m), &m));
                    present.insert(i);
                }
                Op::Replace(i, d, m) if present.contains(&i) => {
                    replace(&book, &txn(u128::from(i) + 1, &d, Some("n1"), None, &m));
                }
                Op::Delete(i) if present.remove(&i) => {
                    book.write(|w| w.delete_transaction(tid(u128::from(i) + 1))).unwrap();
                }
                _ => {}
            }
            prop_assert!(book.text_index_is_current_for_tests().unwrap());
        }
    }
}
