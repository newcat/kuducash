//! Accounts.

use kuducash_app::queries::accounts::{AccountUsage, TargetPurpose};
use kuducash_app::session::{
    AccountDraft, CommodityChoice, ParentChoice, StartingBalance, StartingBalanceRow,
};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName, Statement};
use kuducash_domain::ids::{AccountId, CommodityId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::id;
use super::setup::StartingBalanceLabelsDto;
use super::sidebar::MoneyDto;
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText};

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum AccountClassDto {
    Asset,
    Liability,
    Equity,
    Income,
    Expense,
}

impl From<AccountClass> for AccountClassDto {
    fn from(c: AccountClass) -> Self {
        match c {
            AccountClass::Asset => AccountClassDto::Asset,
            AccountClass::Liability => AccountClassDto::Liability,
            AccountClass::Equity => AccountClassDto::Equity,
            AccountClass::Income => AccountClassDto::Income,
            AccountClass::Expense => AccountClassDto::Expense,
        }
    }
}

impl From<AccountClassDto> for AccountClass {
    fn from(c: AccountClassDto) -> Self {
        match c {
            AccountClassDto::Asset => AccountClass::Asset,
            AccountClassDto::Liability => AccountClass::Liability,
            AccountClassDto::Equity => AccountClass::Equity,
            AccountClassDto::Income => AccountClass::Income,
            AccountClassDto::Expense => AccountClass::Expense,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum AccountKindDto {
    Bank,
    Cash,
    Investment,
    Receivable,
    CreditCard,
    Loan,
    Payable,
    OpeningBalance,
    Category,
    Other,
}

impl From<AccountKind> for AccountKindDto {
    fn from(k: AccountKind) -> Self {
        match k {
            AccountKind::Bank => AccountKindDto::Bank,
            AccountKind::Cash => AccountKindDto::Cash,
            AccountKind::Investment => AccountKindDto::Investment,
            AccountKind::Receivable => AccountKindDto::Receivable,
            AccountKind::CreditCard => AccountKindDto::CreditCard,
            AccountKind::Loan => AccountKindDto::Loan,
            AccountKind::Payable => AccountKindDto::Payable,
            AccountKind::OpeningBalance => AccountKindDto::OpeningBalance,
            AccountKind::Category => AccountKindDto::Category,
            AccountKind::Other => AccountKindDto::Other,
        }
    }
}

impl From<AccountKindDto> for AccountKind {
    fn from(k: AccountKindDto) -> Self {
        match k {
            AccountKindDto::Bank => AccountKind::Bank,
            AccountKindDto::Cash => AccountKind::Cash,
            AccountKindDto::Investment => AccountKind::Investment,
            AccountKindDto::Receivable => AccountKind::Receivable,
            AccountKindDto::CreditCard => AccountKind::CreditCard,
            AccountKindDto::Loan => AccountKind::Loan,
            AccountKindDto::Payable => AccountKind::Payable,
            AccountKindDto::OpeningBalance => AccountKind::OpeningBalance,
            AccountKindDto::Category => AccountKind::Category,
            AccountKindDto::Other => AccountKind::Other,
        }
    }
}

/// A bank statement's date and ending balance (FEAT-RECONCILE).
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementDto {
    pub date: DateText,
    pub ending_balance: DecimalText,
}

impl From<&Statement> for StatementDto {
    fn from(s: &Statement) -> Self {
        StatementDto {
            date: s.date.into(),
            ending_balance: s.ending_balance.into(),
        }
    }
}

impl StatementDto {
    fn parse(&self, field: &str) -> Result<Statement, ApiError> {
        Ok(Statement {
            date: self.date.parse(field)?,
            ending_balance: self.ending_balance.parse(field)?,
        })
    }
}

/// An account with all its attributes; also the input of `update_account`.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AccountDto {
    pub id: IdText,
    pub name: String,
    pub class: AccountClassDto,
    pub kind: AccountKindDto,
    pub commodity: IdText,
    pub parent: Option<IdText>,
    pub placeholder: bool,
    pub hidden: bool,
    pub code: Option<String>,
    pub description: Option<String>,
    pub notes: Option<String>,
    pub last_statement: Option<StatementDto>,
    pub pending_statement: Option<StatementDto>,
    pub statement_ref: Option<String>,
    /// Whether the account has a saved CSV layout (the layout itself never travels in
    /// account DTOs); ignored when sent.
    pub csv_layout_saved: bool,
    /// When sent to `update_account`, removes the saved CSV layout with this edit; without
    /// it the stored layout stays. Always false when read.
    pub forget_csv_layout: bool,
}

impl From<&Account> for AccountDto {
    fn from(a: &Account) -> Self {
        AccountDto {
            id: a.id.as_uuid().into(),
            name: a.name.as_str().to_owned(),
            class: a.class.into(),
            kind: a.kind.into(),
            commodity: a.commodity.as_uuid().into(),
            parent: a.parent.map(|p| p.as_uuid().into()),
            placeholder: a.placeholder,
            hidden: a.hidden,
            code: a.code.clone(),
            description: a.description.clone(),
            notes: a.notes.clone(),
            last_statement: a.last_statement.as_ref().map(StatementDto::from),
            pending_statement: a.pending_statement.as_ref().map(StatementDto::from),
            statement_ref: a.statement_ref.clone(),
            csv_layout_saved: a.csv_layout.is_some(),
            forget_csv_layout: false,
        }
    }
}

impl From<Account> for AccountDto {
    fn from(a: Account) -> Self {
        AccountDto::from(&a)
    }
}

impl TryFrom<AccountDto> for Account {
    type Error = ApiError;

    fn try_from(a: AccountDto) -> Result<Account, ApiError> {
        Ok(Account {
            id: id(&a.id, "id", AccountId::from_uuid)?,
            name: AccountName::parse(&a.name).map_err(|e| ApiError::new(e.code()))?,
            class: a.class.into(),
            kind: a.kind.into(),
            commodity: id(&a.commodity, "commodity", CommodityId::from_uuid)?,
            parent: a
                .parent
                .as_ref()
                .map(|p| id(p, "parent", AccountId::from_uuid))
                .transpose()?,
            placeholder: a.placeholder,
            hidden: a.hidden,
            code: a.code,
            description: a.description,
            notes: a.notes,
            last_statement: a
                .last_statement
                .as_ref()
                .map(|s| s.parse("last_statement"))
                .transpose()?,
            pending_statement: a
                .pending_statement
                .as_ref()
                .map(|s| s.parse("pending_statement"))
                .transpose()?,
            statement_ref: a.statement_ref,
            // The edit keeps the stored layout (`update_account`).
            csv_layout: None,
        })
    }
}

/// The commodity of a new account: a currency by ISO code (created if needed) or an
/// existing commodity.
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CommodityChoiceDto {
    Currency { code: String },
    Existing { id: IdText },
}

/// A new account as entered.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AccountDraftDto {
    pub name: String,
    pub class: AccountClassDto,
    pub kind: Option<AccountKindDto>,
    pub commodity: CommodityChoiceDto,
    pub parent: Option<IdText>,
    pub placeholder: bool,
    pub hidden: bool,
    pub code: Option<String>,
    pub description: Option<String>,
    pub notes: Option<String>,
    pub statement_ref: Option<String>,
}

impl TryFrom<AccountDraftDto> for AccountDraft {
    type Error = ApiError;

    fn try_from(a: AccountDraftDto) -> Result<AccountDraft, ApiError> {
        Ok(AccountDraft {
            name: AccountName::parse(&a.name).map_err(|e| ApiError::new(e.code()))?,
            class: a.class.into(),
            kind: a.kind.map(Into::into),
            commodity: match a.commodity {
                CommodityChoiceDto::Currency { code } => CommodityChoice::Currency(code),
                CommodityChoiceDto::Existing { id: i } => {
                    CommodityChoice::Existing(id(&i, "commodity.id", CommodityId::from_uuid)?)
                }
            },
            parent: a
                .parent
                .as_ref()
                .map(|p| id(p, "parent", AccountId::from_uuid))
                .transpose()?,
            placeholder: a.placeholder,
            hidden: a.hidden,
            code: a.code,
            description: a.description,
            notes: a.notes,
            statement_ref: a.statement_ref,
        })
    }
}

/// A starting balance entered with a new account (FEAT-ACCOUNTS 4.1): the balance in
/// plain sign, which is the raw split amount for Asset and Liability accounts.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StartingBalanceDto {
    pub amount: DecimalText,
    pub as_of: DateText,
    pub labels: StartingBalanceLabelsDto,
}

impl StartingBalanceDto {
    pub(crate) fn parse(self) -> Result<StartingBalance, ApiError> {
        Ok(StartingBalance {
            amount: self.amount.parse("starting_balance.amount")?,
            as_of: self.as_of.parse("starting_balance.as_of")?,
            labels: self.labels.into(),
        })
    }
}

/// One starting-balance transaction (FEAT-ACCOUNTS 4.4).
#[derive(Serialize, TS)]
pub struct StartingBalanceRowDto {
    pub account: IdText,
    pub transaction: IdText,
    pub amount: DecimalText,
    pub date: DateText,
}

impl From<&StartingBalanceRow> for StartingBalanceRowDto {
    fn from(r: &StartingBalanceRow) -> Self {
        StartingBalanceRowDto {
            account: r.account.as_uuid().into(),
            transaction: r.transaction.as_uuid().into(),
            amount: r.amount.into(),
            date: r.date.into(),
        }
    }
}

/// How much an account holds (FEAT-ACCOUNTS 2.3, 6.2, 7.2).
#[derive(Serialize, TS)]
pub struct AccountUsageDto {
    pub transactions: u64,
    pub children: u64,
    pub balances: Vec<MoneyDto>,
}

impl From<&AccountUsage> for AccountUsageDto {
    fn from(u: &AccountUsage) -> Self {
        AccountUsageDto {
            transactions: u.transactions,
            children: u.children,
            balances: u.balances.iter().map(MoneyDto::from).collect(),
        }
    }
}

#[derive(Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum TargetPurposeDto {
    Parent,
    Transactions,
    Children,
    ReconcileAdjustment,
}

impl From<TargetPurposeDto> for TargetPurpose {
    fn from(p: TargetPurposeDto) -> Self {
        match p {
            TargetPurposeDto::Parent => TargetPurpose::Parent,
            TargetPurposeDto::Transactions => TargetPurpose::Transactions,
            TargetPurposeDto::Children => TargetPurpose::Children,
            TargetPurposeDto::ReconcileAdjustment => TargetPurpose::ReconcileAdjustment,
        }
    }
}

/// Where the sub-accounts of a deleted account go.
#[derive(Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParentChoiceDto {
    TopLevel,
    Account { id: IdText },
}

impl ParentChoiceDto {
    pub(crate) fn parse(&self) -> Result<ParentChoice, ApiError> {
        Ok(match self {
            ParentChoiceDto::TopLevel => ParentChoice::TopLevel,
            ParentChoiceDto::Account { id: i } => {
                ParentChoice::Account(id(i, "children_to.id", AccountId::from_uuid)?)
            }
        })
    }
}
