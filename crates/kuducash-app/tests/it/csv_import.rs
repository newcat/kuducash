//! CSV statements through the sources, review and import command, against a real book and
//! the real reader (FEAT-IMPORT-CSV 1, 5, 6).

use crate::common;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::statements::{OWNER, book_id};
use common::*;
use kuducash_app::Origin;
use kuducash_app::history::HistoryKind;
use kuducash_app::import::{ImportError, ImportJob, ImportSourceId};
use kuducash_app::ports::BookStore;
use kuducash_app::statement::{
    CommitOutcome, CsvColumns, CsvGuess, CsvHints, CsvOpen, CsvPreview, CsvReviewed, CsvTable,
    LineFilter, LineStatus, OpenOutcome, OpenRequest, RawStatementFile, StatementFormat,
    StatementReader, StatementSources, StatementTexts,
};
use kuducash_domain::account::{
    CsvDateFormat, CsvEncoding, CsvFileSettings, CsvLayout, CsvRole, CsvSeparator, DecimalSeparator,
};
use kuducash_import_bank::BankStatementReader;
use rust_decimal_macros::dec;

fn csv_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/import/statements/csv")
        .join(name)
}

fn hints() -> CsvHints {
    CsvHints {
        today: d(2026, 12, 10),
        date_format: None,
        decimal: DecimalSeparator::Point,
    }
}

/// Date, Description, Amount of the `days-*` and `coffee-*` files.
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

/// The Sparkasse file: Date, Description, Memo, Amount, Balance.
fn sparkasse() -> CsvLayout {
    CsvLayout {
        settings: CsvFileSettings {
            encoding: CsvEncoding::Windows1252,
            separator: CsvSeparator::Semicolon,
            skip_top: 4,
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
        header_texts: Some(
            [
                "Buchungstag",
                "Empfänger",
                "Verwendungszweck",
                "Betrag",
                "Saldo",
            ]
            .map(String::from)
            .to_vec(),
        ),
        reverse_signs: false,
        direction_in: String::new(),
        direction_out: String::new(),
        date_format: CsvDateFormat::DmyDot,
        decimal: DecimalSeparator::Comma,
    }
}

struct Csv {
    f: Fixture,
    sources: StatementSources,
    id: ImportSourceId,
}

fn setup_with(reader: Arc<dyn StatementReader>) -> Csv {
    let f = Fixture::new();
    let sources = StatementSources::new(reader);
    let (id, format) = sources
        .add(
            OWNER,
            book_id(&f),
            csv_path("days-1-10.csv"),
            "x.csv".into(),
            false,
        )
        .unwrap();
    assert_eq!(format, StatementFormat::Csv);
    Csv { f, sources, id }
}

fn setup() -> Csv {
    setup_with(Arc::new(BankStatementReader))
}

impl Csv {
    /// Replaces the source with another file (the old one is discarded).
    fn file(&mut self, name: &str) {
        self.sources.discard(OWNER, &self.id);
        let (id, _) = self
            .sources
            .add(OWNER, book_id(&self.f), csv_path(name), name.into(), false)
            .unwrap();
        self.id = id;
    }

    fn request(&self, layout: Option<&CsvLayout>) -> OpenRequest {
        OpenRequest {
            account: self.f.checking,
            statement: None,
            keep_account: false,
            csv: Some(CsvOpen {
                layout: layout.cloned(),
                hints: hints(),
            }),
        }
    }

    fn open_req(&self, req: OpenRequest) -> OpenOutcome {
        self.sources
            .open(
                OWNER,
                &self.id,
                &self.f.session,
                req,
                &StatementTexts::english(),
            )
            .unwrap()
    }

    fn open(&self, layout: Option<&CsvLayout>) -> OpenOutcome {
        self.open_req(self.request(layout))
    }

    fn review(&self, layout: &CsvLayout) -> (u64, Option<CsvReviewed>) {
        match self.open(Some(layout)) {
            OpenOutcome::Review { summary, csv } => (summary.lines, csv),
            other => panic!("expected a review, got {other:?}"),
        }
    }

    fn columns(&self, layout: Option<&CsvLayout>) -> CsvColumns {
        match self.open(layout) {
            OpenOutcome::CsvColumns(c) => c,
            other => panic!("expected the columns step, got {other:?}"),
        }
    }

    fn statuses(&self) -> Vec<(String, LineStatus)> {
        let page = self
            .sources
            .lines(OWNER, &self.id, LineFilter::All, "", 0, 1000)
            .unwrap();
        let mut rows = page.rows;
        rows.sort_by_key(|r| r.id);
        rows.into_iter()
            .map(|r| (r.description, r.status))
            .collect()
    }

    fn all_statuses(&self) -> Vec<(String, LineStatus)> {
        // "All" hides Already imported lines; ask for them too.
        let mut rows = self.statuses();
        let already = self
            .sources
            .lines(OWNER, &self.id, LineFilter::AlreadyImported, "", 0, 1000)
            .unwrap();
        rows.extend(already.rows.into_iter().map(|r| (r.description, r.status)));
        rows
    }

    fn categorise_all(&self) {
        let page = self
            .sources
            .lines(OWNER, &self.id, LineFilter::NeedsCategory, "", 0, 1000)
            .unwrap();
        let ids: Vec<_> = page.rows.iter().map(|r| r.id).collect();
        self.sources
            .set_category(
                OWNER,
                &self.id,
                &self.f.session,
                &ids,
                Some(self.f.groceries),
            )
            .unwrap();
    }

    fn commit(&self) -> (u64, u64) {
        match self
            .sources
            .commit(OWNER, &self.id, &self.f.session)
            .unwrap()
        {
            CommitOutcome::Done { added, matched, .. } => (added, matched),
            other => panic!("{other:?}"),
        }
    }

    /// Opens `name` with `layout`, categorises every New line and imports.
    fn import(&mut self, name: &str, layout: &CsvLayout) -> (u64, u64) {
        self.file(name);
        self.review(layout);
        self.categorise_all();
        self.commit()
    }

    fn account_layout(&self) -> Option<CsvLayout> {
        BookStore::read(self.f.book(), |r| r.accounts_by_id(&[self.f.checking]))
            .unwrap()
            .remove(0)
            .csv_layout
    }

    fn transactions(&self) -> usize {
        self.f
            .book()
            .read(|r| r.account_split_amounts(self.f.checking))
            .unwrap()
            .len()
    }
}

fn dscs(rows: &[(String, LineStatus)], status: LineStatus) -> Vec<&str> {
    rows.iter()
        .filter(|(_, s)| *s == status)
        .map(|(d, _)| d.as_str())
        .collect()
}

#[test]
fn feat_import_csv_ac1_no_saved_layout_opens_the_columns_step() {
    let s = setup();
    let c = s.columns(None);
    assert!(!c.looks_different);
    assert_eq!(c.layout.roles, vec![CsvRole::Ignore; 3]);
    assert_eq!(c.layout.settings.separator, CsvSeparator::Comma);
    assert!(c.layout.settings.header);
    assert_eq!(c.preview.columns, ["Date", "Description", "Amount"]);
    assert_eq!(c.preview.total, 10);
    assert_eq!(c.preview.rows.len(), 10);
    assert!(c.preview.missing.is_some());
    // Nothing is known about the amounts yet, so no line is reported as unreadable.
    assert_eq!(c.preview.problems, 0);
}

#[test]
fn a_csv_source_needs_the_hints() {
    let s = setup();
    let mut req = s.request(None);
    req.csv = None;
    let err = s
        .sources
        .open(OWNER, &s.id, &s.f.session, req, &StatementTexts::english())
        .unwrap_err();
    assert_eq!(err.code(), "import.csv_hints_required");
}

#[test]
fn feat_import_csv_ac13_saved_layout_goes_to_the_review() {
    let mut s = setup();
    s.import("days-1-10.csv", &dca());
    s.file("days-6-15.csv");
    match s.open(None) {
        OpenOutcome::Review { summary, csv } => {
            assert_eq!(summary.lines, 10);
            let csv = csv.unwrap();
            assert!(csv.saved);
            assert_eq!(csv.layout, dca());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn feat_import_csv_ac14_a_header_with_an_extra_column_looks_different() {
    let mut s = setup();
    s.import("sparkasse-1252.csv", &sparkasse());
    s.file("sparkasse-extra-column.csv");
    let c = s.columns(None);
    assert!(c.looks_different);
    // Prefilled with the saved roles, resized to the file's six columns.
    assert_eq!(&c.layout.roles[..5], sparkasse().roles.as_slice());
    assert_eq!(c.layout.roles.len(), 6);
    assert_eq!(c.preview.columns.len(), 6);
    assert_eq!(c.preview.columns[5], "Kategorie");
}

#[test]
fn feat_import_csv_ac15_the_layout_is_saved_only_with_the_import() {
    let mut s = setup();
    s.file("days-1-10.csv");
    s.review(&dca());
    s.sources.discard(OWNER, &s.id);
    assert_eq!(s.account_layout(), None);

    s.import("days-1-10.csv", &dca());
    assert_eq!(s.account_layout(), Some(dca()));
    s.f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(s.account_layout(), None);

    // Two imports with two layouts: undoing the second brings the first back.
    let mut l2 = dca();
    l2.roles[1] = CsvRole::PaymentText;
    s.import("days-1-10.csv", &dca());
    s.import("days-6-15.csv", &l2);
    assert_eq!(s.account_layout(), Some(l2));
    s.f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(s.account_layout(), Some(dca()));
}

#[test]
fn feat_import_csv_ac16_same_file_and_overlap() {
    let mut s = setup();
    assert_eq!(s.import("days-1-10.csv", &dca()), (10, 0));
    s.file("days-1-10.csv");
    s.review(&dca());
    let rows = s.all_statuses();
    assert_eq!(dscs(&rows, LineStatus::AlreadyImported).len(), 10);

    s.file("days-6-15.csv");
    s.review(&dca());
    let rows = s.all_statuses();
    assert_eq!(dscs(&rows, LineStatus::AlreadyImported).len(), 5);
    assert_eq!(
        dscs(&rows, LineStatus::New),
        ["Shop 11", "Shop 12", "Shop 13", "Shop 14", "Shop 15"]
    );
}

#[test]
fn feat_import_csv_ac17_identical_rows_imported_then_already_imported() {
    let mut s = setup();
    assert_eq!(s.import("cafe-twice.csv", &dca()), (3, 0));
    assert_eq!(s.transactions(), 3);
    s.file("cafe-twice.csv");
    s.review(&dca());
    let rows = s.all_statuses();
    assert_eq!(dscs(&rows, LineStatus::AlreadyImported).len(), 3);
    assert!(dscs(&rows, LineStatus::New).is_empty());
}

#[test]
fn feat_import_csv_ac18_changed_text_matches() {
    let mut s = setup();
    s.import("days-1-10.csv", &dca());
    s.file("days-1-10-changed.csv");
    s.review(&dca());
    let rows = s.all_statuses();
    assert_eq!(dscs(&rows, LineStatus::Match), ["Shop 5 Berlin"]);
    assert_eq!(dscs(&rows, LineStatus::AlreadyImported).len(), 9);
    // Keep mine (the default) imports the match and gives the split the new reference.
    let before = s.transactions();
    assert_eq!(s.commit(), (0, 1));
    assert_eq!(s.transactions(), before);
    s.file("days-1-10-changed.csv");
    s.review(&dca());
    assert_eq!(
        dscs(&s.all_statuses(), LineStatus::AlreadyImported).len(),
        10
    );
}

#[test]
fn feat_import_csv_ac19_origin_is_import_csv() {
    let mut s = setup();
    s.import("days-1-10.csv", &dca());
    let entry = s.f.entry(s.f.history_count());
    assert_eq!(entry.kind, HistoryKind::Command);
    assert_eq!(entry.command, "import_bank_file");
    assert_eq!(entry.origin, Origin::Import("csv".into()));
    assert_eq!(entry.summary.key, "history.import_bank_file");
}

#[test]
fn daily_coffee_new_day_is_new() {
    let mut s = setup();
    s.import("coffee-1-5.csv", &dca());
    s.file("coffee-4-8.csv");
    s.review(&dca());
    let rows = s.all_statuses();
    // Days 4 and 5 were imported; 6 to 8 are new, and none is proposed as a Match.
    assert_eq!(dscs(&rows, LineStatus::AlreadyImported).len(), 2);
    assert_eq!(dscs(&rows, LineStatus::New).len(), 3);
    assert!(dscs(&rows, LineStatus::Match).is_empty());
}

#[test]
fn back_keeps_categories() {
    let mut s = setup();
    s.file("note-on-line-1.csv");
    let mut ignoring_the_note = dca();
    ignoring_the_note.roles.push(CsvRole::Ignore);
    ignoring_the_note
        .header_texts
        .as_mut()
        .unwrap()
        .push("Note".into());
    s.review(&ignoring_the_note);
    let line = kuducash_app::statement::LineId;
    s.sources
        .set_category(
            OWNER,
            &s.id,
            &s.f.session,
            &[line(0), line(1)],
            Some(s.f.groceries),
        )
        .unwrap();
    // Back to the columns step and on again, with the Note as the payment text: only line 1 is
    // read differently, so line 0 keeps its category and line 1 starts without one.
    let mut with_payment_text = ignoring_the_note.clone();
    with_payment_text.roles[3] = CsvRole::PaymentText;
    s.review(&with_payment_text);
    let needs = s
        .sources
        .lines(OWNER, &s.id, LineFilter::NeedsCategory, "", 0, 100)
        .unwrap();
    let mut ids: Vec<_> = needs.rows.iter().map(|r| r.id.0).collect();
    ids.sort_unstable();
    assert_eq!(ids, [1, 2, 3]);
}

/// Counts how often the real reader splits the file.
struct Counting {
    inner: BankStatementReader,
    splits: AtomicUsize,
}

impl StatementReader for Counting {
    fn identify(&self, path: &std::path::Path) -> Result<Option<StatementFormat>, ImportError> {
        self.inner.identify(path)
    }
    fn read(
        &self,
        path: &std::path::Path,
        job: &ImportJob,
    ) -> Result<RawStatementFile, ImportError> {
        self.inner.read(path, job)
    }
    fn load(&self, path: &std::path::Path) -> Result<Vec<u8>, ImportError> {
        self.inner.load(path)
    }
    fn csv_table(
        &self,
        bytes: &[u8],
        settings: &CsvFileSettings,
        job: &ImportJob,
    ) -> Result<CsvTable, ImportError> {
        self.splits.fetch_add(1, Ordering::SeqCst);
        self.inner.csv_table(bytes, settings, job)
    }
    fn csv_guess(
        &self,
        bytes: &[u8],
        hints: &CsvHints,
        job: &ImportJob,
    ) -> Result<CsvGuess, ImportError> {
        self.inner.csv_guess(bytes, hints, job)
    }
}

#[test]
fn preview_reuses_the_split_table() {
    let counting = Arc::new(Counting {
        inner: BankStatementReader,
        splits: AtomicUsize::new(0),
    });
    let s = setup_with(counting.clone());
    s.columns(None);
    let after_open = counting.splits.load(Ordering::SeqCst);
    let preview = |layout: &CsvLayout| -> CsvPreview {
        s.sources
            .csv_preview(OWNER, &s.id, &s.f.session, layout, d(2026, 12, 10))
            .unwrap()
    };
    let mut layout = dca();
    let a = preview(&layout);
    layout.roles[1] = CsvRole::PaymentText;
    let b = preview(&layout);
    assert_eq!(
        counting.splits.load(Ordering::SeqCst),
        after_open,
        "same settings: no new split"
    );
    assert_eq!(a.problems, 0);
    assert_eq!(b.problems, 0);
    assert_eq!(a.results[0].description, "Shop 1");
    assert_eq!(b.results[0].payment_text, "Shop 1");
    assert_eq!(a.results[0].amount, Some(dec!(-11.00)));
    // Other settings split again, and an invalid layout is refused.
    layout.settings.separator = CsvSeparator::Semicolon;
    let c = preview(&layout);
    assert_eq!(counting.splits.load(Ordering::SeqCst), after_open + 1);
    assert_eq!(c.columns.len(), 1);
    let mut bad = dca();
    bad.settings.skip_top = 51;
    let err = s
        .sources
        .csv_preview(OWNER, &s.id, &s.f.session, &bad, d(2026, 12, 10))
        .unwrap_err();
    assert_eq!(err.code(), "csv.layout_invalid");
}
