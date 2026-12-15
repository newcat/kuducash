//! Category suggestions in the statement review (FEAT-IMPORT-RULES 1 to 4), through the
//! sources, against a real book. Bank files are built in the tests; the CSV case reads a
//! file written into the book's temp directory.

use crate::common;

use std::io::Write;
use std::sync::{Arc, Mutex};

use common::statements::*;
use common::*;
use jiff::Span;
use jiff::civil::Date;
use kuducash_app::Origin;
use kuducash_app::history::HistoryKind;
use kuducash_app::ports::BookStore;
use kuducash_app::session::{AccountDraft, CommodityChoice, SplitDraft, TransactionDraft};
use kuducash_app::statement::{
    CommitOutcome, CsvHints, CsvOpen, LineFilter, LineId, LineProblem, LineRow, LineStatus,
    MatchChoice, OpenOutcome, OpenRequest, RawLine, ReviewSummary, StatementFormat,
    StatementSources, StatementTexts,
};
use kuducash_domain::account::{
    AccountClass, AccountKind, AccountName, CsvDateFormat, CsvEncoding, CsvFileSettings, CsvLayout,
    CsvRole, CsvSeparator, DecimalSeparator,
};
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_domain::suggestion::SuggestionLevel::{Check, Confident};
use kuducash_domain::transaction::{ReconcileState, Transaction};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn day(n: i64) -> Date {
    d(2026, 1, 1).checked_add(Span::new().days(n)).unwrap()
}

/// A past transaction of 10.00 from `from` to `to`, `n` days into the year.
fn past(
    f: &Fixture,
    n: i64,
    description: &str,
    notes: Option<&str>,
    from: AccountId,
    to: AccountId,
) -> Transaction {
    let mut draft = draft(
        f.eur,
        day(n),
        description,
        &[
            (from, dec!(-10.00), dec!(-10.00)),
            (to, dec!(10.00), dec!(10.00)),
        ],
    );
    draft.notes = notes.map(str::to_owned);
    f.session
        .create_transaction(Origin::Desktop, draft)
        .unwrap()
        .value
}

/// `count` past transactions "description", Checking to `to`, starting `from_day`.
fn pasts(f: &Fixture, from_day: i64, count: i64, description: &str, to: AccountId) {
    for n in from_day..from_day + count {
        past(f, n, description, None, f.checking, to);
    }
}

fn new_line(n: i64, description: &str, payment_text: &str) -> RawLine {
    let mut l = line(
        d(2026, 11, 5),
        Decimal::new(-(300 + n), 2),
        description,
        Some(&format!("S-{n}")),
    );
    l.payment_text = payment_text.to_owned();
    l
}

/// A review of a statement of lines (description, payment text) for `target`, after
/// `prepare` changed the book.
fn read(lines: &[(&str, &str)], prepare: impl FnOnce(&Fixture)) -> Setup {
    let raw = lines
        .iter()
        .enumerate()
        .map(|(n, (d, p))| new_line(i64::try_from(n).unwrap(), d, p))
        .collect();
    let s = setup(file(vec![statement(None, Some("EUR"), None, raw)]));
    prepare(&s.f);
    s.review(s.f.checking);
    s
}

fn row(s: &Setup, id: u32) -> LineRow {
    [LineFilter::All, LineFilter::AlreadyImported]
        .into_iter()
        .flat_map(|f| s.rows(f).rows)
        .find(|r| r.id == LineId(id))
        .unwrap()
}

fn summary(s: &Setup) -> ReviewSummary {
    s.sources.summary(OWNER, &s.id, &s.f.session).unwrap()
}

fn rematch(s: &Setup) -> ReviewSummary {
    s.sources.rematch(OWNER, &s.id, &s.f.session).unwrap()
}

fn commit(s: &Setup) -> CommitOutcome {
    s.sources.commit(OWNER, &s.id, &s.f.session).unwrap()
}

fn household(f: &Fixture) -> AccountId {
    create_account(
        f,
        "Household",
        AccountClass::Expense,
        AccountKind::Category,
        None,
    )
}

/// The line is suggested `category` at `level`, and is ready exactly when confident.
fn assert_suggested(
    r: &LineRow,
    category: AccountId,
    level: kuducash_domain::suggestion::SuggestionLevel,
) {
    assert_eq!(r.category, Some(category));
    assert_eq!(r.suggested, Some(level));
    assert_eq!(r.ready, level == Confident);
}

fn assert_none(r: &LineRow) {
    assert_eq!((r.category, r.suggested, r.ready), (None, None, false));
}

#[test]
fn feat_import_rules_ac1_twelve_rewe_make_the_line_ready() {
    let s = read(&[("REWE MARKT", "")], |f| {
        pasts(f, 0, 12, "REWE Markt", f.groceries)
    });
    assert_suggested(&row(&s, 0), s.f.groceries, Confident);
    let sum = summary(&s);
    assert_eq!((sum.ready, sum.suggested, sum.to_check), (1, 1, 0));
    assert_eq!(s.rows(LineFilter::All).counts.needs_category, 0);
}

#[test]
fn feat_import_rules_ac2_digits_are_ignored() {
    let s = read(&[("REWE MARKT 0815 BERLIN", "")], |f| {
        pasts(f, 0, 10, "REWE Markt 4711 Berlin", f.groceries)
    });
    assert_suggested(&row(&s, 0), s.f.groceries, Confident);
}

#[test]
fn feat_import_rules_ac3_three_give_check_then_accept_makes_ready() {
    let s = read(&[("REWE Markt", "")], |f| {
        pasts(f, 0, 3, "REWE Markt", f.groceries)
    });
    assert_suggested(&row(&s, 0), s.f.groceries, Check);
    assert_eq!(summary(&s).ready, 0);
    let needs = s.rows(LineFilter::NeedsCategory);
    assert_eq!(
        needs.rows.iter().map(|r| r.id).collect::<Vec<_>>(),
        [LineId(0)]
    );
    assert_eq!(needs.counts.needs_category, 1);

    let after = s
        .sources
        .accept_suggestions(OWNER, &s.id, &s.f.session, &[LineId(0)])
        .unwrap();
    assert_eq!((after.ready, after.suggested, after.to_check), (1, 0, 0));
    let r = row(&s, 0);
    assert_eq!(
        (r.category, r.suggested, r.ready),
        (Some(s.f.groceries), None, true)
    );
    assert_eq!(s.rows(LineFilter::NeedsCategory).total, 0);
}

#[test]
fn feat_import_rules_ac4_berlin_hamburg_and_city_markt_are_to_check() {
    let s = read(&[("REWE Markt Hamburg", "")], |f| {
        pasts(f, 0, 10, "REWE Markt Berlin", f.groceries)
    });
    assert_suggested(&row(&s, 0), s.f.groceries, Check);
    let s = read(&[("REWE Markt", "")], |f| {
        pasts(f, 0, 10, "REWE City", f.groceries)
    });
    assert_suggested(&row(&s, 0), s.f.groceries, Check);
}

#[test]
fn feat_import_rules_ac5_weak_or_distant_give_nothing() {
    let s = read(&[("REWE Markt", "")], |f| {
        pasts(f, 0, 1, "REWE City", f.groceries)
    });
    assert_none(&row(&s, 0));
    let s = read(&[("REEW City", "")], |f| {
        pasts(f, 0, 10, "REWE Markt", f.groceries)
    });
    assert_none(&row(&s, 0));
}

#[test]
fn feat_import_rules_ac6_majority_and_tie() {
    let s = read(&[("dm drogerie", "")], |f| {
        let h = household(f);
        pasts(f, 0, 6, "dm drogerie", f.groceries);
        pasts(f, 6, 4, "dm drogerie", h);
    });
    assert_suggested(&row(&s, 0), s.f.groceries, Check);
    // 5 against 5: the newest neighbour, Household, wins the tie.
    let mut h = None;
    let s = read(&[("dm drogerie", "")], |f| {
        let account = household(f);
        h = Some(account);
        pasts(f, 0, 5, "dm drogerie", f.groceries);
        pasts(f, 5, 5, "dm drogerie", account);
    });
    assert_suggested(&row(&s, 0), h.unwrap(), Check);
}

#[test]
fn feat_import_rules_ac7_recategorise_and_undo() {
    let mut newest = None;
    let s = read(&[("REWE Markt", "")], |f| {
        pasts(f, 0, 11, "REWE Markt", f.groceries);
        newest = Some(past(f, 11, "REWE Markt", None, f.checking, f.groceries));
    });
    assert_suggested(&row(&s, 0), s.f.groceries, Confident);
    let h = household(&s.f);
    let old = newest.unwrap();
    let to = |account: AccountId| TransactionDraft {
        currency: old.currency,
        post_date: old.post_date,
        number: None,
        description: old.description.clone(),
        notes: None,
        splits: old
            .splits
            .iter()
            .map(|sp| SplitDraft {
                id: Some(sp.id),
                account: if sp.account == s.f.groceries {
                    account
                } else {
                    sp.account
                },
                value: sp.value,
                amount: sp.amount,
                memo: String::new(),
                action: None,
                reconcile: ReconcileState::NotReconciled,
            })
            .collect(),
    };
    s.f.session
        .update_transaction(Origin::Desktop, old.id, to(h))
        .unwrap();
    // 9 Groceries and 1 Household among the 10 newest: 9/11.
    let sum = rematch(&s);
    assert_suggested(&row(&s, 0), s.f.groceries, Check);
    assert_eq!((sum.ready, sum.to_check), (0, 1));
    s.f.session.undo(Origin::Desktop).unwrap();
    rematch(&s);
    assert_suggested(&row(&s, 0), s.f.groceries, Confident);
}

#[test]
fn feat_import_rules_ac8_categories_by_target_account() {
    let mut savings = None;
    let s = read(
        &[("REWE Markt", ""), ("Sparplan", ""), ("Depot", "")],
        |f| {
            let card = create_account(
                f,
                "Credit card",
                AccountClass::Liability,
                AccountKind::CreditCard,
                None,
            );
            let sav = create_account(f, "Savings", AccountClass::Asset, AccountKind::Bank, None);
            let broker = create_account(
                f,
                "Brokerage",
                AccountClass::Asset,
                AccountKind::Investment,
                None,
            );
            savings = Some(sav);
            for n in 0..10 {
                past(f, n, "REWE Markt", None, card, f.groceries);
                past(f, n, "Sparplan", None, f.checking, sav);
                past(f, n, "Depot", None, sav, broker);
            }
        },
    );
    assert_suggested(&row(&s, 0), s.f.groceries, Confident);
    assert_suggested(&row(&s, 1), savings.unwrap(), Confident);
    assert_none(&row(&s, 2));

    // Importing into the credit card: the other split is the Checking account.
    let raw = vec![new_line(0, "Kreditkarte", "")];
    let s = setup(file(vec![statement(None, Some("EUR"), None, raw)]));
    let card = create_account(
        &s.f,
        "Credit card",
        AccountClass::Liability,
        AccountKind::CreditCard,
        None,
    );
    for n in 0..10 {
        past(&s.f, n, "Kreditkarte", None, s.f.checking, card);
    }
    s.review(card);
    assert_suggested(&row(&s, 0), s.f.checking, Confident);
}

#[test]
fn feat_import_rules_ac9_split_and_voided_transactions_dont_count() {
    let s = read(&[("REWE Markt", "")], |f| {
        let h = household(f);
        for n in 0..10 {
            f.session
                .create_transaction(
                    Origin::Desktop,
                    draft(
                        f.eur,
                        day(n),
                        "REWE Markt",
                        &[
                            (f.checking, dec!(-10.00), dec!(-10.00)),
                            (f.groceries, dec!(6.00), dec!(6.00)),
                            (h, dec!(4.00), dec!(4.00)),
                        ],
                    ),
                )
                .unwrap();
            let t = past(f, n, "REWE Markt", None, f.checking, f.groceries);
            f.session
                .void_transaction(Origin::Desktop, t.id, "test")
                .unwrap();
        }
    });
    assert_none(&row(&s, 0));
}

#[test]
fn feat_import_rules_ac10_placeholder_or_other_currency_category() {
    let s = read(&[("Amazon", "")], |f| {
        let h = household(f);
        let sh = create_account(
            f,
            "Shopping",
            AccountClass::Expense,
            AccountKind::Category,
            None,
        );
        pasts(f, 0, 8, "Amazon", sh);
        pasts(f, 8, 2, "Amazon", h);
        let mut a = BookStore::read(f.book(), |r| r.accounts_by_id(&[sh]))
            .unwrap()
            .remove(0);
        a.placeholder = true;
        // Straight into the store: an edit would refuse a placeholder with splits.
        f.book().write(|w| w.update_account(&a)).unwrap();
    });
    assert_none(&row(&s, 0));

    // The same when the old category is in another currency.
    let s = read(&[("Amazon", "")], |f| {
        let h = household(f);
        let usd = f
            .session
            .create_account(
                Origin::Desktop,
                AccountDraft {
                    name: AccountName::parse("Shopping").unwrap(),
                    class: AccountClass::Expense,
                    kind: Some(AccountKind::Category),
                    commodity: CommodityChoice::Existing(f.usd),
                    parent: None,
                    placeholder: false,
                    hidden: false,
                    code: None,
                    description: None,
                    notes: None,
                    statement_ref: None,
                },
            )
            .unwrap()
            .value
            .id;
        for n in 0..8 {
            f.session
                .create_transaction(
                    Origin::Desktop,
                    draft(
                        f.eur,
                        day(n),
                        "Amazon",
                        &[
                            (f.checking, dec!(-10.00), dec!(-10.00)),
                            (usd, dec!(10.00), dec!(11.00)),
                        ],
                    ),
                )
                .unwrap();
        }
        pasts(f, 8, 2, "Amazon", h);
    });
    assert_none(&row(&s, 0));
}

#[test]
fn feat_import_rules_ac11_user_choices_survive_rematch() {
    let mut h = None;
    let s = read(
        &[
            ("REWE Markt", ""),
            ("Lidl", ""),
            ("dm drogerie", ""),
            ("Aral", ""),
        ],
        |f| {
            h = Some(household(f));
            pasts(f, 0, 12, "REWE Markt", f.groceries);
            pasts(f, 0, 3, "Lidl", f.groceries);
            pasts(f, 0, 3, "dm drogerie", f.groceries);
        },
    );
    let h = h.unwrap();
    assert_suggested(&row(&s, 0), s.f.groceries, Confident);
    assert_suggested(&row(&s, 1), s.f.groceries, Check);
    assert_none(&row(&s, 3));
    // Choosing in the field and Set category... both replace the suggestion.
    s.set_category(&[0], Some(h));
    s.set_category(&[1], Some(h));
    for id in [0, 1] {
        let r = row(&s, id);
        assert_eq!((r.category, r.suggested, r.ready), (Some(h), None, true));
    }
    // Clearing a suggestion leaves the field empty, and stays a decision.
    s.set_category(&[2], None);
    assert_none(&row(&s, 2));

    // The book changes; the matching runs again. Only suggestions are computed again.
    pasts(&s.f, 20, 10, "Aral", h);
    let sum = rematch(&s);
    for id in [0, 1] {
        let r = row(&s, id);
        assert_eq!((r.category, r.suggested), (Some(h), None));
    }
    assert_suggested(&row(&s, 3), h, Confident);
    // The cleared line stays empty: clearing is the user's choice (4.5, 4.8).
    assert_none(&row(&s, 2));
    assert_eq!((sum.suggested, sum.to_check), (1, 0));
}

#[test]
fn feat_import_rules_ac12_counts_and_import_ready_lines_keep_suggestions() {
    let s = read(
        &[
            ("REWE Markt", ""),
            ("rewe markt", ""),
            ("REWE MARKT 1", ""),
            ("Lidl", ""),
            ("LIDL", ""),
            ("Zzzzzz", ""),
        ],
        |f| {
            pasts(f, 0, 12, "REWE Markt", f.groceries);
            pasts(f, 0, 3, "Lidl", f.groceries);
        },
    );
    let sum = summary(&s);
    assert_eq!((sum.suggested, sum.to_check, sum.ready), (5, 2, 3));
    let suggested = s.rows(LineFilter::Suggested);
    assert_eq!((suggested.total, suggested.counts.suggested), (5, 5));
    let needs = s.rows(LineFilter::NeedsCategory);
    assert_eq!(needs.total, 3);
    let before: Vec<_> = [3, 4].map(|id| row(&s, id)).to_vec();

    match commit(&s) {
        CommitOutcome::Done { added, left, .. } => assert_eq!((added, left), (3, 3)),
        other => panic!("{other:?}"),
    }
    let after: Vec<_> = [3, 4].map(|id| row(&s, id)).to_vec();
    assert_eq!(before, after);
    let sum = summary(&s);
    assert_eq!((sum.suggested, sum.to_check, sum.ready), (2, 2, 0));
    assert_eq!(s.rows(LineFilter::Suggested).total, 2);
}

#[test]
fn feat_import_rules_ac12_import_ready_lines_keeps_the_others_suggestions() {
    // Two older Groceries and one newer Household "Lidl": Groceries to check (2/4).
    let mut h = None;
    let s = read(&[("Lidl", ""), ("Lidl", ""), ("Lidl", "")], |f| {
        h = Some(household(f));
        pasts(f, 0, 2, "Lidl", f.groceries);
        pasts(f, 2, 1, "Lidl", h.unwrap());
    });
    let h = h.unwrap();
    let before: Vec<_> = [1, 2].map(|id| row(&s, id)).to_vec();
    for r in &before {
        assert_suggested(r, s.f.groceries, Check);
    }
    s.set_category(&[0], Some(h));
    match commit(&s) {
        CommitOutcome::Done { added, left, .. } => assert_eq!((added, left), (1, 2)),
        other => panic!("{other:?}"),
    }
    // The imported "Lidl" to Household is now the newest neighbour, so computing again
    // would tie 2 against 2 and give Household. The lines left keep what they had.
    let after: Vec<_> = [1, 2].map(|id| row(&s, id)).to_vec();
    assert_eq!(before, after);
    assert_eq!(s.rows(LineFilter::Suggested).total, 2);
    // The positive control: the matching run again does compute it again.
    rematch(&s);
    assert_suggested(&row(&s, 1), h, Check);
}

#[test]
fn feat_import_rules_lines_that_become_new_show_their_suggestion() {
    let raw = vec![
        line(d(2026, 11, 3), dec!(-42.50), "REWE MARKT", Some("A")),
        line(d(2026, 11, 4), dec!(-7.00), "REWE MARKT", Some("B")),
    ];
    let s = setup(file(vec![statement(None, Some("EUR"), None, raw)]));
    pasts(&s.f, 0, 12, "REWE Markt", s.f.groceries);
    spend(&s.f, d(2026, 11, 3), "REWE Markt", dec!(-42.50));
    s.review(s.f.checking);
    // A Match shows none; "Not a match" makes it New, with its suggestion at once.
    assert_eq!(s.status_of(0), LineStatus::Match);
    assert_eq!(row(&s, 0).suggested, None);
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
    assert_eq!(s.status_of(0), LineStatus::New);
    assert_suggested(&row(&s, 0), s.f.groceries, Confident);
    assert_eq!(summary(&s).suggested, 2);

    // A skipped line that was matched again keeps its suggestion when it is included.
    s.sources
        .set_skipped(OWNER, &s.id, &s.f.session, &[LineId(1)], true)
        .unwrap();
    assert_eq!(row(&s, 1).suggested, None);
    rematch(&s);
    s.sources
        .set_skipped(OWNER, &s.id, &s.f.session, &[LineId(1)], false)
        .unwrap();
    assert_suggested(&row(&s, 1), s.f.groceries, Confident);
}

#[test]
fn feat_import_rules_ac13_match_already_imported_and_problem_lines_get_none() {
    let mut raw = vec![
        line(d(2026, 11, 3), dec!(-42.50), "REWE MARKT", Some("A")),
        line(d(2026, 11, 4), dec!(-7.00), "REWE MARKT", Some("B")),
        line(d(2026, 11, 6), dec!(-8.00), "4711", Some("C")),
    ];
    raw[2].payment_text = "0815".into();
    let mut broken = line(d(2026, 11, 2), dec!(0), "REWE MARKT", None);
    broken.date = None;
    broken.amount = None;
    broken.problem = Some(LineProblem::CsvNoDate);
    raw.push(broken);
    let s = setup(file(vec![statement(None, Some("EUR"), None, raw)]));
    pasts(&s.f, 0, 10, "REWE Markt", s.f.groceries);
    // A Match: the same date and amount exist already.
    spend(&s.f, d(2026, 11, 3), "REWE Markt", dec!(-42.50));
    // Already imported: a split of the book carries the reference "B".
    let mut t = spend(&s.f, d(2026, 10, 1), "Old", dec!(-1.00));
    t.splits[0].bank_ref = Some("B".into());
    s.f.session
        .store()
        .write(|w| w.replace_transaction(&t))
        .unwrap();
    s.review(s.f.checking);
    assert_eq!(s.status_of(0), LineStatus::Match);
    assert_eq!(s.status_of(1), LineStatus::AlreadyImported);
    for filter in [
        LineFilter::Matches,
        LineFilter::AlreadyImported,
        LineFilter::Problems,
    ] {
        let page = s.rows(filter);
        assert_eq!(page.total, 1, "{filter:?}");
        assert_eq!(
            (page.rows[0].category, page.rows[0].suggested),
            (None, None)
        );
    }
    // A New line without letters.
    assert_eq!(s.status_of(2), LineStatus::New);
    assert_none(&row(&s, 2));
    assert_eq!(summary(&s).suggested, 0);
}

fn dca() -> CsvLayout {
    CsvLayout {
        settings: CsvFileSettings {
            encoding: CsvEncoding::Utf8,
            separator: CsvSeparator::Comma,
            skip_top: 0,
            skip_bottom: 0,
            header: true,
        },
        roles: vec![CsvRole::Date, CsvRole::Description, CsvRole::Amount],
        header_texts: Some(vec!["Date".into(), "Description".into(), "Amount".into()]),
        reverse_signs: false,
        direction_in: String::new(),
        direction_out: String::new(),
        date_format: CsvDateFormat::Ymd,
        decimal: DecimalSeparator::Point,
    }
}

#[test]
fn feat_import_rules_ac14_csv_review_gets_suggestions() {
    let f = Fixture::new();
    pasts(&f, 0, 12, "REWE Markt", f.groceries);
    let path = f.dir.path().join("rewe.csv");
    std::fs::File::create(&path)
        .unwrap()
        .write_all(b"Date,Description,Amount\n2026-11-03,REWE MARKT,-12.50\n2026-11-04,Nothing Known,-3.00\n")
        .unwrap();
    let sources = StatementSources::new(Arc::new(kuducash_import_bank::BankStatementReader));
    let (id, format) = sources
        .add(OWNER, book_id(&f), path, "rewe.csv".into(), false)
        .unwrap();
    assert_eq!(format, StatementFormat::Csv);
    let out = sources
        .open(
            OWNER,
            &id,
            &f.session,
            OpenRequest {
                account: f.checking,
                statement: None,
                keep_account: false,
                csv: Some(CsvOpen {
                    layout: Some(dca()),
                    hints: CsvHints {
                        today: d(2026, 12, 10),
                        date_format: None,
                        decimal: DecimalSeparator::Point,
                    },
                }),
            },
            &StatementTexts::english(),
        )
        .unwrap();
    let OpenOutcome::Review { summary, .. } = out else {
        panic!("expected a review");
    };
    assert_eq!(
        (summary.ready, summary.suggested, summary.to_check),
        (1, 1, 0)
    );
    let rows = sources
        .lines(OWNER, &id, LineFilter::All, "", 0, 10)
        .unwrap()
        .rows;
    let rewe = rows.iter().find(|r| r.description == "REWE MARKT").unwrap();
    assert_suggested(rewe, f.groceries, Confident);
    assert_none(
        rows.iter()
            .find(|r| r.description == "Nothing Known")
            .unwrap(),
    );
}

#[test]
fn feat_import_rules_ac16_payment_text_and_first_notes_line() {
    let raw = vec![{
        let mut l = line(d(2026, 11, 3), dec!(-42.50), "REWE Markt", Some("R-1"));
        l.payment_text = "REWE SAGT DANKE 4711".into();
        l
    }];
    let s = setup(file(vec![statement(None, Some("EUR"), None, raw)]));
    // The text of a past transaction is the description and the first line of its notes:
    // the second line must not count, or the similarity would drop below 85/100.
    for n in 0..12 {
        past(
            &s.f,
            n,
            "REWE Markt",
            Some("REWE SAGT DANKE 1234\nsecond line of notes"),
            s.f.checking,
            s.f.groceries,
        );
    }
    s.review(s.f.checking);
    let r = row(&s, 0);
    assert_suggested(&r, s.f.groceries, Confident);
    assert_eq!(r.payment_text, "REWE SAGT DANKE 4711");

    // Saved like a line whose category the user chose (FEAT-IMPORT-BANK 7.1).
    let history = s.f.history_count();
    match commit(&s) {
        CommitOutcome::Done { added, .. } => assert_eq!(added, 1),
        other => panic!("{other:?}"),
    }
    assert_eq!(s.f.history_count(), history + 1);
    let entry = s.f.entry(s.f.history_count());
    assert_eq!(entry.kind, HistoryKind::Command);
    assert_eq!(entry.command, "import_bank_file");
    assert_eq!(entry.summary.key, "history.import_bank_file");
    let mut keys: Vec<_> = entry.summary.params.keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["account", "count", "matched"]);
    let ids: Vec<TransactionId> = BookStore::read(s.f.book(), |r| {
        r.transactions_with_splits_in(&[s.f.checking])
    })
    .unwrap();
    let all = BookStore::read(s.f.book(), |r| r.transactions(&ids)).unwrap();
    let saved = all
        .iter()
        .find(|t| t.post_date == d(2026, 11, 3))
        .expect("the imported transaction");
    assert_eq!(saved.description, "REWE Markt");
    assert_eq!(saved.notes.as_deref(), Some("REWE SAGT DANKE 4711"));
    assert_eq!(saved.splits.len(), 2);
    let mine = saved
        .splits
        .iter()
        .find(|x| x.account == s.f.checking)
        .unwrap();
    let other = saved
        .splits
        .iter()
        .find(|x| x.account == s.f.groceries)
        .unwrap();
    assert_eq!((mine.amount, other.amount), (dec!(-42.50), dec!(42.50)));
    assert_eq!(mine.reconcile, ReconcileState::Cleared);
    assert_eq!(mine.bank_ref.as_deref(), Some("R-1"));
    assert!(other.bank_ref.is_none() && other.memo.is_empty());
}

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Captured;
    fn make_writer(&'a self) -> Captured {
        self.clone()
    }
}

#[test]
fn feat_import_rules_ac17_no_texts_in_logs() {
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(captured.clone())
        .with_max_level(tracing::Level::TRACE)
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        // The capture works.
        tracing::info!("probe");
        let mut l = new_line(0, "Distinctive Merchant", "Unique Payment Words");
        l.number = None;
        let s = setup(file(vec![statement(None, Some("EUR"), None, vec![l])]));
        for n in 0..12 {
            past(
                &s.f,
                n,
                "Distinctive Merchant",
                Some("Unique Payment Words"),
                s.f.checking,
                s.f.groceries,
            );
        }
        s.review(s.f.checking);
        rematch(&s);
        commit(&s);
    });
    let log = String::from_utf8(captured.0.lock().unwrap().clone())
        .unwrap()
        .to_lowercase();
    assert!(log.contains("probe"));
    for secret in ["distinctive", "merchant", "unique payment", "groceries"] {
        assert!(!log.contains(secret), "the log mentions {secret}");
    }
}

#[test]
fn identical_lines_share_one_suggestion() {
    let lines: Vec<(&str, &str)> = (0..60).map(|_| ("REWE Markt", "")).collect();
    let s = read(&lines, |f| pasts(f, 0, 12, "REWE Markt", f.groceries));
    let rows = s.rows(LineFilter::All).rows;
    assert_eq!(rows.len(), 60);
    for r in &rows {
        assert_suggested(r, s.f.groceries, Confident);
    }
}

#[test]
fn feat_import_bank_ac12_still_holds_without_past_transactions() {
    let s = setup(file(vec![statement(None, Some("EUR"), None, five_lines())]));
    let summary = s.review(s.f.checking);
    assert_eq!((summary.new, summary.ready, summary.suggested), (5, 0, 0));
    let after = s.set_category(&[0, 1, 2], Some(s.f.groceries));
    assert_eq!((after.ready, after.suggested, after.to_check), (3, 0, 0));
    let page = s.rows(LineFilter::All);
    assert_eq!((page.counts.needs_category, page.counts.suggested), (2, 0));
    assert!(page.rows.iter().all(|r| r.suggested.is_none()));
}

#[test]
fn accepting_needs_a_suggestion_on_a_new_line() {
    let s = read(&[("REWE Markt", ""), ("Unknown", "")], |f| {
        pasts(f, 0, 3, "REWE Markt", f.groceries)
    });
    let after = s
        .sources
        .accept_suggestions(
            OWNER,
            &s.id,
            &s.f.session,
            &[LineId(0), LineId(1), LineId(99)],
        )
        .unwrap();
    assert_eq!(after.ready, 1);
    assert_none(&row(&s, 1));
}
