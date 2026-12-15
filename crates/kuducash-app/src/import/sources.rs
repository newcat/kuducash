//! The import sources of one transport (ADR 0012 decision 2): files chosen or uploaded for
//! an import, each behind an opaque token and owned by one window or web session. Import
//! operations name a source by its token and never carry file content.

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{
    Adjustment, CheckOutcome, ForeignBookReader, ForeignFormat, ImportEnv, ImportError, ImportJob,
    ImportReport, ImportedBook, Problem,
};
use crate::AppError;

/// An import source's token: 128 random bits as hex.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ImportSourceId(String);

impl ImportSourceId {
    pub(crate) fn random() -> Result<ImportSourceId, AppError> {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes).map_err(|_| AppError::RandomSource)?;
        Ok(ImportSourceId(
            bytes.iter().map(|b| format!("{b:02x}")).collect(),
        ))
    }

    /// The token a client sent; any text, looked up as it is.
    #[must_use]
    pub fn from_text(text: &str) -> ImportSourceId {
        ImportSourceId(text.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ImportSourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A capability: kept out of logs.
        f.write_str("ImportSourceId(..)")
    }
}

/// Which list of a check to page through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemList {
    Problems,
    Adjustments,
}

/// One line of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportItem {
    Problem(Problem),
    Adjustment(Adjustment),
}

/// A page of a list and the list's length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemPage {
    pub total: u64,
    pub items: Vec<ImportItem>,
}

/// The result of a check as step 2 shows it (FEAT-IMPORT-GNUCASH 2.2, 9.4): ready or
/// blocked, the report, and the problems (blocked) or adjustments (ready) counted by
/// kind, in list order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckSummary {
    pub ready: bool,
    pub report: ImportReport,
    pub counts_by_kind: Vec<(String, u64)>,
}

struct Source {
    owner: String,
    path: PathBuf,
    file_name: String,
    /// An uploaded file, deleted with the source.
    owned: bool,
    job: Arc<ImportJob>,
    /// The problems and report of the last check.
    checked: Option<(Vec<Problem>, ImportReport)>,
}

impl Drop for Source {
    fn drop(&mut self) {
        if self.owned {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

pub struct ImportSources {
    reader: Arc<dyn ForeignBookReader>,
    sources: Mutex<HashMap<ImportSourceId, Source>>,
}

fn gone() -> AppError {
    AppError::Import(ImportError::SourceGone)
}

/// Counts of consecutive equal codes, in order.
fn counts<'a>(codes: impl Iterator<Item = &'a str>) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    for code in codes {
        match out.last_mut() {
            Some((last, n)) if last == code => *n += 1,
            _ => out.push((code.to_owned(), 1)),
        }
    }
    out
}

fn summary(problems: &[Problem], report: &ImportReport) -> CheckSummary {
    let ready = problems.is_empty();
    let counts_by_kind = if ready {
        let mut kinds: Vec<_> = report.adjustments.iter().map(|a| a.kind).collect();
        kinds.sort();
        counts(kinds.iter().map(|k| k.code()))
    } else {
        counts(problems.iter().map(|p| p.kind.code()))
    };
    CheckSummary {
        ready,
        report: report.clone(),
        counts_by_kind,
    }
}

impl ImportSources {
    #[must_use]
    pub fn new(reader: Arc<dyn ForeignBookReader>) -> ImportSources {
        ImportSources {
            reader,
            sources: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<ImportSourceId, Source>> {
        self.sources.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `f` on `owner`'s source `id`.
    fn with<T>(
        &self,
        owner: &str,
        id: &ImportSourceId,
        f: impl FnOnce(&mut Source) -> T,
    ) -> Result<T, AppError> {
        let mut sources = self.lock();
        let source = sources
            .get_mut(id)
            .filter(|s| s.owner == owner)
            .ok_or_else(gone)?;
        Ok(f(source))
    }

    /// Registers the file at `path` for `owner` if it is a foreign book this reader knows.
    /// A file that isn't is refused, and deleted when `owned`.
    pub fn add(
        &self,
        owner: &str,
        path: PathBuf,
        file_name: String,
        owned: bool,
    ) -> Result<(ImportSourceId, ForeignFormat), AppError> {
        let identified = self.reader.identify(&path);
        let refuse = |e: ImportError| {
            if owned {
                let _ = std::fs::remove_file(&path);
            }
            AppError::Import(e)
        };
        let format = match identified {
            Ok(Some(format)) => format,
            Ok(None) => return Err(refuse(ImportError::NotAGnucashBook)),
            Err(e) => return Err(refuse(e)),
        };
        let id = ImportSourceId::random().inspect_err(|_| {
            if owned {
                let _ = std::fs::remove_file(&path);
            }
        })?;
        self.lock().insert(
            id.clone(),
            Source {
                owner: owner.to_owned(),
                path,
                file_name,
                owned,
                job: ImportJob::new(),
                checked: None,
            },
        );
        Ok((id, format))
    }

    /// Starts a new job on the source and returns what reading needs.
    fn start(
        &self,
        owner: &str,
        id: &ImportSourceId,
    ) -> Result<(PathBuf, String, Arc<ImportJob>), AppError> {
        self.with(owner, id, |s| {
            s.job = ImportJob::new();
            (s.path.clone(), s.file_name.clone(), s.job.clone())
        })
    }

    fn store(
        &self,
        owner: &str,
        id: &ImportSourceId,
        problems: Vec<Problem>,
        report: ImportReport,
    ) -> CheckSummary {
        let summary = summary(&problems, &report);
        // A source discarded meanwhile keeps nothing.
        let _ = self.with(owner, id, |s| s.checked = Some((problems, report)));
        summary
    }

    fn run(
        &self,
        owner: &str,
        id: &ImportSourceId,
        env: &ImportEnv<'_>,
    ) -> Result<CheckOutcome, AppError> {
        let (path, file_name, job) = self.start(owner, id)?;
        Ok(self.reader.check(&path, &file_name, env, &job)?)
    }

    /// Reads and checks the source (step 1 to step 2), keeping the result for `items`.
    pub fn check(
        &self,
        owner: &str,
        id: &ImportSourceId,
        env: &ImportEnv<'_>,
    ) -> Result<CheckSummary, AppError> {
        Ok(match self.run(owner, id, env)? {
            CheckOutcome::Ready(book) => self.store(owner, id, Vec::new(), book.report),
            CheckOutcome::Blocked { problems, report } => self.store(owner, id, problems, *report),
        })
    }

    /// A page of the last check's problems or adjustments.
    pub fn items(
        &self,
        owner: &str,
        id: &ImportSourceId,
        list: ItemList,
        offset: u64,
        limit: u32,
    ) -> Result<ItemPage, AppError> {
        self.with(owner, id, |s| {
            let Some((problems, report)) = &s.checked else {
                return ItemPage {
                    total: 0,
                    items: Vec::new(),
                };
            };
            let start = usize::try_from(offset).unwrap_or(usize::MAX);
            let take = limit as usize;
            match list {
                ItemList::Problems => ItemPage {
                    total: problems.len() as u64,
                    items: problems
                        .iter()
                        .skip(start)
                        .take(take)
                        .cloned()
                        .map(ImportItem::Problem)
                        .collect(),
                },
                ItemList::Adjustments => ItemPage {
                    total: report.adjustments.len() as u64,
                    items: report
                        .adjustments
                        .iter()
                        .skip(start)
                        .take(take)
                        .cloned()
                        .map(ImportItem::Adjustment)
                        .collect(),
                },
            }
        })
    }

    /// The source's current job, for progress and cancel.
    pub fn job(&self, owner: &str, id: &ImportSourceId) -> Result<Arc<ImportJob>, AppError> {
        self.with(owner, id, |s| s.job.clone())
    }

    /// Re-reads and re-checks the file just before the import (FEAT-IMPORT-GNUCASH 2.6):
    /// the book to write, or the summary of a check that is blocked now. The job that did
    /// it stays the source's job, so the import continues on it.
    pub fn ready_for_import(
        &self,
        owner: &str,
        id: &ImportSourceId,
        env: &ImportEnv<'_>,
    ) -> Result<Result<(ImportedBook, Arc<ImportJob>), CheckSummary>, AppError> {
        let job = self.job(owner, id)?;
        let (path, file_name) = self.with(owner, id, |s| (s.path.clone(), s.file_name.clone()))?;
        match self.reader.check(&path, &file_name, env, &job)? {
            CheckOutcome::Ready(book) => Ok(Ok((*book, job))),
            CheckOutcome::Blocked { problems, report } => {
                Ok(Err(self.store(owner, id, problems, *report)))
            }
        }
    }

    /// Starts a fresh job for an import, so the progress of the check before it is gone.
    pub fn new_job(&self, owner: &str, id: &ImportSourceId) -> Result<Arc<ImportJob>, AppError> {
        Ok(self.start(owner, id)?.2)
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
        let removed: Vec<Source> = {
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
