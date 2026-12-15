//! Transactions and splits.

use kuducash_app::session::{SplitDraft, TransactionDraft, TransactionEdit};
use kuducash_domain::ids::{AccountId, CommodityId, SplitId};
use kuducash_domain::transaction::{ReconcileState, Split, Transaction, VoidRecord};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::id;
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText, TimestampText};

/// A split's reconcile state (DOM-TRANSACTION rule 9).
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReconcileDto {
    NotReconciled,
    Cleared,
    Reconciled { on: DateText },
}

impl From<&ReconcileState> for ReconcileDto {
    fn from(r: &ReconcileState) -> Self {
        match r {
            ReconcileState::NotReconciled => ReconcileDto::NotReconciled,
            ReconcileState::Cleared => ReconcileDto::Cleared,
            ReconcileState::Reconciled { on } => ReconcileDto::Reconciled { on: (*on).into() },
        }
    }
}

impl ReconcileDto {
    fn parse(&self) -> Result<ReconcileState, ApiError> {
        Ok(match self {
            ReconcileDto::NotReconciled => ReconcileState::NotReconciled,
            ReconcileDto::Cleared => ReconcileState::Cleared,
            ReconcileDto::Reconciled { on } => ReconcileState::Reconciled {
                on: on.parse("reconcile.on")?,
            },
        })
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct SplitDto {
    pub id: IdText,
    pub account: IdText,
    pub value: DecimalText,
    pub amount: DecimalText,
    pub memo: String,
    pub action: Option<String>,
    pub reconcile: ReconcileDto,
    /// Read-only: the bank's id of the statement line behind this split.
    pub bank_ref: Option<String>,
}

impl From<&Split> for SplitDto {
    fn from(s: &Split) -> Self {
        SplitDto {
            id: s.id.as_uuid().into(),
            account: s.account.as_uuid().into(),
            value: s.value.into(),
            amount: s.amount.into(),
            memo: s.memo.clone(),
            action: s.action.clone(),
            reconcile: (&s.reconcile).into(),
            bank_ref: s.bank_ref.clone(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct SplitOriginalDto {
    pub split: IdText,
    pub value: DecimalText,
    pub amount: DecimalText,
}

#[derive(Serialize, Deserialize, TS)]
pub struct VoidDto {
    pub reason: String,
    pub voided_at: TimestampText,
    pub originals: Vec<SplitOriginalDto>,
}

impl From<&VoidRecord> for VoidDto {
    fn from(v: &VoidRecord) -> Self {
        VoidDto {
            reason: v.reason.clone(),
            voided_at: v.voided_at.into(),
            originals: v
                .originals
                .iter()
                .map(|o| SplitOriginalDto {
                    split: o.split.as_uuid().into(),
                    value: o.value.into(),
                    amount: o.amount.into(),
                })
                .collect(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct TransactionDto {
    pub id: IdText,
    pub currency: IdText,
    pub post_date: DateText,
    pub entered_at: TimestampText,
    pub number: Option<String>,
    pub description: String,
    pub notes: Option<String>,
    pub splits: Vec<SplitDto>,
    pub void: Option<VoidDto>,
}

impl From<&Transaction> for TransactionDto {
    fn from(t: &Transaction) -> Self {
        TransactionDto {
            id: t.id.as_uuid().into(),
            currency: t.currency.as_uuid().into(),
            post_date: t.post_date.into(),
            entered_at: t.entered_at.into(),
            number: t.number.clone(),
            description: t.description.clone(),
            notes: t.notes.clone(),
            splits: t.splits.iter().map(SplitDto::from).collect(),
            void: t.void.as_ref().map(VoidDto::from),
        }
    }
}

impl From<Transaction> for TransactionDto {
    fn from(t: Transaction) -> Self {
        TransactionDto::from(&t)
    }
}

/// A split as entered. `id` is absent for a new split.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SplitDraftDto {
    pub id: Option<IdText>,
    pub account: IdText,
    pub value: DecimalText,
    pub amount: DecimalText,
    pub memo: String,
    pub action: Option<String>,
    pub reconcile: ReconcileDto,
}

/// A transaction as entered.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TransactionDraftDto {
    pub currency: IdText,
    pub post_date: DateText,
    pub number: Option<String>,
    pub description: String,
    pub notes: Option<String>,
    pub splits: Vec<SplitDraftDto>,
}

impl TryFrom<TransactionDraftDto> for TransactionDraft {
    type Error = ApiError;

    fn try_from(t: TransactionDraftDto) -> Result<TransactionDraft, ApiError> {
        Ok(TransactionDraft {
            currency: id(&t.currency, "currency", CommodityId::from_uuid)?,
            post_date: t.post_date.parse("post_date")?,
            number: t.number,
            description: t.description,
            notes: t.notes,
            splits: t
                .splits
                .into_iter()
                .map(|s| {
                    Ok(SplitDraft {
                        id: s
                            .id
                            .as_ref()
                            .map(|i| id(i, "splits.id", SplitId::from_uuid))
                            .transpose()?,
                        account: id(&s.account, "splits.account", AccountId::from_uuid)?,
                        value: s.value.parse("splits.value")?,
                        amount: s.amount.parse("splits.amount")?,
                        memo: s.memo,
                        action: s.action,
                        reconcile: s.reconcile.parse()?,
                    })
                })
                .collect::<Result<_, ApiError>>()?,
        })
    }
}

/// An edited transaction, and whether a reconciled split changed (FEAT-REGISTER asks
/// before such edits).
#[derive(Serialize, Deserialize, TS)]
pub struct TransactionEditDto {
    pub transaction: TransactionDto,
    pub reconciled_split_changed: bool,
}

impl From<TransactionEdit> for TransactionEditDto {
    fn from(e: TransactionEdit) -> Self {
        TransactionEditDto {
            transaction: (&e.transaction).into(),
            reconciled_split_changed: e.reconciled_split_changed,
        }
    }
}
