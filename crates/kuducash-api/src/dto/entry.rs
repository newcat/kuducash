//! The register's entry form, conversion suggestions and QuickFill (FEAT-REGISTER 5–7,
//! M7b plan decisions 1–6).

use kuducash_app::queries::conversion::Conversion;
use kuducash_app::queries::entry::{EntryAmount, EntryForm, EntryFormView, EntryLine};
use kuducash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::id;
use super::sidebar::SignModeDto;
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText};

/// An amount of the form, signed in the register's display convention. `amount` is in
/// the split account's commodity, present exactly when it differs from the currency.
#[derive(Serialize, Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
pub struct EntryAmountDto {
    pub value: DecimalText,
    pub amount: Option<DecimalText>,
}

impl EntryAmountDto {
    fn parse(&self, field: &str) -> Result<EntryAmount, ApiError> {
        Ok(EntryAmount {
            value: self.value.parse(field)?,
            amount: self.amount.as_ref().map(|a| a.parse(field)).transpose()?,
        })
    }
}

impl From<&EntryAmount> for EntryAmountDto {
    fn from(a: &EntryAmount) -> Self {
        EntryAmountDto {
            value: a.value.into(),
            amount: a.amount.map(Into::into),
        }
    }
}

/// One line of the other side.
#[derive(Serialize, Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
pub struct EntryLineDto {
    pub split: Option<IdText>,
    pub account: IdText,
    pub portion: EntryAmountDto,
    pub memo: String,
}

impl From<&EntryLine> for EntryLineDto {
    fn from(l: &EntryLine) -> Self {
        EntryLineDto {
            split: l.split.map(|s| s.as_uuid().into()),
            account: l.account.as_uuid().into(),
            portion: (&l.portion).into(),
            memo: l.memo.clone(),
        }
    }
}

/// The register's form: a new transaction (`transaction` null) or an edit.
#[derive(Serialize, Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
pub struct EntryFormDto {
    pub transaction: Option<IdText>,
    pub account: IdText,
    /// The transaction currency the values are in: the stored one in a form from
    /// `entry_form` or `quickfill`; null in a new entry takes the register's.
    pub currency: Option<IdText>,
    pub sign: SignModeDto,
    pub post_date: DateText,
    pub number: Option<String>,
    pub description: String,
    pub total: EntryAmountDto,
    /// The memo of this account's split.
    pub memo: String,
    /// The transaction's notes (FEAT-REGISTER 5.2.7).
    pub notes: String,
    pub lines: Vec<EntryLineDto>,
}

impl TryFrom<&EntryFormDto> for EntryForm {
    type Error = ApiError;

    fn try_from(f: &EntryFormDto) -> Result<Self, ApiError> {
        Ok(EntryForm {
            transaction: f
                .transaction
                .as_ref()
                .map(|t| id(t, "form.transaction", TransactionId::from_uuid))
                .transpose()?,
            account: id(&f.account, "form.account", AccountId::from_uuid)?,
            currency: f
                .currency
                .as_ref()
                .map(|c| id(c, "form.currency", CommodityId::from_uuid))
                .transpose()?,
            sign: f.sign.into(),
            post_date: f.post_date.parse("form.post_date")?,
            number: f.number.clone(),
            description: f.description.clone(),
            total: f.total.parse("form.total")?,
            memo: f.memo.clone(),
            notes: f.notes.clone(),
            lines: f
                .lines
                .iter()
                .map(|l| {
                    Ok(EntryLine {
                        split: l
                            .split
                            .as_ref()
                            .map(|s| id(s, "form.lines.split", SplitId::from_uuid))
                            .transpose()?,
                        account: id(&l.account, "form.lines.account", AccountId::from_uuid)?,
                        portion: l.portion.parse("form.lines.portion")?,
                        memo: l.memo.clone(),
                    })
                })
                .collect::<Result<_, ApiError>>()?,
        })
    }
}

impl From<&EntryForm> for EntryFormDto {
    fn from(f: &EntryForm) -> Self {
        EntryFormDto {
            transaction: f.transaction.map(|t| t.as_uuid().into()),
            account: f.account.as_uuid().into(),
            currency: f.currency.map(|c| c.as_uuid().into()),
            sign: f.sign.into(),
            post_date: f.post_date.into(),
            number: f.number.clone(),
            description: f.description.clone(),
            total: (&f.total).into(),
            memo: f.memo.clone(),
            notes: f.notes.clone(),
            lines: f.lines.iter().map(Into::into).collect(),
        }
    }
}

/// A stored transaction as a form, and whether this account has a reconciled split in it.
#[derive(Serialize, Deserialize, TS)]
pub struct EntryFormViewDto {
    pub form: EntryFormDto,
    pub reconciled: bool,
}

impl From<EntryFormView> for EntryFormViewDto {
    fn from(v: EntryFormView) -> Self {
        EntryFormViewDto {
            form: (&v.form).into(),
            reconciled: v.reconciled,
        }
    }
}

/// A suggested converted amount (magnitudes) and the rate behind it.
#[derive(Serialize, Deserialize, TS)]
pub struct ConversionDto {
    pub rate: DecimalText,
    pub rate_date: DateText,
    pub value: DecimalText,
    pub amount: DecimalText,
}

impl From<Conversion> for ConversionDto {
    fn from(c: Conversion) -> Self {
        ConversionDto {
            rate: c.rate.into(),
            rate_date: c.rate_date.into(),
            value: c.value.into(),
            amount: c.amount.into(),
        }
    }
}
