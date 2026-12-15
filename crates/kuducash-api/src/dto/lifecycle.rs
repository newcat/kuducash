//! Opening, unlocking and listing books, and passphrase strength (DOM-BOOK rules 11 and
//! 22, NFR-SECURITY §1–2, FEAT-UNLOCK).

use kuducash_app::open::OpenOutcome;
use kuducash_app::ports::FileKind;
use kuducash_app::secret::BookKey;
use kuducash_app::strength::Strength;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::history::IntegrityProblemDto;
use crate::error::ApiError;
use crate::wire::{IdText, RecoveryKeyText, SecretText, TimestampText};

/// A passphrase or a recovery key, sent once (NFR-SECURITY 7.2).
#[derive(Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum KeyInput {
    Passphrase { passphrase: SecretText },
    RecoveryKey { recovery_key: SecretText },
}

impl KeyInput {
    /// The key, checked before any decryption attempt: an empty passphrase or a recovery
    /// key with a typo is an error here.
    pub fn into_book_key(self) -> Result<BookKey, ApiError> {
        Ok(match self {
            KeyInput::Passphrase { passphrase } => {
                BookKey::Passphrase(passphrase.into_passphrase()?)
            }
            KeyInput::RecoveryKey { recovery_key } => {
                BookKey::Raw(recovery_key.into_recovery_key()?)
            }
        })
    }
}

/// The open book, once unlocked.
#[derive(Serialize, Deserialize, TS)]
pub struct BookInfoDto {
    pub book_id: IdText,
    pub name: String,
    pub encrypted: bool,
    pub format_version: u32,
}

/// Every outcome of opening a book (DOM-BOOK rule 11).
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OpenResultDto {
    Opened {
        book: BookInfoDto,
    },
    NeedsKey,
    WrongKey,
    NotFound,
    #[serde(rename = "not_a_kuducash_book")]
    NotAKuduCashBook,
    InUse,
    TooNew {
        format_version: u32,
    },
    /// `backup_file_name` is the backup migrating will write first (DOM-BOOK rule 17).
    NeedsMigration {
        format_version: u32,
        backup_file_name: String,
    },
    Damaged {
        problems: Vec<IntegrityProblemDto>,
        latest_backup: Option<String>,
    },
}

impl OpenResultDto {
    /// Converts an outcome; `info` describes the opened book, `backup_file_name` names
    /// the backup a migration would write.
    pub fn from_outcome<T>(
        outcome: OpenOutcome<T>,
        backup_file_name: impl FnOnce() -> String,
        info: impl FnOnce(T) -> Result<BookInfoDto, ApiError>,
    ) -> Result<OpenResultDto, ApiError> {
        Ok(match outcome {
            OpenOutcome::Opened(t) => OpenResultDto::Opened { book: info(t)? },
            OpenOutcome::NeedsKey => OpenResultDto::NeedsKey,
            OpenOutcome::WrongKey => OpenResultDto::WrongKey,
            OpenOutcome::NotFound => OpenResultDto::NotFound,
            OpenOutcome::NotAKuduCashBook => OpenResultDto::NotAKuduCashBook,
            OpenOutcome::InUse => OpenResultDto::InUse,
            OpenOutcome::TooNew { format_version } => OpenResultDto::TooNew { format_version },
            OpenOutcome::NeedsMigration { format_version } => OpenResultDto::NeedsMigration {
                format_version,
                backup_file_name: backup_file_name(),
            },
            OpenOutcome::Damaged(report) => OpenResultDto::Damaged {
                problems: report
                    .problems
                    .iter()
                    .map(IntegrityProblemDto::from)
                    .collect(),
                latest_backup: report.latest_backup.map(|p| p.display().to_string()),
            },
        })
    }
}

/// Whether a file in the books folder can be unlocked in web mode (DOM-BOOK rule 22).
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BookFileStatusDto {
    Unlockable,
    Unencrypted,
    #[serde(rename = "not_a_kuducash_book")]
    NotAKuduCashBook,
}

impl From<FileKind> for BookFileStatusDto {
    fn from(k: FileKind) -> Self {
        match k {
            FileKind::Encrypted => BookFileStatusDto::Unlockable,
            FileKind::Plain => BookFileStatusDto::Unencrypted,
            FileKind::NotAKuduCashBook => BookFileStatusDto::NotAKuduCashBook,
        }
    }
}

/// A book file by its file name; the book name of an encrypted book isn't readable.
#[derive(Serialize, Deserialize, TS)]
pub struct BookFileDto {
    pub file_name: String,
    pub status: BookFileStatusDto,
}

/// zxcvbn's score (0–4) and feedback codes (NFR-SECURITY 1.3–1.4).
#[derive(Serialize, Deserialize, TS)]
pub struct StrengthDto {
    pub score: u8,
    /// True for a score of 2 or lower: the form asks for "use anyway".
    pub weak: bool,
    pub warning: Option<String>,
    pub suggestions: Vec<String>,
}

impl From<Strength> for StrengthDto {
    fn from(s: Strength) -> Self {
        StrengthDto {
            score: s.score,
            weak: kuducash_app::strength::is_weak(s.score),
            warning: s.warning.map(str::to_owned),
            suggestions: s.suggestions.into_iter().map(str::to_owned).collect(),
        }
    }
}

/// What the start screen needs to know before anyone unlocks (web mode).
#[derive(Serialize, Deserialize, TS)]
pub struct ServerInfoDto {
    pub show_book_list: bool,
    /// False when this connection may not send a passphrase (NFR-SECURITY 5.4).
    pub unlock_allowed: bool,
    pub idle_timeout_minutes: u32,
    pub session_max_hours: u32,
}

/// The book files a web client may unlock (DOM-BOOK rule 22).
#[derive(Serialize, Deserialize, TS)]
pub struct BookListDto {
    pub books: Vec<BookFileDto>,
}

/// `unlock`: a file in the books folder and its key.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UnlockRequest {
    pub file_name: String,
    pub key: KeyInput,
}

/// Failed unlock attempts since the last successful one (NFR-SECURITY 5.2).
#[derive(Serialize, Deserialize, TS)]
pub struct FailedAttemptsDto {
    pub count: u32,
    pub latest_at: TimestampText,
    pub latest_address: String,
}

/// Every outcome of a web unlock. `needs_key` can't happen: the request carries a key.
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UnlockResultDto {
    Unlocked {
        book: BookInfoDto,
        failed_attempts: Option<FailedAttemptsDto>,
    },
    WrongKey,
    NotFound,
    #[serde(rename = "not_a_kuducash_book")]
    NotAKuduCashBook,
    Unencrypted,
    InUse,
    TooNew {
        format_version: u32,
    },
    /// `backup_file_name` is the backup migrating will write first (DOM-BOOK rule 17).
    NeedsMigration {
        format_version: u32,
        backup_file_name: String,
    },
    Damaged {
        problems: Vec<IntegrityProblemDto>,
        latest_backup: Option<String>,
    },
}

impl UnlockResultDto {
    /// Every outcome but `Opened`; `None` for `Opened`, which the caller builds itself.
    #[must_use]
    pub fn from_failure<T>(
        outcome: &OpenOutcome<T>,
        backup_file_name: impl FnOnce() -> String,
    ) -> Option<UnlockResultDto> {
        Some(match outcome {
            OpenOutcome::Opened(_) => return None,
            OpenOutcome::NeedsKey | OpenOutcome::WrongKey => UnlockResultDto::WrongKey,
            OpenOutcome::NotFound => UnlockResultDto::NotFound,
            OpenOutcome::NotAKuduCashBook => UnlockResultDto::NotAKuduCashBook,
            OpenOutcome::InUse => UnlockResultDto::InUse,
            OpenOutcome::TooNew { format_version } => UnlockResultDto::TooNew {
                format_version: *format_version,
            },
            OpenOutcome::NeedsMigration { format_version } => UnlockResultDto::NeedsMigration {
                format_version: *format_version,
                backup_file_name: backup_file_name(),
            },
            OpenOutcome::Damaged(report) => UnlockResultDto::Damaged {
                problems: report
                    .problems
                    .iter()
                    .map(IntegrityProblemDto::from)
                    .collect(),
                latest_backup: report
                    .latest_backup
                    .as_ref()
                    .map(|p| p.display().to_string()),
            },
        })
    }
}

/// Seconds until the idle lock and until the maximum age (NFR-SECURITY 3.2), and the
/// session's book file, which a tab that didn't unlock it needs to name the book after a
/// lock (DOM-BOOK rule 22, FEAT-UNLOCK 2).
#[derive(Serialize, Deserialize, TS)]
pub struct SessionStatusDto {
    pub idle_seconds_left: u64,
    pub max_seconds_left: u64,
    pub file_name: String,
}

/// No result: `{}`.
#[derive(Serialize, Deserialize, TS, Default)]
pub struct EmptyResponse {}

/// `open_book` (desktop): a path, an optional key, and whether to remember it in the OS
/// keychain (NFR-SECURITY 8.1). Without a key, a remembered one is tried.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OpenBookRequest {
    pub path: String,
    pub key: Option<KeyInput>,
    pub remember: bool,
}

/// The outcome of `open_book`. `remembered_key_failed` says the keychain's key no longer
/// opens the book; its entry was removed (FEAT-UNLOCK 4.3).
#[derive(Serialize, Deserialize, TS)]
pub struct DesktopOpenDto {
    pub result: OpenResultDto,
    pub remembered_key_failed: bool,
}

/// Whether the OS keychain can be used on this device.
#[derive(Serialize, Deserialize, TS)]
pub struct KeychainAvailableDto {
    pub available: bool,
}

/// How a new book is protected (FEAT-BOOK-CREATE 2).
#[derive(Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProtectionDto {
    None,
    Passphrase { passphrase: SecretText },
}

/// `create_book`. `folder` is the desktop's chosen folder; web mode ignores it and uses
/// the books folder. `remember` keeps the key in the OS keychain (desktop).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CreateBookRequest {
    pub folder: Option<String>,
    pub name: String,
    pub default_currency: String,
    pub protection: ProtectionDto,
    pub remember: bool,
}

/// The created book, open; the recovery key of a protected book, shown once.
#[derive(Serialize, TS)]
pub struct CreateBookDto {
    pub book: BookInfoDto,
    pub file_name: String,
    pub recovery_key: Option<RecoveryKeyText>,
}

/// The result of `migrate_book`: opened, failed with the book unchanged and its backup
/// kept, or any other outcome of opening (for example damaged after the upgrade).
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MigrateResultDto {
    Opened { book: BookInfoDto },
    Failed { backup: String },
    Other { result: OpenResultDto },
}

/// The desktop's defaults for a new book: the folder step 1 starts in (FEAT-BOOK-CREATE 2).
#[derive(Serialize, Deserialize, TS)]
pub struct CreateDefaultsDto {
    pub folder: String,
}

/// `preview_book_file`: the file a book called `name` would get in `folder`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PreviewBookFileRequest {
    pub folder: String,
    pub name: String,
}

/// The file name creation would use now; nothing is created (FEAT-BOOK-CREATE 2.1).
#[derive(Serialize, Deserialize, TS)]
pub struct PreviewBookFileDto {
    pub file_name: String,
}

/// `choose_folder`: the folder the dialog starts in.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChooseFolderRequest {
    pub current: String,
}

/// What a native dialog returned; `None` when the user cancelled.
#[derive(Serialize, Deserialize, TS)]
pub struct ChosenPathDto {
    pub path: Option<String>,
}

/// Several paths, for example the recent books to check.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PathsRequest {
    pub paths: Vec<String>,
}

/// Whether each path of a `PathsRequest` exists, in the same order.
#[derive(Serialize, Deserialize, TS)]
pub struct ExistsDto {
    pub exists: Vec<bool>,
}

/// One path.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PathRequest {
    pub path: String,
}

/// Where a book asked for by `request_open` opens (DOM-BOOK rule 13, UX-APP-SHELL 7):
/// in this window, in the window that already shows it, or in a new window.
#[derive(Serialize, Deserialize, TS, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RequestOpenDto {
    Here,
    Focused { label: String },
    NewWindow { label: String },
}

/// What a window should do first: open the book it was made for, if any.
#[derive(Serialize, Deserialize, TS)]
pub struct WindowStartDto {
    pub pending_path: Option<String>,
    /// The window was opened for the GnuCash import (FEAT-IMPORT-GNUCASH 1.1), with the
    /// file dropped on a window, if any (1.2).
    pub import: bool,
    pub import_path: Option<String>,
}

/// `choose_book_file`: the open dialog's filter names, in the UI's language.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChooseBookFileRequest {
    pub book_files: String,
    pub all_files: String,
}
