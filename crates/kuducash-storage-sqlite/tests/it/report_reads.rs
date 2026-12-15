//! FEAT-REPORTS-BASIC: the storage reads behind reports, against real SQLite.
use crate::common;
use common::*;
use jiff::Timestamp;
use jiff::civil::{Date, date};
use kuducash_app::ports::StoreRead;
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::transaction::{ReconcileState, Split, Transaction, void};
use kuducash_storage_sqlite::Book;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn aid(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

fn account(id: u128, name: &str, class: AccountClass, c: &Commodity) -> Account {
    Account::new(
        aid(id),
        AccountName::parse(name).unwrap(),
        class,
        Some(match class {
            AccountClass::Asset => AccountKind::Bank,
            AccountClass::Equity => AccountKind::OpeningBalance,
            _ => AccountKind::Category,
        }),
        c,
        None,
    )
    .unwrap()
}

fn split(id: u128, account: u128, value: Decimal, amount: Decimal) -> Split {
    Split {
        id: SplitId::from_uuid(Uuid::from_u128(id)),
        account: aid(account),
        value,
        amount,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
        bank_ref: None,
    }
}

fn txn(id: u128, currency: &Commodity, post_date: Date, splits: Vec<Split>) -> Transaction {
    Transaction {
        id: TransactionId::from_uuid(Uuid::from_u128(id)),
        currency: currency.id(),
        post_date,
        entered_at: "2026-03-01T08:00:00.000Z".parse().unwrap(),
        number: None,
        description: String::new(),
        notes: None,
        splits,
        void: None,
    }
}

/// EUR book with 1 Checking, 2 Groceries (expense), 3 Salary (income), 4 Opening
/// (equity), 5 US shop (USD expense).
fn seeded() -> (tempfile::TempDir, Book, Commodity, Commodity) {
    use AccountClass::*;
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let id = book.read(|r| r.settings()).unwrap().default_currency;
    let eur = book
        .read(|r| r.commodities())
        .unwrap()
        .into_iter()
        .find(|c| c.id() == id)
        .unwrap();
    let usd = Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(2)), "USD").unwrap();
    book.write(|w| {
        w.insert_commodity(&usd)?;
        w.insert_account(&account(1, "Checking", Asset, &eur))?;
        w.insert_account(&account(2, "Groceries", Expense, &eur))?;
        w.insert_account(&account(3, "Salary", Income, &eur))?;
        w.insert_account(&account(4, "Opening", Equity, &eur))?;
        w.insert_account(&account(5, "US shop", Expense, &usd))
    })
    .unwrap();
    (dir, book, eur, usd)
}

/// A purchase from Checking into `category`.
fn spend(n: u128, eur: &Commodity, d: Date, category: u128, v: Decimal) -> Transaction {
    txn(
        n,
        eur,
        d,
        vec![split(n * 10, 1, -v, -v), split(n * 10 + 1, category, v, v)],
    )
}

fn insert(book: &Book, txns: &[Transaction]) {
    book.write(|w| txns.iter().try_for_each(|t| w.insert_transaction(t)))
        .unwrap();
}

fn flows(book: &Book, from: Date, to: Date) -> Vec<(u128, Date, Decimal, Decimal)> {
    book.read_with(|r| r.category_flows(from, to))
        .unwrap()
        .into_iter()
        .map(|f| (f.account.as_uuid().as_u128(), f.date, f.amount, f.value))
        .collect()
}

#[test]
fn category_flows_sum_per_account_date_currency() {
    let (_d, book, eur, _) = seeded();
    insert(
        &book,
        &[
            spend(1, &eur, date(2026, 11, 3), 2, dec!(40.00)),
            spend(2, &eur, date(2026, 11, 3), 2, dec!(12.50)),
            spend(3, &eur, date(2026, 11, 4), 2, dec!(5.00)),
        ],
    );
    assert_eq!(
        flows(&book, date(2026, 11, 1), date(2026, 11, 30)),
        vec![
            (2, date(2026, 11, 3), dec!(52.50), dec!(52.50)),
            (2, date(2026, 11, 4), dec!(5.00), dec!(5.00)),
        ]
    );
}

#[test]
fn category_flows_skip_voided() {
    let (_d, book, eur, _) = seeded();
    let t = spend(1, &eur, date(2026, 11, 3), 2, dec!(40.00));
    let v = void(
        &t,
        "oops",
        "2026-11-05T12:00:00.250Z".parse::<Timestamp>().unwrap(),
    )
    .unwrap();
    insert(
        &book,
        &[v, spend(2, &eur, date(2026, 11, 3), 2, dec!(1.00))],
    );
    assert_eq!(
        flows(&book, date(2026, 11, 1), date(2026, 11, 30)),
        vec![(2, date(2026, 11, 3), dec!(1.00), dec!(1.00))]
    );
}

#[test]
fn category_flows_skip_asset_and_equity() {
    let (_d, book, eur, _) = seeded();
    insert(
        &book,
        &[
            txn(
                1,
                &eur,
                date(2026, 11, 3),
                vec![
                    split(10, 4, dec!(-9.00), dec!(-9.00)),
                    split(11, 1, dec!(9.00), dec!(9.00)),
                ],
            ),
            txn(
                2,
                &eur,
                date(2026, 11, 3),
                vec![
                    split(20, 1, dec!(100.00), dec!(100.00)),
                    split(21, 3, dec!(-100.00), dec!(-100.00)),
                ],
            ),
        ],
    );
    assert_eq!(
        flows(&book, date(2026, 11, 1), date(2026, 11, 30)),
        vec![(3, date(2026, 11, 3), dec!(-100.00), dec!(-100.00))]
    );
}

#[test]
fn category_flows_respect_bounds() {
    let (_d, book, eur, _) = seeded();
    insert(
        &book,
        &[
            spend(1, &eur, date(2026, 10, 31), 2, dec!(1.00)),
            spend(2, &eur, date(2026, 11, 1), 2, dec!(2.00)),
            spend(3, &eur, date(2026, 11, 30), 2, dec!(3.00)),
            spend(4, &eur, date(2026, 12, 1), 2, dec!(4.00)),
        ],
    );
    let got: Vec<Decimal> = flows(&book, date(2026, 11, 1), date(2026, 11, 30))
        .into_iter()
        .map(|f| f.2)
        .collect();
    assert_eq!(got, vec![dec!(2.00), dec!(3.00)]);
}

#[test]
fn category_flows_keep_amount_and_value_apart() {
    let (_d, book, eur, _) = seeded();
    insert(
        &book,
        &[txn(
            1,
            &eur,
            date(2026, 11, 3),
            vec![
                split(10, 1, dec!(-9.20), dec!(-9.20)),
                split(11, 5, dec!(9.20), dec!(10.00)),
            ],
        )],
    );
    assert_eq!(
        flows(&book, date(2026, 11, 1), date(2026, 11, 30)),
        vec![(5, date(2026, 11, 3), dec!(10.00), dec!(9.20))]
    );
}

#[test]
fn oldest_post_date_of_empty_book_is_none() {
    let (_d, book, eur, _) = seeded();
    assert_eq!(book.read_with(|r| r.oldest_post_date()).unwrap(), None);
    insert(
        &book,
        &[
            spend(1, &eur, date(2026, 5, 2), 2, dec!(1.00)),
            spend(2, &eur, date(2025, 1, 9), 2, dec!(1.00)),
        ],
    );
    assert_eq!(
        book.read_with(|r| r.oldest_post_date()).unwrap(),
        Some(date(2025, 1, 9))
    );
}

#[test]
fn count_between_includes_voided() {
    let (_d, book, eur, _) = seeded();
    let t = spend(1, &eur, date(2026, 11, 3), 2, dec!(1.00));
    let v = void(
        &t,
        "oops",
        "2026-11-05T12:00:00.250Z".parse::<Timestamp>().unwrap(),
    )
    .unwrap();
    insert(
        &book,
        &[
            v,
            spend(2, &eur, date(2026, 10, 1), 2, dec!(1.00)),
            spend(3, &eur, date(2026, 12, 1), 2, dec!(1.00)),
        ],
    );
    let count = |from, to| {
        book.read_with(|r| r.transaction_count_between(from, to))
            .unwrap()
    };
    assert_eq!(count(Some(date(2026, 11, 1)), date(2026, 11, 30)), 1);
    assert_eq!(count(None, date(2026, 11, 30)), 2);
}
