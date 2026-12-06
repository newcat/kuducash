//! Request bodies of the book-scoped and core operations. Field names follow the
//! application's parameters.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::account::{AccountDraftDto, AccountDto};
use super::book::BookSettingsDto;
use super::commodity::SecurityDraftDto;
use super::history::EntityRefDto;
use super::price::PriceDraftDto;
use super::register::RegisterOrderDto;
use super::sidebar::{CategoryPeriodDto, SignModeDto};
use super::transaction::TransactionDraftDto;
use crate::wire::{DateText, IdText, SecretText};

/// No parameters: `{}`.
#[derive(Serialize, Deserialize, TS, Default)]
#[serde(deny_unknown_fields)]
pub struct EmptyRequest {}

/// Just the id of the entity to act on.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct IdRequest {
    pub id: IdText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CreateTransactionRequest {
    pub draft: TransactionDraftDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CreateTransactionsRequest {
    pub drafts: Vec<TransactionDraftDto>,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UpdateTransactionRequest {
    pub id: IdText,
    pub draft: TransactionDraftDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct VoidTransactionRequest {
    pub id: IdText,
    pub reason: String,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CreateAccountRequest {
    pub draft: AccountDraftDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UpdateAccountRequest {
    pub account: AccountDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CreateSecurityRequest {
    pub draft: SecurityDraftDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetCommodityScaleRequest {
    pub id: IdText,
    pub scale: u8,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetPriceRequest {
    pub draft: PriceDraftDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UpdateSettingsRequest {
    pub settings: BookSettingsDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RenameBookRequest {
    pub name: String,
}

/// Removes the history recorded before `before` (UTC midnight).
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CompactHistoryRequest {
    pub before: DateText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RegisterPageRequest {
    pub account: IdText,
    pub order: RegisterOrderDto,
    pub offset: u64,
    pub limit: u32,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RegisterGoToDateRequest {
    pub account: IdText,
    pub order: RegisterOrderDto,
    pub date: DateText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RegisterPositionOfRequest {
    pub account: IdText,
    pub order: RegisterOrderDto,
    pub transaction: IdText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HistoryForRequest {
    pub entity: EntityRefDto,
    pub before_seq: Option<i64>,
    pub limit: u32,
}

/// `today` is the device's local date.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SidebarBalancesRequest {
    pub today: DateText,
    pub period: CategoryPeriodDto,
    pub sign_mode: SignModeDto,
    pub offset: u64,
    pub limit: u32,
}

/// The passphrase being typed, with the book name and file name for zxcvbn's
/// dictionaries (NFR-SECURITY 1.3).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct EstimatePassphraseRequest {
    pub passphrase: SecretText,
    pub book_name: String,
    pub file_name: String,
}
