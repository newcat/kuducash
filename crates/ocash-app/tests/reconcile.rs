//! Reconciling an account against a statement (FEAT-RECONCILE).

mod common;

use common::*;
use ocash_app::ports::BookStore;
use ocash_app::queries::sidebar::SignMode;
use ocash_app::reconcile::{StatementInput, reconcilable};
use ocash_app::session::TransactionDraft;
use ocash_app::{AppError, Origin};
use ocash_domain::account::{Account, AccountClass, AccountKind, AccountName, Statement};
use ocash_domain::ids::{AccountId, TransactionId};
use ocash_domain::transaction::ReconcileState;
use proptest::prelude::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

/// Adds an EUR account of `class` and `kind` to the fixture's book.
fn add_account(
    f: &Fixture,
    n: u128,
    name: &str,
    class: AccountClass,
    kind: AccountKind,
) -> AccountId {
    let id = AccountId::from_uuid(Uuid::from_u128(n));
    let eur = BookStore::read(f.book(), |r| r.commodities())
        .unwrap()
        .into_iter()
        .find(|c| c.id() == f.eur)
        .unwrap();
    let account = Account::new(
        id,
        AccountName::parse(name).unwrap(),
        class,
        Some(kind),
        &eur,
        None,
    )
    .unwrap();
    f.book().write(|w| w.insert_account(&account)).unwrap();
    id
}

fn card(f: &Fixture) -> AccountId {
    add_account(
        f,
        80,
        "Credit card",
        AccountClass::Liability,
        AccountKind::CreditCard,
    )
}

fn account(f: &Fixture, id: AccountId) -> Account {
    BookStore::read(f.book(), |r| r.accounts_by_id(&[id]))
        .unwrap()
        .remove(0)
}

fn input(date: jiff::civil::Date, balance: Decimal, sign: SignMode) -> StatementInput {
    StatementInput {
        date,
        balance,
        sign,
    }
}

/// A transaction between Checking and Groceries for `amount` in Checking, with Checking's
/// split in `state`.
fn checking_txn(
    f: &Fixture,
    date: jiff::civil::Date,
    description: &str,
    amount: Decimal,
    state: ReconcileState,
) -> TransactionId {
    let mut t: TransactionDraft = draft(
        f.eur,
        date,
        description,
        &[
            (f.checking, amount, amount),
            (f.groceries, -amount, -amount),
        ],
    );
    t.splits[0].reconcile = state;
    f.session
        .create_transaction(Origin::Desktop, t)
        .unwrap()
        .value
        .id
}

fn reconciled() -> ReconcileState {
    ReconcileState::Reconciled {
        on: d(2026, 10, 31),
    }
}

// --- Task 1: who can reconcile, statement commands, the dialog's query ---

#[test]
fn feat_reconcile_ac1_defaults_without_history() {
    let f = Fixture::new();
    let start = f
        .session
        .reconcile_start(f.checking, SignMode::Plain, d(2026, 12, 9))
        .unwrap();
    assert_eq!(start.default_date, d(2026, 11, 30));
    assert_eq!(start.field_balance, None);
    assert_eq!(start.reconciled_balance, Decimal::ZERO);
    assert_eq!(start.last, None);
    assert_eq!(start.changed, None);
    assert_eq!(start.since, None);
}

#[test]
fn default_date_is_today_when_last_month_is_already_reconciled() {
    let f = Fixture::new();
    record_statement(
        &f,
        f.checking,
        Some(Statement {
            date: d(2026, 11, 30),
            ending_balance: Decimal::ZERO,
        }),
    );
    let start = f
        .session
        .reconcile_start(f.checking, SignMode::Plain, d(2026, 12, 9))
        .unwrap();
    assert_eq!(start.default_date, d(2026, 12, 9));
}

#[test]
fn default_date_is_the_pending_date() {
    let f = Fixture::new();
    f.session
        .start_reconciliation(
            Origin::Desktop,
            f.checking,
            input(d(2026, 12, 3), dec!(10.00), SignMode::Plain),
        )
        .unwrap();
    let start = f
        .session
        .reconcile_start(f.checking, SignMode::Plain, d(2026, 12, 9))
        .unwrap();
    assert_eq!(start.default_date, d(2026, 12, 3));
    assert_eq!(start.field_balance, Some(dec!(10.00)));
}

#[test]
fn feat_reconcile_ac2_amount_owed_is_stored_negative() {
    let f = Fixture::new();
    let card = card(&f);
    f.session
        .start_reconciliation(
            Origin::Desktop,
            card,
            input(d(2026, 11, 30), dec!(312.40), SignMode::Plain),
        )
        .unwrap();
    let pending = account(&f, card).pending_statement.unwrap();
    assert_eq!(pending.ending_balance, dec!(-312.40));
    assert_eq!(pending.date, d(2026, 11, 30));
    let start = f
        .session
        .reconcile_start(card, SignMode::Plain, d(2026, 12, 9))
        .unwrap();
    assert_eq!(start.field_balance, Some(dec!(312.40)));
}

#[test]
fn expert_and_asset_balances_keep_their_sign() {
    let f = Fixture::new();
    let card = card(&f);
    f.session
        .start_reconciliation(
            Origin::Desktop,
            card,
            input(d(2026, 11, 30), dec!(-312.40), SignMode::Expert),
        )
        .unwrap();
    assert_eq!(
        account(&f, card).pending_statement.unwrap().ending_balance,
        dec!(-312.40)
    );
    for sign in [SignMode::Plain, SignMode::Expert] {
        f.session
            .start_reconciliation(
                Origin::Desktop,
                f.checking,
                input(d(2026, 11, 30), dec!(-50.00), sign),
            )
            .unwrap();
        assert_eq!(
            account(&f, f.checking)
                .pending_statement
                .unwrap()
                .ending_balance,
            dec!(-50.00)
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn statement_input_signs_round_trip(
        liability in any::<bool>(),
        expert in any::<bool>(),
        cents in -10_000_000i64..10_000_000,
    ) {
        let f = Fixture::new();
        let id = if liability { card(&f) } else { f.checking };
        let sign = if expert { SignMode::Expert } else { SignMode::Plain };
        let typed = Decimal::new(cents, 2);
        f.session
            .start_reconciliation(Origin::Desktop, id, input(d(2026, 11, 30), typed, sign))
            .unwrap();
        let start = f.session.reconcile_start(id, sign, d(2026, 12, 9)).unwrap();
        prop_assert_eq!(start.field_balance, Some(typed));
        let stored = account(&f, id).pending_statement.unwrap().ending_balance;
        let expected = if liability && !expert { -typed } else { typed };
        prop_assert_eq!(stored, expected);
    }
}

#[test]
fn feat_reconcile_ac8_stop_clears_pending_and_undo_restores() {
    let f = Fixture::new();
    let statement = input(d(2026, 11, 30), dec!(1407.50), SignMode::Plain);
    f.session
        .start_reconciliation(Origin::Desktop, f.checking, statement)
        .unwrap();
    f.session
        .stop_reconciliation(Origin::Desktop, f.checking)
        .unwrap();
    assert_eq!(account(&f, f.checking).pending_statement, None);
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(
        account(&f, f.checking).pending_statement,
        Some(Statement {
            date: d(2026, 11, 30),
            ending_balance: dec!(1407.50)
        })
    );
}

#[test]
fn stop_without_pending_is_refused() {
    let f = Fixture::new();
    assert!(matches!(
        f.session.stop_reconciliation(Origin::Desktop, f.checking),
        Err(AppError::NoPendingStatement)
    ));
}

#[test]
fn feat_reconcile_ac13_not_offered() {
    let f = Fixture::new();
    let equity = add_account(
        &f,
        81,
        "Other equity",
        AccountClass::Equity,
        AccountKind::Other,
    );
    let group = add_account(&f, 82, "Banks", AccountClass::Asset, AccountKind::Bank);
    let mut g = account(&f, group);
    g.placeholder = true;
    f.book().write(|w| w.update_account(&g)).unwrap();
    let commodities = BookStore::read(f.book(), |r| r.commodities()).unwrap();
    let commodity_of = |a: &Account| {
        commodities
            .iter()
            .find(|c| c.id() == a.commodity)
            .unwrap()
            .clone()
    };
    for id in [f.groceries, f.salary, group, equity, f.acme_shares] {
        let a = account(&f, id);
        assert!(!reconcilable(&a, &commodity_of(&a)), "{id:?}");
        assert!(matches!(
            f.session.start_reconciliation(
                Origin::Desktop,
                id,
                input(d(2026, 11, 30), Decimal::ZERO, SignMode::Plain)
            ),
            Err(AppError::NotReconcilable)
        ));
        assert!(matches!(
            f.session
                .reconcile_start(id, SignMode::Plain, d(2026, 12, 9)),
            Err(AppError::NotReconcilable)
        ));
    }
    let checking = account(&f, f.checking);
    assert!(reconcilable(&checking, &commodity_of(&checking)));
    let card = account(&f, card(&f));
    assert!(reconcilable(&card, &commodity_of(&card)));
}

#[test]
fn feat_reconcile_ac10_changed_start() {
    let f = Fixture::new();
    checking_txn(&f, d(2026, 10, 2), "Salary", dec!(2790.10), reconciled());
    let gone = checking_txn(&f, d(2026, 10, 5), "Refund", dec!(50.00), reconciled());
    record_statement(
        &f,
        f.checking,
        Some(Statement {
            date: d(2026, 10, 31),
            ending_balance: dec!(2840.10),
        }),
    );
    let before = f
        .session
        .reconcile_start(f.checking, SignMode::Plain, d(2026, 12, 9))
        .unwrap();
    assert_eq!(before.changed, None);
    assert_eq!(before.reconciled_balance, dec!(2840.10));
    f.session.delete_transaction(Origin::Desktop, gone).unwrap();
    let start = f
        .session
        .reconcile_start(f.checking, SignMode::Plain, d(2026, 12, 9))
        .unwrap();
    let changed = start.changed.unwrap();
    assert_eq!(changed.was, dec!(2840.10));
    assert_eq!(changed.now, dec!(2790.10));
    assert_eq!(start.reconciled_balance, dec!(2790.10));
    assert_eq!(
        start.since,
        Some(
            f.session
                .last_reconciliation(f.checking)
                .unwrap()
                .unwrap()
                .since
        )
    );
    assert_eq!(
        start.last,
        Some(Statement {
            date: d(2026, 10, 31),
            ending_balance: dec!(2840.10)
        })
    );
}

#[test]
fn start_records_one_history_entry() {
    let f = Fixture::new();
    let committed = f
        .session
        .start_reconciliation(
            Origin::Desktop,
            f.checking,
            input(d(2026, 11, 30), dec!(1.00), SignMode::Plain),
        )
        .unwrap();
    let entry = f.entry(committed.seq);
    assert_eq!(entry.command, "start_reconciliation");
    assert_eq!(entry.summary.key, "history.start_reconciliation");
    let params: Vec<(&str, &str)> = entry
        .summary
        .params
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert!(params.contains(&("name", "Checking")));
    assert!(params.contains(&("date", "2026-11-30")));
    assert_eq!(entry.changes.len(), 1);
}
