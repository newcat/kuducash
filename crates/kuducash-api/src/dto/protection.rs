//! Protecting a book, changing its passphrase, removing protection and showing the
//! recovery key (FEAT-BOOK-ENCRYPTION, ADR 0011).

use kuducash_app::rewrite::RewritePhase;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::lifecycle::KeyInput;
use crate::wire::{RecoveryKeyText, SecretText};

/// `protect_book` (desktop).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ProtectBookRequest {
    pub passphrase: SecretText,
    /// Delete the unprotected backups afterwards (FEAT-BOOK-ENCRYPTION 3).
    pub delete_backups: bool,
}

/// `change_passphrase`: the current passphrase or recovery key, and the new passphrase.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChangePassphraseRequest {
    pub current: KeyInput,
    pub passphrase: SecretText,
}

/// `remove_protection` (desktop).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RemoveProtectionRequest {
    pub current: KeyInput,
}

/// `verify_key`: checks the current key before a dialog moves on.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct VerifyKeyRequest {
    pub current: KeyInput,
}

/// `show_recovery_key`: only the passphrase is accepted (FEAT-BOOK-ENCRYPTION 6).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ShowRecoveryKeyRequest {
    pub passphrase: SecretText,
}

/// The result of a rewrite: the new recovery key after Protect and Change passphrase.
#[derive(Serialize, TS)]
pub struct RewriteDoneDto {
    pub recovery_key: Option<RecoveryKeyText>,
}

#[derive(Serialize, TS)]
pub struct RecoveryKeyDto {
    pub recovery_key: RecoveryKeyText,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RewritePhaseDto {
    CheckingSpace,
    Writing,
    Verifying,
    Replacing,
    Done,
}

impl From<RewritePhase> for RewritePhaseDto {
    fn from(p: RewritePhase) -> Self {
        match p {
            RewritePhase::CheckingSpace => RewritePhaseDto::CheckingSpace,
            RewritePhase::Writing => RewritePhaseDto::Writing,
            RewritePhase::Verifying => RewritePhaseDto::Verifying,
            RewritePhase::Replacing => RewritePhaseDto::Replacing,
            RewritePhase::Done => RewritePhaseDto::Done,
        }
    }
}

/// The running rewrite's phase; `null` when none runs.
#[derive(Serialize, Deserialize, TS)]
pub struct RewriteProgressDto {
    pub phase: Option<RewritePhaseDto>,
}

#[derive(Serialize, Deserialize, TS)]
pub struct BackupCountDto {
    pub count: u32,
}

/// `remember_device` (desktop): keep the open book's key in the OS keychain, or forget it
/// (FEAT-BOOK-ENCRYPTION 8).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RememberDeviceRequest {
    pub on: bool,
}

/// Whether this device remembers the open book's key, and whether it could.
#[derive(Serialize, Deserialize, TS)]
pub struct DeviceStatusDto {
    pub remembered: bool,
    pub keychain_available: bool,
}

/// `copy_secret` (desktop): copies a recovery key; the clipboard is cleared after 60 s if
/// it still holds it (NFR-SECURITY 2.4).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CopySecretRequest {
    pub text: SecretText,
}

/// `save_recovery_key` (desktop): the file name the save dialog suggests, and the file's
/// contents.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SaveRecoveryKeyRequest {
    pub default_name: String,
    pub contents: SecretText,
}

/// Whether the file was saved; false when the user cancelled the dialog.
#[derive(Serialize, Deserialize, TS)]
pub struct SavedDto {
    pub saved: bool,
}
