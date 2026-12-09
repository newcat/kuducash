//! The reconcile operations' types (FEAT-RECONCILE; M7d plan, Task 4).

use ocash_app::reconcile::{
    ChangedStart, ReconcilePage, ReconcileQuery, ReconcileRow, ReconcileStart, ReconcileSummary,
    StatementInput,
};
use ocash_domain::ids::AccountId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::dto::account::StatementDto;
use crate::dto::register::RegisterEntryDto;
use crate::dto::sidebar::SignModeDto;
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText};

/// The statement as typed: in plain mode a Liability's balance is the amount owed.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementInputDto {
    pub date: DateText,
    pub balance: DecimalText,
    pub sign: SignModeDto,
}

impl TryFrom<&StatementInputDto> for StatementInput {
    type Error = ApiError;

    fn try_from(s: &StatementInputDto) -> Result<Self, ApiError> {
        Ok(StatementInput {
            date: s.date.parse("input.date")?,
            balance: s.balance.parse("input.balance")?,
            sign: s.sign.into(),
        })
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct ChangedStartDto {
    pub was: DecimalText,
    pub now: DecimalText,
}

impl From<ChangedStart> for ChangedStartDto {
    fn from(c: ChangedStart) -> Self {
        ChangedStartDto {
            was: c.was.into(),
            now: c.now.into(),
        }
    }
}

/// What the statement dialog shows (FEAT-RECONCILE 3.1, 3.2).
#[derive(Serialize, Deserialize, TS)]
pub struct ReconcileStartDto {
    pub default_date: DateText,
    /// The pending balance in the field's terms.
    pub field_balance: Option<DecimalText>,
    pub reconciled_balance: DecimalText,
    pub last: Option<StatementDto>,
    pub changed: Option<ChangedStartDto>,
    pub since: Option<i64>,
}

impl From<ReconcileStart> for ReconcileStartDto {
    fn from(s: ReconcileStart) -> Self {
        ReconcileStartDto {
            default_date: s.default_date.into(),
            field_balance: s.field_balance.map(Into::into),
            reconciled_balance: s.reconciled_balance.into(),
            last: s.last.as_ref().map(StatementDto::from),
            changed: s.changed.map(Into::into),
            since: s.since,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ReconcileQueryDto {
    pub account: IdText,
    pub sign: SignModeDto,
    pub include_later: bool,
    pub text: Option<String>,
    /// The filter text read as an amount with the user's locale, when it is one.
    pub amount: Option<DecimalText>,
}

impl TryFrom<&ReconcileQueryDto> for ReconcileQuery {
    type Error = ApiError;

    fn try_from(q: &ReconcileQueryDto) -> Result<Self, ApiError> {
        Ok(ReconcileQuery {
            account: q.account.parse("query.account").map(AccountId::from_uuid)?,
            sign: q.sign.into(),
            include_later: q.include_later,
            text: q.text.clone(),
            amount: q
                .amount
                .as_ref()
                .map(|a| a.parse("query.amount"))
                .transpose()?,
        })
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct ReconcileRowDto {
    pub entry: RegisterEntryDto,
    pub ticked: bool,
    pub later: bool,
}

impl From<&ReconcileRow> for ReconcileRowDto {
    fn from(r: &ReconcileRow) -> Self {
        ReconcileRowDto {
            entry: (&r.entry).into(),
            ticked: r.ticked,
            later: r.later,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct ReconcilePageDto {
    pub total: u64,
    pub matched: u64,
    pub offset: u64,
    pub rows: Vec<ReconcileRowDto>,
}

impl From<ReconcilePage> for ReconcilePageDto {
    fn from(p: ReconcilePage) -> Self {
        ReconcilePageDto {
            total: p.total,
            matched: p.matched,
            offset: p.offset,
            rows: p.rows.iter().map(Into::into).collect(),
        }
    }
}

/// The summary bar (FEAT-RECONCILE 4.3), stored sign.
#[derive(Serialize, Deserialize, TS)]
pub struct ReconcileSummaryDto {
    pub statement: StatementDto,
    pub commodity: IdText,
    pub starting: DecimalText,
    pub ticked_in: DecimalText,
    pub ticked_out: DecimalText,
    pub ending: DecimalText,
    pub difference: DecimalText,
    pub balanced: bool,
}

impl From<ReconcileSummary> for ReconcileSummaryDto {
    fn from(s: ReconcileSummary) -> Self {
        ReconcileSummaryDto {
            statement: (&s.statement).into(),
            commodity: s.commodity.as_uuid().into(),
            starting: s.starting.into(),
            ticked_in: s.ticked_in.into(),
            ticked_out: s.ticked_out.into(),
            ending: s.ending.into(),
            difference: s.difference.into(),
            balanced: s.balanced,
        }
    }
}

/// `today` is the device's local date.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ReconcileStartRequest {
    pub account: IdText,
    pub sign: SignModeDto,
    pub today: DateText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StartReconciliationRequest {
    pub account: IdText,
    pub input: StatementInputDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AccountRequest {
    pub account: IdText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ReconcilePageRequest {
    pub query: ReconcileQueryDto,
    pub offset: u64,
    pub limit: u32,
}

/// `include_later`: whether the rows after the statement date are shown and count.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ReconcileSummaryRequest {
    pub account: IdText,
    pub include_later: bool,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ReconcileAdjustmentRequest {
    pub account: IdText,
    pub category: IdText,
    pub description: String,
    pub include_later: bool,
    /// The difference the dialog showed and the user confirmed; the core refuses another.
    pub expected_difference: DecimalText,
}
