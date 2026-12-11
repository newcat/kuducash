//! Registers (FEAT-REGISTER §1–4, §8, §9, §11.1).

use ocash_app::queries::register::{
    RegisterEntry, RegisterFilter, RegisterOrder, RegisterPage, RegisterQuery, RegisterScope,
    RegisterSummary, RowStatus, SecurityColumns,
};
use ocash_domain::ids::AccountId;
use ocash_domain::search::SearchTerm;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::id;
use super::sidebar::{MoneyDto, SignModeDto};
use super::transaction::TransactionDto;
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText};

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum RegisterOrderDto {
    NewestFirst,
    OldestFirst,
}

impl From<RegisterOrderDto> for RegisterOrder {
    fn from(o: RegisterOrderDto) -> Self {
        match o {
            RegisterOrderDto::NewestFirst => RegisterOrder::NewestFirst,
            RegisterOrderDto::OldestFirst => RegisterOrder::OldestFirst,
        }
    }
}

/// A row's reconcile status: the lowest state of the scope's splits in it.
#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum RowStatusDto {
    NotReconciled,
    Cleared,
    Reconciled,
}

impl From<RowStatus> for RowStatusDto {
    fn from(s: RowStatus) -> Self {
        match s {
            RowStatus::NotReconciled => RowStatusDto::NotReconciled,
            RowStatus::Cleared => RowStatusDto::Cleared,
            RowStatus::Reconciled => RowStatusDto::Reconciled,
        }
    }
}

impl From<RowStatusDto> for RowStatus {
    fn from(s: RowStatusDto) -> Self {
        match s {
            RowStatusDto::NotReconciled => RowStatus::NotReconciled,
            RowStatusDto::Cleared => RowStatus::Cleared,
            RowStatusDto::Reconciled => RowStatus::Reconciled,
        }
    }
}

/// Which accounts a register shows (§8).
#[derive(Serialize, Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
pub struct RegisterScopeDto {
    pub account: IdText,
    pub include_subaccounts: bool,
}

impl RegisterScopeDto {
    pub fn parse(&self) -> Result<RegisterScope, ApiError> {
        Ok(RegisterScope {
            account: id(&self.account, "scope.account", AccountId::from_uuid)?,
            include_subaccounts: self.include_subaccounts,
        })
    }
}

/// A filter (§9). `amount` is the filter text read as an amount, when it is one.
#[derive(Serialize, Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
pub struct RegisterFilterDto {
    pub from: Option<DateText>,
    pub to: Option<DateText>,
    pub text: Option<String>,
    pub amount: Option<DecimalText>,
    pub status: Option<RowStatusDto>,
}

impl RegisterFilterDto {
    fn parse(&self) -> Result<RegisterFilter, ApiError> {
        Ok(RegisterFilter {
            from: self
                .from
                .as_ref()
                .map(|d| d.parse("filter.from"))
                .transpose()?,
            to: self.to.as_ref().map(|d| d.parse("filter.to")).transpose()?,
            // Temporary until Task 11 (search terms DTO): the whole text as one term.
            terms: match (self.text.as_deref(), &self.amount) {
                (Some(text), Some(amount)) => vec![SearchTerm::amount_word(
                    text,
                    amount.parse("filter.amount")?,
                )],
                (Some(text), None) => vec![SearchTerm::phrase(text)],
                (None, Some(amount)) => {
                    vec![SearchTerm::amount_word(
                        &amount.0,
                        amount.parse("filter.amount")?,
                    )]
                }
                (None, None) => Vec::new(),
            },
            status: self.status.map(Into::into),
        })
    }
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
pub struct RegisterQueryDto {
    pub scope: RegisterScopeDto,
    pub order: RegisterOrderDto,
    pub sign: SignModeDto,
    pub filter: Option<RegisterFilterDto>,
}

impl RegisterQueryDto {
    pub fn parse(&self) -> Result<RegisterQuery, ApiError> {
        Ok(RegisterQuery {
            scope: self.scope.parse()?,
            order: self.order.into(),
            sign: self.sign.into(),
            filter: self
                .filter
                .as_ref()
                .map(RegisterFilterDto::parse)
                .transpose()?,
        })
    }
}

/// The columns of a security's register (§3.3).
#[derive(Serialize, Deserialize, TS)]
pub struct SecurityColumnsDto {
    pub value: DecimalText,
    pub price: Option<DecimalText>,
}

impl From<&SecurityColumns> for SecurityColumnsDto {
    fn from(s: &SecurityColumns) -> Self {
        SecurityColumnsDto {
            value: s.value.into(),
            price: s.price.map(Into::into),
        }
    }
}

/// One row, in display signs (M7a plan decision 2).
#[derive(Serialize, Deserialize, TS)]
pub struct RegisterEntryDto {
    pub transaction: TransactionDto,
    pub amounts: Vec<MoneyDto>,
    pub balance: Option<DecimalText>,
    pub status: RowStatusDto,
    pub voided_amounts: Vec<MoneyDto>,
    pub security: Option<SecurityColumnsDto>,
    /// The lines of an expanded row (FEAT-REGISTER 2.7), empty when it can't expand.
    pub lines: Vec<RegisterLineDto>,
}

/// A line of an expanded row: a split of the row's transaction and its value in the
/// transaction currency, in display signs.
#[derive(Serialize, Deserialize, TS)]
pub struct RegisterLineDto {
    pub split: IdText,
    /// `None` for this register's own split, shown only for its memo (FEAT-REGISTER 2.7).
    pub value: Option<DecimalText>,
}

impl From<&RegisterEntry> for RegisterEntryDto {
    fn from(r: &RegisterEntry) -> Self {
        RegisterEntryDto {
            transaction: (&r.transaction).into(),
            amounts: r.amounts.iter().map(MoneyDto::from).collect(),
            balance: r.balance.map(Into::into),
            status: r.status.into(),
            voided_amounts: r.voided_amounts.iter().map(MoneyDto::from).collect(),
            security: r.security.as_ref().map(Into::into),
            lines: r
                .lines
                .iter()
                .map(|l| RegisterLineDto {
                    split: l.split.as_uuid().into(),
                    value: l.value.map(Into::into),
                })
                .collect(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct RegisterPageDto {
    pub total: u64,
    pub matched: u64,
    pub offset: u64,
    pub rows: Vec<RegisterEntryDto>,
}

impl From<RegisterPage> for RegisterPageDto {
    fn from(p: RegisterPage) -> Self {
        RegisterPageDto {
            total: p.total,
            matched: p.matched,
            offset: p.offset,
            rows: p.rows.iter().map(Into::into).collect(),
        }
    }
}

/// The summary strip (§1.3).
#[derive(Serialize, Deserialize, TS)]
pub struct RegisterSummaryDto {
    pub balance: Vec<MoneyDto>,
    pub cleared: Vec<MoneyDto>,
    pub including_upcoming: Option<Vec<MoneyDto>>,
    pub has_numbers: bool,
    pub mixed: bool,
}

impl From<RegisterSummary> for RegisterSummaryDto {
    fn from(s: RegisterSummary) -> Self {
        let list = |v: &[ocash_domain::money::Money]| v.iter().map(MoneyDto::from).collect();
        RegisterSummaryDto {
            balance: list(&s.balance),
            cleared: list(&s.cleared),
            including_upcoming: s.including_upcoming.as_deref().map(list),
            has_numbers: s.has_numbers,
            mixed: s.mixed,
        }
    }
}
