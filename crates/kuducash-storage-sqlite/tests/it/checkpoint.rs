use crate::common;

use std::collections::HashMap;

use common::*;
use jiff::civil::{Date, date};
use kuducash_app::AppError;
use kuducash_app::ports::{RegisterRow, StoreRead};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName, own_balance};
use kuducash_domain::ids::{AccountId, SplitId, TransactionId};
use kuducash_domain::transaction::{ReconcileState, Split, SplitOriginal, Transaction, VoidRecord};
use kuducash_storage_sqlite::Book;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

const CHECKING: u128 = 1;
const GROCERIES: u128 = 2;
const SAVINGS: u128 = 3;

fn aid(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

fn book_with_accounts(dir: &std::path::Path) -> Book {
    let book = new_book(dir, "B");
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    let acct = |n, name: &str, class, kind| {
        Account::new(
            aid(n),
            AccountName::parse(name).unwrap(),
            class,
            Some(kind),
            &eur,
            None,
        )
        .unwrap()
    };
    book.write(|w| {
        w.insert_account(&acct(
            CHECKING,
            "Checking",
            AccountClass::Asset,
            AccountKind::Bank,
        ))?;
        w.insert_account(&acct(
            GROCERIES,
            "Groceries",
            AccountClass::Expense,
            AccountKind::Category,
        ))?;
        w.insert_account(&acct(
            SAVINGS,
            "Savings",
            AccountClass::Asset,
            AccountKind::Bank,
        ))
    })
    .unwrap();
    book
}

/// SplitMix64: reproducible test data without a dependency.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn split(id: u128, account: u128, amount: Decimal) -> Split {
    Split {
        id: SplitId::from_uuid(Uuid::from_u128(id)),
        account: aid(account),
        value: amount,
        amount,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
        bank_ref: None,
    }
}

fn txn(id: u128, post_date: Date, entered_secs: i64, splits: Vec<Split>) -> Transaction {
    let eur = kuducash_domain::ids::CommodityId::from_uuid(Uuid::nil());
    Transaction {
        id: TransactionId::from_uuid(Uuid::from_u128(id)),
        currency: eur,
        post_date,
        entered_at: jiff::Timestamp::from_second(1_767_225_600 + entered_secs).unwrap(),
        number: None,
        description: String::new(),
        notes: None,
        splits,
        void: None,
    }
}

fn simple(id: u128, post_date: Date, entered_secs: i64, amount: Decimal) -> Transaction {
    txn(
        id,
        post_date,
        entered_secs,
        vec![
            split(id * 10, CHECKING, amount),
            split(id * 10 + 1, GROCERIES, -amount),
        ],
    )
}

fn insert_all(book: &Book, txns: &[Transaction]) {
    let eur = book.read(|r| r.commodities()).unwrap().remove(0).id();
    book.write(|w| {
        for t in txns {
            let mut t = t.clone();
            t.currency = eur;
            w.insert_transaction(&t)?;
        }
        Ok(())
    })
    .unwrap();
}

fn rows(book: &Book, account: u128) -> Vec<RegisterRow> {
    book.read_with(|r| -> Result<_, AppError> {
        let len = r.register_len(&[aid(account)])?;
        let mut out = Vec::new();
        let mut offset = 0;
        while offset < len {
            out.extend(r.register_rows(&[aid(account)], offset, 500)?);
            offset += 500;
        }
        Ok(out)
    })
    .unwrap()
}

fn balances(book: &Book, as_of: Date) -> HashMap<AccountId, Decimal> {
    book.read_with(|r| r.own_balances_as_of(as_of)).unwrap()
}

/// The register computed the slow way from the transactions themselves.
fn naive_rows(txns: &HashMap<TransactionId, Transaction>, account: u128) -> Vec<RegisterRow> {
    let mut mine: Vec<&Transaction> = txns
        .values()
        .filter(|t| t.splits.iter().any(|s| s.account == aid(account)))
        .collect();
    mine.sort_by_key(|t| (t.post_date, t.entered_at, t.id));
    let mut balance = Decimal::ZERO;
    mine.into_iter()
        .map(|t| {
            let amount: Decimal = t
                .splits
                .iter()
                .filter(|s| s.account == aid(account))
                .map(|s| s.amount)
                .sum();
            balance += amount;
            RegisterRow {
                transaction: t.id,
                amount,
                balance,
            }
        })
        .collect()
}

fn naive_balance(
    txns: &HashMap<TransactionId, Transaction>,
    account: u128,
    as_of: Date,
) -> Decimal {
    let splits = txns.values().flat_map(|t| {
        t.splits
            .iter()
            .filter(|s| s.account == aid(account))
            .map(move |s| (t.post_date, s.amount))
    });
    own_balance(splits, as_of).unwrap()
}

#[test]
fn checkpoints_are_written_every_1024_splits() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_accounts(dir.path());
    let txns: Vec<Transaction> = (1..=2500)
        .map(|i| simple(i, date(2026, 1, 1), i64::try_from(i).unwrap(), dec!(1.00)))
        .collect();
    insert_all(&book, &txns);
    assert_eq!(rows(&book, CHECKING).last().unwrap().balance, dec!(2500.00));
    assert_eq!(
        book.checkpoints_for_tests(aid(CHECKING)).unwrap(),
        vec![(1024, "1024.00".to_owned()), (2048, "2048.00".to_owned())]
    );
}

#[test]
fn dom_data_model_ac8_emptied_checkpoints_give_the_same_results_and_are_rebuilt() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_accounts(dir.path());
    let txns: Vec<Transaction> = (1..=3000)
        .map(|i| {
            let day = date(2026, 1, 1) + jiff::Span::new().days(i64::try_from(i % 300).unwrap());
            simple(
                i,
                day,
                i64::try_from(i).unwrap(),
                Decimal::new(i64::try_from(i).unwrap(), 2),
            )
        })
        .collect();
    insert_all(&book, &txns);
    let dates = [date(2026, 2, 1), date(2026, 6, 30), date(2026, 12, 31)];
    let before_rows = rows(&book, CHECKING);
    let before_balances: Vec<_> = dates.iter().map(|d| balances(&book, *d)).collect();
    assert!(
        !book
            .checkpoints_for_tests(aid(CHECKING))
            .unwrap()
            .is_empty()
    );
    book.execute_for_tests("DELETE FROM account_checkpoint")
        .unwrap();
    assert!(
        book.checkpoints_for_tests(aid(CHECKING))
            .unwrap()
            .is_empty()
    );
    assert_eq!(rows(&book, CHECKING), before_rows);
    let after_balances: Vec<_> = dates.iter().map(|d| balances(&book, *d)).collect();
    assert_eq!(after_balances, before_balances);
    assert_eq!(book.checkpoints_for_tests(aid(CHECKING)).unwrap().len(), 2);
}

#[test]
fn register_matches_a_naive_computation_across_checkpoints() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_accounts(dir.path());
    let eur = book.read(|r| r.commodities()).unwrap().remove(0).id();
    let mut rng = Rng(42);
    let mut model: HashMap<TransactionId, Transaction> = HashMap::new();
    let mut next_id: u128 = 1;
    let make = |rng: &mut Rng, next_id: &mut u128| {
        let id = *next_id;
        *next_id += 1;
        let day = date(2026, 1, 1) + jiff::Span::new().days(i64::try_from(rng.below(200)).unwrap());
        let secs = i64::try_from(rng.below(50)).unwrap();
        let a = Decimal::new(i64::try_from(rng.below(10_000) + 1).unwrap(), 2);
        let mut t = if rng.below(10) == 0 {
            let b = Decimal::new(i64::try_from(rng.below(10_000) + 1).unwrap(), 2);
            txn(
                id,
                day,
                secs,
                vec![
                    split(id * 10, CHECKING, a),
                    split(id * 10 + 1, CHECKING, b),
                    split(id * 10 + 2, GROCERIES, -(a + b)),
                ],
            )
        } else {
            simple(id, day, secs, a)
        };
        if rng.below(20) == 0 {
            t.void = Some(VoidRecord {
                reason: "x".into(),
                voided_at: t.entered_at,
                originals: t
                    .splits
                    .iter()
                    .map(|s| SplitOriginal {
                        split: s.id,
                        value: s.value,
                        amount: s.amount,
                    })
                    .collect(),
            });
            for s in &mut t.splits {
                s.value = dec!(0.00);
                s.amount = dec!(0.00);
            }
        }
        t.currency = eur;
        t
    };
    let initial: Vec<Transaction> = (0..3000).map(|_| make(&mut rng, &mut next_id)).collect();
    insert_all(&book, &initial);
    for t in initial {
        model.insert(t.id, t);
    }
    let dates = [date(2026, 1, 15), date(2026, 4, 1), date(2026, 7, 19)];
    let check = |model: &HashMap<TransactionId, Transaction>| {
        for account in [CHECKING, SAVINGS] {
            assert_eq!(rows(&book, account), naive_rows(model, account));
        }
        for d in dates {
            let b = balances(&book, d);
            for account in [CHECKING, GROCERIES, SAVINGS] {
                assert_eq!(
                    b.get(&aid(account)).copied().unwrap_or_default(),
                    naive_balance(model, account, d),
                    "account {account} on {d}"
                );
            }
        }
    };
    check(&model);
    for _ in 0..5 {
        let mut ids: Vec<TransactionId> = model.keys().copied().collect();
        ids.sort();
        book.write(|w| {
            for _ in 0..20 {
                let t = make(&mut rng, &mut next_id);
                w.insert_transaction(&t)?;
                model.insert(t.id, t);
            }
            for _ in 0..10 {
                let id = ids[usize::try_from(rng.below(ids.len() as u64)).unwrap()];
                let Some(mut t) = model.get(&id).cloned() else {
                    continue;
                };
                if t.void.is_some() {
                    continue;
                }
                if let Some(s) = t.splits.iter_mut().find(|s| s.account == aid(CHECKING)) {
                    s.account = aid(SAVINGS);
                }
                w.replace_transaction(&t)?;
                model.insert(t.id, t);
            }
            for _ in 0..10 {
                let id = ids[usize::try_from(rng.below(ids.len() as u64)).unwrap()];
                if model.remove(&id).is_some() {
                    w.delete_transaction(id)?;
                }
            }
            Ok(())
        })
        .unwrap();
        check(&model);
    }
}

#[test]
fn equal_dates_and_entry_times_are_ordered_by_transaction_id() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_accounts(dir.path());
    let day = date(2026, 3, 1);
    insert_all(
        &book,
        &[
            simple(30, day, 0, dec!(3.00)),
            simple(10, day, 0, dec!(1.00)),
            simple(20, day, 0, dec!(2.00)),
        ],
    );
    let r = rows(&book, CHECKING);
    let ids: Vec<u128> = r
        .iter()
        .map(|x| x.transaction.as_uuid().as_u128())
        .collect();
    assert_eq!(ids, vec![10, 20, 30]);
    let b: Vec<Decimal> = r.iter().map(|x| x.balance).collect();
    assert_eq!(b, vec![dec!(1.00), dec!(3.00), dec!(6.00)]);
}

#[test]
fn positions_of_dates_and_transactions() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_accounts(dir.path());
    let txns: Vec<Transaction> = (1..=5)
        .map(|i| {
            let day = date(2026, 3, i8::try_from(i).unwrap());
            simple(i, day, 0, dec!(1.00))
        })
        .collect();
    insert_all(&book, &txns);
    let pos = |d: Date| {
        book.read_with(|r| r.register_position_of_date(&[aid(CHECKING)], d))
            .unwrap()
    };
    assert_eq!(pos(date(2026, 2, 28)), None);
    assert_eq!(pos(date(2026, 3, 3)), Some(2));
    assert_eq!(pos(date(2026, 12, 31)), Some(4));
    let of = |id: u128, account: u128| {
        book.read_with(|r| {
            r.register_position_of_txn(
                &[aid(account)],
                TransactionId::from_uuid(Uuid::from_u128(id)),
            )
        })
        .unwrap()
    };
    assert_eq!(of(4, CHECKING), Some(3));
    assert_eq!(of(4, SAVINGS), None);
    assert_eq!(of(99, CHECKING), None);
}

/// The register of a set of accounts computed the slow way.
fn naive_set_rows(txns: &[Transaction], accounts: &[AccountId]) -> Vec<RegisterRow> {
    let mut mine: Vec<&Transaction> = txns
        .iter()
        .filter(|t| t.splits.iter().any(|s| accounts.contains(&s.account)))
        .collect();
    mine.sort_by_key(|t| (t.post_date, t.entered_at, t.id));
    let mut balance = Decimal::ZERO;
    mine.into_iter()
        .map(|t| {
            let amount: Decimal = t
                .splits
                .iter()
                .filter(|s| accounts.contains(&s.account))
                .map(|s| s.amount)
                .sum();
            balance += amount;
            RegisterRow {
                transaction: t.id,
                amount,
                balance,
            }
        })
        .collect()
}

#[test]
fn set_register_rows_match_a_naive_sum_across_checkpoints() {
    let dir = tempfile::tempdir().unwrap();
    let book = book_with_accounts(dir.path());
    let start = date(2020, 1, 1);
    let txns: Vec<Transaction> = (1..=3000u128)
        .map(|i| {
            let day = start
                .checked_add(jiff::Span::new().days(i64::try_from(i / 3).unwrap()))
                .unwrap();
            let account = if i % 2 == 0 { CHECKING } else { SAVINGS };
            let amount = Decimal::new(i64::try_from(i % 97).unwrap() + 1, 2);
            txn(
                i,
                day,
                0,
                vec![
                    split(i * 10, account, amount),
                    split(i * 10 + 1, GROCERIES, -amount),
                ],
            )
        })
        .collect();
    insert_all(&book, &txns);
    let set = [aid(CHECKING), aid(SAVINGS)];
    let naive = naive_set_rows(&txns, &set);
    let (len, got) = book
        .read_with(|r| -> Result<_, AppError> {
            let len = r.register_len(&set)?;
            let mut got = Vec::new();
            for offset in [0u64, 1023, 1024, 2999] {
                got.push((offset, r.register_rows(&set, offset, 1)?.remove(0)));
            }
            Ok((len, got))
        })
        .unwrap();
    assert_eq!(len, 3000);
    for (offset, row) in got {
        assert_eq!(
            row,
            naive[usize::try_from(offset).unwrap()],
            "offset {offset}"
        );
    }
    let pos = book
        .read_with(|r| r.register_position_of_txn(&set, naive[1500].transaction))
        .unwrap();
    assert_eq!(pos, Some(1500));
}
