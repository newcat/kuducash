use crate::common;

use std::collections::HashMap;

use common::*;
use kuducash_app::Origin;
use kuducash_app::session::{PriceDraft, SplitDraft, TransactionDraft};
use kuducash_domain::account::{AccountTree, own_balance};
use kuducash_domain::ids::TransactionId;
use kuducash_domain::price::PriceSource;
use kuducash_domain::transaction::{Catalog, validate};
use kuducash_storage_sqlite::DumpScope;
use proptest::prelude::*;
use rust_decimal::Decimal;

#[derive(Debug, Clone)]
enum Op {
    Payment {
        a: i64,
        b: Option<i64>,
    },
    Transfer {
        eur: i64,
        usd: i64,
    },
    Edit {
        i: usize,
        k: i64,
    },
    Void(usize),
    Unvoid(usize),
    Delete(usize),
    SetPrice(i64),
    /// Groceries merged into Salary (`true`) or the other way round.
    Merge(bool),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => (1..100_000_i64, proptest::option::of(1..100_000_i64))
            .prop_map(|(a, b)| Op::Payment { a, b }),
        1 => (1..100_000_i64, 1..100_000_i64).prop_map(|(eur, usd)| Op::Transfer { eur, usd }),
        1 => (0..20_usize, 1..4_i64).prop_map(|(i, k)| Op::Edit { i, k }),
        1 => (0..20_usize).prop_map(Op::Void),
        1 => (0..20_usize).prop_map(Op::Unvoid),
        1 => (0..20_usize).prop_map(Op::Delete),
        1 => (1..100_000_i64).prop_map(Op::SetPrice),
        1 => any::<bool>().prop_map(Op::Merge),
    ]
}

fn cents(n: i64) -> Decimal {
    Decimal::new(n, 2)
}

/// Runs one op; returns whether a command was committed.
fn run(f: &Fixture, ids: &mut Vec<TransactionId>, op: &Op) -> bool {
    let pick = |i: usize| (!ids.is_empty()).then(|| ids[i % ids.len()]);
    let day = d(2026, 3, 1);
    let result = match op {
        Op::Payment { a, b } => {
            let total = cents(*a) + b.map(cents).unwrap_or_default();
            let mut splits = vec![(f.groceries, cents(*a), cents(*a))];
            if let Some(b) = b {
                splits.push((f.salary, cents(*b), cents(*b)));
            }
            splits.push((f.checking, -total, -total));
            f.session
                .create_transaction(Origin::Desktop, draft(f.eur, day, "p", &splits))
                .map(|c| ids.push(c.value.id))
        }
        Op::Transfer { eur, usd } => f
            .session
            .create_transaction(
                Origin::Desktop,
                draft(
                    f.eur,
                    day,
                    "t",
                    &[
                        (f.checking, -cents(*eur), -cents(*eur)),
                        (f.savings_us, cents(*eur), cents(*usd)),
                    ],
                ),
            )
            .map(|c| ids.push(c.value.id)),
        Op::Edit { i, k } => {
            let Some(id) = pick(*i) else { return false };
            let Some(t) = f.book().read(|r| r.transaction(id)).unwrap() else {
                return false;
            };
            let edit = TransactionDraft {
                currency: t.currency,
                post_date: t.post_date,
                number: None,
                description: "edited".into(),
                notes: None,
                splits: t
                    .splits
                    .iter()
                    .map(|s| SplitDraft {
                        id: Some(s.id),
                        account: s.account,
                        value: s.value * Decimal::from(*k),
                        amount: s.amount * Decimal::from(*k),
                        memo: String::new(),
                        action: None,
                        reconcile: s.reconcile,
                    })
                    .collect(),
            };
            f.session
                .update_transaction(Origin::Desktop, id, edit)
                .map(|_| ())
        }
        Op::Void(i) => match pick(*i) {
            Some(id) => f
                .session
                .void_transaction(Origin::Desktop, id, "x")
                .map(|_| ()),
            None => return false,
        },
        Op::Unvoid(i) => match pick(*i) {
            Some(id) => f
                .session
                .unvoid_transaction(Origin::Desktop, id)
                .map(|_| ()),
            None => return false,
        },
        Op::Delete(i) => match pick(*i) {
            Some(id) => f
                .session
                .delete_transaction(Origin::Desktop, id)
                .map(|_| ()),
            None => return false,
        },
        Op::SetPrice(v) => f
            .session
            .set_price(
                Origin::Desktop,
                PriceDraft {
                    commodity: f.acme,
                    currency: f.eur,
                    date: day,
                    value: cents(*v),
                    source: PriceSource::User,
                },
                None,
            )
            .map(|_| ()),
        Op::Merge(forward) => {
            let (from, to) = if *forward {
                (f.groceries, f.salary)
            } else {
                (f.salary, f.groceries)
            };
            f.session
                .delete_account_moving(Origin::Desktop, from, Some(to), None)
                .map(|_| ())
        }
    };
    result.is_ok()
}

fn check_invariants(f: &Fixture, ids: &[TransactionId]) {
    let accounts = f.book().read(|r| r.accounts()).unwrap();
    let commodities: HashMap<_, _> = f
        .book()
        .read(|r| r.commodities())
        .unwrap()
        .into_iter()
        .map(|c| (c.id(), c))
        .collect();
    let tree = AccountTree::new(accounts.clone(), []);
    let catalog = Catalog {
        tree: &tree,
        commodities: &commodities,
    };
    for id in ids {
        if let Some(t) = f.book().read(|r| r.transaction(*id)).unwrap() {
            // Valid means balanced in the transaction currency, among the rest.
            assert_eq!(validate(&t, &catalog), Ok(()));
        }
    }
    let far = d(9999, 12, 31);
    let balances =
        kuducash_app::ports::BookStore::read(f.book(), |r| r.own_balances_as_of(far)).unwrap();
    for a in &accounts {
        let splits = f.book().read(|r| r.account_split_amounts(a.id)).unwrap();
        assert_eq!(
            balances.get(&a.id).copied().unwrap_or_default(),
            own_balance(splits, far).unwrap()
        );
    }
    assert_eq!(
        f.book()
            .read(|r| r.count_ordering_mismatches_for_tests())
            .unwrap(),
        0
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    #[test]
    fn dom_transaction_ac15_and_dom_data_model_ac7_invariants_hold_after_every_command(
        ops in proptest::collection::vec(op(), 1..12)
    ) {
        let f = Fixture::new();
        let mut ids = Vec::new();
        for op in &ops {
            run(&f, &mut ids, op);
            check_invariants(&f, &ids);
        }
    }

    #[test]
    fn dom_history_ac13_undoing_everything_returns_to_the_start_and_redo_returns_to_the_end(
        ops in proptest::collection::vec(op(), 1..12)
    ) {
        let f = Fixture::new();
        let s0 = f.book().logical_dump_for_tests(DumpScope::Data).unwrap();
        let mut ids = Vec::new();
        let committed = ops.iter().filter(|op| run(&f, &mut ids, op)).count();
        let sn = f.book().logical_dump_for_tests(DumpScope::Data).unwrap();
        for _ in 0..committed {
            f.session.undo(Origin::Desktop).unwrap();
        }
        prop_assert_eq!(f.book().logical_dump_for_tests(DumpScope::Data).unwrap(), s0);
        prop_assert!(f.session.undo(Origin::Desktop).is_err());
        for _ in 0..committed {
            f.session.redo(Origin::Desktop).unwrap();
        }
        prop_assert_eq!(f.book().logical_dump_for_tests(DumpScope::Data).unwrap(), sn);
    }
}

mod filtered_register {
    use super::*;
    use kuducash_app::queries::register::{
        RegisterFilter, RegisterOrder, RegisterQuery, RegisterScope, RowStatus,
    };
    use kuducash_app::queries::sidebar::SignMode;
    use kuducash_domain::transaction::ReconcileState;

    proptest! {
        #![proptest_config(ProptestConfig { cases: 4, ..ProptestConfig::default() })]

        #[test]
        fn filtered_balances_equal_unfiltered_across_checkpoints(seed in any::<u64>(), keep in 1u64..8) {
            let f = Fixture::new();
            let mut state = seed | 1;
            let mut next = move || {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state
            };
            let drafts: Vec<TransactionDraft> = (0..1200u64)
                .map(|_| {
                    let cents_value = i64::try_from(next() % 10_000).unwrap() - 5_000;
                    let amount = Decimal::new(cents_value, 2);
                    let day = d(2020, 1, 1)
                        .checked_add(jiff::Span::new().days(i64::try_from(next() % 2000).unwrap()))
                        .unwrap();
                    let marked = next() % keep == 0;
                    let mut t = draft(
                        f.eur,
                        day,
                        if marked { "Marked" } else { "Other" },
                        &[(f.checking, amount, amount), (f.groceries, -amount, -amount)],
                    );
                    if next() % 3 == 0 {
                        t.splits[0].reconcile = ReconcileState::Cleared;
                    }
                    t
                })
                .collect();
            f.session.create_transactions(Origin::Desktop, drafts).unwrap();
            let base = RegisterQuery {
                scope: RegisterScope { account: f.checking, include_subaccounts: false },
                order: RegisterOrder::OldestFirst,
                sign: SignMode::Plain,
                filter: None,
            };
            let mut all = HashMap::new();
            let mut offset = 0;
            loop {
                let page = f.session.register_page(&base, offset, 500).unwrap();
                for r in &page.rows {
                    all.insert(r.transaction.id, r.balance);
                }
                offset += 500;
                if offset >= page.total { break; }
            }
            for filter in [
                RegisterFilter { terms: vec![kuducash_domain::search::SearchTerm::word("marked")], ..RegisterFilter::default() },
                RegisterFilter { status: Some(RowStatus::Cleared), ..RegisterFilter::default() },
            ] {
                let q = RegisterQuery { filter: Some(filter), ..base.clone() };
                let mut offset = 0;
                loop {
                    let page = f.session.register_page(&q, offset, 500).unwrap();
                    for r in &page.rows {
                        prop_assert_eq!(r.balance, all[&r.transaction.id]);
                    }
                    offset += 500;
                    if offset >= page.matched { break; }
                }
            }
        }
    }
}

mod statement_matching {
    use std::collections::HashSet;

    use jiff::Timestamp;
    use jiff::civil::date;
    use kuducash_app::statement::{
        ExistingSplit, ImportCandidate, LineId, MATCH_WINDOW_DAYS, MatchStatus, match_lines,
    };
    use kuducash_domain::ids::{SplitId, TransactionId};
    use proptest::prelude::*;
    use rust_decimal::Decimal;
    use uuid::Uuid;

    const TEXTS: [&str; 4] = ["Shop", "Bakery", "Rent", "x"];

    fn amount(i: usize) -> Decimal {
        [
            Decimal::new(-500, 2),
            Decimal::new(-1000, 2),
            Decimal::new(500, 2),
        ][i]
    }

    fn day(offset: i8) -> jiff::civil::Date {
        date(2026, 11, 10).saturating_add(jiff::Span::new().days(i64::from(offset)))
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 128, ..ProptestConfig::default() })]

        /// FEAT-IMPORT-BANK-AC17: an existing split is proposed for at most one line, and
        /// every proposal has the line's amount and lies within the window.
        #[test]
        fn match_is_one_to_one(
            lines in proptest::collection::vec((0..3_usize, -12..12_i8, 0..4_usize), 0..12),
            splits in proptest::collection::vec((0..3_usize, -12..12_i8, 0..4_usize, any::<bool>()), 0..12),
        ) {
            let candidates: Vec<ImportCandidate> = lines
                .iter()
                .enumerate()
                .map(|(i, (a, d, t))| ImportCandidate {
                    id: LineId(u32::try_from(i).unwrap()),
                    date: Some(day(*d)),
                    amount: Some(amount(*a)),
                    description: TEXTS[*t].into(),
                    payment_text: String::new(),
                    number: None,
                    bank_ref: None,
                    notes: None,
                    problem: None,
                })
                .collect();
            let existing: Vec<ExistingSplit> = splits
                .iter()
                .enumerate()
                .map(|(i, (a, d, t, voided))| ExistingSplit {
                    split: SplitId::from_uuid(Uuid::from_u128(i as u128 + 1)),
                    txn: TransactionId::from_uuid(Uuid::from_u128(1000 + i as u128)),
                    post_date: day(*d),
                    entered_at: Timestamp::from_second(i as i64).unwrap(),
                    amount: amount(*a),
                    description: TEXTS[*t].into(),
                    number: None,
                    bank_ref: None,
                    voided: *voided,
                    reconciled: false,
                })
                .collect();
            let matches = match_lines(&candidates, &HashSet::new(), &existing, &HashSet::new(), None);
            prop_assert_eq!(matches.len(), candidates.len());
            let mut seen = HashSet::new();
            for (line, m) in candidates.iter().zip(&matches) {
                prop_assert_eq!(m.status == MatchStatus::Match, m.proposed.is_some());
                if let Some(id) = m.proposed {
                    prop_assert!(seen.insert(id), "split proposed twice");
                    let s = existing.iter().find(|s| s.split == id).unwrap();
                    prop_assert_eq!(Some(s.amount), line.amount);
                    prop_assert!(!s.voided);
                    prop_assert!((line.date.unwrap() - s.post_date).get_days().abs() <= MATCH_WINDOW_DAYS);
                }
            }
        }
    }
}

mod bank_import_undo {
    use super::common::statements::*;
    use super::common::*;
    use kuducash_app::Origin;
    use kuducash_app::ports::BookStore;
    use kuducash_app::statement::{CommitOutcome, LineFilter, LineStatus, MatchChoice};
    use kuducash_domain::transaction::{ReconcileState, Transaction};
    use proptest::prelude::*;
    use rust_decimal::Decimal;

    fn snapshot(f: &Fixture) -> (Vec<Transaction>, Vec<kuducash_domain::account::Account>) {
        let ids = BookStore::read(f.book(), |r| {
            r.transactions_with_splits_in(&[f.checking, f.groceries, f.salary])
        })
        .unwrap();
        let mut txns = BookStore::read(f.book(), |r| r.transactions(&ids)).unwrap();
        txns.sort_by_key(|t| t.id);
        let mut accounts = BookStore::read(f.book(), |r| r.accounts()).unwrap();
        accounts.sort_by_key(|a| a.id);
        (txns, accounts)
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

        /// FEAT-IMPORT-BANK-AC23: importing and then undoing leaves every transaction and
        /// account as it was, and the book balanced in between.
        #[test]
        fn bank_import_undo_restores_the_book(
            existing in proptest::collection::vec((1..6_i64, 1..6_u8, 0..3_u8), 0..6),
            lines in proptest::collection::vec((1..6_i64, 1..6_u8, any::<bool>()), 1..8),
            choices in proptest::collection::vec(0..3_u8, 8),
        ) {
            let raw_lines: Vec<_> = lines
                .iter()
                .enumerate()
                .map(|(i, (cents, day, with_ref))| {
                    line(
                        d(2026, 11, *day as i8),
                        Decimal::new(-*cents, 0),
                        "Shop",
                        with_ref.then(|| format!("R{i}")).as_deref(),
                    )
                })
                .collect();
            let s = setup(file(vec![statement(Some("ACC"), Some("EUR"), None, raw_lines)]));
            for (cents, day, state) in &existing {
                let mut dr = draft(
                    s.f.eur,
                    d(2026, 11, *day as i8),
                    "Shop",
                    &[
                        (s.f.checking, Decimal::new(-*cents, 0), Decimal::new(-*cents, 0)),
                        (s.f.groceries, Decimal::new(*cents, 0), Decimal::new(*cents, 0)),
                    ],
                );
                dr.splits[0].reconcile = match state {
                    0 => ReconcileState::NotReconciled,
                    1 => ReconcileState::Cleared,
                    _ => ReconcileState::Reconciled { on: d(2026, 10, 31) },
                };
                s.f.session.create_transaction(Origin::Desktop, dr).unwrap();
            }
            s.review(s.f.checking);
            let page = s.rows(LineFilter::All);
            let all_ids: Vec<u32> = page.rows.iter().map(|r| r.id.0).collect();
            for (n, row) in page.rows.iter().enumerate() {
                if row.status == LineStatus::Match {
                    let choice = [
                        MatchChoice::KeepMine,
                        MatchChoice::UseBank,
                        MatchChoice::NotAMatch,
                    ][usize::from(choices[n])];
                    // A reconciled match refuses "Use the bank's"; that is fine here.
                    let _ = s.sources.set_choice(OWNER, &s.id, &s.f.session, row.id, choice, None);
                }
            }
            s.set_category(&all_ids, Some(s.f.groceries));
            let before = snapshot(&s.f);
            match s.sources.commit(OWNER, &s.id, &s.f.session) {
                Ok(CommitOutcome::Done { .. }) => {
                    let (txns, _) = snapshot(&s.f);
                    for t in &txns {
                        let sum: Decimal = t.splits.iter().map(|x| x.value).sum();
                        prop_assert_eq!(sum, Decimal::ZERO);
                    }
                    s.f.session.undo(Origin::Desktop).unwrap();
                    prop_assert_eq!(snapshot(&s.f), before);
                }
                Ok(other) => prop_assert!(false, "unexpected {other:?}"),
                // Nothing ready (every line was skipped or refused): nothing to undo.
                Err(e) => prop_assert_eq!(e.code(), "import.nothing_ready"),
            }
        }
    }
}
