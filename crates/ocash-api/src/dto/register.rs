//! Register pages (FEAT-REGISTER §2.1, §11.1).

use ocash_app::queries::register::{RegisterEntry, RegisterOrder, RegisterPage};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::transaction::TransactionDto;
use crate::wire::DecimalText;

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

/// One row: the transaction, the sum of its splits in this account, and the running
/// balance after it.
#[derive(Serialize, Deserialize, TS)]
pub struct RegisterEntryDto {
    pub transaction: TransactionDto,
    pub amount: DecimalText,
    pub balance: DecimalText,
}

#[derive(Serialize, Deserialize, TS)]
pub struct RegisterPageDto {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<RegisterEntryDto>,
}

impl From<RegisterPage> for RegisterPageDto {
    fn from(p: RegisterPage) -> Self {
        RegisterPageDto {
            total: p.total,
            offset: p.offset,
            rows: p
                .rows
                .into_iter()
                .map(|r: RegisterEntry| RegisterEntryDto {
                    transaction: (&r.transaction).into(),
                    // Until M7a Task 4 replaces this DTO with the full row.
                    amount: r
                        .amounts
                        .first()
                        .map_or(rust_decimal::Decimal::ZERO, |m| m.amount())
                        .into(),
                    balance: r.balance.unwrap_or_default().into(),
                })
                .collect(),
        }
    }
}
