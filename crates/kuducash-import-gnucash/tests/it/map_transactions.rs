//! Mapping transactions and splits, and collecting problems (FEAT-IMPORT-GNUCASH 6, 9).

use crate::support;

use std::collections::HashSet;

use jiff::civil::date;
use kuducash_app::import::{AdjustmentKind as K, ImportedBook, ItemRef, ProblemKind, TextField};
use kuducash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal_macros::dec;
use support::*;

fn txn<'a>(b: &'a ImportedBook, description: &str) -> &'a Transaction {
    b.transactions
        .iter()
        .find(|t| t.description == description)
        .unwrap_or_else(|| panic!("no transaction {description}"))
}

fn eur_book() -> (GncFixture, AccountRef, AccountRef) {
    let mut f = GncFixture::new();
    f.currency("EUR");
    let checking = f.account("Checking", "BANK", "EUR");
    let groceries = f.account("Groceries", "EXPENSE", "EUR");
    (f, checking, groceries)
}

#[test]
fn feat_import_gnucash_ac11_amounts_and_scales() {
    let (mut f, checking, groceries) = eur_book();
    f.security("FUND", "HUNDRED", "Fraction 100", 100);
    f.security("FUND", "THOUSAND", "Fraction 1000", 1000);
    let h = f.account("Depot H", "STOCK", "FUND:HUNDRED");
    let t = f.account("Depot T", "STOCK", "FUND:THOUSAND");
    f.txn(
        "2020-01-01",
        "Shop",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (groceries, "4250/100", "4250/100"),
        ],
    );
    f.txn(
        "2020-01-02",
        "Buy H",
        "EUR",
        &[
            (h, "1000/100", "125/1000"),
            (checking, "-1000/100", "-1000/100"),
        ],
    );
    f.txn(
        "2020-01-03",
        "Buy T",
        "EUR",
        &[
            (t, "1000/100", "2000/1000"),
            (checking, "-1000/100", "-1000/100"),
        ],
    );
    let book = ready(&f);
    let shop = txn(&book, "Shop");
    assert_eq!(shop.splits[0].value, dec!(-42.50));
    assert_eq!(shop.splits[1].value, dec!(42.50));
    assert_eq!(shop.splits[1].amount, dec!(42.50));
    let sec = |sym: &str| book.commodities.iter().find(|c| c.symbol() == sym).unwrap();
    assert_eq!(sec("HUNDRED").scale().get(), 3);
    assert_eq!(sec("THOUSAND").scale().get(), 3);
    assert_eq!(txn(&book, "Buy H").splits[0].amount, dec!(0.125));
    let changed = adjustments(&book.report, K::ScaleChanged);
    assert_eq!(changed.len(), 1);
    assert!(matches!(&changed[0].item, ItemRef::Security { symbol, .. } if symbol == "HUNDRED"));
    assert_eq!(
        (changed[0].from.as_deref(), changed[0].to.as_deref()),
        (Some("2"), Some("3"))
    );
}

#[test]
fn feat_import_gnucash_ac12_post_date_is_zone_independent() {
    let (mut f, checking, groceries) = eur_book();
    for (i, ts) in [
        "2010-03-01 10:59:00 +0000",
        "2010-02-28 23:00:00 +0000",
        "2010-03-01 05:00:00 +0000",
    ]
    .iter()
    .enumerate()
    {
        f.txn(
            ts,
            &format!("T{i}"),
            "EUR",
            &[(checking, "1/1", "1/1"), (groceries, "-1/1", "-1/1")],
        );
    }
    let book = ready(&f);
    assert_eq!(book.transactions.len(), 3);
    for t in &book.transactions {
        assert_eq!(t.post_date, date(2010, 3, 1));
    }
    if std::env::var_os("KUDUCASH_TZ_CHILD").is_none() {
        for tz in ["UTC", "Europe/Berlin", "America/New_York"] {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "map_transactions::feat_import_gnucash_ac12_post_date_is_zone_independent",
                    "--nocapture",
                ])
                .env("KUDUCASH_TZ_CHILD", "1")
                .env("TZ", tz)
                .status()
                .unwrap();
            assert!(status.success(), "with TZ={tz}");
        }
    }
}

#[test]
fn feat_import_gnucash_ac13_entered_at() {
    let (mut f, checking, groceries) = eur_book();
    let a = f.txn(
        "2015-06-01",
        "Kept",
        "EUR",
        &[(checking, "1/1", "1/1"), (groceries, "-1/1", "-1/1")],
    );
    f.tx(a).entered = Some("2015-06-02 08:14:31 +0000".into());
    let b = f.txn(
        "2015-06-01",
        "Missing",
        "EUR",
        &[(checking, "1/1", "1/1"), (groceries, "-1/1", "-1/1")],
    );
    f.tx(b).entered = None;
    let book = ready(&f);
    assert_eq!(
        txn(&book, "Kept").entered_at,
        "2015-06-02T08:14:31Z".parse().unwrap()
    );
    assert_eq!(txn(&book, "Missing").entered_at, NOW);
    assert_eq!(adjustments(&book.report, K::EnteredAtMissing).len(), 1);
}

#[test]
fn feat_import_gnucash_ac14_reconcile_states() {
    let (mut f, checking, groceries) = eur_book();
    let t = f.txn(
        "2020-04-20",
        "States",
        "EUR",
        &[
            (checking, "1/1", "1/1"),
            (checking, "1/1", "1/1"),
            (checking, "1/1", "1/1"),
            (checking, "1/1", "1/1"),
            (checking, "1/1", "1/1"),
            (groceries, "-5/1", "-5/1"),
        ],
    );
    for (i, (state, d)) in [
        ('n', None),
        ('c', None),
        ('y', Some("2020-04-30")),
        ('f', Some("2020-04-30")),
        ('v', None),
    ]
    .into_iter()
    .enumerate()
    {
        f.tx(t).splits[i].reconcile = state;
        f.tx(t).splits[i].reconcile_date = d.map(str::to_owned);
    }
    let u = f.txn(
        "2020-05-05",
        "No date",
        "EUR",
        &[(checking, "1/1", "1/1"), (groceries, "-1/1", "-1/1")],
    );
    f.tx(u).splits[0].reconcile = 'y';
    let book = ready(&f);
    let states: Vec<ReconcileState> = txn(&book, "States")
        .splits
        .iter()
        .map(|s| s.reconcile)
        .collect();
    let on = date(2020, 4, 30);
    assert_eq!(
        states[..5],
        [
            ReconcileState::NotReconciled,
            ReconcileState::Cleared,
            ReconcileState::Reconciled { on },
            ReconcileState::Reconciled { on },
            ReconcileState::NotReconciled,
        ]
    );
    assert_eq!(
        txn(&book, "No date").splits[0].reconcile,
        ReconcileState::Reconciled {
            on: date(2020, 5, 5)
        }
    );
    assert_eq!(adjustments(&book.report, K::ReconcileDateMissing).len(), 1);
}

#[test]
fn feat_import_gnucash_ac15_void_mapping() {
    let (mut f, checking, groceries) = eur_book();
    let a = f.txn(
        "2020-01-01",
        "Dup",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (groceries, "4250/100", "4250/100"),
        ],
    );
    f.void(a, "Duplicate");
    let b = f.txn(
        "2020-01-02",
        "Empty reason",
        "EUR",
        &[(checking, "-1/1", "-1/1"), (groceries, "1/1", "1/1")],
    );
    f.void(b, "");
    let c = f.txn(
        "2020-01-03",
        "No originals",
        "EUR",
        &[(checking, "-1/1", "-1/1"), (groceries, "1/1", "1/1")],
    );
    f.void(c, "Gone");
    for s in &mut f.tx(c).splits {
        s.void_former_value = None;
        s.void_former_amount = None;
    }
    let book = ready(&f);
    let dup = txn(&book, "Dup");
    let void = dup.void.as_ref().unwrap();
    assert_eq!(void.reason, "Duplicate");
    assert!(
        dup.splits
            .iter()
            .all(|s| s.value.is_zero() && s.amount.is_zero())
    );
    let originals: Vec<_> = void.originals.iter().map(|o| (o.value, o.amount)).collect();
    assert_eq!(
        originals,
        vec![(dec!(-42.50), dec!(-42.50)), (dec!(42.50), dec!(42.50))]
    );
    assert_eq!(void.originals[0].split, dup.splits[0].id);
    assert_eq!(
        txn(&book, "Empty reason").void.as_ref().unwrap().reason,
        "Voided in GnuCash"
    );
    assert_eq!(adjustments(&book.report, K::VoidReasonEmpty).len(), 1);
    let none = txn(&book, "No originals").void.as_ref().unwrap();
    assert!(
        none.originals
            .iter()
            .all(|o| o.value.is_zero() && o.amount.is_zero())
    );
    assert_eq!(adjustments(&book.report, K::VoidOriginalsMissing).len(), 1);
}

#[test]
fn feat_import_gnucash_ac10_transaction_text_limits() {
    let (mut f, checking, groceries) = eur_book();
    let t = f.txn(
        "2020-01-01",
        "Long",
        "EUR",
        &[(checking, "-1/1", "-1/1"), (groceries, "1/1", "1/1")],
    );
    let number = "1".repeat(40);
    let memo = "m".repeat(600);
    f.tx(t).num = number.clone();
    f.tx(t).splits[0].memo = memo.clone();
    let book = ready(&f);
    let long = txn(&book, "Long");
    assert_eq!(long.number.as_deref(), Some("1".repeat(32).as_str()));
    assert_eq!(long.splits[0].memo, "m".repeat(500));
    let notes = long.notes.as_deref().unwrap();
    assert!(
        notes
            .lines()
            .any(|l| l == format!("Number in GnuCash: {number}"))
    );
    assert!(
        notes
            .lines()
            .any(|l| l == format!("Memo (Checking) in GnuCash: {memo}"))
    );
    assert_eq!(
        adjustments(&book.report, K::TextShortened(TextField::TransactionNumber)).len(),
        1
    );
    assert_eq!(
        adjustments(&book.report, K::TextShortened(TextField::SplitMemo)).len(),
        1
    );
    assert_eq!(book.report.adjustments.len(), 2);
}

#[test]
fn feat_import_gnucash_ac19_all_problems_listed() {
    let (mut f, checking, groceries) = eur_book();
    f.security("NASDAQ", "ACME", "Acme", 1);
    let depot = f.account("Depot", "STOCK", "NASDAQ:ACME");
    f.account("Fees", "EXPENSE", "NASDAQ:ACME");
    f.txn(
        "2004-05-12",
        "Rent",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (groceries, "4200/100", "4200/100"),
        ],
    );
    f.txn(
        "2004-06-01",
        "Single",
        "EUR",
        &[(checking, "1000/100", "1000/100")],
    );
    f.txn(
        "2004-07-01",
        "Inexact",
        "EUR",
        &[
            (checking, "12345/1000", "12345/1000"),
            (groceries, "-12345/1000", "-12345/1000"),
        ],
    );
    f.txn(
        "2004-08-01",
        "Signs",
        "EUR",
        &[
            (depot, "10000/100", "-1/1"),
            (checking, "-10000/100", "-10000/100"),
        ],
    );
    f.txn(
        "1899-12-31",
        "Old",
        "EUR",
        &[(checking, "1/1", "1/1"), (groceries, "-1/1", "-1/1")],
    );
    let (problems, _) = blocked(&f);
    let kinds: Vec<&str> = problems.iter().map(|p| p.kind.code()).collect();
    assert_eq!(
        kinds,
        vec![
            "unbalanced",
            "unbalanced",
            "inexact",
            "opposite_signs",
            "post_date_out_of_range",
            "income_expense_in_security",
        ]
    );
    let first = &problems[0];
    assert_eq!(
        first.kind,
        ProblemKind::Unbalanced {
            off: dec!(0.50),
            currency: "EUR".into()
        }
    );
    assert!(matches!(
        &first.item,
        ItemRef::Transaction { date: Some(d), description } if *d == date(2004, 5, 12) && description == "Rent"
    ));
    assert_eq!(first.account, Some(path(&["Checking"])));
    assert_eq!(first.amount, Some((dec!(0.50), "EUR".to_owned())));
}

#[test]
fn amount_differs_from_value_in_currency_account_blocks() {
    let (mut f, checking, groceries) = eur_book();
    f.txn(
        "2020-01-01",
        "Odd",
        "EUR",
        &[(checking, "10/1", "11/1"), (groceries, "-10/1", "-10/1")],
    );
    let (problems, _) = blocked(&f);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::AmountDiffersFromValue);
    assert_eq!(problems[0].account, Some(path(&["Checking"])));
}

#[test]
fn transaction_currency_not_a_currency_blocks() {
    let (mut f, checking, groceries) = eur_book();
    f.security("NASDAQ", "ACME", "Acme", 100);
    f.txn(
        "2020-01-01",
        "Odd",
        "NASDAQ:ACME",
        &[(checking, "10/1", "10/1"), (groceries, "-10/1", "-10/1")],
    );
    let (problems, _) = blocked(&f);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::CurrencyNotACurrency);
}

#[test]
fn missing_account_reference_blocks() {
    let (mut f, checking, groceries) = eur_book();
    let t = f.txn(
        "2020-01-01",
        "Lost",
        "EUR",
        &[(checking, "10/1", "10/1"), (groceries, "-10/1", "-10/1")],
    );
    let _ = t;
    let mut xml = f.to_xml();
    xml = xml.replacen(
        &format!(
            "<split:account type=\"guid\">{}</split:account>",
            f.accounts[1].guid
        ),
        "<split:account type=\"guid\">deadbeefdeadbeefdeadbeefdeadbeef</split:account>",
        1,
    );
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.gnucash");
    std::fs::write(&p, xml).unwrap();
    use kuducash_app::import::{CheckOutcome, ForeignBookReader, ImportJob};
    let outcome = kuducash_import_gnucash::GnucashReader
        .check(&p, "x.gnucash", &env(), &ImportJob::new())
        .unwrap();
    let CheckOutcome::Blocked { problems, .. } = outcome else {
        panic!("expected blocked")
    };
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::MissingReference);
}

#[test]
fn feat_import_gnucash_ac20_zero_single_split_skipped() {
    let (mut f, checking, groceries) = eur_book();
    f.txn("2020-01-01", "Nothing", "EUR", &[(checking, "0/1", "0/1")]);
    f.txn(
        "2020-01-02",
        "Real",
        "EUR",
        &[(checking, "1/1", "1/1"), (groceries, "-1/1", "-1/1")],
    );
    let book = ready(&f);
    assert_eq!(book.transactions.len(), 1);
    assert_eq!(
        adjustments(&book.report, K::EmptyTransactionSkipped).len(),
        1
    );
    assert_eq!(book.expected.transactions, 1);
    assert_eq!(book.report.counts.transactions, 1);
}

#[test]
fn inexact_void_originals_block() {
    let (mut f, checking, groceries) = eur_book();
    let t = f.txn(
        "2020-01-01",
        "V",
        "EUR",
        &[
            (checking, "-12345/1000", "-12345/1000"),
            (groceries, "12345/1000", "12345/1000"),
        ],
    );
    f.void(t, "x");
    let (problems, _) = blocked(&f);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::Inexact);
}

#[test]
fn expected_balances_come_from_the_file() {
    let (mut f, checking, groceries) = eur_book();
    f.txn(
        "2020-01-01",
        "A",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (groceries, "85/2", "85/2"),
        ],
    );
    f.txn(
        "2020-01-02",
        "B",
        "EUR",
        &[(checking, "-1/4", "-1/4"), (groceries, "25/100", "25/100")],
    );
    let v = f.txn(
        "2020-01-03",
        "C",
        "EUR",
        &[(checking, "-5/1", "-5/1"), (groceries, "5/1", "5/1")],
    );
    f.void(v, "x");
    let book = ready(&f);
    let id = |name: &str| acct(&book, name).id;
    let expected: HashSet<_> = book.expected.balances.iter().cloned().collect();
    assert!(expected.contains(&(id("Checking"), dec!(-42.75))));
    assert!(expected.contains(&(id("Groceries"), dec!(42.75))));
    assert_eq!(book.expected.transactions, 3);
    assert_eq!(book.report.counts.first_date, Some(date(2020, 1, 1)));
    assert_eq!(book.report.counts.last_date, Some(date(2020, 1, 3)));
    // Split order follows the file.
    assert_eq!(txn(&book, "A").splits[0].account, id("Checking"));
}

fn with_online_id(f: &mut GncFixture, t: TxnRef, split: usize, id: &str) {
    f.tx(t).splits[split]
        .slots
        .push(("online_id".into(), id.into()));
}

#[test]
fn feat_import_gnucash_ac32_online_id_becomes_bank_ref() {
    let (mut f, checking, groceries) = eur_book();
    let t = f.txn(
        "2026-11-03",
        "REWE",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (groceries, "4250/100", "4250/100"),
        ],
    );
    with_online_id(&mut f, t, 0, "20261103-0042");
    let book = ready(&f);
    let rewe = txn(&book, "REWE");
    assert_eq!(rewe.splits[0].bank_ref.as_deref(), Some("20261103-0042"));
    assert_eq!(rewe.splits[1].bank_ref, None);
    let counts = book
        .report
        .not_imported
        .iter()
        .find(|(k, _)| *k == kuducash_app::import::NotImportedKind::Online);
    assert!(counts.is_none(), "online ids are imported now");
}

#[test]
fn transaction_online_id_goes_to_its_only_eligible_split() {
    let (mut f, checking, groceries) = eur_book();
    let savings = f.account("Savings", "BANK", "EUR");
    let one = f.txn(
        "2026-11-03",
        "One bank split",
        "EUR",
        &[
            (checking, "-1000/100", "-1000/100"),
            (groceries, "1000/100", "1000/100"),
        ],
    );
    f.tx(one).slots.push(("online_id".into(), "T-1".into()));
    let two = f.txn(
        "2026-11-04",
        "Two bank splits",
        "EUR",
        &[
            (checking, "-1000/100", "-1000/100"),
            (savings, "1000/100", "1000/100"),
        ],
    );
    f.tx(two).slots.push(("online_id".into(), "T-2".into()));
    let book = ready(&f);
    let one = txn(&book, "One bank split");
    assert_eq!(one.splits[0].bank_ref.as_deref(), Some("T-1"));
    assert_eq!(one.splits[1].bank_ref, None);
    let two = txn(&book, "Two bank splits");
    assert!(two.splits.iter().all(|s| s.bank_ref.is_none()));
}

#[test]
fn long_online_id_is_shortened() {
    let (mut f, checking, groceries) = eur_book();
    let t = f.txn(
        "2026-11-03",
        "REWE",
        "EUR",
        &[
            (checking, "-4250/100", "-4250/100"),
            (groceries, "4250/100", "4250/100"),
        ],
    );
    with_online_id(&mut f, t, 0, &"x".repeat(300));
    let book = ready(&f);
    assert_eq!(
        txn(&book, "REWE").splits[0]
            .bank_ref
            .as_deref()
            .map(str::len),
        Some(255)
    );
    assert_eq!(adjustments(&book.report, K::BankRefShortened).len(), 1);
}
