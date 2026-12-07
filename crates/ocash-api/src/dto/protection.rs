//! Protecting a book, changing its passphrase, removing protection and showing the
//! recovery key (FEAT-BOOK-ENCRYPTION, ADR 0011).

use ocash_app::rewrite::RewritePhase;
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
