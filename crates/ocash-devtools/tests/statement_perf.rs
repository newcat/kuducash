//! FEAT-IMPORT-BANK-AC29: a statement of 10,000 lines against the reference book. Run by
//! `just perf`, never by `just check`. A test fails above twice its budget, like the hot
//! paths of NFR-PERFORMANCE 4.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ocash_app::ports::BookStore;
use ocash_app::session::BookSession;
use ocash_app::statement::{
    CommitOutcome, LineId, OpenOutcome, OpenRequest, StatementSources, StatementTexts,
    statement_eligible,
};
use ocash_app::{RandomIds, SystemClock};
use ocash_devtools::refbook::{DEFAULT_SEED, cached_reference_book};
use ocash_domain::account::AccountClass;
use ocash_storage_sqlite::{Book, OpenOutcome as Opened, open_book};

const LINES: u32 = 10_000;
/// Reading and matching 10,000 lines (milliseconds).
const OPEN_BUDGET_MS: u64 = 3_000;
/// Saving 10,000 ready lines (milliseconds).
const IMPORT_BUDGET_MS: u64 = 10_000;

fn timed<T>(name: &str, budget_ms: u64, f: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let value = f();
    let took = started.elapsed();
    println!("{name}: {} ms (budget {budget_ms} ms)", took.as_millis());
    assert!(
        took <= Duration::from_millis(2 * budget_ms),
        "{name} took {} ms, more than twice its budget of {budget_ms} ms",
        took.as_millis()
    );
    value
}

/// A generated OFX 2 statement: distinct FITIDs, dates across 2025, amounts that
/// partly coincide with the book's own.
fn ofx(currency: &str) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<?OFX OFXHEADER=\"200\" VERSION=\"220\" SECURITY=\"NONE\" OLDFILEUID=\"NONE\" NEWFILEUID=\"NONE\"?>\n");
    write!(
        out,
        "<OFX><BANKMSGSRSV1><STMTTRNRS><TRNUID>1</TRNUID><STMTRS><CURDEF>{currency}</CURDEF>\
         <BANKACCTFROM><BANKID>1</BANKID><ACCTID>PERF</ACCTID><ACCTTYPE>CHECKING</ACCTTYPE></BANKACCTFROM><BANKTRANLIST>"
    )
    .unwrap();
    for n in 0..LINES {
        let day = n % 365;
        let month = 1 + day / 31 % 12;
        let dom = 1 + day % 28;
        let cents = u64::from(n).wrapping_mul(37) % 99_900 + 100;
        write!(
            out,
            "<STMTTRN><TRNTYPE>DEBIT</TRNTYPE><DTPOSTED>2025{month:02}{dom:02}</DTPOSTED>\
             <TRNAMT>-{}.{:02}</TRNAMT><FITID>PERF-{n}</FITID><NAME>Shop {}</NAME><MEMO>Payment {n}</MEMO></STMTTRN>",
            cents / 100,
            cents % 100,
            n % 500
        )
        .unwrap();
    }
    out.push_str("</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>\n");
    out
}

#[test]
#[ignore = "performance test, run by `just perf`"]
fn feat_import_bank_ac29_10000_lines_on_the_reference_book() {
    let source = cached_reference_book(DEFAULT_SEED).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reference.ocash");
    std::fs::copy(source, &path).unwrap();
    let Opened::Opened(book) = open_book(&path, None).unwrap() else {
        panic!("expected Opened");
    };
    let session: BookSession<Book> =
        BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));

    // A statement account and a category in the same two-decimal currency.
    let (account, category, currency, book_id) = BookStore::read(session.store(), |r| {
        let commodities = r.commodities()?;
        let accounts = r.accounts()?;
        let two_places = |a: &ocash_domain::account::Account| {
            commodities
                .iter()
                .find(|c| c.id() == a.commodity)
                .is_some_and(|c| c.scale().get() == 2)
        };
        let target = accounts
            .iter()
            .find(|a| {
                let c = commodities.iter().find(|c| c.id() == a.commodity).unwrap();
                statement_eligible(a, c) && two_places(a)
            })
            .expect("the reference book has a bank account");
        let category = accounts
            .iter()
            .find(|a| {
                a.class == AccountClass::Expense
                    && !a.placeholder
                    && a.commodity == target.commodity
            })
            .expect("the reference book has an expense category");
        let code = commodities
            .iter()
            .find(|c| c.id() == target.commodity)
            .unwrap()
            .symbol()
            .to_owned();
        Ok((target.id, category.id, code, r.book_meta()?.book_id))
    })
    .unwrap();

    let file = dir.path().join("statement.ofx");
    std::fs::write(&file, ofx(&currency)).unwrap();
    let sources = StatementSources::new(Arc::new(ocash_import_bank::BankStatementReader));
    let (id, _) = sources
        .add("window", book_id, file, "statement.ofx".into(), false)
        .unwrap();
    let request = OpenRequest {
        account,
        statement: None,
        keep_account: false,
        csv: None,
    };
    let summary = timed("open 10,000 lines", OPEN_BUDGET_MS, || {
        match sources
            .open("window", &id, &session, request, &StatementTexts::english())
            .unwrap()
        {
            OpenOutcome::Review { summary, .. } => summary,
            _ => panic!("expected a review"),
        }
    });
    assert_eq!(summary.lines, u64::from(LINES));
    println!(
        "{} new, {} matches, {} already imported",
        summary.new, summary.matches, summary.already_imported
    );
    let ids: Vec<LineId> = (0..LINES).map(LineId).collect();
    let summary = sources
        .set_category("window", &id, &session, &ids, Some(category))
        .unwrap();
    assert_eq!(summary.ready, u64::from(LINES) - summary.already_imported);
    let outcome = timed("import 10,000 ready lines", IMPORT_BUDGET_MS, || {
        sources.commit("window", &id, &session).unwrap()
    });
    match outcome {
        CommitOutcome::Done {
            added,
            matched,
            left,
            ..
        } => {
            println!("added {added}, matched {matched}, left {left}");
            assert_eq!(added + matched, summary.ready);
            assert_eq!(left, 0);
        }
        CommitOutcome::Changed(_) => panic!("nothing changed the book"),
    }
}
