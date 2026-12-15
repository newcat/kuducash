use crate::common;
use common::*;
use jiff::Timestamp;
use jiff::civil::{Date, date};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, SplitId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::transaction::{ReconcileState, Split, Transaction};
use kuducash_storage_sqlite::Book;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn aid(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

fn tid(n: u128) -> TransactionId {
    TransactionId::from_uuid(Uuid::from_u128(n))
}

fn account(id: u128, name: &str, class: AccountClass, c: &Commodity) -> Account {
    Account::new(
        aid(id),
        AccountName::parse(name).unwrap(),
        class,
        Some(match class {
            AccountClass::Asset => AccountKind::Bank,
            _ => AccountKind::Category,
        }),
        c,
        None,
    )
    .unwrap()
}

fn split(id: u128, account: u128, v: Decimal) -> Split {
    Split {
        id: SplitId::from_uuid(Uuid::from_u128(id)),
        account: aid(account),
        value: v,
        amount: v,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
        bank_ref: None,
    }
}

fn txn(n: u128, eur: &Commodity, post: Date, entered: &str) -> Transaction {
    Transaction {
        id: tid(n),
        currency: eur.id(),
        post_date: post,
        entered_at: entered.parse::<Timestamp>().unwrap(),
        number: None,
        description: String::new(),
        notes: None,
        splits: vec![
            split(n * 10, 1, dec!(-1.00)),
            split(n * 10 + 1, 2, dec!(1.00)),
        ],
        void: None,
    }
}

fn seeded() -> (tempfile::TempDir, Book, Commodity) {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let id = book.read(|r| r.settings()).unwrap().default_currency;
    let eur = book
        .read(|r| r.commodities())
        .unwrap()
        .into_iter()
        .find(|c| c.id() == id)
        .unwrap();
    book.write(|w| {
        w.insert_account(&account(1, "Checking", AccountClass::Asset, &eur))?;
        w.insert_account(&account(2, "Groceries", AccountClass::Expense, &eur))
    })
    .unwrap();
    (dir, book, eur)
}

fn recent(book: &Book, limit: u32) -> Vec<TransactionId> {
    book.read_with(|r| r.recent_transaction_ids(limit)).unwrap()
}

#[test]
fn feat_overview_ac9_recent_by_entered_at_not_post_date() {
    let (_d, book, eur) = seeded();
    book.write(|w| {
        for n in 1..=12u128 {
            let entered = format!("2026-03-{:02}T08:00:00.000Z", n);
            let post = if n == 12 {
                date(2025, 3, 1)
            } else {
                date(2026, 3, 1)
            };
            w.insert_transaction(&txn(n, &eur, post, &entered))?;
        }
        Ok(())
    })
    .unwrap();
    let ids = recent(&book, 10);
    assert_eq!(ids.len(), 10);
    assert_eq!(ids[0], tid(12));
    assert_eq!(ids[9], tid(3));
}

#[test]
fn ties_on_entered_at_order_by_id_descending() {
    let (_d, book, eur) = seeded();
    book.write(|w| {
        for n in [1u128, 3, 2] {
            w.insert_transaction(&txn(n, &eur, date(2026, 3, 1), "2026-03-01T08:00:00.000Z"))?;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(recent(&book, 10), vec![tid(3), tid(2), tid(1)]);
}

#[test]
fn empty_book_has_no_recent() {
    let (_d, book, _eur) = seeded();
    assert_eq!(recent(&book, 10), Vec::<TransactionId>::new());
}
