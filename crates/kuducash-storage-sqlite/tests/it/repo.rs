use crate::common;
use common::*;
use jiff::Timestamp;
use jiff::civil::{Date, date};
use kuducash_domain::account::{
    Account, AccountClass, AccountKind, AccountName, CsvDateFormat, CsvEncoding, CsvFileSettings,
    CsvLayout, CsvRole, CsvSeparator, DecimalSeparator, Statement, own_balance,
};
use kuducash_domain::ids::{AccountId, CommodityId, PriceId, SplitId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::{Price, PriceSource, transaction_prices};
use kuducash_domain::price_provider::{ProviderName, ProviderSource};
use kuducash_domain::transaction::{ReconcileState, Split, Transaction, void};
use kuducash_storage_sqlite::{Book, StorageError, open_book};
use proptest::prelude::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn cid(n: u128) -> CommodityId {
    CommodityId::from_uuid(Uuid::from_u128(n))
}
fn aid(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}
fn tid(n: u128) -> TransactionId {
    TransactionId::from_uuid(Uuid::from_u128(n))
}
fn sid(n: u128) -> SplitId {
    SplitId::from_uuid(Uuid::from_u128(n))
}
fn pid(n: u128) -> PriceId {
    PriceId::from_uuid(Uuid::from_u128(n))
}
fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

fn eur_of(book: &Book) -> Commodity {
    let id = book.read(|r| r.settings()).unwrap().default_currency;
    book.read(|r| r.commodities())
        .unwrap()
        .into_iter()
        .find(|c| c.id() == id)
        .unwrap()
}

fn account(
    id: u128,
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    c: &Commodity,
    parent: Option<u128>,
) -> Account {
    Account::new(
        aid(id),
        AccountName::parse(name).unwrap(),
        class,
        Some(kind),
        c,
        parent.map(aid),
    )
    .unwrap()
}

fn split(id: u128, account: u128, value: Decimal, amount: Decimal) -> Split {
    Split {
        id: sid(id),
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
        id: tid(id),
        currency: currency.id(),
        post_date,
        entered_at: ts("2026-03-01T08:00:00.000Z"),
        number: None,
        description: String::new(),
        notes: None,
        splits,
        void: None,
    }
}

/// A book with EUR (from creation), USD and ACME, and accounts 1 Checking (EUR),
/// 2 Groceries (EUR expense), 3 Savings US (USD), 4 ACME shares.
fn seeded() -> (tempfile::TempDir, Book, Commodity, Commodity, Commodity) {
    use AccountClass::*;
    use AccountKind::*;
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let eur = eur_of(&book);
    let usd = Commodity::currency(cid(2), "USD").unwrap();
    let acme = Commodity::security(cid(10), "NASDAQ", "ACME", "Acme Corp.", 4).unwrap();
    book.write(|w| {
        w.insert_commodity(&usd)?;
        w.insert_commodity(&acme)?;
        w.insert_account(&account(1, "Checking", Asset, Bank, &eur, None))?;
        w.insert_account(&account(2, "Groceries", Expense, Category, &eur, None))?;
        w.insert_account(&account(3, "Savings US", Asset, Bank, &usd, None))?;
        w.insert_account(&account(4, "ACME shares", Asset, Investment, &acme, None))
    })
    .unwrap();
    (dir, book, eur, usd, acme)
}

#[test]
fn round_trips_preserve_every_field() {
    use AccountClass::*;
    use AccountKind::*;
    let (_dir, book, eur, usd, acme) = seeded();
    let mut parent = account(5, "Assets", Asset, Other, &eur, None);
    parent.placeholder = true;
    parent.hidden = true;
    parent.code = Some("1000".into());
    parent.description = Some("All assets".into());
    parent.notes = Some("Top level".into());
    parent.statement_ref = Some("DE89370400440532013000".into());
    parent.last_statement = Some(Statement {
        date: date(2026, 2, 28),
        ending_balance: dec!(12.30),
    });
    parent.pending_statement = Some(Statement {
        date: date(2026, 3, 31),
        ending_balance: dec!(-4.00),
    });
    let child = account(6, "Wallet", Asset, Cash, &eur, Some(5));

    let mut shop = txn(
        1,
        &eur,
        date(2026, 3, 2),
        vec![
            split(1, 1, dec!(-25.50), dec!(-25.50)),
            split(2, 2, dec!(25.50), dec!(25.50)),
        ],
    );
    shop.number = Some("42".into());
    shop.description = "Weekly shop".into();
    shop.notes = Some("with receipt".into());
    shop.splits[0].memo = "card".into();
    shop.splits[0].action = Some("ATM".into());
    shop.splits[0].bank_ref = Some("20261103-0042".into());
    shop.splits[0].reconcile = ReconcileState::Cleared;
    shop.splits[1].reconcile = ReconcileState::Reconciled {
        on: date(2026, 3, 31),
    };

    let transfer = txn(
        2,
        &eur,
        date(2026, 3, 1),
        vec![
            split(3, 1, dec!(-920.00), dec!(-920.00)),
            split(4, 3, dec!(920.00), dec!(1000.00)),
        ],
    );
    let voided = void(&transfer, "duplicate", ts("2026-03-05T12:00:00.250Z")).unwrap();

    let buy = txn(
        3,
        &eur,
        date(2026, 3, 3),
        vec![
            split(5, 4, dec!(100.00), dec!(3.0000)),
            split(6, 1, dec!(-100.00), dec!(-100.00)),
        ],
    );
    let tree = kuducash_domain::account::AccountTree::new(book.read(|r| r.accounts()).unwrap(), []);
    let commodities = [eur.clone(), usd.clone(), acme.clone()]
        .into_iter()
        .map(|c| (c.id(), c))
        .collect();
    let derived = transaction_prices(
        &buy,
        &kuducash_domain::transaction::Catalog {
            tree: &tree,
            commodities: &commodities,
        },
    )
    .unwrap();
    let txn_price = Price::from_transaction(pid(1), &buy, &derived[0]);
    let price = |n: u128, c: &Commodity, cur: &Commodity, v: Decimal, source: PriceSource| Price {
        id: pid(n),
        commodity: c.id(),
        currency: cur.id(),
        date: date(2026, 3, 1),
        value: v,
        source,
        transaction: None,
        entered_at: ts("2026-03-01T09:00:00.000Z"),
    };
    let prices = vec![
        txn_price.clone(),
        price(2, &acme, &eur, dec!(33.5), PriceSource::User),
        price(3, &usd, &eur, dec!(0.92), PriceSource::Import),
        price(4, &usd, &eur, dec!(0.9175), PriceSource::Online),
    ];

    book.write(|w| {
        w.insert_account(&parent)?;
        w.insert_account(&child)?;
        w.insert_transaction(&shop)?;
        w.insert_transaction(&voided)?;
        w.insert_transaction(&buy)?;
        for p in &prices {
            w.insert_price(p)?;
        }
        Ok(())
    })
    .unwrap();

    let path = book.path().to_owned();
    book.close().unwrap();
    let book = opened(open_book(&path, None).unwrap());
    let mut commodities = book.read(|r| r.commodities()).unwrap();
    commodities.sort_by_key(Commodity::id);
    let mut expected = vec![eur.clone(), usd, acme];
    expected.sort_by_key(Commodity::id);
    assert_eq!(commodities, expected);
    let accounts = book.read(|r| r.accounts()).unwrap();
    assert_eq!(accounts.iter().find(|a| a.id == aid(5)), Some(&parent));
    assert_eq!(accounts.iter().find(|a| a.id == aid(6)), Some(&child));
    assert_eq!(accounts.len(), 6);
    assert_eq!(book.read(|r| r.transaction(tid(1))).unwrap(), Some(shop));
    assert_eq!(book.read(|r| r.transaction(tid(2))).unwrap(), Some(voided));
    assert_eq!(book.read(|r| r.transaction(tid(3))).unwrap(), Some(buy));
    assert_eq!(book.read(|r| r.transaction(tid(99))).unwrap(), None);
    let mut stored = book.read(|r| r.prices()).unwrap();
    stored.sort_by_key(|p| p.id);
    assert_eq!(stored, prices);
    assert_eq!(
        book.read(|r| r.prices_for_transaction(tid(3))).unwrap(),
        vec![txn_price]
    );
}

#[test]
fn dom_data_model_ac5_ten_times_ten_cents_is_exactly_one_euro() {
    let (_dir, book, eur, _, _) = seeded();
    book.write(|w| {
        for n in 0..10 {
            w.insert_transaction(&txn(
                100 + n,
                &eur,
                date(2026, 3, 1),
                vec![
                    split(1000 + 2 * n, 1, dec!(-0.10), dec!(-0.10)),
                    split(1001 + 2 * n, 2, dec!(0.10), dec!(0.10)),
                ],
            ))?;
        }
        Ok(())
    })
    .unwrap();
    let amounts = book.read(|r| r.account_split_amounts(aid(2))).unwrap();
    assert_eq!(amounts.len(), 10);
    let balance = own_balance(amounts, date(9999, 12, 31)).unwrap();
    assert_eq!(balance.to_string(), "1.00");
    let path = book.path().to_owned();
    book.close().unwrap();
    let c = raw(&path);
    let mut stmt = c
        .prepare("SELECT value, typeof(value) FROM split WHERE account_id = ?1")
        .unwrap();
    let rows: Vec<(String, String)> = stmt
        .query_map([aid(2).to_string()], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(rows.len(), 10);
    assert!(rows.iter().all(|(v, t)| v == "0.10" && t == "text"));
}

#[test]
fn amounts_use_their_commodity_scale() {
    use AccountClass::*;
    use AccountKind::*;
    let (_dir, book, eur, _, _) = seeded();
    let jpy = Commodity::currency(cid(3), "JPY").unwrap();
    let bhd = Commodity::currency(cid(4), "BHD").unwrap();
    book.write(|w| {
        w.insert_commodity(&jpy)?;
        w.insert_commodity(&bhd)?;
        w.insert_account(&account(7, "Yen", Asset, Bank, &jpy, None))?;
        w.insert_account(&account(8, "Dinar", Asset, Bank, &bhd, None))?;
        w.insert_transaction(&txn(
            1,
            &eur,
            date(2026, 3, 1),
            vec![
                split(1, 1, dec!(-920), dec!(-920)),
                split(2, 3, dec!(920), dec!(1000)),
            ],
        ))?;
        w.insert_transaction(&txn(
            2,
            &eur,
            date(2026, 3, 1),
            vec![
                split(3, 1, dec!(-6.1), dec!(-6.1)),
                split(4, 7, dec!(6.1), dec!(1000)),
            ],
        ))?;
        w.insert_transaction(&txn(
            3,
            &eur,
            date(2026, 3, 1),
            vec![
                split(5, 1, dec!(-0.01), dec!(-0.01)),
                split(6, 8, dec!(0.01), dec!(0.005)),
            ],
        ))
    })
    .unwrap();
    let path = book.path().to_owned();
    book.close().unwrap();
    let c = raw(&path);
    let get = |split: u128| -> (String, String) {
        c.query_row(
            "SELECT value, amount FROM split WHERE id = ?1",
            [sid(split).to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    };
    assert_eq!(get(2), ("920.00".into(), "1000.00".into()));
    assert_eq!(get(4), ("6.10".into(), "1000".into()));
    assert_eq!(get(6), ("0.01".into(), "0.005".into()));
}

#[test]
fn values_that_dont_fit_the_scale_are_rejected() {
    let (_dir, book, eur, _, _) = seeded();
    let err = book
        .write(|w| {
            w.insert_transaction(&txn(
                1,
                &eur,
                date(2026, 3, 1),
                vec![
                    split(1, 1, dec!(-1.005), dec!(-1.005)),
                    split(2, 2, dec!(1.005), dec!(1.005)),
                ],
            ))
        })
        .unwrap_err();
    assert_eq!(err.code(), "storage.invalid_input");
    assert_eq!(book.read(|r| r.transaction(tid(1))).unwrap(), None);
}

#[test]
fn sub_millisecond_entered_at_is_rejected() {
    let (_dir, book, eur, _, _) = seeded();
    let mut t = txn(
        1,
        &eur,
        date(2026, 3, 1),
        vec![
            split(1, 1, dec!(-1), dec!(-1)),
            split(2, 2, dec!(1), dec!(1)),
        ],
    );
    t.entered_at = Timestamp::new(1_700_000_000, 1_234_567).unwrap();
    let err = book.write(|w| w.insert_transaction(&t)).unwrap_err();
    assert_eq!(err.code(), "storage.timestamp_precision");
}

#[test]
fn write_rolls_back_on_error() {
    let (_dir, book, eur, _, _) = seeded();
    let t1 = txn(
        1,
        &eur,
        date(2026, 3, 1),
        vec![
            split(1, 1, dec!(-1), dec!(-1)),
            split(2, 2, dec!(1), dec!(1)),
        ],
    );
    let result: Result<(), _> = book.write(|w| {
        w.insert_transaction(&t1)?;
        Err(StorageError::NotFound)
    });
    assert!(result.is_err());
    assert_eq!(book.read(|r| r.transaction(tid(1))).unwrap(), None);
}

#[test]
fn replace_and_delete_transactions() {
    let (_dir, book, eur, _, _) = seeded();
    let t = txn(
        1,
        &eur,
        date(2026, 3, 1),
        vec![
            split(1, 1, dec!(-1), dec!(-1)),
            split(2, 2, dec!(1), dec!(1)),
        ],
    );
    book.write(|w| w.insert_transaction(&t)).unwrap();
    let mut edited = t.clone();
    edited.post_date = date(2026, 4, 1);
    edited.description = "edited".into();
    edited.splits = vec![
        split(3, 1, dec!(-2), dec!(-2)),
        split(4, 2, dec!(1.5), dec!(1.5)),
        split(5, 2, dec!(0.5), dec!(0.5)),
    ];
    book.write(|w| w.replace_transaction(&edited)).unwrap();
    assert_eq!(book.read(|r| r.transaction(tid(1))).unwrap(), Some(edited));
    book.write(|w| w.delete_transaction(tid(1))).unwrap();
    assert_eq!(book.read(|r| r.transaction(tid(1))).unwrap(), None);
    assert_eq!(
        book.write(|w| w.delete_transaction(tid(1)))
            .unwrap_err()
            .code(),
        "storage.not_found"
    );
    assert_eq!(
        book.write(|w| w.replace_transaction(&t))
            .unwrap_err()
            .code(),
        "storage.not_found"
    );
}

#[test]
fn update_and_delete_accounts() {
    let (_dir, book, _, _, _) = seeded();
    let mut groceries = book
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.id == aid(2))
        .unwrap();
    groceries.name = AccountName::parse("Food").unwrap();
    groceries.hidden = true;
    book.write(|w| w.update_account(&groceries)).unwrap();
    assert!(book.read(|r| r.accounts()).unwrap().contains(&groceries));
    book.write(|w| w.delete_account(aid(2))).unwrap();
    assert!(
        !book
            .read(|r| r.accounts())
            .unwrap()
            .iter()
            .any(|a| a.id == aid(2))
    );
    assert_eq!(
        book.write(|w| w.delete_account(aid(2))).unwrap_err().code(),
        "storage.not_found"
    );
    assert_eq!(
        book.write(|w| w.update_account(&groceries))
            .unwrap_err()
            .code(),
        "storage.not_found"
    );
}

#[test]
fn transaction_price_blocks_deleting_its_transaction() {
    let (_dir, book, eur, _, acme) = seeded();
    let buy = txn(
        3,
        &eur,
        date(2026, 3, 3),
        vec![
            split(5, 4, dec!(100.00), dec!(3.0000)),
            split(6, 1, dec!(-100.00), dec!(-100.00)),
        ],
    );
    let p = Price {
        id: pid(1),
        commodity: acme.id(),
        currency: eur.id(),
        date: buy.post_date,
        value: dec!(33.33333333333333),
        source: PriceSource::Transaction,
        transaction: Some(buy.id),
        entered_at: buy.entered_at,
    };
    book.write(|w| {
        w.insert_transaction(&buy)?;
        w.insert_price(&p)
    })
    .unwrap();
    assert_eq!(
        book.write(|w| w.delete_transaction(buy.id))
            .unwrap_err()
            .code(),
        "storage.constraint"
    );
    book.write(|w| {
        w.delete_price(p.id)?;
        w.delete_transaction(buy.id)
    })
    .unwrap();
    assert_eq!(
        book.read(|r| r.account_split_amounts(aid(4))).unwrap(),
        vec![]
    );
    assert_eq!(
        book.write(|w| w.delete_price(p.id)).unwrap_err().code(),
        "storage.not_found"
    );
}

#[test]
fn duplicate_user_price_for_same_pair_date_is_a_constraint_error() {
    let (_dir, book, eur, _, acme) = seeded();
    let p = |n: u128, v: Decimal| Price {
        id: pid(n),
        commodity: acme.id(),
        currency: eur.id(),
        date: date(2026, 3, 1),
        value: v,
        source: PriceSource::User,
        transaction: None,
        entered_at: ts("2026-03-01T09:00:00.000Z"),
    };
    book.write(|w| w.insert_price(&p(1, dec!(100)))).unwrap();
    assert_eq!(
        book.write(|w| w.insert_price(&p(2, dec!(101))))
            .unwrap_err()
            .code(),
        "storage.constraint"
    );
}

#[test]
fn corrupt_decimal_is_reported_not_panicked() {
    let (_dir, book, eur, _, _) = seeded();
    book.write(|w| {
        w.insert_transaction(&txn(
            1,
            &eur,
            date(2026, 3, 1),
            vec![
                split(1, 1, dec!(-1), dec!(-1)),
                split(2, 2, dec!(1), dec!(1)),
            ],
        ))
    })
    .unwrap();
    let path = book.path().to_owned();
    book.close().unwrap();
    raw(&path)
        .execute(
            "UPDATE split SET value = '0.1' WHERE id = ?1",
            [sid(1).to_string()],
        )
        .unwrap();
    let book = opened(open_book(&path, None).unwrap());
    match book.read(|r| r.transaction(tid(1))) {
        Err(StorageError::CorruptRow {
            table: "split",
            column: "value",
        }) => {}
        other => panic!("expected CorruptRow(split.value), got {other:?}"),
    }
}

#[test]
fn dom_book_ac13_changing_default_currency_changes_no_data() {
    let (_dir, book, eur, usd, _) = seeded();
    book.write(|w| {
        w.insert_transaction(&txn(
            1,
            &usd,
            date(2026, 3, 1),
            vec![
                split(1, 3, dec!(-5.00), dec!(-5.00)),
                split(2, 3, dec!(5.00), dec!(5.00)),
            ],
        ))?;
        w.insert_price(&Price {
            id: pid(1),
            commodity: usd.id(),
            currency: eur.id(),
            date: date(2026, 3, 1),
            value: dec!(0.92),
            source: PriceSource::User,
            transaction: None,
            entered_at: ts("2026-03-01T09:00:00.000Z"),
        })
    })
    .unwrap();
    let path = book.path().to_owned();
    let dump = |path: &std::path::Path| -> Vec<String> {
        let c = raw(path);
        let mut out = Vec::new();
        for table in ["txn", "split", "price"] {
            let mut stmt = c
                .prepare(&format!("SELECT * FROM {table} ORDER BY id"))
                .unwrap();
            let n = stmt.column_count();
            let rows = stmt
                .query_map([], |r| {
                    Ok((0..n)
                        .map(|i| format!("{:?}", r.get_ref(i).unwrap()))
                        .collect::<Vec<_>>()
                        .join("|"))
                })
                .unwrap();
            out.extend(rows.map(Result::unwrap));
        }
        out
    };
    book.close().unwrap();
    let before = dump(&path);
    let book = opened(open_book(&path, None).unwrap());
    let mut s = book.read(|r| r.settings()).unwrap();
    s.default_currency = usd.id();
    book.write(|w| w.update_settings(&s)).unwrap();
    assert_eq!(
        book.read(|r| r.settings()).unwrap().default_currency,
        usd.id()
    );
    book.close().unwrap();
    assert_eq!(dump(&path), before);
    assert_eq!(before.len(), 4);
}

#[derive(Debug, Clone)]
enum Op {
    Insert { day: u8, entered_ms: i64 },
    Replace { index: usize, day: u8 },
    Delete { index: usize },
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (1_u8..=28, 0_i64..1_000_000).prop_map(|(day, entered_ms)| Op::Insert { day, entered_ms }),
        (0_usize..8, 1_u8..=28).prop_map(|(index, day)| Op::Replace { index, day }),
        (0_usize..8).prop_map(|index| Op::Delete { index }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn dom_data_model_ac7_ordering_copies_always_match(ops in proptest::collection::vec(op(), 1..12)) {
        let (_dir, book, eur, _, _) = seeded();
        let mut live: Vec<Transaction> = Vec::new();
        let mut next: u128 = 1;
        for op in ops {
            match op {
                Op::Insert { day, entered_ms } => {
                    let mut t = txn(next, &eur, date(2026, 3, i8::try_from(day).unwrap()),
                        vec![split(next * 10, 1, dec!(-1), dec!(-1)), split(next * 10 + 1, 2, dec!(1), dec!(1))]);
                    t.entered_at = Timestamp::from_millisecond(1_700_000_000_000 + entered_ms).unwrap();
                    next += 1;
                    book.write(|w| w.insert_transaction(&t)).unwrap();
                    live.push(t);
                }
                Op::Replace { index, day } if !live.is_empty() => {
                    let i = index % live.len();
                    live[i].post_date = date(2026, 4, i8::try_from(day).unwrap());
                    let t = live[i].clone();
                    book.write(|w| w.replace_transaction(&t)).unwrap();
                }
                Op::Delete { index } if !live.is_empty() => {
                    let t = live.remove(index % live.len());
                    book.write(|w| w.delete_transaction(t.id)).unwrap();
                }
                _ => {}
            }
            let path = book.path().to_owned();
            let mismatches: i64 = book.read(|r| r.count_ordering_mismatches_for_tests()).unwrap();
            prop_assert_eq!(mismatches, 0, "{}", path.display());
        }
    }
}

/// DOM-DATA-MODEL-AC13 (unencrypted half): a plain SQLite connection, with no KuduCash code
/// and no custom functions, reads every table and column; decimals, dates and timestamps
/// are human-readable text. The encrypted half is
/// `encryption::dom_data_model_ac13_encrypted_book_opens_with_plain_sqlcipher_pragma_key`.
#[test]
fn dom_data_model_ac13_unencrypted_book_is_readable_with_plain_sqlite() {
    let (_dir, book, eur, usd, _) = seeded();
    let mut transfer = txn(
        1,
        &eur,
        date(2026, 3, 1),
        vec![
            split(1, 1, dec!(-920.00), dec!(-920.00)),
            split(2, 3, dec!(920.00), dec!(1000.00)),
        ],
    );
    transfer.splits[0].reconcile = ReconcileState::Reconciled {
        on: date(2026, 3, 31),
    };
    let voided = void(&transfer, "duplicate", ts("2026-03-05T12:00:00.250Z")).unwrap();
    book.write(|w| {
        w.insert_transaction(&voided)?;
        w.insert_price(&Price {
            id: pid(1),
            commodity: usd.id(),
            currency: eur.id(),
            date: date(2026, 3, 1),
            value: dec!(0.92),
            source: PriceSource::User,
            transaction: None,
            entered_at: ts("2026-03-01T09:00:00.000Z"),
        })
    })
    .unwrap();
    let path = book.path().to_owned();
    book.close().unwrap();

    let c = rusqlite::Connection::open(&path).unwrap();
    let decimal = regex_lite(r"^-?(0|[1-9][0-9]*)(\.[0-9]+)?$");
    let day = regex_lite(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$");
    let stamp = regex_lite(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3}Z$");
    let decimals = [
        "value",
        "amount",
        "void_value",
        "void_amount",
        "balance",
        "last_statement_balance",
        "pending_statement_balance",
    ];
    let dates = [
        "post_date",
        "date",
        "reconciled_on",
        "ord_post_date",
        "last_statement_date",
        "pending_statement_date",
    ];
    let stamps = [
        "created_at",
        "entered_at",
        "voided_at",
        "ord_entered_at",
        "recorded_at",
    ];
    let mut tables = c
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
        .unwrap();
    let tables: Vec<String> = tables
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(tables.len(), 15);
    let mut checked = 0;
    for table in &tables {
        let mut stmt = c.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let columns: Vec<String> = stmt.column_names().map(str::to_owned).collect();
        let mut rows = stmt.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for (i, column) in columns.iter().enumerate() {
                let rule = if decimals.contains(&column.as_str()) {
                    &decimal
                } else if dates.contains(&column.as_str()) {
                    &day
                } else if stamps.contains(&column.as_str()) {
                    &stamp
                } else {
                    continue;
                };
                match row.get_ref(i).unwrap() {
                    rusqlite::types::ValueRef::Null => {}
                    rusqlite::types::ValueRef::Text(t) => {
                        let text = std::str::from_utf8(t).unwrap();
                        assert!(rule.is_match(text), "{table}.{column} = {text:?}");
                        checked += 1;
                    }
                    other => panic!("{table}.{column} is not text: {other:?}"),
                }
            }
        }
    }
    assert!(checked >= 20, "too few values checked: {checked}");
}

fn regex_lite(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).unwrap()
}

#[test]
fn split_bank_ref_round_trips() {
    let (_dir, book, eur, _usd, _acme) = seeded();
    let mut t = txn(
        1,
        &eur,
        date(2026, 3, 2),
        vec![
            split(1, 1, dec!(-5.00), dec!(-5.00)),
            split(2, 2, dec!(5.00), dec!(5.00)),
        ],
    );
    t.splits[0].bank_ref = Some("F-1".into());
    book.write(|w| w.insert_transaction(&t)).unwrap();
    let stored = book.read(|r| r.transaction(tid(1))).unwrap().unwrap();
    assert_eq!(stored.splits[0].bank_ref.as_deref(), Some("F-1"));
    assert_eq!(stored.splits[1].bank_ref, None);
    // A replacement without the reference clears it.
    t.splits[0].bank_ref = None;
    book.write(|w| w.replace_transaction(&t)).unwrap();
    let stored = book.read(|r| r.transaction(tid(1))).unwrap().unwrap();
    assert_eq!(stored.splits[0].bank_ref, None);
}

#[test]
fn account_statement_ref_round_trips() {
    use AccountClass::*;
    use AccountKind::*;
    let (_dir, book, eur, _usd, _acme) = seeded();
    let mut a = account(7, "Giro", Asset, Bank, &eur, None);
    a.statement_ref = Some("DE89370400440532013000".into());
    book.write(|w| w.insert_account(&a)).unwrap();
    let read = |book: &Book| {
        book.read(|r| r.account(aid(7)))
            .unwrap()
            .unwrap()
            .statement_ref
    };
    assert_eq!(read(&book).as_deref(), Some("DE89370400440532013000"));
    a.statement_ref = None;
    book.write(|w| w.update_account(&a)).unwrap();
    assert_eq!(read(&book), None);
}

#[test]
fn account_csv_layout_round_trips() {
    use AccountClass::*;
    use AccountKind::*;
    let (dir, book, eur, _usd, _acme) = seeded();
    let layout = CsvLayout {
        settings: CsvFileSettings {
            encoding: CsvEncoding::Windows1252,
            separator: CsvSeparator::Semicolon,
            skip_top: 4,
            skip_bottom: 1,
            header: true,
        },
        roles: vec![CsvRole::Date, CsvRole::Description, CsvRole::Amount],
        header_texts: Some(vec!["Tag".into(), "Text".into(), "Betrag".into()]),
        reverse_signs: true,
        direction_in: "H".into(),
        direction_out: "S".into(),
        date_format: CsvDateFormat::DmyDot,
        decimal: DecimalSeparator::Comma,
    };
    let mut a = account(7, "Giro", Asset, Bank, &eur, None);
    a.csv_layout = Some(layout.clone());
    book.write(|w| w.insert_account(&a)).unwrap();
    let read = |book: &Book| {
        book.read(|r| r.account(aid(7)))
            .unwrap()
            .unwrap()
            .csv_layout
    };
    assert_eq!(read(&book), Some(layout.clone()));
    a.csv_layout = None;
    book.write(|w| w.update_account(&a)).unwrap();
    assert_eq!(read(&book), None);
    // Written again, the stored text is a JSON document with a version.
    a.csv_layout = Some(layout);
    book.write(|w| w.update_account(&a)).unwrap();
    book.close().unwrap();
    let stored: String = raw(&book_path(dir.path(), "B"))
        .query_row(
            "SELECT csv_layout FROM account WHERE name = 'Giro'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let json: serde_json::Value = serde_json::from_str(&stored).unwrap();
    assert_eq!(json["version"], 1);
}

fn read_store<T>(
    book: &Book,
    f: impl FnOnce(&dyn kuducash_app::ports::StoreRead) -> Result<T, kuducash_app::AppError>,
) -> T {
    book.read_with(|r| f(r)).unwrap()
}

/// Checking (1) with splits on 2026-03-01 .. 2026-03-03 and a voided one, plus Savings (3).
fn statement_book() -> (tempfile::TempDir, Book) {
    let (dir, book, eur, _usd, _acme) = seeded();
    let mk = |n: u128, day: i8, amount: Decimal| {
        txn(
            n,
            &eur,
            date(2026, 3, day),
            vec![
                split(n * 10, 1, amount, amount),
                split(n * 10 + 1, 2, -amount, -amount),
            ],
        )
    };
    let mut a = mk(1, 3, dec!(-5.00));
    a.description = "Later".into();
    a.number = Some("7".into());
    a.splits[0].bank_ref = Some("REF-A".into());
    a.splits[0].reconcile = ReconcileState::Reconciled {
        on: date(2026, 3, 31),
    };
    let mut b = mk(2, 1, dec!(-7.25));
    b.description = "Earlier".into();
    let outside = mk(3, 20, dec!(-1.00));
    let mut v = mk(4, 2, dec!(-9.00));
    v.description = "Mistake".into();
    let v = void(&v, "oops", ts("2026-03-05T12:00:00.250Z")).unwrap();
    book.write(|w| {
        for t in [&a, &b, &outside, &v] {
            w.insert_transaction(t)?;
        }
        Ok(())
    })
    .unwrap();
    (dir, book)
}

#[test]
fn match_splits_returns_the_window_in_canonical_order() {
    let (_dir, book) = statement_book();
    let found = read_store(&book, |r| {
        r.match_splits(aid(1), date(2026, 3, 1), date(2026, 3, 3))
    });
    let seen: Vec<_> = found
        .iter()
        .map(|s| (s.post_date, s.description.as_str(), s.voided, s.reconciled))
        .collect();
    assert_eq!(
        seen,
        [
            (date(2026, 3, 1), "Earlier", false, false),
            (date(2026, 3, 2), "Mistake", true, false),
            (date(2026, 3, 3), "Later", false, true),
        ]
    );
    assert_eq!(found[2].number.as_deref(), Some("7"));
    assert_eq!(found[2].bank_ref.as_deref(), Some("REF-A"));
    assert_eq!(found[0].amount, dec!(-7.25));
    assert_eq!(found[0].split, sid(20));
    // A narrower window leaves the others out.
    let one = read_store(&book, |r| {
        r.match_splits(aid(1), date(2026, 3, 3), date(2026, 3, 3))
    });
    assert_eq!(one.len(), 1);
}

#[test]
fn bank_refs_in_finds_only_this_account() {
    let (_dir, book) = statement_book();
    let refs = ["REF-A".to_owned(), "REF-X".to_owned()];
    let found = read_store(&book, |r| r.bank_refs_in(aid(1), &refs));
    assert_eq!(found.into_iter().collect::<Vec<_>>(), ["REF-A".to_owned()]);
    // The same reference in another account isn't returned for Checking.
    let (_dir, book, eur, _usd, _acme) = seeded();
    let mut t = txn(
        1,
        &eur,
        date(2026, 3, 1),
        vec![
            split(1, 2, dec!(5.00), dec!(5.00)),
            split(2, 1, dec!(-5.00), dec!(-5.00)),
        ],
    );
    t.splits[0].bank_ref = Some("SHARED".into());
    book.write(|w| w.insert_transaction(&t)).unwrap();
    let in_checking = read_store(&book, |r| r.bank_refs_in(aid(1), &["SHARED".to_owned()]));
    assert!(in_checking.is_empty());
    let in_groceries = read_store(&book, |r| r.bank_refs_in(aid(2), &["SHARED".to_owned()]));
    assert_eq!(in_groceries.len(), 1);
}

#[test]
fn bank_refs_in_handles_1200_refs() {
    let (_dir, book, eur, _usd, _acme) = seeded();
    book.write(|w| {
        for n in 0..1200_u128 {
            let mut t = txn(
                n + 1,
                &eur,
                date(2026, 3, 1),
                vec![
                    split(n * 2 + 1, 1, dec!(1.00), dec!(1.00)),
                    split(n * 2 + 2, 2, dec!(-1.00), dec!(-1.00)),
                ],
            );
            t.splits[0].bank_ref = Some(format!("R-{n}"));
            w.insert_transaction(&t)?;
        }
        Ok(())
    })
    .unwrap();
    let asked: Vec<String> = (0..1500).map(|n| format!("R-{n}")).collect();
    let found = read_store(&book, |r| r.bank_refs_in(aid(1), &asked));
    assert_eq!(found.len(), 1200);
    assert!(found.contains("R-0") && found.contains("R-1199") && !found.contains("R-1200"));
}

#[test]
fn commodity_lookup_round_trips() {
    use kuducash_domain::ids::PriceProviderId;
    use kuducash_domain::price_provider::{Isin, PriceLookup, ProviderParams};
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let fund = Commodity::security(cid(30), "FUND", "VWRL", "World", 4)
        .unwrap()
        .with_lookup(PriceLookup {
            isin: Some(Isin::parse("IE00BK5BQT80").unwrap()),
            provider: Some(PriceProviderId::from_uuid(Uuid::from_u128(77))),
            params: ProviderParams::new(vec![
                ("zone".into(), "eu".into()),
                ("alpha".into(), "1".into()),
            ])
            .unwrap(),
        })
        .unwrap();
    book.write(|w| w.insert_commodity(&fund)).unwrap();
    let read = book.read(|r| r.commodities()).unwrap();
    let back = read.iter().find(|c| c.id() == fund.id()).unwrap();
    assert_eq!(back, &fund);
    assert_eq!(back.lookup().params.as_slice()[0].0, "zone");

    let changed = fund.clone().with_lookup(PriceLookup::default()).unwrap();
    book.write(|w| w.update_commodity(&changed)).unwrap();
    let read = book.read(|r| r.commodities()).unwrap();
    assert_eq!(read.iter().find(|c| c.id() == fund.id()).unwrap(), &changed);
}

fn provider(n: u128, name: &str, source: &str) -> kuducash_domain::price_provider::PriceProvider {
    use kuducash_domain::ids::PriceProviderId;
    use kuducash_domain::price_provider::{
        AllowedHosts, PriceProvider, ProviderName, ProviderSource,
    };
    let at: Timestamp = "2026-03-01T08:00:00Z".parse().unwrap();
    PriceProvider {
        id: PriceProviderId::from_uuid(Uuid::from_u128(n)),
        name: ProviderName::new(name).unwrap(),
        source: ProviderSource::new(source.to_owned()).unwrap(),
        allowed_hosts: AllowedHosts::new(vec!["API.example.com".into(), "b.example".into()])
            .unwrap(),
        created_at: at,
        updated_at: at,
    }
}

#[test]
fn provider_round_trip_and_delete_without_history() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let history = book.history_count_for_tests().unwrap();
    let mut p = provider(1, "Yahoo", "return {}");
    book.write(|w| w.put_price_provider(&p)).unwrap();
    assert_eq!(book.read(|r| r.price_providers()).unwrap(), vec![p.clone()]);
    assert_eq!(
        book.read(|r| r.price_provider(p.id)).unwrap(),
        Some(p.clone())
    );

    p.name = ProviderName::new("Yahoo 2").unwrap();
    p.source = ProviderSource::new("return {1}".to_owned()).unwrap();
    p.updated_at = "2026-03-02T08:00:00Z".parse().unwrap();
    book.write(|w| w.put_price_provider(&p)).unwrap();
    assert_eq!(book.read(|r| r.price_providers()).unwrap(), vec![p.clone()]);

    book.write(|w| w.delete_price_provider(p.id)).unwrap();
    assert!(book.read(|r| r.price_providers()).unwrap().is_empty());
    assert_eq!(book.read(|r| r.price_provider(p.id)).unwrap(), None);
    assert!(matches!(
        book.write(|w| w.delete_price_provider(p.id)),
        Err(StorageError::NotFound)
    ));
    assert_eq!(book.history_count_for_tests().unwrap(), history);
}

#[test]
fn use_counts() {
    use kuducash_domain::price_provider::PriceLookup;
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    let p = provider(1, "Yahoo", "return {}");
    let lookup = PriceLookup {
        provider: Some(p.id),
        ..PriceLookup::default()
    };
    let usd = Commodity::currency(cid(2), "USD")
        .unwrap()
        .with_lookup(lookup.clone())
        .unwrap();
    let a = Commodity::security(cid(10), "NASDAQ", "A", "A", 4)
        .unwrap()
        .with_lookup(lookup.clone())
        .unwrap();
    let b = Commodity::security(cid(11), "NASDAQ", "B", "B", 4)
        .unwrap()
        .with_lookup(lookup)
        .unwrap();
    let c = Commodity::security(cid(12), "NASDAQ", "C", "C", 4).unwrap();
    book.write(|w| {
        w.put_price_provider(&p)?;
        for x in [&usd, &a, &b, &c] {
            w.insert_commodity(x)?;
        }
        Ok(())
    })
    .unwrap();
    let counts = book.read(|r| r.provider_use_counts()).unwrap();
    assert_eq!(counts.len(), 1);
    assert_eq!(counts[&p.id], (2, 1));
}

#[test]
fn name_key_unique() {
    let dir = tempfile::tempdir().unwrap();
    let book = new_book(dir.path(), "B");
    book.write(|w| w.put_price_provider(&provider(1, "Yahoo", "return {}")))
        .unwrap();
    let clash = book.write(|w| w.put_price_provider(&provider(2, "YAHOO", "return {}")));
    assert!(clash.is_err());
    assert_eq!(book.read(|r| r.price_providers()).unwrap().len(), 1);
}
