//! Request bodies of the book-scoped and core operations. Field names follow the
//! application's parameters.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::account::{
    AccountDraftDto, AccountDto, ParentChoiceDto, StartingBalanceDto, TargetPurposeDto,
};
use super::book::BookSettingsDto;
use super::commodity::{SecurityAccountDto, SecurityDraftDto};
use super::price::PriceDraftDto;
use super::register::{RegisterQueryDto, RegisterScopeDto};
use super::search::SearchLanguageDto;
use super::setup::StartingBalanceLabelsDto;
use super::sidebar::{CategoryPeriodDto, SignModeDto};
use super::transaction::TransactionDraftDto;
use crate::wire::{DateText, DecimalText, IdText, SecretText, TimestampText};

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

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CreateAccountRequest {
    pub draft: AccountDraftDto,
    pub starting_balance: Option<StartingBalanceDto>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RenameAccountRequest {
    pub id: IdText,
    pub name: String,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct MoveAccountRequest {
    pub id: IdText,
    pub parent: Option<IdText>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetAccountHiddenRequest {
    pub id: IdText,
    pub hidden: bool,
}

/// Delete account… / Merge into… (FEAT-ACCOUNTS 7.2): where the account's splits and
/// sub-accounts go.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct DeleteAccountMovingRequest {
    pub id: IdText,
    pub transactions_to: Option<IdText>,
    pub children_to: Option<ParentChoiceDto>,
}

/// `today` is the device's local date.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AccountUsageRequest {
    pub id: IdText,
    pub today: DateText,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AccountTargetsRequest {
    pub id: IdText,
    pub purpose: TargetPurposeDto,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AccountNameFreeRequest {
    pub parent: Option<IdText>,
    pub name: String,
    pub except: Option<IdText>,
}

/// Adds (`transaction` null) or changes a starting balance; an amount of zero removes it.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetStartingBalanceRequest {
    pub account: IdText,
    pub transaction: Option<IdText>,
    pub amount: DecimalText,
    pub as_of: DateText,
    pub labels: StartingBalanceLabelsDto,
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
    /// May be left out: only the security is created.
    pub account: Option<SecurityAccountDto>,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UpdateSecurityRequest {
    pub id: IdText,
    pub draft: SecurityDraftDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct DeleteCommodityRequest {
    pub id: IdText,
    /// The number of prices the user agreed to delete with a security.
    pub prices: u64,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SecuritiesPageRequest {
    pub date: DateText,
    pub language: SearchLanguageDto,
    pub offset: u64,
    pub limit: u32,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SecurityUsageRequest {
    pub id: IdText,
    /// The device's local date, up to which balances count.
    pub today: DateText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SecurityScaleCheckRequest {
    pub id: IdText,
    pub scale: u8,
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
    /// The device's local date: a later price date is refused (FEAT-PRICES 5.1).
    pub not_after: Option<DateText>,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct EditPriceRequest {
    pub id: IdText,
    pub currency: IdText,
    pub date: DateText,
    pub value: DecimalText,
    pub not_after: Option<DateText>,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UserPriceOnRequest {
    pub commodity: IdText,
    pub currency: IdText,
    pub date: DateText,
    pub except: Option<IdText>,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PriceUpdatePageRequest {
    pub date: DateText,
    pub show_all: bool,
    pub offset: u64,
    pub limit: u32,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PriceUpdateRowRequest {
    pub commodity: IdText,
    pub date: DateText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PriceUpdatePositionRequest {
    pub date: DateText,
    pub show_all: bool,
    pub commodity: IdText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PriceListRequest {
    pub commodity: IdText,
    pub user_only: bool,
    pub offset: u64,
    pub limit: u32,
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

/// Removes the history recorded before `cutoff`, the start of `before` in the user's time
/// zone (FEAT-HISTORY 7.2).
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CompactHistoryRequest {
    pub before: DateText,
    pub cutoff: TimestampText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RegisterPageRequest {
    pub query: RegisterQueryDto,
    pub offset: u64,
    pub limit: u32,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RegisterGoToDateRequest {
    pub query: RegisterQueryDto,
    pub date: DateText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RegisterPositionOfRequest {
    pub query: RegisterQueryDto,
    pub transaction: IdText,
}

/// `today` is the device's local date.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RegisterSummaryRequest {
    pub scope: RegisterScopeDto,
    pub sign: SignModeDto,
    pub today: DateText,
}

/// Marks the account's splits in each transaction as cleared or not cleared.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetClearedRequest {
    pub account: IdText,
    pub transactions: Vec<IdText>,
    pub cleared: bool,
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

/// Saves the register's form (FEAT-REGISTER 5.5).
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SaveEntryRequest {
    pub form: crate::dto::entry::EntryFormDto,
    /// Marks a new transaction's split in the form's account as Cleared (FEAT-RECONCILE
    /// 5.1); ignored for an edit.
    pub cleared: bool,
}

/// The form of a stored transaction in an account's register.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct EntryFormRequest {
    pub transaction: IdText,
    pub account: IdText,
    pub sign: crate::dto::sidebar::SignModeDto,
}

/// A suggested converted amount: give exactly one of `value` and `amount`.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SuggestConversionRequest {
    pub commodity: IdText,
    pub currency: IdText,
    pub date: DateText,
    pub value: Option<DecimalText>,
    pub amount: Option<DecimalText>,
}

/// QuickFill's description suggestions (at most 8).
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct DescriptionSuggestionsRequest {
    pub account: IdText,
    pub query: String,
    pub limit: u32,
}

/// The fields QuickFill copies for a chosen description.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct QuickfillRequest {
    pub account: IdText,
    pub sign: crate::dto::sidebar::SignModeDto,
    pub description: String,
}
