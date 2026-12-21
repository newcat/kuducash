use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::history::HistoryKind;
use kuducash_app::integrity::Repair;
use kuducash_app::queries::register::{RegisterOrder, RegisterQuery, RegisterScope};
use kuducash_app::queries::sidebar::SignMode;
use kuducash_app::session::TransactionDraft;
use rust_decimal_macros::dec;

fn payments(f: &Fixture, n: i64) -> Vec<TransactionDraft> {
    (0..n)
        .map(|i| {
            draft(
                f.eur,
                d(2026, 1, 1) + jiff::Span::new().days(i % 300),
                "Payment",
                &[
                    (f.checking, dec!(1.00), dec!(1.00)),
                    (f.groceries, dec!(-1.00), dec!(-1.00)),
                ],
            )
        })
        .collect()
}

fn top_balance(f: &Fixture) -> rust_decimal::Decimal {
    f.session
        .register_page(
            &RegisterQuery {
                scope: RegisterScope {
                    account: f.checking,
                    include_subaccounts: false,
                },
                order: RegisterOrder::NewestFirst,
                sign: SignMode::Plain,
                filter: None,
            },
            0,
            1,
        )
        .unwrap()
        .rows[0]
        .balance
        .unwrap()
}

#[test]
fn dom_data_model_ac9_a_wrong_checkpoint_is_repaired_and_reported() {
    let f = Fixture::new();
    f.session
        .create_transactions(Origin::Desktop, payments(&f, 1100))
        .unwrap();
    assert_eq!(top_balance(&f), dec!(1100.00));
    f.book()
        .execute_for_tests(&format!(
            "UPDATE account_checkpoint SET balance = '0.00' WHERE account_id = '{}'",
            f.checking
        ))
        .unwrap();
    let report = f.session.check_book(Origin::Desktop).unwrap().value;
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(
        report.repairs,
        vec![Repair::Checkpoints {
            account: f.checking
        }]
    );
    assert_eq!(top_balance(&f), dec!(1100.00));
    let again = f.session.check_book(Origin::Desktop).unwrap().value;
    assert!(again.repairs.is_empty());
}

#[test]
fn an_ordering_copy_mismatch_is_repaired() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(Origin::Desktop, payments(&f, 1).remove(0))
        .unwrap()
        .value;
    f.book()
        .execute_for_tests(&format!(
            "UPDATE split SET ord_post_date = '1999-01-01' WHERE txn_id = '{}'",
            t.id
        ))
        .unwrap();
    let report = f.session.check_book(Origin::Desktop).unwrap().value;
    assert!(report.problems.is_empty());
    assert_eq!(report.repairs, vec![Repair::OrderingCopies { splits: 2 }]);
    assert_eq!(
        f.book()
            .read(|r| r.count_ordering_mismatches_for_tests())
            .unwrap(),
        0
    );
}

#[test]
fn check_book_records_an_audit_entry_that_undo_skips() {
    let f = Fixture::new();
    f.session
        .create_transaction(Origin::Desktop, payments(&f, 1).remove(0))
        .unwrap();
    let before = f.session.peek_undo().unwrap().unwrap().seq;
    let c = f.session.check_book(Origin::Web).unwrap();
    let e = f.entry(c.seq);
    assert_eq!(
        (e.kind, e.command.as_str()),
        (HistoryKind::Audit, "check_book")
    );
    assert_eq!(e.origin, Origin::Web);
    assert_eq!(e.summary.key, "history.check_book");
    assert_eq!(e.summary.params["problems"], "0");
    assert_eq!(e.summary.params["repairs"], "0");
    assert!(e.changes.is_empty());
    assert_eq!(f.session.peek_undo().unwrap().unwrap().seq, before);
}

#[test]
fn dom_price_provider_ac14_unparsable_lookups_and_providers_are_damage() {
    let provider = "INSERT INTO price_provider (id, name, name_key, source, allowed_hosts, \
         created_at, updated_at) VALUES ('00000000-0000-0000-0000-000000000051', 'P', 'p', \
         'return {}', 'x', '2026-03-01T10:00:00.000Z', '2026-03-01T10:00:00.000Z')";
    let damage = [
        "UPDATE commodity SET isin = 'NOT-AN-ISIN'",
        "UPDATE commodity SET price_provider_id = 'not-a-uuid'",
        "UPDATE commodity SET provider_params = '{broken'",
        provider,
    ];
    for sql in damage {
        let f = Fixture::new();
        f.book().execute_for_tests(sql).unwrap();
        let report = f
            .session
            .check_book(Origin::Desktop)
            .unwrap_or_else(|e| panic!("{sql}: the check must not fail: {e:?}"))
            .value;
        assert!(!report.problems.is_empty(), "{sql}: no problem reported");
    }
}
