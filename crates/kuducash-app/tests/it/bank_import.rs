use crate::common;

use common::statements::*;
use common::*;
use kuducash_app::history::HistoryKind;
use kuducash_app::ports::BookStore;
use kuducash_app::session::BookSession;
use kuducash_app::statement::{
    CommitOutcome, LineFilter, LineId, LineStatus, MatchChoice, RawLine,
};
use kuducash_app::{AppError, Origin};
use kuducash_domain::ids::{AccountId, SplitId, TransactionId};
use kuducash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal_macros::dec;

fn all_transactions(f: &Fixture) -> Vec<Transaction> {
    let ids = BookStore::read(f.book(), |r| {
        r.transactions_with_splits_in(&[f.checking, f.groceries, f.salary])
    })
    .unwrap();
    BookStore::read(f.book(), |r| r.transactions(&ids)).unwrap()
}

fn find(f: &Fixture, id: TransactionId) -> Transaction {
    BookStore::read(f.book(), |r| r.transaction(id))
        .unwrap()
        .unwrap()
}

fn account(f: &Fixture, id: AccountId) -> kuducash_domain::account::Account {
    BookStore::read(f.book(), |r| r.accounts_by_id(&[id]))
        .unwrap()
        .remove(0)
}

fn checking_split(t: &Transaction, f: &Fixture) -> kuducash_domain::transaction::Split {
    t.splits
        .iter()
        .find(|s| s.account == f.checking)
        .unwrap()
        .clone()
}

impl Setup {
    fn commit(&self) -> CommitOutcome {
        self.sources
            .commit(OWNER, &self.id, &self.f.session)
            .unwrap()
    }
}

fn done(out: CommitOutcome) -> (u64, u64, u64) {
    match out {
        CommitOutcome::Done {
            added,
            matched,
            left,
            ..
        } => (added, matched, left),
        other => panic!("{other:?}"),
    }
}

fn five(ref_prefix: &str) -> Vec<kuducash_app::statement::RawLine> {
    (1..=5)
        .map(|n| {
            line(
                d(2026, 11, n),
                rust_decimal::Decimal::new(-(100 * i64::from(n)), 2),
                &format!("Shop {n}"),
                Some(&format!("{ref_prefix}-{n}")),
            )
        })
        .collect()
}

fn one_statement(
    lines: Vec<kuducash_app::statement::RawLine>,
) -> kuducash_app::statement::RawStatementFile {
    file(vec![statement(
        Some("DE89 3704 0044 0532 0130 00"),
        Some("EUR"),
        None,
        lines,
    )])
}

#[test]
fn feat_import_bank_ac13_partial_import() {
    let s = setup(one_statement(five("F")));
    s.review(s.f.checking);
    s.set_category(&[0, 1, 2], Some(s.f.groceries));
    let (added, matched, left) = done(s.commit());
    assert_eq!((added, matched, left), (3, 0, 2));
    let all = all_transactions(&s.f);
    assert_eq!(all.len(), 3);
    for t in &all {
        let mine = checking_split(t, &s.f);
        assert_eq!(mine.reconcile, ReconcileState::Cleared);
        assert!(mine.bank_ref.as_deref().unwrap().starts_with("F-"));
        let other = t
            .splits
            .iter()
            .find(|x| x.account == s.f.groceries)
            .unwrap();
        assert_eq!(other.amount, -mine.amount);
        assert!(other.bank_ref.is_none() && other.memo.is_empty());
    }
    // The other two are still New and can go in later.
    assert_eq!(s.status_of(3), LineStatus::New);
    assert_eq!(s.status_of(0), LineStatus::AlreadyImported);
    assert_eq!(s.rows(LineFilter::NeedsCategory).total, 2);
    s.set_category(&[3, 4], Some(s.f.groceries));
    assert_eq!(done(s.commit()), (2, 0, 0));
    assert_eq!(all_transactions(&s.f).len(), 5);
}

#[test]
fn feat_import_bank_ac14_same_file_again() {
    let mut s = setup(one_statement(five("F")));
    s.review(s.f.checking);
    s.set_category(&[0, 1, 2, 3, 4], Some(s.f.groceries));
    done(s.commit());
    // The file is read again as a fresh review.
    s.reopen_with(one_statement(five("F")));
    let summary = s.review(s.f.checking);
    assert_eq!(
        (summary.already_imported, summary.new, summary.ready),
        (5, 0, 0)
    );
    // An overlapping statement: lines 4 and 5 are known, 6 is new.
    let mut overlap = five("F")[3..].to_vec();
    overlap.push(line(d(2026, 11, 6), dec!(-6.00), "Shop 6", Some("F-6")));
    s.reopen_with(one_statement(overlap));
    let summary = s.review(s.f.checking);
    assert_eq!((summary.already_imported, summary.new), (2, 1));
}

#[test]
fn feat_import_bank_ac18_keep_mine() {
    let s = setup(one_statement(vec![line(
        d(2026, 11, 3),
        dec!(-42.50),
        "REWE SAGT DANKE 4711",
        Some("R1"),
    )]));
    let existing = spend(&s.f, d(2026, 11, 5), "REWE Markt", dec!(-42.50));
    let before_count = all_transactions(&s.f).len();
    s.review(s.f.checking);
    assert_eq!(done(s.commit()), (0, 1, 0));
    let after = find(&s.f, existing.id);
    assert_eq!(after.description, existing.description);
    assert_eq!(after.post_date, existing.post_date);
    let split = checking_split(&after, &s.f);
    assert_eq!(split.bank_ref.as_deref(), Some("R1"));
    assert_eq!(split.reconcile, ReconcileState::Cleared);
    assert_eq!(split.amount, dec!(-42.50));
    assert_eq!(all_transactions(&s.f).len(), before_count);
}

/// Imports `l` with Use the bank's over a split REWE transaction whose Checking memo is
/// "card"; returns the transaction before and after.
fn use_the_banks(l: RawLine, notes: Option<&str>) -> (Transaction, Transaction, Fixture) {
    let s = setup(one_statement(vec![l]));
    let mut dr = draft(
        s.f.eur,
        d(2026, 11, 5),
        "REWE Markt",
        &[
            (s.f.checking, dec!(-42.50), dec!(-42.50)),
            (s.f.groceries, dec!(30.00), dec!(30.00)),
            (s.f.salary, dec!(12.50), dec!(12.50)),
        ],
    );
    dr.splits[0].memo = "card".into();
    dr.notes = notes.map(str::to_owned);
    let existing =
        s.f.session
            .create_transaction(Origin::Desktop, dr)
            .unwrap()
            .value;
    s.review(s.f.checking);
    s.sources
        .set_choice(
            OWNER,
            &s.id,
            &s.f.session,
            LineId(0),
            MatchChoice::UseBank,
            None,
        )
        .unwrap();
    assert_eq!(done(s.commit()), (0, 1, 0));
    let after = find(&s.f, existing.id);
    (existing, after, s.f)
}

#[test]
fn feat_import_bank_ac32_use_the_banks_sets_notes_and_keeps_memos() {
    let mut l = line(d(2026, 11, 3), dec!(-42.50), "REWE Markt GmbH", Some("R1"));
    l.payment_text = "REWE SAGT DANKE 4711".into();
    l.number = Some("1043".into());
    let (existing, after, f) = use_the_banks(l, Some("old"));
    assert_eq!(after.post_date, d(2026, 11, 3));
    assert_eq!(after.description, "REWE Markt GmbH");
    assert_eq!(after.number.as_deref(), Some("1043"));
    assert_eq!(after.notes.as_deref(), Some("REWE SAGT DANKE 4711"));
    let mine = checking_split(&after, &f);
    assert_eq!(mine.memo, "card");
    for other in after.splits.iter().filter(|x| x.account != f.checking) {
        let was = existing.splits.iter().find(|x| x.id == other.id).unwrap();
        assert_eq!(other, was);
    }
}

#[test]
fn use_the_banks_without_notes_keeps_the_existing_notes() {
    let l = line(d(2026, 11, 3), dec!(-42.50), "REWE Markt GmbH", Some("R1"));
    let (_, after, f) = use_the_banks(l, Some("Mum's birthday"));
    assert_eq!(after.description, "REWE Markt GmbH");
    assert_eq!(after.notes.as_deref(), Some("Mum's birthday"));
    assert_eq!(checking_split(&after, &f).memo, "card");
}

#[test]
fn feat_import_bank_ac33_new_line_notes_are_the_payment_text() {
    let mut l = line(d(2026, 11, 3), dec!(-42.50), "REWE Markt GmbH", Some("R1"));
    l.payment_text = "REWE SAGT DANKE 4711".into();
    let s = setup(one_statement(vec![l]));
    s.review(s.f.checking);
    s.set_category(&[0], Some(s.f.groceries));
    assert_eq!(done(s.commit()), (1, 0, 0));
    let all = all_transactions(&s.f);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].notes.as_deref(), Some("REWE SAGT DANKE 4711"));
    assert!(all[0].splits.iter().all(|x| x.memo.is_empty()));
}

#[test]
fn feat_import_bank_ac20_reconciled_stays_reconciled() {
    let s = setup(one_statement(vec![line(
        d(2026, 11, 3),
        dec!(-42.50),
        "REWE",
        Some("R1"),
    )]));
    let mut dr = draft(
        s.f.eur,
        d(2026, 11, 3),
        "REWE Markt",
        &[
            (s.f.checking, dec!(-42.50), dec!(-42.50)),
            (s.f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    dr.splits[0].reconcile = ReconcileState::Reconciled {
        on: d(2026, 10, 31),
    };
    let existing =
        s.f.session
            .create_transaction(Origin::Desktop, dr)
            .unwrap()
            .value;
    s.review(s.f.checking);
    assert_eq!(done(s.commit()), (0, 1, 0));
    let split = checking_split(&find(&s.f, existing.id), &s.f);
    assert_eq!(
        split.reconcile,
        ReconcileState::Reconciled {
            on: d(2026, 10, 31)
        }
    );
    assert_eq!(split.bank_ref.as_deref(), Some("R1"));
}

#[test]
fn feat_import_bank_ac21_not_a_match_creates_a_new_one() {
    let s = setup(one_statement(vec![line(
        d(2026, 11, 3),
        dec!(-42.50),
        "REWE",
        Some("R1"),
    )]));
    let existing = spend(&s.f, d(2026, 11, 3), "REWE Markt", dec!(-42.50));
    s.review(s.f.checking);
    s.sources
        .set_choice(
            OWNER,
            &s.id,
            &s.f.session,
            LineId(0),
            MatchChoice::NotAMatch,
            None,
        )
        .unwrap();
    s.set_category(&[0], Some(s.f.groceries));
    assert_eq!(done(s.commit()), (1, 0, 0));
    assert_eq!(all_transactions(&s.f).len(), 2);
    assert!(
        checking_split(&find(&s.f, existing.id), &s.f)
            .bank_ref
            .is_none()
    );
}

#[test]
fn feat_import_bank_ac22_transfer_keep_mine() {
    let s = setup(one_statement(vec![line(
        d(2026, 11, 5),
        dec!(500.00),
        "Transfer from Checking",
        Some("S1"),
    )]));
    let savings = create_account(
        &s.f,
        "Savings",
        kuducash_domain::account::AccountClass::Asset,
        kuducash_domain::account::AccountKind::Bank,
        None,
    );
    let t =
        s.f.session
            .create_transaction(
                Origin::Desktop,
                draft(
                    s.f.eur,
                    d(2026, 11, 3),
                    "To savings",
                    &[
                        (s.f.checking, dec!(-500.00), dec!(-500.00)),
                        (savings, dec!(500.00), dec!(500.00)),
                    ],
                ),
            )
            .unwrap()
            .value;
    s.review(savings);
    assert_eq!(done(s.commit()), (0, 1, 0));
    let after = find(&s.f, t.id);
    assert_eq!(
        after
            .splits
            .iter()
            .find(|x| x.account == savings)
            .unwrap()
            .bank_ref
            .as_deref(),
        Some("S1")
    );
    assert!(checking_split(&after, &s.f).bank_ref.is_none());
    assert_eq!(all_transactions(&s.f).len(), 1);
}

#[test]
fn feat_import_bank_ac23_one_history_entry_one_undo() {
    let lines: Vec<_> = (0..205_i64)
        .map(|n| {
            let day = i8::try_from(n % 28).unwrap() + 1;
            line(
                d(2026, 10, day),
                rust_decimal::Decimal::new(-(100 + n), 2),
                &format!("Shop {n}"),
                Some(&format!("R-{n}")),
            )
        })
        .collect();
    let s = setup(one_statement(lines.clone()));
    // 25 of them exist already, to be matched.
    let mut existing = Vec::new();
    for l in &lines[180..] {
        existing.push(spend(&s.f, l.date.unwrap(), &l.name, l.amount.unwrap()));
    }
    let before_txns = all_transactions(&s.f);
    let before_account = account(&s.f, s.f.checking);
    let summary = s.review(s.f.checking);
    assert_eq!((summary.new, summary.matches), (180, 25));
    let all: Vec<u32> = (0..205).collect();
    s.set_category(&all, Some(s.f.groceries));
    let entries_before = s.f.history_count();
    let (added, matched, _) = done(s.commit());
    assert_eq!((added, matched), (180, 25));
    assert_eq!(s.f.history_count(), entries_before + 1);
    let entry = s.f.entry(s.f.history_count());
    assert_eq!(entry.kind, HistoryKind::Command);
    assert_eq!(entry.command, "import_bank_file");
    assert_eq!(entry.origin, Origin::Import("ofx".into()));
    assert_eq!(entry.summary.key, "history.import_bank_file");
    assert_eq!(entry.summary.params["count"], "180");
    assert_eq!(entry.summary.params["matched"], "25");
    assert_eq!(entry.summary.params["account"], "Checking");
    assert_eq!(all_transactions(&s.f).len(), 205);
    assert_eq!(
        account(&s.f, s.f.checking).statement_ref.as_deref(),
        Some("DE89 3704 0044 0532 0130 00")
    );

    s.f.session.undo(Origin::Desktop).unwrap();
    let mut now = all_transactions(&s.f);
    let mut was = before_txns;
    now.sort_by_key(|t| t.id);
    was.sort_by_key(|t| t.id);
    assert_eq!(now, was, "undo restores every matched transaction exactly");
    assert_eq!(account(&s.f, s.f.checking), before_account);
    let _ = existing;
}

#[test]
fn feat_import_bank_ac24_changed_while_reviewing() {
    let s = setup(one_statement(vec![
        line(d(2026, 11, 3), dec!(-42.50), "REWE", Some("R1")),
        line(d(2026, 11, 4), dec!(-7.00), "Bakery", Some("R2")),
    ]));
    let existing = spend(&s.f, d(2026, 11, 3), "REWE Markt", dec!(-42.50));
    s.review(s.f.checking);
    s.set_category(&[1], Some(s.f.groceries));
    assert_eq!(s.status_of(0), LineStatus::Match);
    // Another tab deletes the matched transaction.
    s.f.session
        .delete_transaction(Origin::Web, existing.id)
        .unwrap();
    let before = all_transactions(&s.f).len();
    match s.commit() {
        CommitOutcome::Changed(summary) => {
            assert_eq!((summary.new, summary.matches), (2, 0));
            assert_eq!(summary.ready, 1, "the category of line 1 is kept");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(all_transactions(&s.f).len(), before, "nothing was written");
    assert_eq!(s.status_of(0), LineStatus::New);
    // Edited instead of deleted: also refused.
    let s2 = setup(one_statement(vec![line(
        d(2026, 11, 3),
        dec!(-42.50),
        "REWE",
        Some("R1"),
    )]));
    let existing = spend(&s2.f, d(2026, 11, 3), "REWE Markt", dec!(-42.50));
    s2.review(s2.f.checking);
    let mut edited = draft(
        s2.f.eur,
        d(2026, 11, 3),
        "REWE Markt edited",
        &[
            (s2.f.checking, dec!(-42.50), dec!(-42.50)),
            (s2.f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    for (dr, old) in edited.splits.iter_mut().zip(&existing.splits) {
        dr.id = Some(old.id);
    }
    s2.f.session
        .update_transaction(Origin::Web, existing.id, edited)
        .unwrap();
    assert!(matches!(s2.commit(), CommitOutcome::Changed(_)));
}

/// Changes the Checking amount of `t` (and its other side) in another window.
fn change_amount(f: &Fixture, t: &Transaction, amount: rust_decimal::Decimal) {
    let mut edited = draft(
        f.eur,
        t.post_date,
        &t.description,
        &[
            (f.checking, amount, amount),
            (f.groceries, -amount, -amount),
        ],
    );
    for (dr, old) in edited.splits.iter_mut().zip(&t.splits) {
        dr.id = Some(old.id);
    }
    f.session
        .update_transaction(Origin::Web, t.id, edited)
        .unwrap();
}

#[test]
fn feat_import_bank_ac24_a_choice_after_the_change_still_refuses_the_import() {
    let s = setup(one_statement(vec![line(
        d(2026, 11, 3),
        dec!(-42.50),
        "REWE",
        Some("R1"),
    )]));
    let existing = spend(&s.f, d(2026, 11, 3), "REWE Markt", dec!(-42.50));
    s.review(s.f.checking);
    // Another window changes the amount; then the user confirms Keep mine.
    change_amount(&s.f, &existing, dec!(-99.00));
    s.sources
        .set_choice(
            OWNER,
            &s.id,
            &s.f.session,
            LineId(0),
            MatchChoice::KeepMine,
            None,
        )
        .unwrap();
    assert!(matches!(s.commit(), CommitOutcome::Changed(_)));
    assert_eq!(
        checking_split(&find(&s.f, existing.id), &s.f).bank_ref,
        None
    );
    assert_eq!(s.status_of(0), LineStatus::New);
}

#[test]
fn feat_import_bank_ac24_picking_a_changed_match_matches_again() {
    let s = setup(one_statement(vec![line(
        d(2026, 11, 3),
        dec!(-5.00),
        "Shop",
        Some("R1"),
    )]));
    let near = spend(&s.f, d(2026, 11, 3), "Shop", dec!(-5.00));
    let far = spend(&s.f, d(2026, 11, 6), "Shop", dec!(-5.00));
    s.review(s.f.checking);
    // Another window voids the other possible match; then the user picks it.
    s.f.session
        .void_transaction(Origin::Web, far.id, "wrong")
        .unwrap();
    let far_split = checking_split(&far, &s.f).id;
    s.sources
        .set_choice(
            OWNER,
            &s.id,
            &s.f.session,
            LineId(0),
            MatchChoice::KeepMine,
            Some(far_split),
        )
        .unwrap();
    // It is no longer a candidate, so the line keeps its proposal.
    assert_eq!(done(s.commit()), (0, 1, 0));
    assert_eq!(
        checking_split(&find(&s.f, near.id), &s.f)
            .bank_ref
            .as_deref(),
        Some("R1")
    );
    assert_eq!(checking_split(&find(&s.f, far.id), &s.f).bank_ref, None);
}

#[test]
fn a_reference_that_appeared_meanwhile_refuses_the_import() {
    let s = setup(one_statement(vec![line(
        d(2026, 11, 3),
        dec!(-5.00),
        "Shop",
        Some("R1"),
    )]));
    s.review(s.f.checking);
    s.set_category(&[0], Some(s.f.groceries));
    // Another import brought the same reference in.
    let other = spend(&s.f, d(2026, 11, 1), "Old", dec!(-9.00));
    let mut t = other.clone();
    t.splits
        .iter_mut()
        .find(|x| x.account == s.f.checking)
        .unwrap()
        .bank_ref = Some("R1".into());
    s.f.session
        .store()
        .write(|w| w.replace_transaction(&t))
        .unwrap();
    match s.commit() {
        CommitOutcome::Changed(summary) => assert_eq!(summary.already_imported, 1),
        other => panic!("{other:?}"),
    }
}

#[test]
fn nothing_ready_is_refused() {
    let s = setup(one_statement(five("F")));
    s.review(s.f.checking);
    let err = s.sources.commit(OWNER, &s.id, &s.f.session).unwrap_err();
    assert_eq!(err.code(), "import.nothing_ready");
}

#[test]
fn match_changes_only_the_matched_split() {
    // A transfer between two lines of one account: both splits are in Checking.
    let s = setup(one_statement(vec![line(
        d(2026, 11, 3),
        dec!(-10.00),
        "Move",
        Some("M1"),
    )]));
    let t =
        s.f.session
            .create_transaction(
                Origin::Desktop,
                draft(
                    s.f.eur,
                    d(2026, 11, 3),
                    "Move",
                    &[
                        (s.f.checking, dec!(-10.00), dec!(-10.00)),
                        (s.f.checking, dec!(10.00), dec!(10.00)),
                    ],
                ),
            )
            .unwrap()
            .value;
    s.review(s.f.checking);
    s.sources
        .set_choice(
            OWNER,
            &s.id,
            &s.f.session,
            LineId(0),
            MatchChoice::UseBank,
            None,
        )
        .unwrap();
    done(s.commit());
    let after = find(&s.f, t.id);
    let refs: Vec<_> = after.splits.iter().map(|x| x.bank_ref.clone()).collect();
    assert_eq!(refs, [Some("M1".to_owned()), None]);
    assert_eq!(after.splits[1].reconcile, t.splits[1].reconcile);
}

#[test]
fn statement_ref_is_stored_and_replaced() {
    let s = setup(one_statement(five("F")));
    let mut a = account(&s.f, s.f.checking);
    a.statement_ref = Some("OLD".into());
    s.f.session.update_account(Origin::Desktop, a).unwrap();
    s.review(s.f.checking);
    s.set_category(&[0], Some(s.f.groceries));
    done(s.commit());
    assert_eq!(
        account(&s.f, s.f.checking).statement_ref.as_deref(),
        Some("DE89 3704 0044 0532 0130 00")
    );
}

#[allow(dead_code)]
fn _types(_: &BookSession<kuducash_storage_sqlite::Book>, _: SplitId, _: AppError) {}
