//! The text index (DOM-DATA-MODEL 3 rule 5, FEAT-SEARCH 8.3, FEAT-IMPORT-RULES 6.2).

use crate::common;

use common::*;
use jiff::civil::date;
use kuducash_app::integrity::Repair;
use kuducash_app::ports::{SearchScan, StoreRead, StoreWrite};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use kuducash_domain::transaction::{ReconcileState, Split, Transaction, void};
use kuducash_storage_sqlite::Book;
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
                .map_err(|_| kuducash_storage_sqlite::StorageError::InvalidInput)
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
                .map_err(|_| kuducash_storage_sqlite::StorageError::InvalidInput)
        })
        .unwrap();
    assert!(!again.repairs.contains(&Repair::TextIndex));
}

fn candidates(book: &Book, part: &str) -> Vec<TransactionId> {
    let mut ids = book.read_with(|r| r.text_part_candidates(part)).unwrap();
    ids.sort();
    ids
}

#[test]
fn part_candidates_find_inner_parts() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(&book, &txn(1, "REWE Markt", None, None, ""));
    insert(&book, &txn(2, "Rent", None, None, ""));
    insert(&book, &txn(3, "IKEA", None, None, ""));
    assert_eq!(candidates(&book, "arkt"), [tid(1)]);
    assert_eq!(candidates(&book, "re"), [tid(1), tid(2)]);
    assert_eq!(candidates(&book, "rewe"), [tid(1)]);
    assert!(candidates(&book, "zzz").is_empty());
}

#[test]
fn index_lookup_treats_pattern_characters_literally() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(&book, &txn(1, "Rabatt 50%", None, None, ""));
    insert(&book, &txn(2, "Rabatt 500", None, None, ""));
    insert(&book, &txn(3, "a_b", None, None, ""));
    assert_eq!(candidates(&book, "50"), [tid(1), tid(2)]);
    assert_eq!(candidates(&book, "a"), [tid(1), tid(2), tid(3)]);
    assert!(candidates(&book, "%").is_empty());
    assert!(candidates(&book, "_").is_empty());
}

#[test]
fn words_by_length_filter_by_chars() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(&book, &txn(1, "Möbel Haus IKEA", None, None, ""));
    let mut words = book.read_with(|r| r.index_words_by_length(4, 5)).unwrap();
    words.sort();
    assert_eq!(words, ["haus", "ikea", "mobel"]);
    let words = book.read_with(|r| r.index_words_by_length(5, 5)).unwrap();
    assert_eq!(words, ["mobel"]);
}

#[test]
fn trigram_counts_and_transactions() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(&book, &txn(1, "rewe markt", None, None, ""));
    insert(&book, &txn(2, "rent", None, None, ""));
    let counts = book
        .read_with(|r| {
            r.trigram_word_counts(&["ren".to_owned(), "rew".to_owned(), "qqq".to_owned()])
        })
        .unwrap();
    assert_eq!(
        counts,
        [
            ("ren".to_owned(), 1),
            ("rew".to_owned(), 1),
            ("qqq".to_owned(), 0)
        ]
    );
    let shared = book
        .read_with(|r| r.trigram_word_counts(&["  r".to_owned()]))
        .unwrap();
    assert_eq!(shared, [("  r".to_owned(), 2)]);
    let mut ids = book
        .read_with(|r| r.transactions_with_trigrams(&["  r".to_owned()]))
        .unwrap();
    ids.sort();
    assert_eq!(ids, [tid(1), tid(2)]);
    let ids = book
        .read_with(|r| r.transactions_with_trigrams(&["ent".to_owned(), "qqq".to_owned()]))
        .unwrap();
    assert_eq!(ids, [tid(2)]);
    let ids = book
        .read_with(|r| r.transactions_with_words(&["markt".to_owned(), "nope".to_owned()]))
        .unwrap();
    assert_eq!(ids, [tid(1)]);
    assert!(
        book.read_with(|r| r.transactions_with_words(&[]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn scan_honours_period_accounts_and_candidates() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    let mut a = txn(1, "one", None, Some("n"), "memo one");
    a.post_date = date(2026, 1, 10);
    let mut b = txn(2, "two", Some("7"), None, "");
    b.post_date = date(2026, 2, 10);
    let mut c = txn(3, "three", None, None, "");
    c.post_date = date(2026, 3, 10);
    c.splits = vec![split(31, 2, -100, ""), split(32, 2, 100, "")];
    for t in [&a, &b, &c] {
        insert(&book, t);
    }
    let scan = |s: SearchScan| book.read_with(|r| r.search_scan(&s)).unwrap();
    let all = SearchScan {
        from: None,
        to: None,
        accounts: None,
        transactions: None,
        with_texts: false,
    };
    let rows = scan(all.clone());
    assert_eq!(
        rows.iter().map(|r| r.id).collect::<Vec<_>>(),
        [tid(1), tid(2), tid(3)]
    );
    assert!(rows[0].memos.is_empty());
    assert_eq!(rows[0].notes.as_deref(), Some("n"));
    assert_eq!(rows[1].number.as_deref(), Some("7"));
    assert_eq!(rows[0].splits.len(), 2);
    assert_eq!(rows[0].splits[0].account, aid(1));
    assert_eq!(rows[0].splits[0].amount, Decimal::new(-500, 2));
    assert!(!rows[0].void);
    let texts = scan(SearchScan {
        with_texts: true,
        ..all.clone()
    });
    assert_eq!(texts[0].memos, ["memo one"]);
    let ids =
        |rows: Vec<kuducash_app::ports::ScanRow>| rows.iter().map(|r| r.id).collect::<Vec<_>>();
    assert_eq!(
        ids(scan(SearchScan {
            from: Some(date(2026, 2, 10)),
            to: Some(date(2026, 3, 9)),
            ..all.clone()
        })),
        [tid(2)]
    );
    assert_eq!(
        ids(scan(SearchScan {
            accounts: Some(vec![aid(1)]),
            ..all.clone()
        })),
        [tid(1), tid(2)]
    );
    assert_eq!(
        ids(scan(SearchScan {
            transactions: Some(vec![tid(3), tid(1)]),
            to: Some(date(2026, 2, 1)),
            ..all.clone()
        })),
        [tid(1)]
    );
    assert!(
        scan(SearchScan {
            transactions: Some(vec![]),
            ..all
        })
        .is_empty()
    );
    let past = book
        .read_with(|r| r.past_transactions(&[tid(3), tid(1)]))
        .unwrap();
    assert_eq!(past.len(), 2);
    assert_eq!(past[0].id, tid(1));
    assert_eq!(past[0].accounts, [aid(1), aid(2)]);
    assert_eq!(past[0].notes.as_deref(), Some("n"));
    assert_eq!(past[1].accounts, [aid(2), aid(2)]);
    assert!(!past[0].voided);
}

#[test]
fn scan_gives_original_values_of_voided_transactions() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    let t = txn(1, "void me", None, None, "");
    insert(&book, &t);
    let eur = book.read(|r| r.commodities()).unwrap().remove(0).id();
    let mut stored = t.clone();
    stored.currency = eur;
    let voided = void(
        &stored,
        "mistake",
        jiff::Timestamp::from_second(1_800_000_000).unwrap(),
    )
    .unwrap();
    book.write(|w| w.replace_transaction(&voided)).unwrap();
    let rows = book
        .read_with(|r| {
            r.search_scan(&SearchScan {
                from: None,
                to: None,
                accounts: None,
                transactions: None,
                with_texts: false,
            })
        })
        .unwrap();
    assert!(rows[0].void);
    assert_eq!(rows[0].splits[0].amount, Decimal::new(-500, 2));
    assert_eq!(rows[0].splits[0].value, Decimal::new(-500, 2));
    assert_eq!(rows[0].splits[1].amount, Decimal::new(500, 2));
    let past = book.read_with(|r| r.past_transactions(&[tid(1)])).unwrap();
    assert!(past[0].voided);
}

#[test]
fn a_word_kept_across_a_replace_keeps_its_id() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    // "zeta" (a higher id) stays, so a deleted and re-inserted "alpha" would get a new id.
    insert(&book, &txn(1, "Alpha", None, None, ""));
    insert(&book, &txn(2, "Zeta", None, None, ""));
    let id = |word: &str| book.text_word_id_for_tests(word).unwrap();
    let before = id("alpha");
    assert!(id("zeta") > before);
    replace(&book, &txn(1, "Alpha Gamma", None, None, ""));
    assert_eq!(id("alpha"), before);
    assert!(book.text_index_is_current_for_tests().unwrap());
}

#[test]
fn repair_removes_extra_rows() {
    let dir = tempfile::tempdir().unwrap();
    let book = book(dir.path());
    insert(&book, &txn(1, "REWE Markt", None, None, ""));
    book.execute_for_tests("INSERT INTO text_word (word) VALUES ('stray')")
        .unwrap();
    book.execute_for_tests(&format!(
            "INSERT INTO text_posting (word_id, txn_id) SELECT id, '{}' FROM text_word WHERE word = 'stray'",
            tid(1)
        ),
    )
    .unwrap();
    assert!(!book.text_index_is_current_for_tests().unwrap());
    let report = book
        .write(|w| {
            w.check_integrity()
                .map_err(|_| kuducash_storage_sqlite::StorageError::InvalidInput)
        })
        .unwrap();
    assert!(report.repairs.contains(&Repair::TextIndex));
    assert!(book.text_index_is_current_for_tests().unwrap());
    assert_eq!(book.text_vocabulary_for_tests().unwrap(), ["markt", "rewe"]);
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
