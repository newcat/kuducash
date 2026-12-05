//! What the application takes from its environment: the clock, new ids, the origin of a
//! command, and why a backup is written. All of them are injected (ADR 0003).

use std::time::{SystemTime, UNIX_EPOCH};

use jiff::Timestamp;
use uuid::Uuid;

use crate::AppError;

/// A source of the current time, in whole milliseconds (the stored precision).
pub trait Clock: Send + Sync {
    fn now(&self) -> Timestamp;
}

/// The system's clock, truncated to milliseconds.
#[derive(Debug, Default, Copy, Clone)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        Timestamp::from_millisecond(millis).unwrap_or(Timestamp::UNIX_EPOCH)
    }
}

/// A source of new ids (UUIDv7, DOM-BOOK rule 1). Injected so that generated books can be
/// reproduced exactly (NFR-PERFORMANCE 1.2).
pub trait IdSource: Send + Sync {
    fn new_uuid(&self, now: Timestamp) -> Result<Uuid, AppError>;
}

/// UUIDv7 from the given time and the system's random source.
#[derive(Debug, Default, Copy, Clone)]
pub struct RandomIds;

impl IdSource for RandomIds {
    fn new_uuid(&self, now: Timestamp) -> Result<Uuid, AppError> {
        let millis = u64::try_from(now.as_millisecond()).map_err(|_| AppError::RandomSource)?;
        let mut random = [0_u8; 10];
        getrandom::fill(&mut random).map_err(|_| AppError::RandomSource)?;
        Ok(uuid::Builder::from_unix_timestamp_millis(millis, &random).into_uuid())
    }
}

/// Where a command came from (DOM-HISTORY rule 2).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Origin {
    Desktop,
    Web,
    /// An importer, by its short name (e.g. `csv`).
    Import(String),
    System,
}

impl Origin {
    /// The stored form: `desktop`, `web`, `import:<name>` or `system`.
    #[must_use]
    pub fn as_text(&self) -> String {
        match self {
            Origin::Desktop => "desktop".to_owned(),
            Origin::Web => "web".to_owned(),
            Origin::Import(name) => format!("import:{name}"),
            Origin::System => "system".to_owned(),
        }
    }

    /// Parses the stored form; an importer name may not be empty.
    #[must_use]
    pub fn parse(text: &str) -> Option<Origin> {
        match text {
            "desktop" => Some(Origin::Desktop),
            "web" => Some(Origin::Web),
            "system" => Some(Origin::System),
            _ => text
                .strip_prefix("import:")
                .filter(|name| !name.is_empty())
                .map(|name| Origin::Import(name.to_owned())),
        }
    }
}

/// Why a backup is written; part of its file name (DOM-BOOK rule 18).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BackupReason {
    Migration,
    BulkUndo,
    Compaction,
}

impl BackupReason {
    #[must_use]
    pub fn as_text(self) -> &'static str {
        match self {
            BackupReason::Migration => "migration",
            BackupReason::BulkUndo => "bulk-undo",
            BackupReason::Compaction => "compaction",
        }
    }

    #[must_use]
    pub fn from_text(text: &str) -> Option<BackupReason> {
        match text {
            "migration" => Some(BackupReason::Migration),
            "bulk-undo" => Some(BackupReason::BulkUndo),
            "compaction" => Some(BackupReason::Compaction),
            _ => None,
        }
    }
}
