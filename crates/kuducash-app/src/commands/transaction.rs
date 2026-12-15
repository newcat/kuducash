//! Transaction commands (DOM-TRANSACTION) with their derived prices (DOM-PRICE rule 5).

use std::collections::HashMap;

use kuducash_domain::ids::{AccountId, PriceId, SplitId, TransactionId};
use kuducash_domain::money::format_amount;
use kuducash_domain::price::{Price, transaction_prices};
use kuducash_domain::transaction::{self, ReconcileState, Split, Transaction};
use rust_decimal::Decimal;

use crate::context::StoreContext;
use crate::history::{Change, EntityState, EntityType, Summary};
use crate::ports::{BookStore, StoreRead};
use crate::session::{
    BookSession, Committed, Outcome, SplitDraft, TransactionDraft, TransactionEdit,
};
use crate::{AppError, Origin, summary};

/// The changes of one transaction change, in an order that keeps foreign keys valid:
/// price deletions, the transaction itself, then price updates and creations.
struct TransactionChanges {
    price_deletes: Vec<Change>,
    transaction: Change,
    price_upserts: Vec<Change>,
}

impl TransactionChanges {
    fn into_vec(self) -> Vec<Change> {
        let mut all = self.price_deletes;
        all.push(self.transaction);
        all.extend(self.price_upserts);
        all
    }
}

fn accounts_of(splits: impl IntoIterator<Item = AccountId>) -> Vec<AccountId> {
    let mut ids: Vec<AccountId> = splits.into_iter().collect();
    ids.sort();
    ids.dedup();
    ids
}

pub(crate) fn not_found() -> AppError {
    AppError::NotFound {
        entity: EntityType::Transaction,
    }
}

/// The summary of a transaction (decision 4 of the M3 plan): its description, the sum of
/// its positive split values, its currency and its post date.
pub(crate) fn transaction_summary(
    key: &str,
    txn: &Transaction,
    ctx: &StoreContext,
) -> Result<Summary, AppError> {
    let total = txn
        .splits
        .iter()
        .map(|s| s.value)
        .filter(|v| v.is_sign_positive() && !v.is_zero())
        .try_fold(Decimal::ZERO, Decimal::checked_add)
        .ok_or(AppError::Transaction(vec![
            transaction::TransactionError::Overflow,
        ]))?;
    let scale = ctx
        .commodities
        .get(&txn.currency)
        .map(|c| c.scale())
        .ok_or(AppError::Transaction(vec![
            transaction::TransactionError::UnknownCommodity,
        ]))?;
    let amount = format_amount(total, scale)
        .map_err(|_| AppError::Transaction(vec![transaction::TransactionError::Overflow]))?;
    Ok(Summary::new(key)
        .with("description", txn.description.clone())
        .with("amount", amount)
        .with("commodity", txn.currency.to_string())
        .with("date", txn.post_date.to_string()))
}

impl<S: BookStore> BookSession<S> {
    /// Builds a transaction from a draft. Split ids of `old` are kept where the draft
    /// names them; new splits get new ids.
    pub(crate) fn build_transaction(
        &self,
        id: TransactionId,
        entered_at: jiff::Timestamp,
        draft: TransactionDraft,
        old: Option<&Transaction>,
    ) -> Result<Transaction, AppError> {
        let mut splits = Vec::with_capacity(draft.splits.len());
        for s in draft.splits {
            let SplitDraft {
                id: split_id,
                account,
                value,
                amount,
                memo,
                action,
                reconcile,
            } = s;
            let split_id = match split_id {
                None => SplitId::from_uuid(self.new_id()?),
                Some(sid) if old.is_some_and(|o| o.splits.iter().any(|x| x.id == sid)) => sid,
                Some(_) => return Err(AppError::UnknownSplit),
            };
            // The bank reference belongs to the stored split: edits keep it, new and
            // duplicated splits start without one (FEAT-IMPORT-BANK-AC31).
            let bank_ref = old
                .and_then(|o| o.splits.iter().find(|x| x.id == split_id))
                .and_then(|x| x.bank_ref.clone());
            splits.push(Split {
                id: split_id,
                account,
                value,
                amount,
                memo,
                action,
                reconcile,
                bank_ref,
            });
        }
        Ok(Transaction {
            id,
            currency: draft.currency,
            post_date: draft.post_date,
            entered_at,
            number: draft.number,
            description: draft.description,
            notes: draft.notes,
            splits,
            void: None,
        })
    }

    /// The price changes that keep a transaction's derived prices in step with it
    /// (decision 3 of the M3 plan): matched by (commodity, currency), updated in place,
    /// created or deleted. A voided or deleted transaction has none.
    fn price_changes(
        &self,
        old_prices: Vec<Price>,
        txn: Option<&Transaction>,
        ctx: &StoreContext,
    ) -> Result<(Vec<Change>, Vec<Change>), AppError> {
        let wanted = match txn {
            Some(t) => transaction_prices(t, ctx).map_err(|e| AppError::Price(vec![e]))?,
            None => Vec::new(),
        };
        let mut old: HashMap<_, Price> = old_prices
            .into_iter()
            .map(|p| ((p.commodity, p.currency), p))
            .collect();
        let mut upserts = Vec::new();
        for tp in &wanted {
            let Some(t) = txn else { break };
            match old.remove(&(tp.commodity, tp.currency)) {
                Some(existing) => {
                    let updated = Price::from_transaction(existing.id, t, tp);
                    if updated != existing {
                        upserts.push(Change::update(
                            EntityState::Price(existing),
                            EntityState::Price(updated),
                        ));
                    }
                }
                None => {
                    let created =
                        Price::from_transaction(PriceId::from_uuid(self.new_id()?), t, tp);
                    upserts.push(Change::create(EntityState::Price(created)));
                }
            }
        }
        let mut deletes: Vec<Price> = old.into_values().collect();
        deletes.sort_by_key(|p| p.id);
        Ok((
            deletes
                .into_iter()
                .map(|p| Change::delete(EntityState::Price(p)))
                .collect(),
            upserts,
        ))
    }

    /// Validates a new transaction and builds its changes.
    pub(crate) fn new_transaction(
        &self,
        r: &dyn StoreRead,
        draft: TransactionDraft,
    ) -> Result<(Transaction, Vec<Change>, StoreContext), AppError> {
        self.new_transaction_with(r, draft, |_| {})
    }

    /// Like `new_transaction`, with `adjust` applied to the built transaction before it is
    /// validated (an import sets the bank references, which drafts don't carry).
    pub(crate) fn new_transaction_with(
        &self,
        r: &dyn StoreRead,
        draft: TransactionDraft,
        adjust: impl FnOnce(&mut Transaction),
    ) -> Result<(Transaction, Vec<Change>, StoreContext), AppError> {
        let ctx = StoreContext::load(r, &accounts_of(draft.splits.iter().map(|s| s.account)))?;
        let id = TransactionId::from_uuid(self.new_id()?);
        let mut txn = self.build_transaction(id, self.clock().now(), draft, None)?;
        adjust(&mut txn);
        transaction::validate(&txn, &ctx).map_err(AppError::Transaction)?;
        let (_, creates) = self.price_changes(Vec::new(), Some(&txn), &ctx)?;
        let changes = TransactionChanges {
            price_deletes: Vec::new(),
            transaction: Change::create(EntityState::Transaction(txn.clone())),
            price_upserts: creates,
        };
        Ok((txn, changes.into_vec(), ctx))
    }

    /// Replaces a stored transaction with `new` (an edit, void or unvoid) and moves its
    /// derived prices along.
    pub(crate) fn replace(
        &self,
        r: &dyn StoreRead,
        old: Transaction,
        new: &Transaction,
    ) -> Result<(Vec<Change>, StoreContext), AppError> {
        let ctx = StoreContext::load(
            r,
            &accounts_of(
                old.splits
                    .iter()
                    .chain(new.splits.iter())
                    .map(|s| s.account),
            ),
        )?;
        let old_prices = r.prices_for_transaction(old.id)?;
        let live = new.void.is_none().then_some(new);
        let (price_deletes, price_upserts) = self.price_changes(old_prices, live, &ctx)?;
        let changes = TransactionChanges {
            price_deletes,
            transaction: Change::update(
                EntityState::Transaction(old),
                EntityState::Transaction(new.clone()),
            ),
            price_upserts,
        };
        Ok((changes.into_vec(), ctx))
    }

    /// Creates a transaction; the entry time and the ids come from the system
    /// (DOM-TRANSACTION rule 1).
    pub fn create_transaction(
        &self,
        origin: Origin,
        draft: TransactionDraft,
    ) -> Result<Committed<Transaction>, AppError> {
        self.command(origin, "create_transaction", |w| {
            let (txn, changes, ctx) = self.new_transaction(w, draft)?;
            Ok(Outcome {
                summary: transaction_summary(summary::CREATE_TRANSACTION, &txn, &ctx)?,
                value: txn,
                changes,
            })
        })
    }

    /// Creates several transactions as one command with one history entry (for imports,
    /// DOM-HISTORY rule 4). If one fails, none is stored.
    pub fn create_transactions(
        &self,
        origin: Origin,
        drafts: Vec<TransactionDraft>,
    ) -> Result<Committed<Vec<Transaction>>, AppError> {
        self.command(origin, "create_transactions", |w| {
            let mut created = Vec::with_capacity(drafts.len());
            let mut changes = Vec::new();
            for (index, draft) in drafts.into_iter().enumerate() {
                let (txn, c, _) =
                    self.new_transaction(w, draft)
                        .map_err(|error| AppError::Batch {
                            index,
                            error: Box::new(error),
                        })?;
                created.push(txn);
                changes.extend(c);
            }
            Ok(Outcome {
                summary: Summary::new(summary::CREATE_TRANSACTIONS)
                    .with("count", created.len().to_string()),
                value: created,
                changes,
            })
        })
    }

    /// Edits a transaction (DOM-TRANSACTION rules 16 and 17). The entry time stays.
    pub fn update_transaction(
        &self,
        origin: Origin,
        id: TransactionId,
        draft: TransactionDraft,
    ) -> Result<Committed<TransactionEdit>, AppError> {
        self.command(origin, "update_transaction", |w| {
            let old = w.transaction(id)?.ok_or_else(not_found)?;
            self.edit_transaction(w, old, draft)
        })
    }

    /// The changes of an edit of `old` (DOM-TRANSACTION rules 16 and 17), shared by
    /// `update_transaction` and `save_entry`.
    pub(crate) fn edit_transaction(
        &self,
        r: &dyn StoreRead,
        old: Transaction,
        draft: TransactionDraft,
    ) -> Result<Outcome<TransactionEdit>, AppError> {
        let id = old.id;
        let new = self.build_transaction(id, old.entered_at, draft, Some(&old))?;
        let outcome =
            transaction::check_edit(&old, &new).map_err(|e| AppError::Transaction(vec![e]))?;
        let (changes, ctx) = self.replace(r, old, &new)?;
        transaction::validate(&new, &ctx).map_err(AppError::Transaction)?;
        Ok(Outcome {
            summary: transaction_summary(summary::UPDATE_TRANSACTION, &new, &ctx)?,
            value: TransactionEdit {
                transaction: new,
                reconciled_split_changed: outcome.reconciled_split_changed,
            },
            changes,
        })
    }

    /// Voids a transaction (DOM-TRANSACTION rule 13); its prices are removed.
    pub fn void_transaction(
        &self,
        origin: Origin,
        id: TransactionId,
        reason: &str,
    ) -> Result<Committed<Transaction>, AppError> {
        self.command(origin, "void_transaction", |w| {
            let old = w.transaction(id)?.ok_or_else(not_found)?;
            let voided = transaction::void(&old, reason, self.clock().now())
                .map_err(|e| AppError::Transaction(vec![e]))?;
            // The summary shows what was voided: the original amounts.
            let (changes, ctx) = self.replace(w, old.clone(), &voided)?;
            Ok(Outcome {
                summary: transaction_summary(summary::VOID_TRANSACTION, &old, &ctx)?,
                value: voided,
                changes,
            })
        })
    }

    /// Unvoids a transaction (DOM-TRANSACTION rule 14); its prices come back.
    pub fn unvoid_transaction(
        &self,
        origin: Origin,
        id: TransactionId,
    ) -> Result<Committed<Transaction>, AppError> {
        self.command(origin, "unvoid_transaction", |w| {
            let old = w.transaction(id)?.ok_or_else(not_found)?;
            let restored = transaction::unvoid(&old).map_err(|e| AppError::Transaction(vec![e]))?;
            let (changes, ctx) = self.replace(w, old, &restored)?;
            transaction::validate(&restored, &ctx).map_err(AppError::Transaction)?;
            Ok(Outcome {
                summary: transaction_summary(summary::UNVOID_TRANSACTION, &restored, &ctx)?,
                value: restored,
                changes,
            })
        })
    }

    /// Marks the splits of `account` in each transaction as Cleared (`cleared`) or Not
    /// reconciled, as one command (FEAT-REGISTER 10.9, FEAT-RECONCILE 4.5 and 4.6).
    /// Reconciled splits are refused, and then nothing changes.
    pub fn set_cleared(
        &self,
        origin: Origin,
        account: AccountId,
        transactions: &[TransactionId],
        cleared: bool,
    ) -> Result<Committed<Vec<Transaction>>, AppError> {
        let state = if cleared {
            ReconcileState::Cleared
        } else {
            ReconcileState::NotReconciled
        };
        self.command(origin, "set_cleared", |w| {
            let mut changes = Vec::new();
            let mut changed = Vec::with_capacity(transactions.len());
            for id in transactions {
                let old = w.transaction(*id)?.ok_or_else(not_found)?;
                let mut new = old.clone();
                // Reconciled splits are skipped; a row with only reconciled splits in the
                // account is refused (M7d plan decision 7).
                let mut open = new
                    .splits
                    .iter_mut()
                    .filter(|s| s.account == account)
                    .filter(|s| !matches!(s.reconcile, ReconcileState::Reconciled { .. }))
                    .peekable();
                if open.peek().is_none() && old.splits.iter().any(|s| s.account == account) {
                    return Err(AppError::ReconciledNotToggled);
                }
                for s in open {
                    s.reconcile = state;
                }
                let (c, _) = self.replace(w, old, &new)?;
                changes.extend(c);
                changed.push(new);
            }
            let key = if cleared {
                summary::MARK_CLEARED
            } else {
                summary::MARK_NOT_CLEARED
            };
            let mut summary = Summary::new(key).with("count", changed.len().to_string());
            if let [one] = changed.as_slice() {
                summary = summary.with("description", one.description.clone());
            }
            Ok(Outcome {
                summary,
                value: changed,
                changes,
            })
        })
    }

    /// Deletes a transaction and its prices (DOM-TRANSACTION rule 18). Undo restores
    /// both with their ids.
    pub fn delete_transaction(
        &self,
        origin: Origin,
        id: TransactionId,
    ) -> Result<Committed<()>, AppError> {
        self.command(origin, "delete_transaction", |w| {
            let old = w.transaction(id)?.ok_or_else(not_found)?;
            let ctx = StoreContext::load(w, &accounts_of(old.splits.iter().map(|s| s.account)))?;
            let summary = transaction_summary(summary::DELETE_TRANSACTION, &old, &ctx)?;
            let mut changes: Vec<Change> = w
                .prices_for_transaction(id)?
                .into_iter()
                .map(|p| Change::delete(EntityState::Price(p)))
                .collect();
            changes.push(Change::delete(EntityState::Transaction(old)));
            Ok(Outcome {
                value: (),
                summary,
                changes,
            })
        })
    }
}
