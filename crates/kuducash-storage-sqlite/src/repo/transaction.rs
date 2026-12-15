use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use kuducash_domain::transaction::{ReconcileState, Split, SplitOriginal, Transaction, VoidRecord};
use rusqlite::{OptionalExtension, params};
use rust_decimal::Decimal;

use super::{account, commodity_scale, corrupt, expect_one, parse_id, scale_from_column};
use crate::StorageError;
use crate::book::{BookReader, BookWriter};
use crate::codec;
use crate::sql::queries;
use crate::{checkpoint, text_index};

impl BookReader<'_> {
    /// A transaction with its splits in position order, or `None`.
    pub fn transaction(&self, id: TransactionId) -> Result<Option<Transaction>, StorageError> {
        let conn = self.conn();
        let row = conn
            .query_row(queries::SELECT_TXN, [id.to_string()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, u8>(8)?,
                ))
            })
            .optional()?;
        let Some((
            currency,
            post_date,
            entered_at,
            number,
            description,
            notes,
            reason,
            voided_at,
            scale,
        )) = row
        else {
            return Ok(None);
        };
        let value_scale = scale_from_column(scale, "commodity")?;

        let mut stmt = conn.prepare(queries::SELECT_SPLITS_OF_TXN)?;
        let rows = stmt.query_map([id.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, u8>(10)?,
                r.get::<_, Option<String>>(11)?,
            ))
        })?;
        let mut splits = Vec::new();
        let mut originals = Vec::new();
        for row in rows {
            let (
                split_id,
                account_id,
                value,
                amount,
                memo,
                action,
                state,
                reconciled_on,
                void_value,
                void_amount,
                scale,
                bank_ref,
            ) = row?;
            let amount_scale = scale_from_column(scale, "commodity")?;
            let split_id = parse_id(&split_id, SplitId::parse, "split", "id")?;
            let reconciled_on = reconciled_on
                .map(|d| codec::parse_date(&d).ok_or_else(|| corrupt("split", "reconciled_on")))
                .transpose()?;
            splits.push(Split {
                id: split_id,
                account: parse_id(&account_id, AccountId::parse, "split", "account_id")?,
                value: codec::parse_amount_column(&value, value_scale, "split", "value")?,
                amount: codec::parse_amount_column(&amount, amount_scale, "split", "amount")?,
                memo,
                action,
                reconcile: codec::reconcile_state_from_text(&state, reconciled_on)
                    .ok_or_else(|| corrupt("split", "reconcile_state"))?,
                bank_ref,
            });
            match (void_value, void_amount) {
                (None, None) => {}
                (Some(v), Some(a)) => originals.push(SplitOriginal {
                    split: split_id,
                    value: codec::parse_amount_column(&v, value_scale, "split", "void_value")?,
                    amount: codec::parse_amount_column(&a, amount_scale, "split", "void_amount")?,
                }),
                _ => return Err(corrupt("split", "void_amount")),
            }
        }
        let void = match (reason, voided_at) {
            (None, None) if originals.is_empty() => None,
            (Some(reason), Some(at)) => Some(VoidRecord {
                reason,
                voided_at: codec::parse_timestamp(&at)
                    .ok_or_else(|| corrupt("txn", "voided_at"))?,
                originals,
            }),
            _ => return Err(corrupt("txn", "void_reason")),
        };
        Ok(Some(Transaction {
            id,
            currency: parse_id(&currency, CommodityId::parse, "txn", "currency_id")?,
            post_date: codec::parse_date(&post_date).ok_or_else(|| corrupt("txn", "post_date"))?,
            entered_at: codec::parse_timestamp(&entered_at)
                .ok_or_else(|| corrupt("txn", "entered_at"))?,
            number,
            description,
            notes,
            splits,
            void,
        }))
    }

    /// An account's split dates and amounts in canonical order.
    pub fn account_split_amounts(
        &self,
        id: AccountId,
    ) -> Result<Vec<(Date, Decimal)>, StorageError> {
        let mut stmt = self.conn().prepare(queries::SELECT_ACCOUNT_SPLIT_AMOUNTS)?;
        let rows = stmt.query_map([id.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, u8>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (date, amount, scale) = row?;
            let scale = scale_from_column(scale, "commodity")?;
            out.push((
                codec::parse_date(&date).ok_or_else(|| corrupt("split", "ord_post_date"))?,
                codec::parse_amount_column(&amount, scale, "split", "amount")?,
            ));
        }
        Ok(out)
    }

    /// The distinct transactions with a split in any of `accounts`, in canonical order.
    pub fn transactions_with_splits_in(
        &self,
        accounts: &[AccountId],
    ) -> Result<Vec<TransactionId>, StorageError> {
        let mut keys = std::collections::BTreeSet::new();
        let mut stmt = self.conn().prepare_cached(queries::SELECT_ACCOUNT_TXNS)?;
        for a in accounts {
            let rows = stmt.query_map([a.to_string()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            for row in rows {
                keys.insert(row?);
            }
        }
        keys.into_iter()
            .map(|(_, _, id)| parse_id(&id, TransactionId::parse, "split", "txn_id"))
            .collect()
    }

    /// The ids of the `limit` transactions entered last: newest `entered_at` first,
    /// ties by id descending. Voided transactions are included.
    pub fn recent_transaction_ids(&self, limit: u32) -> Result<Vec<TransactionId>, StorageError> {
        let mut stmt = self.conn().prepare_cached(queries::SELECT_RECENT_TXN_IDS)?;
        let rows = stmt.query_map([limit], |r| r.get::<_, String>(0))?;
        rows.map(|id| parse_id(&id?, TransactionId::parse, "txn", "id"))
            .collect()
    }

    /// The number of distinct transactions with a split in `account`.
    pub fn transaction_count(&self, account: AccountId) -> Result<u64, StorageError> {
        let n: i64 =
            self.conn()
                .query_row(queries::COUNT_ACCOUNT_TXNS, [account.to_string()], |r| {
                    r.get(0)
                })?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    /// Splits whose ordering copies differ from their transaction (DOM-DATA-MODEL-AC7).
    #[doc(hidden)]
    pub fn count_ordering_mismatches_for_tests(&self) -> Result<i64, StorageError> {
        Ok(self
            .conn()
            .query_row(queries::COUNT_ORDERING_MISMATCHES, [], |r| r.get(0))?)
    }
}

impl BookWriter<'_> {
    pub fn insert_transaction(&self, t: &Transaction) -> Result<(), StorageError> {
        self.write_txn_row(queries::INSERT_TXN, t)?;
        self.insert_splits(t)?;
        text_index::index_txn(self.conn(), &t.id.to_string())?;
        checkpoint::invalidate_txn(self.conn(), t.id)
    }

    /// Replaces the transaction row and all its splits.
    pub fn replace_transaction(&self, t: &Transaction) -> Result<(), StorageError> {
        checkpoint::invalidate_txn(self.conn(), t.id)?;
        let old_words = text_index::drop_postings(self.conn(), &t.id.to_string())?;
        expect_one(self.write_txn_row(queries::UPDATE_TXN, t)?)?;
        self.conn()
            .execute(queries::DELETE_SPLITS_OF_TXN, [t.id.to_string()])?;
        self.insert_splits(t)?;
        text_index::index_txn(self.conn(), &t.id.to_string())?;
        text_index::delete_orphans(self.conn(), &old_words)?;
        checkpoint::invalidate_txn(self.conn(), t.id)
    }

    /// Deletes a transaction and (by cascade) its splits. Its transaction prices must be
    /// deleted first; otherwise this is a constraint error.
    pub fn delete_transaction(&self, id: TransactionId) -> Result<(), StorageError> {
        checkpoint::invalidate_txn(self.conn(), id)?;
        text_index::unindex_txn(self.conn(), &id.to_string())?;
        expect_one(self.conn().execute(queries::DELETE_TXN, [id.to_string()])?)
    }

    fn write_txn_row(&self, sql: &str, t: &Transaction) -> Result<usize, StorageError> {
        let (reason, voided_at) = match &t.void {
            None => (None, None),
            Some(v) => (
                Some(v.reason.as_str()),
                Some(codec::format_timestamp(v.voided_at)?),
            ),
        };
        Ok(self.conn().execute(
            sql,
            params![
                t.id.to_string(),
                t.currency.to_string(),
                codec::format_date(t.post_date),
                codec::format_timestamp(t.entered_at)?,
                t.number,
                t.description,
                t.notes,
                reason,
                voided_at,
            ],
        )?)
    }

    fn insert_splits(&self, t: &Transaction) -> Result<(), StorageError> {
        let conn = self.conn();
        let value_scale = commodity_scale(conn, &t.currency.to_string())?;
        let post_date = codec::format_date(t.post_date);
        let entered_at = codec::format_timestamp(t.entered_at)?;
        let originals: HashMap<SplitId, &SplitOriginal> = t
            .void
            .iter()
            .flat_map(|v| v.originals.iter().map(|o| (o.split, o)))
            .collect();
        for (position, s) in t.splits.iter().enumerate() {
            let amount_scale = account::scale_of(conn, s.account)?;
            let (void_value, void_amount) = match originals.get(&s.id) {
                None => (None, None),
                Some(o) => (
                    Some(codec::format_amount_column(o.value, value_scale)?),
                    Some(codec::format_amount_column(o.amount, amount_scale)?),
                ),
            };
            let reconciled_on = match s.reconcile {
                ReconcileState::Reconciled { on } => Some(codec::format_date(on)),
                ReconcileState::NotReconciled | ReconcileState::Cleared => None,
            };
            conn.execute(
                queries::INSERT_SPLIT,
                params![
                    s.id.to_string(),
                    t.id.to_string(),
                    i64::try_from(position).map_err(|_| StorageError::InvalidInput)?,
                    s.account.to_string(),
                    codec::format_amount_column(s.value, value_scale)?,
                    codec::format_amount_column(s.amount, amount_scale)?,
                    s.memo,
                    s.action,
                    codec::reconcile_state_to_text(&s.reconcile),
                    reconciled_on,
                    void_value,
                    void_amount,
                    post_date,
                    entered_at,
                    s.bank_ref,
                ],
            )?;
        }
        Ok(())
    }
}
