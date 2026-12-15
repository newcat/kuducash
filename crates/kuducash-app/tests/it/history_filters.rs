//! The book-wide history page: rows, the undone flag and the filters (FEAT-HISTORY 3, 6
//! and 8.1–8.2; DOM-HISTORY rule 14).

use crate::common;

use common::*;
use kuducash_app::history::{HistoryFilter, HistoryQuery, HistoryRow, HistoryType};
use kuducash_app::ports::BookStore;
use kuducash_app::session::{SecurityDraft, TransactionDraft};
use kuducash_app::{AppError, Origin};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName, Statement};
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_domain::transaction::ReconcileState;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn page(f: &Fixture, filter: HistoryFilter) -> Vec<HistoryRow> {
    f.session
        .history(&HistoryQuery {
            before_seq: None,
            limit: 500,
            filter,
        })
        .unwrap()
}

fn keys(rows: &[HistoryRow]) -> Vec<&str> {
    rows.iter().map(|r| r.summary.key.as_str()).collect()
}

/// Adds a EUR asset account "Savings" next to the fixture's accounts.
fn savings(f: &Fixture) -> AccountId {
    let id = AccountId::from_uuid(Uuid::from_u128(70));
    let eur = BookStore::read(f.book(), |r| r.commodities())
        .unwrap()
        .into_iter()
        .find(|c| c.id() == f.eur)
        .unwrap();
    let account = Account::new(
        id,
        AccountName::parse("Savings").unwrap(),
        AccountClass::Asset,
        Some(AccountKind::Bank),
        &eur,
        None,
    )
    .unwrap();
    f.book().write(|w| w.insert_account(&account)).unwrap();
    id
}

fn between(
    f: &Fixture,
    from: AccountId,
    to: AccountId,
    amount: Decimal,
    reconcile: ReconcileState,
) -> TransactionDraft {
    let mut t = draft(
        f.eur,
        d(2026, 2, 27),
        "REWE Markt",
        &[(to, amount, amount), (from, -amount, -amount)],
    );
    for s in &mut t.splits {
        s.reconcile = reconcile;
    }
    t
}

fn create(f: &Fixture, t: TransactionDraft) -> TransactionId {
    f.session
        .create_transaction(Origin::Desktop, t)
        .unwrap()
        .value
        .id
}

fn reconciled() -> ReconcileState {
    ReconcileState::Reconciled { on: d(2026, 2, 28) }
}

/// An edit of `id` that keeps its splits and changes the description.
fn retitle(f: &Fixture, id: TransactionId, description: &str) {
    let t = BookStore::read(f.book(), |r| r.transaction(id))
        .unwrap()
        .unwrap();
    let mut edit = draft(t.currency, t.post_date, description, &[]);
    edit.splits = t
        .splits
        .iter()
        .map(|s| {
            let mut d = split(s.account, s.value, s.amount);
            d.id = Some(s.id);
            d.reconcile = s.reconcile;
            d
        })
        .collect();
    f.session
        .update_transaction(Origin::Desktop, id, edit)
        .unwrap();
}

#[test]
fn feat_history_ac1_newest_first_with_summaries() {
    let f = Fixture::new();
    let t = between(
        &f,
        f.checking,
        f.groceries,
        dec!(42.50),
        ReconcileState::NotReconciled,
    );
    let id = create(&f, t);
    let mut edit = between(
        &f,
        f.checking,
        f.groceries,
        dec!(45.00),
        ReconcileState::NotReconciled,
    );
    let old = BookStore::read(f.book(), |r| r.transaction(id))
        .unwrap()
        .unwrap();
    for (s, o) in edit.splits.iter_mut().zip(&old.splits) {
        s.id = Some(o.id);
    }
    f.session
        .update_transaction(Origin::Desktop, id, edit)
        .unwrap();
    let rows = page(&f, HistoryFilter::default());
    assert_eq!(
        keys(&rows)[..2],
        ["history.update_transaction", "history.create_transaction"]
    );
    assert_eq!(*keys(&rows).last().unwrap(), "history.create_book");
    assert!(rows.windows(2).all(|w| w[0].seq > w[1].seq));
}

#[test]
fn feat_history_ac4_undone_flag() {
    let f = Fixture::new();
    let id = create(
        &f,
        between(
            &f,
            f.checking,
            f.groceries,
            dec!(1),
            ReconcileState::NotReconciled,
        ),
    );
    let deletion = f
        .session
        .delete_transaction(Origin::Desktop, id)
        .unwrap()
        .seq;
    f.session.undo(Origin::Desktop).unwrap();
    let row = |f: &Fixture| {
        page(f, HistoryFilter::default())
            .into_iter()
            .find(|r| r.seq == deletion)
            .unwrap()
    };
    assert!(row(&f).undone);
    f.session.redo(Origin::Desktop).unwrap();
    assert!(!row(&f).undone);
    let rows = page(&f, HistoryFilter::default());
    assert_eq!(rows[0].summary.key, "history.redo");
    // Undo and redo entries are never "undone" themselves.
    assert!(
        rows.iter()
            .filter(|r| r.summary.key != "history.delete_transaction")
            .all(|r| !r.undone)
    );
}

#[test]
fn feat_history_ac5_type_filter() {
    let f = Fixture::new();
    create(
        &f,
        between(
            &f,
            f.checking,
            f.groceries,
            dec!(1),
            ReconcileState::NotReconciled,
        ),
    );
    f.session
        .rename_account(
            Origin::Desktop,
            f.groceries,
            AccountName::parse("Food shop").unwrap(),
        )
        .unwrap();
    let settings = BookStore::read(f.book(), |r| r.settings()).unwrap();
    f.session
        .update_settings(Origin::Desktop, settings)
        .unwrap();
    f.session.check_book(Origin::Desktop).unwrap();
    f.session
        .create_security(
            Origin::Desktop,
            SecurityDraft {
                namespace: "XETRA".into(),
                symbol: "VWCE".into(),
                name: "Vanguard FTSE All-World".into(),
                scale: 4,
            },
        )
        .unwrap();
    let only = |t| HistoryFilter {
        entity_type: Some(t),
        ..HistoryFilter::default()
    };
    assert_eq!(
        keys(&page(&f, only(HistoryType::Accounts))),
        ["history.rename_account"]
    );
    assert_eq!(
        keys(&page(&f, only(HistoryType::Transactions))),
        ["history.create_transaction"]
    );
    assert_eq!(
        keys(&page(&f, only(HistoryType::Book))),
        [
            "history.create_security",
            "history.check_book",
            "history.update_settings",
            "history.create_book"
        ]
    );
    assert!(page(&f, only(HistoryType::Prices)).is_empty());
}

#[test]
fn feat_history_ac6_account_filter() {
    let f = Fixture::new();
    let savings = savings(&f);
    f.session
        .rename_account(
            Origin::Desktop,
            f.checking,
            AccountName::parse("Giro").unwrap(),
        )
        .unwrap();
    create(
        &f,
        between(
            &f,
            savings,
            f.groceries,
            dec!(5),
            ReconcileState::NotReconciled,
        ),
    );
    create(
        &f,
        between(
            &f,
            f.checking,
            f.groceries,
            dec!(7),
            ReconcileState::NotReconciled,
        ),
    );
    let on = |a| HistoryFilter {
        account: Some(a),
        ..HistoryFilter::default()
    };
    let rows = page(&f, on(f.checking));
    assert_eq!(
        keys(&rows),
        ["history.create_transaction", "history.rename_account"]
    );
    assert_eq!(rows[0].summary.params["amount"], "7.00");

    // A transaction moved from Checking to Savings is listed for both.
    let moved = create(
        &f,
        between(
            &f,
            f.checking,
            f.groceries,
            dec!(9),
            ReconcileState::NotReconciled,
        ),
    );
    let t = BookStore::read(f.book(), |r| r.transaction(moved))
        .unwrap()
        .unwrap();
    let mut edit = draft(t.currency, t.post_date, "REWE Markt", &[]);
    edit.splits = t
        .splits
        .iter()
        .map(|s| {
            let account = if s.account == f.checking {
                savings
            } else {
                s.account
            };
            let mut d = split(account, s.value, s.amount);
            d.id = Some(s.id);
            d
        })
        .collect();
    let seq = f
        .session
        .update_transaction(Origin::Desktop, moved, edit)
        .unwrap()
        .seq;
    assert_eq!(page(&f, on(f.checking))[0].seq, seq);
    assert_eq!(page(&f, on(savings))[0].seq, seq);
}

#[test]
fn feat_history_ac6_merge_lists_both_accounts() {
    let f = Fixture::new();
    let savings = savings(&f);
    create(
        &f,
        between(
            &f,
            savings,
            f.groceries,
            dec!(5),
            ReconcileState::NotReconciled,
        ),
    );
    let merge = f
        .session
        .delete_account_moving(Origin::Desktop, savings, Some(f.checking), None)
        .unwrap()
        .seq;
    let on = |a| HistoryFilter {
        account: Some(a),
        ..HistoryFilter::default()
    };
    assert_eq!(page(&f, on(savings))[0].seq, merge);
    assert_eq!(page(&f, on(f.checking))[0].seq, merge);
    assert_eq!(page(&f, on(f.groceries))[0].seq, merge);
}

#[test]
fn feat_history_ac13_reconciled_since() {
    let f = Fixture::new();
    let savings = savings(&f);
    let early = create(
        &f,
        between(&f, f.checking, f.groceries, dec!(10), reconciled()),
    );
    // Changed before the reconciliation: not listed.
    retitle(&f, early, "Early edit");
    let gone = create(
        &f,
        between(&f, f.checking, f.groceries, dec!(50), reconciled()),
    );
    let open = create(
        &f,
        between(
            &f,
            f.checking,
            f.groceries,
            dec!(3),
            ReconcileState::NotReconciled,
        ),
    );
    let other = create(&f, between(&f, savings, f.groceries, dec!(4), reconciled()));
    let since = record_statement(
        &f,
        f.checking,
        Some(Statement {
            date: d(2026, 2, 28),
            ending_balance: dec!(2840.10),
        }),
    );
    let deletion = f
        .session
        .delete_transaction(Origin::Desktop, gone)
        .unwrap()
        .seq;
    retitle(&f, open, "Edited");
    retitle(&f, other, "Edited");
    let rows = page(
        &f,
        HistoryFilter {
            account: Some(f.checking),
            reconciled_since: Some(since),
            ..HistoryFilter::default()
        },
    );
    assert_eq!(rows.iter().map(|r| r.seq).collect::<Vec<_>>(), [deletion]);
}

#[test]
fn reconciled_since_lists_unreconciling_but_not_plain_edits() {
    let f = Fixture::new();
    let t = create(
        &f,
        between(&f, f.checking, f.groceries, dec!(20), reconciled()),
    );
    let plain = create(
        &f,
        between(
            &f,
            f.checking,
            f.groceries,
            dec!(3),
            ReconcileState::NotReconciled,
        ),
    );
    let since = record_statement(
        &f,
        f.checking,
        Some(Statement {
            date: d(2026, 2, 28),
            ending_balance: dec!(20),
        }),
    );
    // Unreconcile through the split editor: R field cleared.
    let old = BookStore::read(f.book(), |r| r.transaction(t))
        .unwrap()
        .unwrap();
    let mut edit = draft(old.currency, old.post_date, &old.description, &[]);
    edit.splits = old
        .splits
        .iter()
        .map(|s| {
            let mut d = split(s.account, s.value, s.amount);
            d.id = Some(s.id);
            d
        })
        .collect();
    let unreconciled = f
        .session
        .update_transaction(Origin::Desktop, t, edit)
        .unwrap()
        .seq;
    retitle(&f, plain, "Edited");
    let rows = page(
        &f,
        HistoryFilter {
            account: Some(f.checking),
            reconciled_since: Some(since),
            ..HistoryFilter::default()
        },
    );
    assert_eq!(
        rows.iter().map(|r| r.seq).collect::<Vec<_>>(),
        [unreconciled]
    );
}

#[test]
fn reconciled_since_needs_an_account() {
    let f = Fixture::new();
    let err = f
        .session
        .history(&HistoryQuery {
            before_seq: None,
            limit: 10,
            filter: HistoryFilter {
                reconciled_since: Some(1),
                ..HistoryFilter::default()
            },
        })
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidRequest { .. }));
    assert_eq!(err.code(), "app.reconciled_needs_account");
}

#[test]
fn change_count_counts_all_changes() {
    let f = Fixture::new();
    // A currency transfer saves a transaction price: two changes in one entry.
    let t = draft(
        f.eur,
        d(2026, 2, 20),
        "Transfer",
        &[
            (f.savings_us, dec!(920.00), dec!(1000.00)),
            (f.checking, dec!(-920.00), dec!(-920.00)),
        ],
    );
    create(&f, t);
    assert_eq!(page(&f, HistoryFilter::default())[0].change_count, 2);
}

#[test]
fn newer_count_respects_filters() {
    let f = Fixture::new();
    let newest = page(&f, HistoryFilter::default())[0].seq;
    create(
        &f,
        between(
            &f,
            f.checking,
            f.groceries,
            dec!(1),
            ReconcileState::NotReconciled,
        ),
    );
    f.session
        .rename_account(
            Origin::Desktop,
            f.groceries,
            AccountName::parse("Food shop").unwrap(),
        )
        .unwrap();
    assert_eq!(
        f.session
            .history_newer_count(newest, &HistoryFilter::default())
            .unwrap(),
        2
    );
    let accounts = HistoryFilter {
        entity_type: Some(HistoryType::Accounts),
        ..HistoryFilter::default()
    };
    assert_eq!(f.session.history_newer_count(newest, &accounts).unwrap(), 1);
}
