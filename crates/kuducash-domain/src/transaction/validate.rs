//! The invariants checked on every save (DOM-TRANSACTION 1–8).

use std::collections::HashMap;

use jiff::civil::{Date, date};
use rust_decimal::Decimal;

use super::{Transaction, TransactionError, VoidRecord};
use crate::account::{Account, AccountTree};
use crate::ids::{AccountId, CommodityId};
use crate::money::{Commodity, Money, exact_add};
use crate::text::char_len;

pub(crate) const FIRST_POST_DATE: Date = date(1900, 1, 1);
pub(crate) const LAST_POST_DATE: Date = date(9999, 12, 31);

/// The data beyond the transaction itself that validation needs.
pub trait TransactionContext {
    fn commodity(&self, id: CommodityId) -> Option<&Commodity>;
    fn account(&self, id: AccountId) -> Option<&Account>;
}

/// A context backed by the account tree and the book's commodities.
pub struct Catalog<'a> {
    pub tree: &'a AccountTree,
    pub commodities: &'a HashMap<CommodityId, Commodity>,
}

impl TransactionContext for Catalog<'_> {
    fn commodity(&self, id: CommodityId) -> Option<&Commodity> {
        self.commodities.get(&id)
    }

    fn account(&self, id: AccountId) -> Option<&Account> {
        self.tree.get(id)
    }
}

fn too_long(text: Option<&str>, max: usize) -> bool {
    text.is_some_and(|t| char_len(t) > max)
}

/// Checks every invariant and returns **all** violations, in a stable order:
/// transaction-level fields, then each split in order, then the balance.
pub fn validate(
    txn: &Transaction,
    ctx: &impl TransactionContext,
) -> Result<(), Vec<TransactionError>> {
    let mut errors = Vec::new();

    if txn.splits.len() < 2 {
        errors.push(TransactionError::TooFewSplits);
    }
    let currency = ctx.commodity(txn.currency);
    match currency {
        None => errors.push(TransactionError::UnknownCommodity),
        Some(c) if !c.is_currency() => errors.push(TransactionError::CurrencyNotACurrency),
        Some(_) => {}
    }
    if !(FIRST_POST_DATE..=LAST_POST_DATE).contains(&txn.post_date) {
        errors.push(TransactionError::PostDateOutOfRange);
    }
    if too_long(txn.number.as_deref(), 32) {
        errors.push(TransactionError::FieldTooLong { field: "number" });
    }
    if too_long(Some(&txn.description), 500) {
        errors.push(TransactionError::FieldTooLong {
            field: "description",
        });
    }

    for (index, split) in txn.splits.iter().enumerate() {
        if txn.splits[..index]
            .iter()
            .any(|earlier| earlier.id == split.id)
        {
            errors.push(TransactionError::DuplicateSplitId { split: index });
        }
        if too_long(Some(&split.memo), 500) {
            errors.push(TransactionError::FieldTooLong { field: "memo" });
        }
        if split
            .bank_ref
            .as_deref()
            .is_some_and(|r| r.is_empty() || char_len(r) > 255)
        {
            errors.push(TransactionError::BankRefLength);
        }
        if too_long(split.action.as_deref(), 32) {
            errors.push(TransactionError::FieldTooLong { field: "action" });
        }
        if let Some(c) = currency
            && Money::new(split.value, c.id()).validate_for(c).is_err()
        {
            errors.push(TransactionError::ValuePrecision { split: index });
        }
        let Some(account) = ctx.account(split.account) else {
            errors.push(TransactionError::UnknownAccount { split: index });
            continue;
        };
        if account.placeholder {
            errors.push(TransactionError::PlaceholderAccount { split: index });
        }
        match ctx.commodity(account.commodity) {
            None => errors.push(TransactionError::UnknownCommodity),
            Some(c) => {
                if Money::new(split.amount, c.id()).validate_for(c).is_err() {
                    errors.push(TransactionError::AmountPrecision { split: index });
                }
            }
        }
        if account.commodity == txn.currency && split.amount != split.value {
            errors.push(TransactionError::AmountNotEqualValue { split: index });
        }
        let both_non_zero = !split.value.is_zero() && !split.amount.is_zero();
        if both_non_zero && split.value.is_sign_negative() != split.amount.is_sign_negative() {
            errors.push(TransactionError::InconsistentSigns { split: index });
        }
    }

    let total = txn
        .splits
        .iter()
        .try_fold(Decimal::ZERO, |total, split| exact_add(total, split.value));
    match total {
        Ok(sum) if !sum.is_zero() => errors.push(TransactionError::Unbalanced { imbalance: sum }),
        Ok(_) => {}
        Err(_) => errors.push(TransactionError::Overflow),
    }

    if let Some(record) = &txn.void {
        if txn
            .splits
            .iter()
            .any(|s| !s.value.is_zero() || !s.amount.is_zero())
        {
            errors.push(TransactionError::VoidedWithValues);
        }
        if !void_record_matches(txn, record) {
            errors.push(TransactionError::InvalidVoidRecord);
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// The originals name each split exactly once and their values balance, so unvoiding
/// yields a balanced transaction (DOM-TRANSACTION 13, 14).
fn void_record_matches(txn: &Transaction, record: &VoidRecord) -> bool {
    let same_splits = record.originals.len() == txn.splits.len()
        && txn
            .splits
            .iter()
            .all(|s| record.originals.iter().filter(|o| o.split == s.id).count() == 1);
    let balanced = record
        .originals
        .iter()
        .try_fold(Decimal::ZERO, |total, o| exact_add(total, o.value))
        .is_ok_and(|sum| sum.is_zero());
    same_splits && balanced
}
