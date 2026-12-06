//! Register pages with running balances (FEAT-REGISTER 2 and 11.1).

use std::collections::HashMap;

use jiff::civil::Date;
use ocash_domain::ids::{AccountId, TransactionId};
use ocash_domain::transaction::Transaction;
use rust_decimal::Decimal;

use crate::AppError;
use crate::history::EntityType;
use crate::ports::BookStore;
use crate::session::BookSession;

/// The most items a list query returns at once (NFR-PERFORMANCE 3.1).
pub const MAX_PAGE: u32 = 500;

/// The order of a register (FEAT-REGISTER 2.2).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum RegisterOrder {
    NewestFirst,
    OldestFirst,
}

/// One register row: the transaction, the sum of its splits in this account, and the
/// running balance after it.
#[derive(Clone, PartialEq, Eq)]
pub struct RegisterEntry {
    pub transaction: Transaction,
    pub amount: Decimal,
    pub balance: Decimal,
}

impl std::fmt::Debug for RegisterEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The transaction's own Debug is redacted (ocash-domain).
        f.debug_struct("RegisterEntry")
            .field("transaction", &self.transaction)
            .field("amount", &"[redacted]")
            .field("balance", &"[redacted]")
            .finish()
    }
}

/// A page of a register. `total` is the number of rows in the whole register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterPage {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<RegisterEntry>,
}

pub(crate) fn check_limit(limit: u32) -> Result<(), AppError> {
    if limit == 0 || limit > MAX_PAGE {
        Err(AppError::PageSize)
    } else {
        Ok(())
    }
}

/// A display position from a canonical (oldest-first) one, and back: the same mapping.
fn flip(order: RegisterOrder, total: u64, position: u64) -> u64 {
    match order {
        RegisterOrder::OldestFirst => position,
        RegisterOrder::NewestFirst => total.saturating_sub(1).saturating_sub(position),
    }
}

impl<S: BookStore> BookSession<S> {
    /// Rows `offset .. offset + limit` in display order, with their running balances.
    pub fn register_page(
        &self,
        account: AccountId,
        order: RegisterOrder,
        offset: u64,
        limit: u32,
    ) -> Result<RegisterPage, AppError> {
        check_limit(limit)?;
        self.store().read(|r| {
            if r.accounts_by_id(&[account])?.is_empty() {
                return Err(AppError::NotFound {
                    entity: EntityType::Account,
                });
            }
            let total = r.register_len(account)?;
            let (start, count) = match order {
                RegisterOrder::OldestFirst => (offset, u64::from(limit)),
                RegisterOrder::NewestFirst => {
                    let end = total.saturating_sub(offset);
                    let start = end.saturating_sub(u64::from(limit));
                    (start, end - start)
                }
            };
            let mut rows = if count == 0 || start >= total {
                Vec::new()
            } else {
                let count = u32::try_from(count).map_err(|_| AppError::PageSize)?;
                r.register_rows(account, start, count)?
            };
            if order == RegisterOrder::NewestFirst {
                rows.reverse();
            }
            let ids: Vec<TransactionId> = rows.iter().map(|row| row.transaction).collect();
            let mut by_id: HashMap<TransactionId, Transaction> = r
                .transactions(&ids)?
                .into_iter()
                .map(|t| (t.id, t))
                .collect();
            let mut entries = Vec::with_capacity(rows.len());
            for row in rows {
                let transaction = by_id.remove(&row.transaction).ok_or(AppError::NotFound {
                    entity: EntityType::Transaction,
                })?;
                entries.push(RegisterEntry {
                    transaction,
                    amount: row.amount,
                    balance: row.balance,
                });
            }
            Ok(RegisterPage {
                total,
                offset,
                rows: entries,
            })
        })
    }

    /// "Go to date…": the display position of the last transaction on or before `date`,
    /// whose running balance is the balance as of that date; the oldest transaction if
    /// there is none (FEAT-REGISTER open question, proposal accepted for M3).
    pub fn register_go_to_date(
        &self,
        account: AccountId,
        order: RegisterOrder,
        date: Date,
    ) -> Result<u64, AppError> {
        self.store().read(|r| {
            let total = r.register_len(account)?;
            let position = r.register_position_of_date(account, date)?.unwrap_or(0);
            Ok(flip(order, total, position))
        })
    }

    /// The display position of a transaction's row, if it has splits in the account.
    pub fn register_position_of(
        &self,
        account: AccountId,
        order: RegisterOrder,
        txn: TransactionId,
    ) -> Result<Option<u64>, AppError> {
        self.store().read(|r| {
            let total = r.register_len(account)?;
            Ok(r.register_position_of_txn(account, txn)?
                .map(|p| flip(order, total, p)))
        })
    }
}
