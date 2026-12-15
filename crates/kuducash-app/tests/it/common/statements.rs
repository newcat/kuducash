//! Helpers for the statement tests: raw files, a registry on a fake reader, accounts.
#![allow(dead_code)]

use std::path::PathBuf;

use jiff::civil::Date;
use kuducash_app::Origin;
use kuducash_app::ports::BookStore;
use kuducash_app::session::{AccountDraft, CommodityChoice};
use kuducash_app::statement::{
    LineFilter, LineId, LineStatus, OpenOutcome, OpenRequest, RawLine, RawStatement,
    RawStatementFile, StatementFormat, StatementSources, StatementTexts,
};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, BookId};
use rust_decimal::Decimal;

use super::*;

pub const OWNER: &str = "window-1";

pub fn line(date: Date, amount: Decimal, name: &str, bank_ref: Option<&str>) -> RawLine {
    RawLine {
        date: Some(date),
        amount: Some(amount),
        name: name.into(),
        payment_text: String::new(),
        number: None,
        bank_ref: bank_ref.map(str::to_owned),
        payments: Vec::new(),
        fields: Vec::new(),
        problem: None,
    }
}

pub fn statement(
    account_ref: Option<&str>,
    currency: Option<&str>,
    closing: Option<(Date, Decimal)>,
    lines: Vec<RawLine>,
) -> RawStatement {
    RawStatement {
        account_ref: account_ref.map(str::to_owned),
        currency: currency.map(str::to_owned),
        period: None,
        closing,
        lines,
        skipped_pending: 0,
    }
}

pub fn file(statements: Vec<RawStatement>) -> RawStatementFile {
    RawStatementFile {
        format: StatementFormat::Ofx2,
        statements,
    }
}

pub fn book_id(f: &Fixture) -> BookId {
    BookStore::read(f.session.store(), |r| r.book_meta())
        .unwrap()
        .book_id
}

pub struct Setup {
    pub f: Fixture,
    pub sources: StatementSources,
    pub id: kuducash_app::import::ImportSourceId,
    pub reader: std::sync::Arc<FakeStatementReader>,
}

pub fn setup(raw: RawStatementFile) -> Setup {
    let f = Fixture::new();
    let reader = FakeStatementReader::new(raw);
    let sources = StatementSources::new(reader.clone());
    let (id, _) = sources
        .add(
            OWNER,
            book_id(&f),
            PathBuf::from("/nonexistent/s.ofx"),
            "s.ofx".into(),
            false,
        )
        .unwrap();
    Setup {
        f,
        sources,
        id,
        reader,
    }
}

impl Setup {
    /// Reads another file into a new source of the same registry (the old one is dropped).
    pub fn reopen_with(&mut self, raw: RawStatementFile) {
        self.sources.discard(OWNER, &self.id);
        *self.reader.file.lock().unwrap() = raw;
        let book = book_id(&self.f);
        let (id, _) = self
            .sources
            .add(
                OWNER,
                book,
                PathBuf::from("/nonexistent/again.ofx"),
                "again.ofx".into(),
                false,
            )
            .unwrap();
        self.id = id;
    }

    pub fn open(&self, account: AccountId) -> OpenOutcome {
        self.open_with(OpenRequest {
            account,
            statement: None,
            keep_account: false,
            csv: None,
        })
    }

    pub fn open_with(&self, req: OpenRequest) -> OpenOutcome {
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

    pub fn review(&self, account: AccountId) -> kuducash_app::statement::ReviewSummary {
        match self.open(account) {
            OpenOutcome::Review { summary, .. } => summary,
            other => panic!("expected a review, got {other:?}"),
        }
    }

    pub fn rows(&self, filter: LineFilter) -> kuducash_app::statement::LinePage {
        self.sources
            .lines(OWNER, &self.id, filter, "", 0, 500)
            .unwrap()
    }

    pub fn status_of(&self, id: u32) -> LineStatus {
        self.rows(LineFilter::All)
            .rows
            .into_iter()
            .chain(self.rows(LineFilter::AlreadyImported).rows)
            .find(|r| r.id == LineId(id))
            .unwrap()
            .status
    }

    pub fn set_category(
        &self,
        lines: &[u32],
        category: Option<AccountId>,
    ) -> kuducash_app::statement::ReviewSummary {
        let ids: Vec<LineId> = lines.iter().map(|n| LineId(*n)).collect();
        self.sources
            .set_category(OWNER, &self.id, &self.f.session, &ids, category)
            .unwrap()
    }
}

pub fn create_account(
    f: &Fixture,
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    statement_ref: Option<&str>,
) -> AccountId {
    f.session
        .create_account(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse(name).unwrap(),
                class,
                kind: Some(kind),
                commodity: CommodityChoice::Existing(f.eur),
                parent: None,
                placeholder: false,
                hidden: false,
                code: None,
                description: None,
                notes: None,
                statement_ref: statement_ref.map(str::to_owned),
            },
        )
        .unwrap()
        .value
        .id
}

pub fn spend(
    f: &Fixture,
    date: Date,
    description: &str,
    amount: Decimal,
) -> kuducash_domain::transaction::Transaction {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                date,
                description,
                &[
                    (f.checking, amount, amount),
                    (f.groceries, -amount, -amount),
                ],
            ),
        )
        .unwrap()
        .value
}

pub fn five_lines() -> Vec<RawLine> {
    (1..=5)
        .map(|n| {
            line(
                d(2026, 11, n),
                Decimal::new(-(100 * i64::from(n)), 2),
                &format!("Shop {n}"),
                Some(&format!("F-{n}")),
            )
        })
        .collect()
}
