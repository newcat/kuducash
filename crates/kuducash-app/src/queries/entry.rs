//! The register's entry form in display terms, and its mapping to and from stored splits
//! (FEAT-REGISTER 4.2, 5.6 and 7.2; M7b plan decisions 1 and 3).
//!
//! The form shows this account's total with the direction of its register, and the lines
//! of the other side in the same convention: a receipt of −100.00 with lines −70.00 and
//! −18.00 has 12.00 left to assign. The core, not the UI, turns that into debit-positive
//! splits.

use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_domain::account::{Account, AccountClass};
use kuducash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use kuducash_domain::transaction::{ReconcileState, Transaction, TransactionError};
use rust_decimal::Decimal;

use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, StoreRead};
use crate::queries::sidebar::SignMode;
use crate::session::{BookSession, SplitDraft, TransactionDraft};

/// An amount of the form. `value` is in the transaction currency; `amount` is in the
/// split account's commodity, present exactly when that differs from the currency. Both
/// carry the sign of the register's display convention.
#[derive(Clone, PartialEq, Eq)]
pub struct EntryAmount {
    pub value: Decimal,
    pub amount: Option<Decimal>,
}

/// One line of the other side.
#[derive(Clone, PartialEq, Eq)]
pub struct EntryLine {
    /// The stored split this line edits, if any.
    pub split: Option<SplitId>,
    pub account: AccountId,
    pub portion: EntryAmount,
    pub memo: String,
}

/// The register's form: a new transaction, or an edit of `transaction`.
#[derive(Clone, PartialEq, Eq)]
pub struct EntryForm {
    pub transaction: Option<TransactionId>,
    /// The account whose register this is; its split is the total.
    pub account: AccountId,
    /// The transaction currency the values are in. An edit always keeps the stored one; a
    /// new entry without one takes the register's (FEAT-REGISTER 5.6), a copy (Duplicate,
    /// QuickFill) the one of the transaction it came from.
    pub currency: Option<CommodityId>,
    pub sign: SignMode,
    pub post_date: Date,
    pub number: Option<String>,
    pub description: String,
    pub total: EntryAmount,
    /// The memo of this account's split, edited in the split editor (FEAT-REGISTER 7.2).
    pub memo: String,
    /// The transaction's notes, the register's "Note" (FEAT-REGISTER 5.2.7), as typed.
    pub notes: String,
    pub lines: Vec<EntryLine>,
}

/// A stored transaction as a form, and whether this account has a reconciled split in
/// it (FEAT-REGISTER 10.5).
#[derive(Clone, PartialEq, Eq)]
pub struct EntryFormView {
    pub form: EntryForm,
    pub reconciled: bool,
}

// Amounts and descriptions are financial data (NFR-SECURITY 9).
impl std::fmt::Debug for EntryAmount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EntryAmount(..)")
    }
}

impl std::fmt::Debug for EntryLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntryLine")
            .field("split", &self.split)
            .field("account", &self.account)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for EntryForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntryForm")
            .field("transaction", &self.transaction)
            .field("account", &self.account)
            .field("lines", &self.lines.len())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for EntryFormView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntryFormView")
            .field("form", &self.form)
            .field("reconciled", &self.reconciled)
            .finish()
    }
}

/// Whether display signs negate stored ones for this class (DOM-ACCOUNT rule 17, the
/// rule M7a's register uses).
pub(crate) fn negates(class: AccountClass, sign: SignMode) -> bool {
    sign == SignMode::Plain && matches!(class, AccountClass::Income | AccountClass::Equity)
}

fn signed(v: Decimal, negate: bool) -> Decimal {
    if negate { -v } else { v }
}

fn overflow() -> AppError {
    AppError::Transaction(vec![TransactionError::Overflow])
}

fn account_not_found() -> AppError {
    AppError::NotFound {
        entity: EntityType::Account,
    }
}

/// The transaction currency of a new entry: the account's commodity when it's a
/// currency, otherwise the book's default currency (FEAT-REGISTER 5.6).
fn new_currency(r: &dyn StoreRead, account: &Account) -> Result<CommodityId, AppError> {
    let currency = r
        .commodities()?
        .into_iter()
        .find(|c| c.id() == account.commodity)
        .is_some_and(|c| c.is_currency());
    if currency {
        Ok(account.commodity)
    } else {
        Ok(r.settings()?.default_currency)
    }
}

/// `total − Σ portions`, in the display convention (decision 2).
pub(crate) fn remaining(form: &EntryForm) -> Result<Decimal, AppError> {
    form.lines.iter().try_fold(form.total.value, |acc, l| {
        acc.checked_sub(l.portion.value).ok_or_else(overflow)
    })
}

/// Builds the stored transaction draft of a form. `old` is the stored transaction of an
/// edit: its currency, split ids, actions and reconcile states are kept. Notes that are
/// empty or only blanks are stored as none; others as typed.
pub(crate) fn form_to_draft(
    r: &dyn StoreRead,
    form: &EntryForm,
    old: Option<&Transaction>,
) -> Result<TransactionDraft, AppError> {
    let account = r
        .accounts_by_id(&[form.account])?
        .into_iter()
        .next()
        .ok_or_else(account_not_found)?;
    let currency = match (old, form.currency) {
        (Some(t), _) => t.currency,
        (None, Some(c)) => c,
        (None, None) => new_currency(r, &account)?,
    };
    if !remaining(form)?.is_zero() {
        return Err(AppError::Unassigned);
    }
    let negate = negates(account.class, form.sign);
    let old_split = |id: Option<SplitId>| {
        old.and_then(|t| id.and_then(|id| t.splits.iter().find(|s| s.id == id)))
    };
    let own_id = old.and_then(|t| {
        t.splits
            .iter()
            .find(|s| s.account == form.account)
            .map(|s| s.id)
            // A line that already edits that split keeps it (a changed account).
            .filter(|id| form.lines.iter().all(|l| l.split != Some(*id)))
    });
    let mut splits = Vec::with_capacity(form.lines.len() + 1);
    let mut push = |id: Option<SplitId>, account: AccountId, a: &EntryAmount, memo: &str, flip| {
        let negate = negate != flip;
        let value = signed(a.value, negate);
        let amount = a.amount.map_or(value, |m| signed(m, negate));
        let kept = old_split(id);
        splits.push(SplitDraft {
            id,
            account,
            value,
            amount,
            memo: memo.to_owned(),
            action: kept.and_then(|s| s.action.clone()),
            reconcile: kept.map_or(ReconcileState::NotReconciled, |s| s.reconcile),
        });
    };
    push(own_id, form.account, &form.total, &form.memo, false);
    for l in &form.lines {
        // The other side is the negated value (FEAT-REGISTER 5.6).
        push(l.split, l.account, &l.portion, &l.memo, true);
    }
    Ok(TransactionDraft {
        currency,
        post_date: form.post_date,
        number: form.number.clone(),
        description: form.description.clone(),
        notes: (!form.notes.trim().is_empty()).then(|| form.notes.clone()),
        splits,
    })
}

/// The form of a stored transaction, seen from `account` (decision 3): its first split is
/// the total, every other split a line, so the form is lossless.
pub(crate) fn transaction_to_form(
    r: &dyn StoreRead,
    txn: &Transaction,
    account: AccountId,
    sign: SignMode,
) -> Result<EntryFormView, AppError> {
    if txn.void.is_some() {
        return Err(AppError::Transaction(vec![
            TransactionError::VoidedNotEditable,
        ]));
    }
    let mut ids: Vec<AccountId> = txn.splits.iter().map(|s| s.account).collect();
    ids.sort();
    ids.dedup();
    let accounts: HashMap<AccountId, Account> = r
        .accounts_by_id(&ids)?
        .into_iter()
        .map(|a| (a.id, a))
        .collect();
    let own = accounts.get(&account).ok_or(AppError::NotInTransaction)?;
    let own_index = txn
        .splits
        .iter()
        .position(|s| s.account == account)
        .ok_or(AppError::NotInTransaction)?;
    let negate = negates(own.class, sign);
    let to_amount = |i: usize, flip: bool| -> Result<EntryAmount, AppError> {
        let s = &txn.splits[i];
        let negate = negate != flip;
        let commodity = accounts
            .get(&s.account)
            .ok_or_else(account_not_found)?
            .commodity;
        Ok(EntryAmount {
            value: signed(s.value, negate),
            amount: (commodity != txn.currency).then(|| signed(s.amount, negate)),
        })
    };
    let own_split = &txn.splits[own_index];
    let mut lines = Vec::with_capacity(txn.splits.len() - 1);
    for (i, s) in txn.splits.iter().enumerate() {
        if i == own_index {
            continue;
        }
        lines.push(EntryLine {
            split: Some(s.id),
            account: s.account,
            portion: to_amount(i, true)?,
            memo: s.memo.clone(),
        });
    }
    Ok(EntryFormView {
        reconciled: txn.splits.iter().any(|s| {
            s.account == account && matches!(s.reconcile, ReconcileState::Reconciled { .. })
        }),
        form: EntryForm {
            transaction: Some(txn.id),
            account,
            currency: Some(txn.currency),
            sign,
            post_date: txn.post_date,
            number: txn.number.clone(),
            description: txn.description.clone(),
            total: to_amount(own_index, false)?,
            memo: own_split.memo.clone(),
            notes: txn.notes.clone().unwrap_or_default(),
            lines,
        },
    })
}

impl<S: BookStore> BookSession<S> {
    /// The form of a stored transaction for editing it in `account`'s register.
    pub fn entry_form(
        &self,
        transaction: TransactionId,
        account: AccountId,
        sign: SignMode,
    ) -> Result<EntryFormView, AppError> {
        self.store().read(|r| {
            let txn = r.transaction(transaction)?.ok_or(AppError::NotFound {
                entity: EntityType::Transaction,
            })?;
            transaction_to_form(r, &txn, account, sign)
        })
    }
}
