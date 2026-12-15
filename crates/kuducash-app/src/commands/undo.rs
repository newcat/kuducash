//! Undo, redo and their previews (DOM-HISTORY rules 6–12).

use crate::history::{HistoryEntry, HistoryKind, Seq, Summary, inverse_all};
use crate::ports::{BookStore, StoreRead};
use crate::session::{BookSession, Committed};
use crate::{AppError, BackupReason, Origin, check};

/// Above this many affected entities, undo and redo write a backup first (DOM-HISTORY
/// rule 10).
pub const BULK_UNDO_THRESHOLD: usize = 1000;

/// What undo or redo would do, for showing before it happens (DOM-HISTORY rule 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub seq: Seq,
    pub command: String,
    pub summary: Summary,
}

#[derive(Copy, Clone)]
enum Direction {
    Undo,
    Redo,
}

impl Direction {
    fn target(self, r: &dyn StoreRead) -> Result<Option<Seq>, AppError> {
        match self {
            Direction::Undo => r.undo_target(),
            Direction::Redo => r.redo_target(),
        }
    }

    fn nothing(self) -> AppError {
        match self {
            Direction::Undo => AppError::NothingToUndo,
            Direction::Redo => AppError::NothingToRedo,
        }
    }
}

fn load(r: &dyn StoreRead, direction: Direction) -> Result<Option<HistoryEntry>, AppError> {
    match direction.target(r)? {
        None => Ok(None),
        Some(seq) => r.history_entry(seq),
    }
}

impl<S: BookStore> BookSession<S> {
    /// Undoes the most recent change that isn't undone yet, even after a restart
    /// (DOM-HISTORY rules 6–8).
    pub fn undo(&self, origin: Origin) -> Result<Committed<Summary>, AppError> {
        self.step(origin, Direction::Undo)
    }

    /// Redoes the most recently undone change, while no new command came after it.
    pub fn redo(&self, origin: Origin) -> Result<Committed<Summary>, AppError> {
        self.step(origin, Direction::Redo)
    }

    /// What `undo` would undo, without changing anything.
    pub fn peek_undo(&self) -> Result<Option<Preview>, AppError> {
        self.peek(Direction::Undo)
    }

    /// What `redo` would redo, without changing anything.
    pub fn peek_redo(&self) -> Result<Option<Preview>, AppError> {
        self.peek(Direction::Redo)
    }

    fn peek(&self, direction: Direction) -> Result<Option<Preview>, AppError> {
        self.store().read(|r| {
            Ok(load(r, direction)?.map(|e| Preview {
                seq: e.seq,
                command: e.command,
                summary: e.summary,
            }))
        })
    }

    fn step(&self, origin: Origin, direction: Direction) -> Result<Committed<Summary>, AppError> {
        let _serial = self.serial()?;
        let target = self
            .store()
            .read(|r| load(r, direction))?
            .ok_or_else(|| direction.nothing())?;
        if target.changes.len() > BULK_UNDO_THRESHOLD {
            self.store().backup(BackupReason::BulkUndo, self.clock())?;
        }
        self.store().write(|w| {
            // Commands are serialised, so the target can't have moved since it was read.
            if direction.target(w)? != Some(target.seq) {
                return Err(AppError::HistoryMismatch);
            }
            let (changes, kind, command, key) = match direction {
                Direction::Undo => (
                    inverse_all(&target.changes),
                    HistoryKind::Undo,
                    "undo",
                    "history.undo",
                ),
                Direction::Redo => (
                    target.changes.clone(),
                    HistoryKind::Redo,
                    "redo",
                    "history.redo",
                ),
            };
            // Every entity must be exactly as the history left it (rule 8).
            for change in &changes {
                if w.entity_state(&change.entity)? != change.before {
                    return Err(AppError::HistoryMismatch);
                }
            }
            let mut summary = target.summary.clone();
            summary.key = key.to_owned();
            summary
                .params
                .insert("target_key".to_owned(), target.summary.key.clone());
            let entry = self.entry(kind, command, origin, summary.clone(), Some(target.seq))?;
            let seq = w.record(&entry, &changes)?;
            check::touched(w, &changes)?;
            Ok(Committed {
                value: summary,
                seq,
            })
        })
    }
}
