//! Transaction and split entities (DOM-TRANSACTION 1, 2, 13).

use std::fmt;

use jiff::Timestamp;
use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::ids::{AccountId, CommodityId, SplitId, TransactionId};

/// A split's reconciliation state. `Reconciled` carries the statement date, so the date
/// is present exactly when the state is reconciled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ReconcileState {
    #[default]
    NotReconciled,
    Cleared,
    Reconciled {
        on: Date,
    },
}

/// One line of a transaction: a value in the transaction currency and an amount in the
/// account's commodity, both debit-positive.
#[derive(Clone, PartialEq, Eq)]
pub struct Split {
    pub id: SplitId,
    pub account: AccountId,
    pub value: Decimal,
    pub amount: Decimal,
    pub memo: String,
    pub action: Option<String>,
    pub reconcile: ReconcileState,
    /// The bank's own id of the statement line this split was imported or matched from
    /// (DOM-TRANSACTION rule 2). 1–255 chars; never copied by QuickFill or duplicate.
    pub bank_ref: Option<String>,
}

/// A split's value and amount before voiding.
#[derive(Clone, PartialEq, Eq)]
pub struct SplitOriginal {
    pub split: SplitId,
    pub value: Decimal,
    pub amount: Decimal,
}

/// Why and when a transaction was voided, and what it was before.
#[derive(Clone, PartialEq, Eq)]
pub struct VoidRecord {
    pub reason: String,
    pub voided_at: Timestamp,
    pub originals: Vec<SplitOriginal>,
}

/// A transaction (DOM-TRANSACTION rule 1).
#[derive(Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: TransactionId,
    pub currency: CommodityId,
    pub post_date: Date,
    pub entered_at: Timestamp,
    pub number: Option<String>,
    pub description: String,
    pub notes: Option<String>,
    pub splits: Vec<Split>,
    pub void: Option<VoidRecord>,
}

const REDACTED: fmt::Arguments<'static> = format_args!("[redacted]");

impl fmt::Debug for Split {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Split")
            .field("id", &self.id)
            .field("account", &self.account)
            .field("value", &REDACTED)
            .field("amount", &REDACTED)
            .field("memo", &REDACTED)
            .field("action", &REDACTED)
            .field("reconcile", &self.reconcile)
            .field("bank_ref", &REDACTED)
            .finish()
    }
}

impl fmt::Debug for SplitOriginal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SplitOriginal")
            .field("split", &self.split)
            .field("value", &REDACTED)
            .field("amount", &REDACTED)
            .finish()
    }
}

impl fmt::Debug for VoidRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoidRecord")
            .field("reason", &REDACTED)
            .field("voided_at", &self.voided_at)
            .field("originals", &self.originals)
            .finish()
    }
}

impl fmt::Debug for Transaction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transaction")
            .field("id", &self.id)
            .field("currency", &self.currency)
            .field("post_date", &self.post_date)
            .field("entered_at", &self.entered_at)
            .field("number", &REDACTED)
            .field("description", &REDACTED)
            .field("notes", &REDACTED)
            .field("splits", &self.splits)
            .field("void", &self.void)
            .finish()
    }
}
