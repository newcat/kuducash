//! FEAT-IMPORT-BANK-AC29: a statement of 10,000 lines against the reference book. Run by
//! `just perf`, never by `just check`. A test fails above twice its budget, like the hot
//! paths of NFR-PERFORMANCE 4.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kuducash_app::ports::BookStore;
use kuducash_app::session::BookSession;
use kuducash_app::statement::{
    CommitOutcome, LineId, OpenOutcome, OpenRequest, StatementSources, StatementTexts,
    statement_eligible,
};
use kuducash_app::{RandomIds, SystemClock};
use kuducash_devtools::refbook::{DEFAULT_SEED, cached_reference_book};
use kuducash_domain::account::AccountClass;
use kuducash_storage_sqlite::{Book, OpenOutcome as Opened, open_book};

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
    ofx_lines(currency, LINES)
}

/// The same statement with `lines` lines.
fn ofx_lines(currency: &str, lines: u32) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<?OFX OFXHEADER=\"200\" VERSION=\"220\" SECURITY=\"NONE\" OLDFILEUID=\"NONE\" NEWFILEUID=\"NONE\"?>\n");
    write!(
        out,
        "<OFX><BANKMSGSRSV1><STMTTRNRS><TRNUID>1</TRNUID><STMTRS><CURDEF>{currency}</CURDEF>\
         <BANKACCTFROM><BANKID>1</BANKID><ACCTID>PERF</ACCTID><ACCTTYPE>CHECKING</ACCTTYPE></BANKACCTFROM><BANKTRANLIST>"
    )
    .unwrap();
    for n in 0..lines {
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

struct Env {
    dir: tempfile::TempDir,
    session: BookSession<Book>,
    account: kuducash_domain::ids::AccountId,
    category: kuducash_domain::ids::AccountId,
    currency: String,
    book_id: kuducash_domain::ids::BookId,
}

/// A copy of the reference book with a statement account and a category in the same
/// two-decimal currency.
fn env() -> Env {
    // The tests of this file run in parallel: only one may generate a cold cache.
    static GENERATING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let source = {
        let _guard = GENERATING.lock().unwrap_or_else(|e| e.into_inner());
        cached_reference_book(DEFAULT_SEED).unwrap()
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reference.kuducash");
    std::fs::copy(source, &path).unwrap();
    let Opened::Opened(book) = open_book(&path, None).unwrap() else {
        panic!("expected Opened");
    };
    let session: BookSession<Book> =
        BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));

    let (account, category, currency, book_id) = BookStore::read(session.store(), |r| {
        let commodities = r.commodities()?;
        let accounts = r.accounts()?;
        let two_places = |a: &kuducash_domain::account::Account| {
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

    Env {
        dir,
        session,
        account,
        category,
        currency,
        book_id,
    }
}

#[test]
#[ignore = "performance test, run by `just perf`"]
fn feat_import_bank_ac29_10000_lines_on_the_reference_book() {
    let Env {
        dir,
        session,
        account,
        category,
        currency,
        book_id,
    } = env();
    let file = dir.path().join("statement.ofx");
    std::fs::write(&file, ofx(&currency)).unwrap();
    let sources = StatementSources::new(Arc::new(kuducash_import_bank::BankStatementReader));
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

/// A generated Sparkasse-like file: four lines of preamble, a header, 10,000 rows.
fn sparkasse_like() -> Vec<u8> {
    let mut out = String::from(
        "Umsatzanzeige;Datum:;10.12.2026\r\nKonto;DE00 0000 0000 0000 0000 00\r\nZeitraum;365 Tage\r\n\r\n\
         Buchungstag;Empf\u{e4}nger;Verwendungszweck;Betrag;Saldo\r\n",
    );
    for n in 0..LINES {
        let day = n % 365;
        let month = 1 + day / 31 % 12;
        let dom = 1 + day % 28;
        let cents = u64::from(n).wrapping_mul(37) % 99_900 + 100;
        write!(
            out,
            "{dom:02}.{month:02}.2025;Shop {};Payment {n};-{},{:02};{},{:02}\r\n",
            n % 500,
            cents / 100,
            cents % 100,
            1000 + n,
            n % 100
        )
        .unwrap();
    }
    // cp1252: the only non-ASCII character is the a-umlaut.
    out.chars()
        .map(|c| if c == '\u{e4}' { 0xE4 } else { c as u8 })
        .collect()
}

fn layout(
    separator: kuducash_domain::account::CsvSeparator,
) -> kuducash_domain::account::CsvLayout {
    use kuducash_domain::account::{
        CsvDateFormat, CsvEncoding, CsvFileSettings, CsvLayout, CsvRole, DecimalSeparator,
    };
    CsvLayout {
        settings: CsvFileSettings {
            encoding: CsvEncoding::Windows1252,
            separator,
            skip_top: 3,
            skip_bottom: 0,
            header: true,
        },
        roles: vec![
            CsvRole::Date,
            CsvRole::Description,
            CsvRole::PaymentText,
            CsvRole::Amount,
            CsvRole::Balance,
        ],
        header_texts: None,
        reverse_signs: false,
        direction_in: String::new(),
        direction_out: String::new(),
        date_format: CsvDateFormat::DmyDot,
        decimal: DecimalSeparator::Comma,
    }
}

#[test]
#[ignore = "performance test, run by `just perf`"]
fn feat_import_csv_ac20_10000_csv_lines_on_the_reference_book() {
    use kuducash_app::statement::{CsvHints, CsvOpen};
    use kuducash_domain::account::{CsvRole, CsvSeparator, DecimalSeparator};

    let Env {
        dir,
        session,
        account,
        book_id,
        ..
    } = env();
    let file = dir.path().join("statement.csv");
    std::fs::write(&file, sparkasse_like()).unwrap();
    let sources = StatementSources::new(Arc::new(kuducash_import_bank::BankStatementReader));
    let (id, _) = sources
        .add("window", book_id, file, "statement.csv".into(), false)
        .unwrap();
    let today = jiff::civil::date(2026, 12, 10);
    let hints = CsvHints {
        today,
        date_format: None,
        decimal: DecimalSeparator::Comma,
    };
    let request = |layout| OpenRequest {
        account,
        statement: None,
        keep_account: false,
        csv: Some(CsvOpen { layout, hints }),
    };
    let texts = StatementTexts::english();

    // Load, guess and preview.
    let opened = timed(
        "first open of 10,000 CSV lines (columns step)",
        1_000,
        || {
            sources
                .open("window", &id, &session, request(None), &texts)
                .unwrap()
        },
    );
    let OpenOutcome::CsvColumns(columns) = opened else {
        panic!("expected the columns step");
    };
    assert_eq!(columns.preview.total, u64::from(LINES));

    // A role change reuses the split table; another separator splits again.
    let mut changed = layout(CsvSeparator::Semicolon);
    let preview = timed("preview after a role change", 100, || {
        sources
            .csv_preview("window", &id, &session, &changed, today)
            .unwrap()
    });
    assert_eq!(preview.problems, 0);
    changed.roles[2] = CsvRole::Ignore;
    timed("preview after another role change", 100, || {
        sources
            .csv_preview("window", &id, &session, &changed, today)
            .unwrap()
    });
    changed.settings.separator = CsvSeparator::Comma;
    timed("preview after a separator change", 300, || {
        sources
            .csv_preview("window", &id, &session, &changed, today)
            .unwrap()
    });

    // Apply and match.
    let layout = layout(CsvSeparator::Semicolon);
    let summary = timed(
        "open 10,000 CSV lines with the layout",
        OPEN_BUDGET_MS,
        || match sources
            .open("window", &id, &session, request(Some(layout)), &texts)
            .unwrap()
        {
            OpenOutcome::Review { summary, .. } => summary,
            _ => panic!("expected a review"),
        },
    );
    assert_eq!(summary.lines, u64::from(LINES));
}

/// FEAT-IMPORT-RULES 6.4: about 2 s for 500 lines is a guide, not a tested budget; the
/// time is printed only.
#[test]
#[ignore = "performance test, run by `just perf`"]
fn feat_import_rules_suggestions_for_500_lines() {
    let Env {
        dir,
        session,
        account,
        currency,
        book_id,
        ..
    } = env();
    let file = dir.path().join("statement.ofx");
    std::fs::write(&file, ofx_lines(&currency, 500)).unwrap();
    let sources = StatementSources::new(Arc::new(kuducash_import_bank::BankStatementReader));
    let (id, _) = sources
        .add("window", book_id, file, "statement.ofx".into(), false)
        .unwrap();
    let request = OpenRequest {
        account,
        statement: None,
        keep_account: false,
        csv: None,
    };
    let started = Instant::now();
    let summary = match sources
        .open("window", &id, &session, request, &StatementTexts::english())
        .unwrap()
    {
        OpenOutcome::Review { summary, .. } => summary,
        _ => panic!("expected a review"),
    };
    println!(
        "open 500 lines with suggestions: {} ms (guide 2000 ms, not asserted); {} new",
        started.elapsed().as_millis(),
        summary.new
    );
    assert_eq!(summary.lines, 500);
}
