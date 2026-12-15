//! The setup flow after creating a book: accounts with starting balances and categories
//! from a starter template (FEAT-BOOK-CREATE 3).

use kuducash_app::session::{SetUpAccountRow, StartingBalanceLabels};
use kuducash_app::templates::{TemplateKey, TemplateNode};
use kuducash_domain::account::AccountName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::account::{AccountClassDto, AccountKindDto};
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText};

/// One account of the "Your accounts" step. `starting_balance` uses the plain sign: what
/// you have is positive, what you owe on a liability is positive too (plan decision 4).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetUpAccountRowDto {
    pub name: String,
    pub class: AccountClassDto,
    pub kind: AccountKindDto,
    pub currency: String,
    pub starting_balance: Option<DecimalText>,
}

impl TryFrom<SetUpAccountRowDto> for SetUpAccountRow {
    type Error = ApiError;
    fn try_from(r: SetUpAccountRowDto) -> Result<SetUpAccountRow, ApiError> {
        Ok(SetUpAccountRow {
            name: AccountName::parse(&r.name).map_err(|e| ApiError::new(e.code()))?,
            class: r.class.into(),
            kind: r.kind.into(),
            currency: r.currency,
            starting_balance: r
                .starting_balance
                .map(|b| b.parse("starting_balance"))
                .transpose()?,
        })
    }
}

/// The localised names of the starting-balances account and transactions (plan decision 3).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StartingBalanceLabelsDto {
    pub account_name: String,
    pub description: String,
}

impl From<StartingBalanceLabelsDto> for StartingBalanceLabels {
    fn from(l: StartingBalanceLabelsDto) -> Self {
        StartingBalanceLabels {
            account_name: l.account_name,
            description: l.description,
        }
    }
}

/// `set_up_accounts`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetUpAccountsRequest {
    pub rows: Vec<SetUpAccountRowDto>,
    pub as_of: DateText,
    pub labels: StartingBalanceLabelsDto,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum TemplateKeyDto {
    Everyday,
    Minimal,
}

impl From<TemplateKeyDto> for TemplateKey {
    fn from(k: TemplateKeyDto) -> Self {
        match k {
            TemplateKeyDto::Everyday => TemplateKey::Everyday,
            TemplateKeyDto::Minimal => TemplateKey::Minimal,
        }
    }
}

/// A chosen category: its template slug and the (localised, maybe edited) name.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TemplateCategoryDto {
    pub slug: String,
    pub name: String,
}

/// `set_up_categories`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SetUpCategoriesRequest {
    pub template: TemplateKeyDto,
    pub categories: Vec<TemplateCategoryDto>,
}

/// `starter_template`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StarterTemplateRequest {
    pub template: TemplateKeyDto,
}

/// One category of a template; the UI names it with `template.category.<slug>`.
#[derive(Serialize, Deserialize, TS)]
pub struct TemplateNodeDto {
    pub slug: String,
    pub parent: Option<String>,
    pub class: AccountClassDto,
}

impl From<&TemplateNode> for TemplateNodeDto {
    fn from(n: &TemplateNode) -> Self {
        TemplateNodeDto {
            slug: n.slug.to_owned(),
            parent: n.parent.map(str::to_owned),
            class: n.class.into(),
        }
    }
}

/// A template's categories, parents before children.
#[derive(Serialize, Deserialize, TS)]
pub struct StarterTemplateDto {
    pub nodes: Vec<TemplateNodeDto>,
}
