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

// --- Task 2: the list and the summary ---

use ocash_app::reconcile::{ReconcilePage, ReconcileQuery};

fn query(
    f: &Fixture,
    account: AccountId,
    include_later: bool,
    text: Option<&str>,
) -> ReconcileQuery {
    let _ = f;
    ReconcileQuery {
        account,
        sign: SignMode::Plain,
        include_later,
        text: text.map(str::to_owned),
        amount: text.and_then(|t| t.parse().ok()),
    }
}

fn list(f: &Fixture, q: &ReconcileQuery) -> ReconcilePage {
    f.session.reconcile_page(q, 0, 500).unwrap()
}

fn start(f: &Fixture, account: AccountId, date: jiff::civil::Date, balance: Decimal) {
    f.session
        .start_reconciliation(
            Origin::Desktop,
            account,
            input(date, balance, SignMode::Plain),
        )
        .unwrap();
}

/// The book of AC3: Cleared +2,400.00, Cleared −42.50, and a non-cleared −950.00, all in
/// November; a statement of 30 Nov 2026 ending at `ending`.
fn ac3_book(f: &Fixture, ending: Decimal) -> [TransactionId; 3] {
    let salary = checking_txn(
        f,
        d(2026, 11, 3),
        "Salary",
        dec!(2400.00),
        ReconcileState::Cleared,
    );
    let rent = checking_txn(
        f,
        d(2026, 11, 10),
        "Rent",
        dec!(-950.00),
        ReconcileState::NotReconciled,
    );
    let rewe = checking_txn(
        f,
        d(2026, 11, 5),
        "REWE Markt",
        dec!(-42.50),
        ReconcileState::Cleared,
    );
    start(f, f.checking, d(2026, 11, 30), ending);
    [salary, rewe, rent]
}

fn amounts(page: &ReconcilePage) -> Vec<Decimal> {
    page.rows
        .iter()
        .map(|r| r.entry.amounts[0].amount())
        .collect()
}

#[test]
fn feat_reconcile_ac3_rows_in_date_order_with_ticks() {
    let f = Fixture::new();
    let ids = ac3_book(&f, dec!(1407.50));
    let page = list(&f, &query(&f, f.checking, false, None));
    assert_eq!(
        page.rows
            .iter()
            .map(|r| r.entry.transaction.id)
            .collect::<Vec<_>>(),
        ids
    );
    assert_eq!(amounts(&page), [dec!(2400.00), dec!(-42.50), dec!(-950.00)]);
    assert_eq!(
        page.rows.iter().map(|r| r.ticked).collect::<Vec<_>>(),
        [true, true, false]
    );
    assert!(
        page.rows
            .iter()
            .all(|r| !r.later && r.entry.balance.is_none())
    );
    assert_eq!((page.total, page.matched), (3, 3));
    let s = f.session.reconcile_summary(f.checking, false).unwrap();
    assert_eq!(s.ticked_in, dec!(2400.00));
    assert_eq!(s.ticked_out, dec!(-42.50));
    assert_eq!(s.starting, Decimal::ZERO);
    assert_eq!(s.ending, dec!(1407.50));
    assert_eq!(s.commodity, f.eur);
}

#[test]
fn feat_reconcile_ac4_balanced_after_tick() {
    let f = Fixture::new();
    let [_, _, rent] = ac3_book(&f, dec!(1407.50));
    let s = f.session.reconcile_summary(f.checking, false).unwrap();
    assert_eq!(s.difference, dec!(-950.00));
    assert!(!s.balanced);
    f.session
        .set_cleared(Origin::Desktop, f.checking, &[rent], true)
        .unwrap();
    let s = f.session.reconcile_summary(f.checking, false).unwrap();
    assert_eq!(s.difference, Decimal::ZERO);
    assert!(s.balanced);
}

#[test]
fn feat_reconcile_ac11_later_rows() {
    let f = Fixture::new();
    ac3_book(&f, dec!(1407.50));
    let later = checking_txn(
        &f,
        d(2026, 12, 2),
        "Bakery",
        dec!(-3.20),
        ReconcileState::NotReconciled,
    );
    let page = list(&f, &query(&f, f.checking, false, None));
    assert!(page.rows.iter().all(|r| r.entry.transaction.id != later));
    let page = list(&f, &query(&f, f.checking, true, None));
    let last = page.rows.last().unwrap();
    assert_eq!(last.entry.transaction.id, later);
    assert!(last.later);
    assert_eq!(page.rows.iter().filter(|r| r.later).count(), 1);
}

#[test]
fn ticked_after_statement_date_counts_only_when_shown() {
    let f = Fixture::new();
    ac3_book(&f, dec!(1407.50));
    checking_txn(
        &f,
        d(2026, 12, 2),
        "Bakery",
        dec!(-3.20),
        ReconcileState::Cleared,
    );
    let hidden = f.session.reconcile_summary(f.checking, false).unwrap();
    assert_eq!(hidden.ticked_out, dec!(-42.50));
    let shown = f.session.reconcile_summary(f.checking, true).unwrap();
    assert_eq!(shown.ticked_out, dec!(-45.70));
    assert_eq!(shown.difference, hidden.difference + dec!(3.20));
}

#[test]
fn earlier_statement_date_moves_rows_to_later() {
    let f = Fixture::new();
    ac3_book(&f, dec!(1407.50));
    start(&f, f.checking, d(2026, 11, 4), dec!(2400.00));
    let page = list(&f, &query(&f, f.checking, false, None));
    assert_eq!(amounts(&page), [dec!(2400.00)]);
    let s = f.session.reconcile_summary(f.checking, false).unwrap();
    assert_eq!((s.ticked_in, s.ticked_out), (dec!(2400.00), Decimal::ZERO));
    assert!(s.balanced);
    let all = list(&f, &query(&f, f.checking, true, None));
    assert_eq!(
        all.rows.iter().map(|r| r.later).collect::<Vec<_>>(),
        [false, true, true]
    );
}

#[test]
fn mixed_row_counts_only_its_open_split() {
    let f = Fixture::new();
    let mut t = draft(
        f.eur,
        d(2026, 11, 7),
        "Two parts",
        &[
            (f.checking, dec!(-10.00), dec!(-10.00)),
            (f.checking, dec!(-5.00), dec!(-5.00)),
            (f.groceries, dec!(15.00), dec!(15.00)),
        ],
    );
    t.splits[0].reconcile = reconciled();
    t.splits[1].reconcile = ReconcileState::Cleared;
    f.session.create_transaction(Origin::Desktop, t).unwrap();
    start(&f, f.checking, d(2026, 11, 30), dec!(-15.00));
    let page = list(&f, &query(&f, f.checking, false, None));
    assert_eq!(page.rows.len(), 1);
    assert!(page.rows[0].ticked);
    assert_eq!(amounts(&page), [dec!(-5.00)]);
    let s = f.session.reconcile_summary(f.checking, false).unwrap();
    assert_eq!(s.starting, dec!(-10.00));
    assert_eq!(s.ticked_out, dec!(-5.00));
    assert!(s.balanced);
}

#[test]
fn reconciled_and_voided_are_not_listed() {
    let f = Fixture::new();
    checking_txn(&f, d(2026, 11, 2), "Old", dec!(-1.00), reconciled());
    let voided = checking_txn(
        &f,
        d(2026, 11, 3),
        "Typo",
        dec!(-2.00),
        ReconcileState::Cleared,
    );
    f.session
        .void_transaction(Origin::Desktop, voided, "Duplicate")
        .unwrap();
    let open = checking_txn(
        &f,
        d(2026, 11, 4),
        "Open",
        dec!(-3.00),
        ReconcileState::NotReconciled,
    );
    start(&f, f.checking, d(2026, 11, 30), Decimal::ZERO);
    let page = list(&f, &query(&f, f.checking, true, None));
    assert_eq!(
        page.rows
            .iter()
            .map(|r| r.entry.transaction.id)
            .collect::<Vec<_>>(),
        [open]
    );
    let s = f.session.reconcile_summary(f.checking, false).unwrap();
    assert_eq!(s.ticked_out, Decimal::ZERO);
}

#[test]
fn feat_reconcile_ac12_text_filter_keeps_sums() {
    let f = Fixture::new();
    ac3_book(&f, dec!(1407.50));
    let before = f.session.reconcile_summary(f.checking, false).unwrap();
    let page = list(&f, &query(&f, f.checking, false, Some("rewe")));
    assert_eq!((page.total, page.matched), (3, 1));
    assert_eq!(amounts(&page), [dec!(-42.50)]);
    let by_amount = list(&f, &query(&f, f.checking, false, Some("950")));
    assert_eq!(amounts(&by_amount), [dec!(-950.00)]);
    assert_eq!(
        f.session.reconcile_summary(f.checking, false).unwrap(),
        before
    );
}

#[test]
fn feat_reconcile_ac14_usd_account() {
    let f = Fixture::new();
    let mut t = draft(
        f.usd,
        d(2026, 11, 3),
        "Transfer",
        &[
            (f.savings_us, dec!(-25.00), dec!(-25.00)),
            (f.groceries, dec!(25.00), dec!(23.00)),
        ],
    );
    t.splits[0].reconcile = ReconcileState::Cleared;
    f.session.create_transaction(Origin::Desktop, t).unwrap();
    start(&f, f.savings_us, d(2026, 11, 30), dec!(-25.00));
    let s = f.session.reconcile_summary(f.savings_us, false).unwrap();
    assert_eq!(s.commodity, f.usd);
    assert!(s.balanced);
    let page = list(&f, &query(&f, f.savings_us, false, None));
    assert_eq!(page.rows[0].entry.amounts[0].commodity(), f.usd);
    assert_eq!(amounts(&page), [dec!(-25.00)]);
}

#[test]
fn page_limit_501_is_refused() {
    let f = Fixture::new();
    ac3_book(&f, Decimal::ZERO);
    assert!(matches!(
        f.session
            .reconcile_page(&query(&f, f.checking, false, None), 0, 501),
        Err(AppError::PageSize)
    ));
}

#[test]
fn no_pending_is_refused() {
    let f = Fixture::new();
    assert!(matches!(
        f.session
            .reconcile_page(&query(&f, f.checking, false, None), 0, 100),
        Err(AppError::NoPendingStatement)
    ));
    assert!(matches!(
        f.session.reconcile_summary(f.checking, false),
        Err(AppError::NoPendingStatement)
    ));
}

#[test]
fn pages_cover_the_list_in_order() {
    let f = Fixture::new();
    for i in 0..7 {
        checking_txn(
            &f,
            d(2026, 11, 1 + i),
            "Row",
            Decimal::from(-(i64::from(i) + 1)),
            ReconcileState::NotReconciled,
        );
    }
    start(&f, f.checking, d(2026, 11, 30), Decimal::ZERO);
    let q = query(&f, f.checking, false, None);
    let a = f.session.reconcile_page(&q, 0, 4).unwrap();
    let b = f.session.reconcile_page(&q, 4, 4).unwrap();
    assert_eq!((a.offset, b.offset, a.total), (0, 4, 7));
    let all: Vec<Decimal> = amounts(&a).into_iter().chain(amounts(&b)).collect();
    assert_eq!(all, (1..=7).map(|i| Decimal::from(-i)).collect::<Vec<_>>());
}
