//! The statement sources of one transport (plan decision 9): files chosen or uploaded for
//! a bank statement import, each behind an opaque token and owned by one window or web
//! session, with the review state of the statement being read.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jiff::civil::Date;
use ocash_domain::account::Account;
use ocash_domain::ids::{AccountId, BookId, SplitId};
use ocash_domain::money::Commodity;

use super::review::{
    LineFilter, LinePage, MatchChoice, MatchDetails, ReviewSummary, StatementReview,
};
use super::{
    LineId, MAX_STATEMENT_LINES, RawStatementFile, StatementFormat, StatementReader,
    StatementTexts, statement_eligible, to_candidates,
};
use crate::import::{ImportError, ImportJob, ImportPhase, ImportSourceId};
use crate::ports::BookStore;
use crate::session::BookSession;
use crate::{AppError, Origin};

/// The result of an import (FEAT-IMPORT-BANK 7, 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitOutcome {
    Done {
        added: u64,
        matched: u64,
        /// The New lines not imported.
        left: u64,
        summary: ReviewSummary,
    },
    /// The book changed while the statement was reviewed; nothing was written and the
    /// lines were matched again (7.4).
    Changed(ReviewSummary),
}

/// What `open` is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenRequest {
    pub account: AccountId,
    /// Which statement of a file with several (by `StatementInfo::index`).
    pub statement: Option<u32>,
    /// Review into `account` even though another account remembers the file's number.
    pub keep_account: bool,
}

/// One statement of a file, as the picker lists it (1.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementInfo {
    pub index: u32,
    pub account_ref: Option<String>,
    pub currency: Option<String>,
    pub period: Option<(Date, Date)>,
    pub lines: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenOutcome {
    ChooseStatement(Vec<StatementInfo>),
    /// Another account remembers this file's account number (1.5).
    ProposeAccount {
        account: AccountId,
    },
    WrongCurrency {
        statement: String,
        account: String,
    },
    Review(ReviewSummary),
}

struct StatementSource {
    owner: String,
    book: BookId,
    path: PathBuf,
    /// An uploaded file, deleted with the source.
    owned: bool,
    format: StatementFormat,
    job: Arc<ImportJob>,
    /// The file as read; kept so choosing a statement or account doesn't read it again.
    raw: Option<Arc<RawStatementFile>>,
    review: Option<StatementReview>,
}

impl Drop for StatementSource {
    fn drop(&mut self) {
        if self.owned {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

pub struct StatementSources {
    reader: Arc<dyn StatementReader>,
    sources: Mutex<HashMap<ImportSourceId, StatementSource>>,
}

fn gone() -> AppError {
    AppError::Import(ImportError::SourceGone)
}

fn eligible_account(
    accounts: &[Account],
    commodities: &[Commodity],
    id: AccountId,
) -> Option<usize> {
    let i = accounts.iter().position(|a| a.id == id)?;
    let commodity = commodities
        .iter()
        .find(|c| c.id() == accounts[i].commodity)?;
    statement_eligible(&accounts[i], commodity).then_some(i)
}

impl StatementSources {
    /// The most sources one window or session holds at once.
    pub const MAX_PER_OWNER: usize = 2;

    #[must_use]
    pub fn new(reader: Arc<dyn StatementReader>) -> StatementSources {
        StatementSources {
            reader,
            sources: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<ImportSourceId, StatementSource>> {
        self.sources.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `f` on `owner`'s source `id`.
    fn with<T>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        f: impl FnOnce(&mut StatementSource) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut sources = self.lock();
        let source = sources
            .get_mut(id)
            .filter(|s| s.owner == owner)
            .ok_or_else(gone)?;
        f(source)
    }

    /// Like `with`, for the review of a source opened for this session's book.
    fn with_review<S: BookStore, T>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
        f: impl FnOnce(&mut StatementReview) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let book = session.store().read(|r| r.book_meta())?.book_id;
        self.with(owner, id, |s| {
            if s.book != book {
                return Err(gone());
            }
            f(s.review.as_mut().ok_or_else(gone)?)
        })
    }

    /// Registers the file at `path` for `owner` if it is a statement this reader knows.
    /// A file that isn't, or one too many, is refused, and deleted when `owned`.
    pub fn add(
        &self,
        owner: &str,
        book: BookId,
        path: PathBuf,
        _file_name: String,
        owned: bool,
    ) -> Result<(ImportSourceId, StatementFormat), AppError> {
        let refuse = |e: AppError| {
            if owned {
                let _ = std::fs::remove_file(&path);
            }
            e
        };
        if self.lock().values().filter(|s| s.owner == owner).count() >= Self::MAX_PER_OWNER {
            return Err(refuse(AppError::Import(ImportError::Busy)));
        }
        let format = match self.reader.identify(&path) {
            Ok(Some(format)) => format,
            Ok(None) => return Err(refuse(AppError::Import(ImportError::NotAStatement))),
            Err(e) => return Err(refuse(AppError::Import(e))),
        };
        let id = ImportSourceId::random().map_err(refuse)?;
        self.lock().insert(
            id.clone(),
            StatementSource {
                owner: owner.to_owned(),
                book,
                path,
                owned,
                format,
                job: ImportJob::new(),
                raw: None,
                review: None,
            },
        );
        Ok((id, format))
    }

    /// Reads the file if needed and starts the review (or asks what is missing).
    pub fn open<S: BookStore>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
        req: OpenRequest,
        texts: &StatementTexts,
    ) -> Result<OpenOutcome, AppError> {
        let book = session.store().read(|r| r.book_meta())?.book_id;
        let (accounts, commodities) = session
            .store()
            .read(|r| Ok((r.accounts()?, r.commodities()?)))?;
        // Reading and matching run outside the lock.
        let (path, raw, job, format) = self.with(owner, id, |s| {
            if s.book != book {
                return Err(gone());
            }
            s.job = ImportJob::new();
            Ok((s.path.clone(), s.raw.clone(), s.job.clone(), s.format))
        })?;
        let target = eligible_account(&accounts, &commodities, req.account)
            .ok_or(AppError::NotEligibleForStatement)?;
        let raw = match raw {
            Some(raw) => raw,
            None => {
                let read = Arc::new(self.reader.read(&path, &job)?);
                let _ = self.with(owner, id, |s| {
                    s.raw = Some(read.clone());
                    Ok(())
                });
                read
            }
        };
        job.set_phase(ImportPhase::Checking)?;
        if raw.statements.len() > 1 && req.statement.is_none() {
            let infos = raw
                .statements
                .iter()
                .enumerate()
                .map(|(i, s)| StatementInfo {
                    index: u32::try_from(i).unwrap_or(u32::MAX),
                    account_ref: s.account_ref.clone(),
                    currency: s.currency.clone(),
                    period: s.period,
                    lines: s.lines.len() as u64,
                })
                .collect();
            return Ok(OpenOutcome::ChooseStatement(infos));
        }
        let index = req.statement.unwrap_or(0) as usize;
        let statement = raw
            .statements
            .get(index)
            .ok_or(AppError::Import(ImportError::Unreadable))?;
        if !req.keep_account
            && let Some(file_ref) = statement.account_ref.as_deref()
            && let Some(other) = accounts.iter().find(|a| {
                a.id != req.account
                    && a.statement_ref.as_deref() == Some(file_ref)
                    && eligible_account(&accounts, &commodities, a.id).is_some()
            })
        {
            return Ok(OpenOutcome::ProposeAccount { account: other.id });
        }
        let account = &accounts[target];
        let commodity = commodities
            .iter()
            .find(|c| c.id() == account.commodity)
            .ok_or(AppError::NotEligibleForStatement)?;
        if let Some(currency) = statement.currency.as_deref()
            && !currency.eq_ignore_ascii_case(commodity.symbol())
        {
            return Ok(OpenOutcome::WrongCurrency {
                statement: currency.to_owned(),
                account: commodity.symbol().to_owned(),
            });
        }
        if statement.lines.len() > MAX_STATEMENT_LINES {
            return Err(AppError::Import(ImportError::TooLarge));
        }
        let candidates = to_candidates(statement, u32::from(commodity.scale().get()), texts);
        job.check()?;
        let review = StatementReview::new(
            session,
            format,
            account.id,
            account.class,
            statement.account_ref.clone(),
            candidates,
            statement.closing,
        )?;
        job.check()?;
        let summary = review.summary(session)?;
        self.with(owner, id, |s| {
            s.review = Some(review);
            Ok(())
        })?;
        Ok(OpenOutcome::Review(summary))
    }

    /// A page of the review's lines.
    pub fn lines(
        &self,
        owner: &str,
        id: &ImportSourceId,
        filter: LineFilter,
        text: &str,
        offset: u64,
        limit: u32,
    ) -> Result<LinePage, AppError> {
        self.with(owner, id, |s| {
            let review = s.review.as_ref().ok_or_else(gone)?;
            Ok(review.lines_page(filter, text, offset, limit))
        })
    }

    pub fn summary<S: BookStore>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
    ) -> Result<ReviewSummary, AppError> {
        self.with_review(owner, id, session, |r| r.summary(session))
    }

    /// Gives a category to the New lines among `lines`; `None` clears it.
    pub fn set_category<S: BookStore>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
        lines: &[LineId],
        category: Option<AccountId>,
    ) -> Result<ReviewSummary, AppError> {
        self.with_review(owner, id, session, |r| {
            if let Some(category) = category {
                // A category is a usable account in the target's currency, not the target.
                let accounts = session
                    .store()
                    .read(|s| s.accounts_by_id(&[category, r.account]))?;
                let find = |id| accounts.iter().find(|a| a.id == id);
                match (find(category), find(r.account)) {
                    (Some(c), Some(t))
                        if c.id != t.id && !c.placeholder && c.commodity == t.commodity => {}
                    _ => return Err(AppError::InvalidTarget),
                }
            }
            r.set_category(lines, category);
            r.summary(session)
        })
    }

    pub fn set_skipped<S: BookStore>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
        lines: &[LineId],
        skipped: bool,
    ) -> Result<ReviewSummary, AppError> {
        self.with_review(owner, id, session, |r| {
            r.set_skipped(lines, skipped);
            r.summary(session)
        })
    }

    pub fn set_choice<S: BookStore>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
        line: LineId,
        choice: MatchChoice,
        split: Option<SplitId>,
    ) -> Result<ReviewSummary, AppError> {
        self.with_review(owner, id, session, |r| {
            r.set_choice(session, line, choice, split)?;
            r.summary(session)
        })
    }

    pub fn match_details<S: BookStore>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
        line: LineId,
    ) -> Result<MatchDetails, AppError> {
        self.with_review(owner, id, session, |r| r.match_details(session, line))
    }

    /// Matches the lines against the book again, keeping every category, skip and choice.
    pub fn rematch<S: BookStore>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
    ) -> Result<ReviewSummary, AppError> {
        self.with_review(owner, id, session, |r| {
            r.rematch(session)?;
            r.summary(session)
        })
    }

    /// Records that an import saved `imported` lines and created `created`, then matches
    /// the rest again.
    pub fn record_import<S: BookStore>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
        imported: &[LineId],
        created: &[SplitId],
    ) -> Result<ReviewSummary, AppError> {
        self.with_review(owner, id, session, |r| {
            r.record_import(session, imported, created)?;
            r.summary(session)
        })
    }

    /// Imports every ready line (FEAT-IMPORT-BANK 7). If the book changed in a way that
    /// affects them, nothing is written and the lines are matched again.
    pub fn commit<S: BookStore>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        session: &BookSession<S>,
    ) -> Result<CommitOutcome, AppError> {
        self.with_review(owner, id, session, |r| {
            let ready = r.ready_import()?.ok_or(AppError::InvalidRequest {
                code: "import.nothing_ready",
            })?;
            let origin = Origin::Import(r.format.origin_name().to_owned());
            match session.import_bank_file(origin, ready.plan) {
                Ok(committed) => {
                    let done = committed.value;
                    let mut ignore = done.created_splits;
                    ignore.extend(ready.matched_splits);
                    r.record_import(session, &ready.lines, &ignore)?;
                    let summary = r.summary(session)?;
                    Ok(CommitOutcome::Done {
                        added: done.added,
                        matched: done.matched,
                        left: summary.new,
                        summary,
                    })
                }
                Err(AppError::StatementChanged { .. }) => {
                    r.rematch(session)?;
                    Ok(CommitOutcome::Changed(r.summary(session)?))
                }
                Err(e) => Err(e),
            }
        })
    }

    /// The source's current job, for progress and cancel.
    pub fn job(&self, owner: &str, id: &ImportSourceId) -> Result<Arc<ImportJob>, AppError> {
        self.with(owner, id, |s| Ok(s.job.clone()))
    }

    /// Forgets the source; an uploaded file is deleted. Unknown sources are ignored.
    pub fn discard(&self, owner: &str, id: &ImportSourceId) {
        let removed = {
            let mut sources = self.lock();
            match sources.get(id) {
                Some(s) if s.owner == owner => sources.remove(id),
                _ => None,
            }
        };
        // Deleted outside the lock.
        drop(removed);
    }

    /// Forgets every source of `owner` (its window closed or its session ended).
    pub fn discard_owner(&self, owner: &str) {
        let removed: Vec<StatementSource> = {
            let mut sources = self.lock();
            let ids: Vec<ImportSourceId> = sources
                .iter()
                .filter(|(_, s)| s.owner == owner)
                .map(|(id, _)| id.clone())
                .collect();
            ids.iter().filter_map(|id| sources.remove(id)).collect()
        };
        drop(removed);
    }

    /// How many sources `owner` has, and how many there are in all.
    #[must_use]
    pub fn count(&self, owner: &str) -> (usize, usize) {
        let sources = self.lock();
        (
            sources.values().filter(|s| s.owner == owner).count(),
            sources.len(),
        )
    }
}
