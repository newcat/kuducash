use crate::common;

use std::path::PathBuf;
use std::sync::Arc;

use common::statements::*;
use common::*;
use jiff::civil::date;
use kuducash_app::AppError;
use kuducash_app::Origin;
use kuducash_app::ports::BookStore;
use kuducash_app::session::BookSession;
use kuducash_app::statement::{
    LineFilter, LineId, LineProblem, LineStatus, MatchChoice, OpenOutcome, OpenRequest, RawLine,
    StatementSources, StatementTexts,
};
use kuducash_domain::account::{AccountClass, AccountKind};
use kuducash_domain::ids::SplitId;
use kuducash_domain::transaction::ReconcileState;
use kuducash_storage_sqlite::Book;
use rust_decimal_macros::dec;

#[test]
fn feat_import_bank_ac9_wrong_currency() {
    let s = setup(file(vec![statement(None, Some("USD"), None, five_lines())]));
    let out = s.open(s.f.checking);
    assert!(
        matches!(&out, OpenOutcome::WrongCurrency { statement, account } if statement == "USD" && account == "EUR"),
        "{out:?}"
    );
}

#[test]
fn feat_import_bank_ac10_choose_one_statement() {
    let first = statement(Some("A"), Some("EUR"), None, five_lines()[..2].to_vec());
    let second = statement(Some("B"), Some("EUR"), None, five_lines()[..4].to_vec());
    let s = setup(file(vec![first, second]));
    match s.open(s.f.checking) {
        OpenOutcome::ChooseStatement(list) => {
            assert_eq!(list.len(), 2);
            assert_eq!(list[1].index, 1);
            assert_eq!(list[1].lines, 4);
            assert_eq!(list[0].account_ref.as_deref(), Some("A"));
        }
        other => panic!("{other:?}"),
    }
    let out = s.open_with(OpenRequest {
        account: s.f.checking,
        statement: Some(1),
        keep_account: false,
        csv: None,
    });
    match out {
        OpenOutcome::Review { summary, .. } => assert_eq!(summary.lines, 4),
        other => panic!("{other:?}"),
    }
}

#[test]
fn feat_import_bank_ac11_remembered_account() {
    let s = setup(file(vec![statement(
        Some("DE89370400440532013000"),
        Some("EUR"),
        None,
        five_lines(),
    )]));
    let savings = create_account(
        &s.f,
        "Savings",
        AccountClass::Asset,
        AccountKind::Bank,
        None,
    );
    let checking = s.f.checking;
    // Checking remembers the number.
    let mut account = BookStore::read(s.f.session.store(), |r| r.accounts_by_id(&[checking]))
        .unwrap()
        .remove(0);
    account.statement_ref = Some("DE89370400440532013000".into());
    s.f.session
        .update_account(Origin::Desktop, account)
        .unwrap();

    match s.open(savings) {
        OpenOutcome::ProposeAccount { account } => assert_eq!(account, checking),
        other => panic!("{other:?}"),
    }
    let out = s.open_with(OpenRequest {
        account: savings,
        statement: None,
        keep_account: true,
        csv: None,
    });
    assert!(matches!(out, OpenOutcome::Review { .. }), "{out:?}");
}

#[test]
fn an_account_that_cannot_take_statements_is_refused() {
    let s = setup(file(vec![statement(None, None, None, five_lines())]));
    for account in [s.f.acme_shares, s.f.food, s.f.groceries] {
        let err = s
            .sources
            .open(
                OWNER,
                &s.id,
                &s.f.session,
                OpenRequest {
                    account,
                    statement: None,
                    keep_account: false,
                    csv: None,
                },
                &StatementTexts::english(),
            )
            .unwrap_err();
        assert_eq!(err.code(), "import.account_not_eligible");
    }
}

#[test]
fn feat_import_bank_ac12_ready_count() {
    let s = setup(file(vec![statement(None, Some("EUR"), None, five_lines())]));
    let summary = s.review(s.f.checking);
    assert_eq!((summary.lines, summary.new, summary.ready), (5, 5, 0));
    let after = s.set_category(&[0, 1, 2], Some(s.f.groceries));
    assert_eq!(after.ready, 3);
    let page = s.rows(LineFilter::All);
    assert_eq!(page.counts.needs_category, 2);
    assert_eq!(page.counts.all, 5);
    let needs = s.rows(LineFilter::NeedsCategory);
    assert_eq!(
        needs.rows.iter().map(|r| r.id).collect::<Vec<_>>(),
        [LineId(3), LineId(4)]
    );
    assert!(page.rows.iter().filter(|r| r.ready).count() == 3);
    // Money in and out cover the ready lines only.
    assert_eq!(after.money_out, dec!(6.00));
    assert_eq!(after.money_in, dec!(0));
}

#[test]
fn a_category_must_be_a_usable_account_in_the_currency() {
    let s = setup(file(vec![statement(None, Some("EUR"), None, five_lines())]));
    s.review(s.f.checking);
    for bad in [s.f.food, s.f.savings_us, s.f.checking] {
        let err = s
            .sources
            .set_category(OWNER, &s.id, &s.f.session, &[LineId(0)], Some(bad))
            .unwrap_err();
        assert!(matches!(err, AppError::InvalidTarget), "{err:?}");
    }
    // Clearing works.
    s.set_category(&[0], Some(s.f.groceries));
    assert_eq!(s.set_category(&[0], None).ready, 0);
}

#[test]
fn feat_import_bank_ac25_closing_check_follows_skips() {
    let lines = vec![
        line(d(2026, 11, 10), dec!(-10.00), "A", Some("1")),
        line(d(2026, 11, 20), dec!(-20.00), "B", Some("2")),
        line(
            d(2026, 12, 5),
            dec!(-99.00),
            "After the closing date",
            Some("3"),
        ),
    ];
    let s = setup(file(vec![statement(
        None,
        Some("EUR"),
        Some((d(2026, 11, 30), dec!(1234.56))),
        lines,
    )]));
    // 1,000.00 in the book on the 1st.
    s.f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                s.f.eur,
                d(2026, 11, 1),
                "Salary",
                &[
                    (s.f.checking, dec!(1000.00), dec!(1000.00)),
                    (s.f.salary, dec!(-1000.00), dec!(-1000.00)),
                ],
            ),
        )
        .unwrap();
    s.review(s.f.checking);
    let summary = s.set_category(&[0, 1, 2], Some(s.f.groceries));
    let closing = summary.closing.unwrap();
    assert_eq!(closing.date, d(2026, 11, 30));
    assert_eq!(closing.statement, dec!(1234.56));
    // 1000 - 10 - 20; the December line is after the date.
    assert_eq!(closing.after_import, dec!(970.00));
    let skipped = s
        .sources
        .set_skipped(OWNER, &s.id, &s.f.session, &[LineId(1)], true)
        .unwrap();
    assert_eq!(skipped.closing.unwrap().after_import, dec!(990.00));
    assert_eq!(skipped.skipped, 1);
}

#[test]
fn card_closing_check_in_plain_sign() {
    let s = setup(file(vec![statement(
        None,
        Some("EUR"),
        Some((d(2026, 11, 30), dec!(-250.00))),
        vec![line(d(2026, 11, 20), dec!(-50.00), "Shop", Some("1"))],
    )]));
    let card = create_account(
        &s.f,
        "Card",
        AccountClass::Liability,
        AccountKind::CreditCard,
        None,
    );
    s.f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                s.f.eur,
                d(2026, 11, 1),
                "Earlier",
                &[
                    (card, dec!(-200.00), dec!(-200.00)),
                    (s.f.groceries, dec!(200.00), dec!(200.00)),
                ],
            ),
        )
        .unwrap();
    s.review(card);
    let closing = s.set_category(&[0], Some(s.f.groceries)).closing.unwrap();
    // Liabilities keep the stored sign (DOM-ACCOUNT rule 17): owing shows negative, for both.
    assert_eq!(closing.statement, dec!(-250.00));
    assert_eq!(closing.after_import, dec!(-250.00));
}

#[test]
fn feat_import_bank_ac27_include_a_duplicate() {
    let lines = vec![
        line(d(2026, 11, 3), dec!(-1.00), "A", Some("SAME")),
        line(d(2026, 11, 4), dec!(-1.00), "B", Some("SAME")),
    ];
    let s = setup(file(vec![statement(None, Some("EUR"), None, lines)]));
    s.review(s.f.checking);
    assert_eq!(s.status_of(1), LineStatus::Skipped);
    let row = s.rows(LineFilter::Skipped).rows.remove(0);
    assert_eq!(row.reason.as_deref(), Some("duplicate:2026-11-03"));
    s.sources
        .set_skipped(OWNER, &s.id, &s.f.session, &[LineId(1)], false)
        .unwrap();
    assert_eq!(s.status_of(1), LineStatus::New);
}

#[test]
fn feat_import_bank_ac20_reconciled_match_refuses_use_bank() {
    let s = setup(file(vec![statement(
        None,
        Some("EUR"),
        None,
        vec![line(d(2026, 11, 3), dec!(-42.50), "REWE", Some("R1"))],
    )]));
    let mut d1 = draft(
        s.f.eur,
        d(2026, 11, 3),
        "REWE Markt",
        &[
            (s.f.checking, dec!(-42.50), dec!(-42.50)),
            (s.f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    d1.splits[0].reconcile = ReconcileState::Reconciled {
        on: d(2026, 11, 30),
    };
    s.f.session.create_transaction(Origin::Desktop, d1).unwrap();
    s.review(s.f.checking);
    let row = s.rows(LineFilter::Matches).rows.remove(0);
    assert!(row.reconciled_match);
    assert_eq!(row.choice, Some(MatchChoice::KeepMine));
    assert!(row.ready);
    let err = s
        .sources
        .set_choice(
            OWNER,
            &s.id,
            &s.f.session,
            LineId(0),
            MatchChoice::UseBank,
            None,
        )
        .unwrap_err();
    assert_eq!(err.code(), "import.use_bank_refused");
}

#[test]
fn a_match_can_become_not_a_match_and_back() {
    let s = setup(file(vec![statement(
        None,
        Some("EUR"),
        None,
        vec![line(d(2026, 11, 3), dec!(-42.50), "REWE", None)],
    )]));
    spend(&s.f, d(2026, 11, 4), "REWE Markt", dec!(-42.50));
    s.review(s.f.checking);
    assert_eq!(s.status_of(0), LineStatus::Match);
    // A category applies to New lines only.
    assert_eq!(s.set_category(&[0], Some(s.f.groceries)).ready, 1);
    assert!(s.rows(LineFilter::All).rows[0].category.is_none());
    let summary = s
        .sources
        .set_choice(
            OWNER,
            &s.id,
            &s.f.session,
            LineId(0),
            MatchChoice::NotAMatch,
            None,
        )
        .unwrap();
    assert_eq!((summary.new, summary.matches, summary.ready), (1, 0, 0));
    s.set_category(&[0], Some(s.f.groceries));
    let back = s
        .sources
        .set_choice(
            OWNER,
            &s.id,
            &s.f.session,
            LineId(0),
            MatchChoice::UseBank,
            None,
        )
        .unwrap();
    assert_eq!((back.new, back.matches, back.ready), (0, 1, 1));
    let details = s
        .sources
        .match_details(OWNER, &s.id, &s.f.session, LineId(0))
        .unwrap();
    assert_eq!(details.options.len(), 1);
    assert_eq!(details.chosen, Some(details.options[0].comparison.split));
}

#[test]
fn all_hides_already_imported() {
    let s = setup(file(vec![statement(None, Some("EUR"), None, five_lines())]));
    let tx = spend(&s.f, d(2026, 11, 1), "Old", dec!(-1.00));
    // Mark one existing split with the first line's reference through a transaction update.
    let mut t = tx.clone();
    t.splits[0].bank_ref = Some("F-1".into());
    s.f.session
        .store()
        .write(|w| w.replace_transaction(&t))
        .unwrap();
    let summary = s.review(s.f.checking);
    assert_eq!(summary.already_imported, 1);
    let all = s.rows(LineFilter::All);
    assert_eq!(all.counts.all, 4);
    assert!(
        all.rows
            .iter()
            .all(|r| r.status != LineStatus::AlreadyImported)
    );
    let imported = s.rows(LineFilter::AlreadyImported);
    assert_eq!(imported.total, 1);
    assert_eq!(imported.counts.already_imported, 1);
}

#[test]
fn own_created_splits_are_not_matched() {
    let two = vec![
        line(d(2026, 11, 3), dec!(-5.00), "Shop", None),
        line(d(2026, 11, 3), dec!(-5.00), "Shop", None),
    ];
    let s = setup(file(vec![statement(None, Some("EUR"), None, two)]));
    s.review(s.f.checking);
    assert_eq!(s.status_of(0), LineStatus::New);
    // Line 0 is imported: its transaction now exists, and its split is the review's own.
    let created = spend(&s.f, d(2026, 11, 3), "Shop", dec!(-5.00));
    let created_split: SplitId = created
        .splits
        .iter()
        .find(|x| x.account == s.f.checking)
        .unwrap()
        .id;
    let summary = s
        .sources
        .record_import(OWNER, &s.id, &s.f.session, &[LineId(0)], &[created_split])
        .unwrap();
    assert_eq!(s.status_of(0), LineStatus::AlreadyImported);
    assert_eq!(
        s.status_of(1),
        LineStatus::New,
        "the line must not match the split its twin just created"
    );
    assert_eq!((summary.new, summary.matches), (1, 0));
}

#[test]
fn re_matching_keeps_categories_skips_and_choices() {
    let s = setup(file(vec![statement(None, Some("EUR"), None, five_lines())]));
    s.review(s.f.checking);
    s.set_category(&[0, 1], Some(s.f.groceries));
    s.sources
        .set_skipped(OWNER, &s.id, &s.f.session, &[LineId(2)], true)
        .unwrap();
    // The book gains a matching split for line 3 meanwhile; re-open keeps the work.
    spend(&s.f, d(2026, 11, 4), "Shop 4", dec!(-4.00));
    let summary = s.sources.rematch(OWNER, &s.id, &s.f.session).unwrap();
    assert_eq!((summary.ready, summary.skipped, summary.matches), (3, 1, 1));
    let cats: Vec<_> = s
        .rows(LineFilter::All)
        .rows
        .iter()
        // "Shop 4" in the book now makes the other shops' lines a suggestion to check.
        .filter(|r| r.category.is_some() && r.suggested.is_none())
        .map(|r| r.id)
        .collect();
    assert_eq!(cats, [LineId(0), LineId(1)]);
}

#[test]
fn the_text_filter_matches_description_and_payment_text() {
    let mut l = line(d(2026, 11, 3), dec!(-1.00), "Bäckerei Müller", None);
    l.payment_text = "Brötchen".into();
    let s = setup(file(vec![statement(
        None,
        Some("EUR"),
        None,
        vec![l, line(d(2026, 11, 4), dec!(-2.00), "Other", None)],
    )]));
    s.review(s.f.checking);
    for text in ["backerei", "BROTCHEN"] {
        let page = s
            .sources
            .lines(OWNER, &s.id, LineFilter::All, text, 0, 50)
            .unwrap();
        assert_eq!(page.total, 1, "{text}");
    }
    let page = s
        .sources
        .lines(OWNER, &s.id, LineFilter::All, "", 1, 1)
        .unwrap();
    assert_eq!((page.total, page.rows.len()), (2, 1));
}

#[test]
fn a_row_carries_the_bank_reference_for_the_line_details() {
    let s = setup(file(vec![statement(
        None,
        Some("EUR"),
        None,
        vec![
            line(d(2026, 11, 3), dec!(-1.00), "With reference", Some("REF-1")),
            line(d(2026, 11, 4), dec!(-2.00), "Without", None),
        ],
    )]));
    s.review(s.f.checking);
    let page = s
        .sources
        .lines(OWNER, &s.id, LineFilter::All, "", 0, 10)
        .unwrap();
    let refs: Vec<_> = page.rows.iter().map(|r| r.bank_ref.as_deref()).collect();
    assert_eq!(refs, [Some("REF-1"), None]);
}

#[test]
fn third_source_is_busy() {
    let s = setup(file(vec![statement(None, None, None, five_lines())]));
    let book = book_id(&s.f);
    s.sources
        .add(OWNER, book, PathBuf::from("/x/2"), "2".into(), false)
        .unwrap();
    let err = s
        .sources
        .add(OWNER, book, PathBuf::from("/x/3"), "3".into(), false)
        .unwrap_err();
    assert_eq!(err.code(), "import.busy");
    // Another owner is not affected.
    s.sources
        .add("window-2", book, PathBuf::from("/x/4"), "4".into(), false)
        .unwrap();
    assert_eq!(s.sources.count(OWNER), (2, 3));
}

#[test]
fn source_of_another_book_is_gone() {
    let s = setup(file(vec![statement(None, None, None, five_lines())]));
    let other = Fixture::new();
    let err = s
        .sources
        .open(
            OWNER,
            &s.id,
            &other.session,
            OpenRequest {
                account: other.checking,
                statement: None,
                keep_account: false,
                csv: None,
            },
            &StatementTexts::english(),
        )
        .unwrap_err();
    // Two fresh books have different ids.
    assert_eq!(err.code(), "import.source_gone");
    // Another owner can't use it either.
    assert_eq!(
        s.sources
            .lines("window-2", &s.id, LineFilter::All, "", 0, 10)
            .unwrap_err()
            .code(),
        "import.source_gone"
    );
}

#[test]
fn owned_file_deleted_on_discard() {
    let f = Fixture::new();
    let sources = StatementSources::new(FakeStatementReader::new(file(vec![statement(
        None,
        None,
        None,
        vec![],
    )])));
    let path = f.dir.path().join("upload.ofx");
    std::fs::write(&path, b"x").unwrap();
    let (id, _) = sources
        .add(OWNER, book_id(&f), path.clone(), "upload.ofx".into(), true)
        .unwrap();
    assert!(path.exists());
    sources.discard(OWNER, &id);
    assert!(!path.exists());
    let kept = f.dir.path().join("kept.ofx");
    std::fs::write(&kept, b"x").unwrap();
    let (id, _) = sources
        .add(OWNER, book_id(&f), kept.clone(), "kept.ofx".into(), false)
        .unwrap();
    sources.discard_owner(OWNER);
    assert!(kept.exists());
    assert_eq!(
        sources.job(OWNER, &id).unwrap_err().code(),
        "import.source_gone"
    );
}

#[allow(dead_code)]
fn _types(_: &BookSession<Book>, _: Arc<()>) {}

#[test]
fn feat_import_bank_ac17_a_line_whose_match_is_picked_elsewhere_gets_its_next_best() {
    let s = setup(file(vec![statement(
        None,
        Some("EUR"),
        None,
        vec![
            line(d(2026, 11, 3), dec!(-9.99), "Shop", None),
            line(d(2026, 11, 6), dec!(-9.99), "Shop", None),
        ],
    )]));
    let near = spend(&s.f, d(2026, 11, 3), "Shop", dec!(-9.99));
    let late = spend(&s.f, d(2026, 11, 6), "Shop", dec!(-9.99));
    let checking = |t: &kuducash_domain::transaction::Transaction| {
        t.splits
            .iter()
            .find(|x| x.account == s.f.checking)
            .unwrap()
            .id
    };
    s.review(s.f.checking);
    let chosen = |line: u32| {
        s.sources
            .match_details(OWNER, &s.id, &s.f.session, LineId(line))
            .unwrap()
            .chosen
    };
    assert_eq!(chosen(0), Some(checking(&near)));
    assert_eq!(chosen(1), Some(checking(&late)));
    // The first line takes the second line's match; the second gets the one left over.
    let summary = s
        .sources
        .set_choice(
            OWNER,
            &s.id,
            &s.f.session,
            LineId(0),
            MatchChoice::KeepMine,
            Some(checking(&late)),
        )
        .unwrap();
    assert_eq!((summary.new, summary.matches), (0, 2));
    assert_eq!(chosen(0), Some(checking(&late)));
    assert_eq!(chosen(1), Some(checking(&near)));
}

#[test]
fn feat_import_bank_ac26_decisions_count_what_leaving_would_lose() {
    let mut lines = five_lines();
    // The fifth line repeats the first one's reference, so it starts out skipped.
    lines[4].bank_ref = Some("F-1".into());
    let s = setup(file(vec![statement(None, Some("EUR"), None, lines)]));
    let start = s.review(s.f.checking);
    assert_eq!((start.skipped, start.decisions), (1, 0));
    s.set_category(&[0, 1], Some(s.f.groceries));
    let skip = |ids: &[u32], skipped: bool| {
        let ids: Vec<LineId> = ids.iter().map(|n| LineId(*n)).collect();
        s.sources
            .set_skipped(OWNER, &s.id, &s.f.session, &ids, skipped)
            .unwrap()
    };
    assert_eq!(skip(&[2], true).decisions, 3);
    // Including the repeated line is a decision too; clearing a category is one as well
    // (FEAT-IMPORT-RULES 4.5: no suggestion comes back), replacing the category.
    assert_eq!(skip(&[4], false).decisions, 4);
    assert_eq!(s.set_category(&[1], None).decisions, 4);
    // After importing the ready line, the cleared line, the skip and the inclusion are
    // still decisions.
    let after = s.sources.commit(OWNER, &s.id, &s.f.session).unwrap();
    match after {
        kuducash_app::statement::CommitOutcome::Done { summary, .. } => {
            assert_eq!(summary.decisions, 3);
        }
        other => panic!("{other:?}"),
    }
}

fn unreadable(problem: LineProblem) -> RawLine {
    let mut l = line(date(2026, 11, 2), dec!(0), "Broken", None);
    l.date = None;
    l.amount = None;
    l.problem = Some(problem);
    l
}

#[test]
fn undated_problem_lines_sort_last() {
    let s = setup(file(vec![statement(
        None,
        Some("EUR"),
        None,
        vec![
            line(date(2026, 11, 3), dec!(-1.00), "B", None),
            unreadable(LineProblem::CsvNoDate),
            line(date(2026, 11, 1), dec!(-2.00), "A", None),
        ],
    )]));
    let summary = s.review(s.f.checking);
    assert_eq!((summary.lines, summary.problems), (3, 1));
    let rows = s.rows(LineFilter::All).rows;
    let dates: Vec<_> = rows.iter().map(|r| r.date).collect();
    assert_eq!(
        dates,
        [Some(date(2026, 11, 1)), Some(date(2026, 11, 3)), None]
    );
    let last = &rows[2];
    assert_eq!(last.status, LineStatus::Problem);
    assert_eq!(last.amount, None);
    assert_eq!(last.reason.as_deref(), Some("import.line.csv_no_date"));
}

#[test]
fn csv_currency_reason_params() {
    let mut l = line(date(2026, 11, 3), dec!(-1.00), "Dollar", None);
    l.problem = Some(LineProblem::CsvCurrency {
        found: "usd".into(),
        currency: "EUR".into(),
    });
    let s = setup(file(vec![statement(None, Some("EUR"), None, vec![l])]));
    s.review(s.f.checking);
    let row = &s.rows(LineFilter::All).rows[0];
    assert_eq!(row.reason.as_deref(), Some("import.line.csv_currency"));
    let mut params = row.reason_params.clone();
    params.sort();
    let expect = |k: &str, v: &str| (k.to_owned(), v.to_owned());
    assert_eq!(
        params,
        [
            expect("account", "Checking"),
            expect("currency", "EUR"),
            expect("found", "USD")
        ]
    );
}
