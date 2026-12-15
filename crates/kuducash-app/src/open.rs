//! The outcomes of opening a book file (DOM-BOOK rule 11).

use std::path::PathBuf;

use crate::integrity::IntegrityProblem;

/// Why a book can't be opened as it is, and the newest backup to fall back on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageReport {
    pub problems: Vec<IntegrityProblem>,
    pub latest_backup: Option<PathBuf>,
}

/// Every result of opening a book (DOM-BOOK rule 11).
#[derive(Debug)]
pub enum OpenOutcome<B> {
    Opened(B),
    NeedsKey,
    WrongKey,
    NotFound,
    NotAKuduCashBook,
    InUse,
    TooNew { format_version: u32 },
    NeedsMigration { format_version: u32 },
    Damaged(DamageReport),
}

impl<B> OpenOutcome<B> {
    /// Converts the opened book, keeping every other outcome.
    pub fn map<C>(self, f: impl FnOnce(B) -> C) -> OpenOutcome<C> {
        match self {
            OpenOutcome::Opened(b) => OpenOutcome::Opened(f(b)),
            OpenOutcome::NeedsKey => OpenOutcome::NeedsKey,
            OpenOutcome::WrongKey => OpenOutcome::WrongKey,
            OpenOutcome::NotFound => OpenOutcome::NotFound,
            OpenOutcome::NotAKuduCashBook => OpenOutcome::NotAKuduCashBook,
            OpenOutcome::InUse => OpenOutcome::InUse,
            OpenOutcome::TooNew { format_version } => OpenOutcome::TooNew { format_version },
            OpenOutcome::NeedsMigration { format_version } => {
                OpenOutcome::NeedsMigration { format_version }
            }
            OpenOutcome::Damaged(report) => OpenOutcome::Damaged(report),
        }
    }
}
