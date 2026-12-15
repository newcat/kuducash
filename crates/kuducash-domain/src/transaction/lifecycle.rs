//! Void, unvoid, edit checks and the canonical order (DOM-TRANSACTION 13–19).

use std::cmp::Ordering;
use std::collections::HashMap;

use jiff::Timestamp;
use rust_decimal::Decimal;

use super::{ReconcileState, SplitOriginal, Transaction, TransactionError, VoidRecord};

/// What an allowed edit implies for the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditOutcome {
    /// A reconciled split was removed, or its account, value, amount or state changed.
    pub reconciled_split_changed: bool,
}

/// Voids `txn`: keeps the originals and the reason, and zeroes every value and amount.
pub fn void(
    txn: &Transaction,
    reason: &str,
    voided_at: Timestamp,
) -> Result<Transaction, TransactionError> {
    if txn.void.is_some() {
        return Err(TransactionError::AlreadyVoided);
    }
    if reason.trim().is_empty() {
        return Err(TransactionError::EmptyVoidReason);
    }
    let mut voided = txn.clone();
    let originals = txn
        .splits
        .iter()
        .map(|s| SplitOriginal {
            split: s.id,
            value: s.value,
            amount: s.amount,
        })
        .collect();
    for split in &mut voided.splits {
        split.value = Decimal::ZERO;
        split.amount = Decimal::ZERO;
    }
    voided.void = Some(VoidRecord {
        reason: reason.to_owned(),
        voided_at,
        originals,
    });
    Ok(voided)
}

/// Restores the original values and amounts exactly and removes the void record.
pub fn unvoid(txn: &Transaction) -> Result<Transaction, TransactionError> {
    let record = txn.void.as_ref().ok_or(TransactionError::NotVoided)?;
    let originals: HashMap<_, _> = record.originals.iter().map(|o| (o.split, o)).collect();
    let mut restored = txn.clone();
    for split in &mut restored.splits {
        if let Some(original) = originals.get(&split.id) {
            split.value = original.value;
            split.amount = original.amount;
        }
    }
    restored.void = None;
    Ok(restored)
}

/// Whether `old` may be replaced by `new`, and whether that touches a reconciled split.
/// The invariants of `new` are checked separately by `validate`.
pub fn check_edit(old: &Transaction, new: &Transaction) -> Result<EditOutcome, TransactionError> {
    if old.void.is_some() {
        return Err(TransactionError::VoidedNotEditable);
    }
    if old.id != new.id {
        return Err(TransactionError::IdChanged);
    }
    if old.entered_at != new.entered_at {
        return Err(TransactionError::EnteredAtChanged);
    }
    if new.void.is_some() {
        return Err(TransactionError::VoidChanged);
    }
    let reconciled_split_changed = old
        .splits
        .iter()
        .filter(|s| matches!(s.reconcile, ReconcileState::Reconciled { .. }))
        .any(
            |before| match new.splits.iter().find(|s| s.id == before.id) {
                None => true,
                Some(after) => {
                    after.account != before.account
                        || after.value != before.value
                        || after.amount != before.amount
                        || after.reconcile != before.reconcile
                }
            },
        );
    Ok(EditOutcome {
        reconciled_split_changed,
    })
}

/// The canonical order: post date, then entry time, then id (rule 19).
#[must_use]
pub fn canonical_cmp(a: &Transaction, b: &Transaction) -> Ordering {
    (a.post_date, a.entered_at, a.id).cmp(&(b.post_date, b.entered_at, b.id))
}
