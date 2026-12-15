//! Reading the history (DOM-HISTORY rule 14).

use crate::AppError;
use std::collections::{BTreeSet, HashMap};

use kuducash_domain::account::{Account, AccountClass};
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_domain::price::PriceSource;

use jiff::Timestamp;
use jiff::civil::Date;

use crate::commands::compaction::compaction_cutoff;
use crate::history::{
    Change, ChangePage, ChangeView, DeletedRef, EntityRef, EntityState, EntityType, EntryDetails,
    EntryHeader, HistoryEntry, HistoryFilter, HistoryFloor, HistoryQuery, HistoryRow, ItemEntry,
    ItemHistory, ReconciliationPoint, Seq, ShownLine,
};
use crate::ports::BookStore;
use crate::ports::StoreRead;
use crate::queries::register::check_limit;
use crate::queries::sidebar::SignMode;
use crate::session::BookSession;

/// Reconciled-since is defined per account (FEAT-HISTORY 6.2).
fn check_filter(filter: &HistoryFilter) -> Result<(), AppError> {
    if filter.reconciled_since.is_some() && filter.account.is_none() {
        return Err(AppError::InvalidRequest {
            code: "app.reconciled_needs_account",
        });
    }
    Ok(())
}

impl<S: BookStore> BookSession<S> {
    /// A page of the book-wide history, newest first (at most 500 entries), filtered
    /// (FEAT-HISTORY 3.2, 6 and 8.1).
    pub fn history(&self, query: &HistoryQuery) -> Result<Vec<HistoryRow>, AppError> {
        check_limit(query.limit)?;
        check_filter(&query.filter)?;
        self.store().read(|r| r.history_rows(query))
    }

    /// The number of entries newer than `after_seq` that match `filter` (FEAT-HISTORY 3.6).
    pub fn history_newer_count(
        &self,
        after_seq: Seq,
        filter: &HistoryFilter,
    ) -> Result<u64, AppError> {
        check_filter(filter)?;
        self.store()
            .read(|r| r.history_newer_count(after_seq, filter))
    }

    /// The newest `limit` entries that touched one entity, before `before_seq` if given,
    /// oldest first, each with that entity's changes.
    pub fn history_for(
        &self,
        entity: &EntityRef,
        before_seq: Option<Seq>,
        limit: u32,
    ) -> Result<Vec<HistoryEntry>, AppError> {
        check_limit(limit)?;
        let mut page = self
            .store()
            .read(|r| r.history_for_page(entity, before_seq, limit))?;
        page.reverse();
        let mut out = Vec::with_capacity(page.len());
        for (row, changes) in page {
            let stored = self
                .store()
                .read(|r| r.history_entry(row.seq))?
                .ok_or(AppError::EntryNotFound)?;
            out.push(HistoryEntry {
                seq: row.seq,
                id: stored.id,
                has_details: stored.has_details,
                recorded_at: row.recorded_at,
                kind: row.kind,
                command: row.command,
                origin: row.origin,
                summary: row.summary,
                target: row.target,
                changes,
            });
        }
        Ok(out)
    }

    /// How many entries shortening before `cutoff`, the start of `date` in the user's time
    /// zone, would remove (FEAT-HISTORY 7.2, 8.4).
    pub fn history_count_before(&self, date: Date, cutoff: Timestamp) -> Result<u64, AppError> {
        let cutoff = compaction_cutoff(date, cutoff)?;
        self.store().read(|r| r.history_count_before(cutoff))
    }

    /// When the history was last shortened, from the newest `compact_history` entry.
    pub fn history_floor(&self) -> Result<Option<HistoryFloor>, AppError> {
        let query = HistoryQuery {
            before_seq: None,
            limit: 1,
            filter: HistoryFilter {
                command: Some("compact_history".into()),
                ..HistoryFilter::default()
            },
        };
        let Some(row) = self.store().read(|r| r.history_rows(&query))?.pop() else {
            return Ok(None);
        };
        let before = row
            .summary
            .params
            .get("before")
            .and_then(|d| d.parse::<Date>().ok())
            .ok_or(AppError::HistoryMismatch)?;
        Ok(Some(HistoryFloor {
            before,
            removed_at: row.recorded_at,
        }))
    }

    /// The entry that finished `account`'s last reconciliation (FEAT-HISTORY 6.1, 8.5):
    /// the newest one that changed its `last_statement`. `None` without a last statement.
    pub fn last_reconciliation(
        &self,
        account: AccountId,
    ) -> Result<Option<ReconciliationPoint>, AppError> {
        self.store().read(|r| {
            let current = r
                .accounts_by_id(&[account])?
                .pop()
                .ok_or(AppError::NotFound {
                    entity: EntityType::Account,
                })?;
            let Some(statement) = current.last_statement else {
                return Ok(None);
            };
            let entity = EntityRef::Account(account);
            let mut before_seq = None;
            loop {
                let page = r.history_for_page(&entity, before_seq, PAGE)?;
                for (row, changes) in &page {
                    let changed = changes.iter().any(|c| match (&c.before, &c.after) {
                        (Some(EntityState::Account(b)), Some(EntityState::Account(a))) => {
                            b.last_statement != a.last_statement
                        }
                        _ => false,
                    });
                    if changed {
                        return Ok(Some(ReconciliationPoint {
                            since: row.seq,
                            statement_date: statement.date,
                            shortened: false,
                        }));
                    }
                }
                match page.last() {
                    Some((row, _)) if page.len() == PAGE as usize => before_seq = Some(row.seq),
                    _ => break,
                }
            }
            Ok(Some(ReconciliationPoint {
                since: r.history_lowest_seq()? - 1,
                statement_date: statement.date,
                shortened: true,
            }))
        })
    }

    /// The header of one entry: its row, whether its target still exists, and its
    /// changes counted by type (FEAT-HISTORY 4.1 and 4.4).
    pub fn history_entry(&self, seq: Seq) -> Result<EntryHeader, AppError> {
        self.store().read(|r| {
            let row = r.history_row(seq)?.ok_or(AppError::EntryNotFound)?;
            let target_exists = match row.target {
                Some(t) => r.history_row(t)?.is_some(),
                None => false,
            };
            let counts = r.history_change_counts(seq)?;
            Ok(EntryHeader {
                row,
                target_exists,
                counts,
            })
        })
    }

    /// The details an entry keeps: an import's report (FEAT-IMPORT-GNUCASH 13.2).
    pub fn history_entry_details(&self, seq: Seq) -> Result<Option<EntryDetails>, AppError> {
        self.store().read(|r| {
            r.history_row(seq)?.ok_or(AppError::EntryNotFound)?;
            r.entry_details(seq)
        })
    }

    /// A page of at most 100 of one entry's changes, in recorded order (FEAT-HISTORY 4.4).
    pub fn history_entry_changes(
        &self,
        seq: Seq,
        offset: u64,
        limit: u32,
        sign: SignMode,
    ) -> Result<ChangePage, AppError> {
        if limit == 0 || limit > MAX_CHANGES {
            return Err(AppError::PageSize);
        }
        self.store().read(|r| {
            r.history_row(seq)?.ok_or(AppError::EntryNotFound)?;
            let (total, changes) = r.history_changes_page(seq, offset, limit)?;
            let lookup = Lookup::of(r, changes.iter())?;
            let mut views = Vec::with_capacity(changes.len());
            for change in changes {
                let derived_from = match derived_transaction(&change) {
                    Some(t) if r.history_entry_touches(seq, &EntityRef::Transaction(t))? => Some(t),
                    _ => None,
                };
                views.push(lookup.view(change, derived_from, sign));
            }
            Ok(ChangePage {
                total,
                offset,
                changes: views,
                deleted: lookup.deleted(),
            })
        })
    }

    /// The history of one item, newest first, with only its own changes (FEAT-HISTORY 5).
    pub fn history_item(
        &self,
        entity: &EntityRef,
        before_seq: Option<Seq>,
        limit: u32,
        sign: SignMode,
    ) -> Result<ItemHistory, AppError> {
        check_limit(limit)?;
        self.store().read(|r| {
            // One more than asked tells whether older entries exist.
            let mut page = r.history_for_page(entity, before_seq, limit.saturating_add(1))?;
            let more = page.len() > usize::try_from(limit).unwrap_or(usize::MAX);
            page.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
            let current = r.entity_state(entity)?;
            let (state, deleted_at) = match current {
                Some(state) => (state, None),
                None => {
                    // The newest entry about the item names its last state; without one,
                    // look further back than this page.
                    let newest = match before_seq {
                        None => page.first().cloned(),
                        Some(_) => r.history_for_page(entity, None, 1)?.into_iter().next(),
                    };
                    let Some((row, changes)) = newest else {
                        return Err(AppError::NotFound {
                            entity: entity.entity_type(),
                        });
                    };
                    let last = changes
                        .iter()
                        .rev()
                        .find_map(|c| c.after.clone().or_else(|| c.before.clone()))
                        .ok_or(AppError::EntryNotFound)?;
                    let deleted = changes.iter().any(|c| c.after.is_none());
                    (last, deleted.then_some(row.recorded_at))
                }
            };
            let complete = !more
                && page.last().is_some_and(|(_, changes)| {
                    changes.first().is_some_and(|c| c.before.is_none())
                });
            let lookup = Lookup::of(r, page.iter().flat_map(|(_, c)| c.iter()))?;
            let entries = page
                .into_iter()
                .map(|(row, changes)| ItemEntry {
                    row,
                    changes: changes
                        .into_iter()
                        // An item's own view has no derived changes to group (that's 4.3).
                        .map(|c| lookup.view(c, None, sign))
                        .collect(),
                })
                .collect();
            Ok(ItemHistory {
                state,
                deleted_at,
                entries,
                complete,
                more,
                deleted: lookup.deleted(),
            })
        })
    }
}

/// The page size for scanning an account's own history.
const PAGE: u32 = 500;

/// The most changes one page of an entry holds (FEAT-HISTORY 4.4, AC11).
const MAX_CHANGES: u32 = 100;

/// The transaction a price change was saved from, for a transaction price.
fn derived_transaction(change: &Change) -> Option<TransactionId> {
    [&change.before, &change.after]
        .into_iter()
        .flatten()
        .find_map(|s| match s {
            EntityState::Price(p) if p.source == PriceSource::Transaction => p.transaction,
            _ => None,
        })
}

/// What the views need to know about the accounts and commodities that changes refer to:
/// the current ones, and the last recorded state of the deleted ones.
struct Lookup {
    accounts: HashMap<AccountId, Account>,
    deleted: Vec<DeletedRef>,
}

impl Lookup {
    fn of<'a>(
        r: &dyn StoreRead,
        changes: impl Iterator<Item = &'a Change>,
    ) -> Result<Lookup, AppError> {
        let mut account_ids = BTreeSet::new();
        let mut commodity_ids = BTreeSet::new();
        for change in changes {
            for state in change.before.iter().chain(change.after.iter()) {
                match state {
                    EntityState::Transaction(t) => {
                        commodity_ids.insert(t.currency);
                        account_ids.extend(t.splits.iter().map(|s| s.account));
                    }
                    EntityState::Account(a) => {
                        commodity_ids.insert(a.commodity);
                        account_ids.extend(a.parent);
                    }
                    EntityState::Price(p) => {
                        commodity_ids.insert(p.commodity);
                        commodity_ids.insert(p.currency);
                    }
                    _ => {}
                }
            }
        }
        let ids: Vec<AccountId> = account_ids.into_iter().collect();
        let mut accounts: HashMap<AccountId, Account> = r
            .accounts_by_id(&ids)?
            .into_iter()
            .map(|a| (a.id, a))
            .collect();
        let mut deleted = Vec::new();
        for id in ids {
            if accounts.contains_key(&id) {
                continue;
            }
            if let Some(EntityState::Account(a)) = last_recorded(r, &EntityRef::Account(id))? {
                deleted.push(DeletedRef {
                    entity: EntityRef::Account(id),
                    name: a.name.as_str().to_owned(),
                    account: Some(a.clone()),
                });
                accounts.insert(id, a);
            }
        }
        for id in commodity_ids {
            let entity = EntityRef::Commodity(id);
            if r.entity_state(&entity)?.is_some() {
                continue;
            }
            if let Some(EntityState::Commodity(c)) = last_recorded(r, &entity)? {
                deleted.push(DeletedRef {
                    entity,
                    name: c.symbol().to_owned(),
                    account: None,
                });
            }
        }
        Ok(Lookup { accounts, deleted })
    }

    fn deleted(&self) -> Vec<DeletedRef> {
        self.deleted.clone()
    }

    /// A transaction state's splits with the signs of their accounts' registers.
    fn shown(&self, state: Option<&EntityState>, sign: SignMode) -> Vec<ShownLine> {
        let Some(EntityState::Transaction(t)) = state else {
            return Vec::new();
        };
        t.splits
            .iter()
            .map(|s| {
                let negate = sign == SignMode::Plain
                    && self.accounts.get(&s.account).is_some_and(|a| {
                        matches!(a.class, AccountClass::Income | AccountClass::Equity)
                    });
                ShownLine {
                    split: s.id,
                    amount: if negate { -s.amount } else { s.amount },
                }
            })
            .collect()
    }

    fn view(
        &self,
        change: Change,
        derived_from: Option<TransactionId>,
        sign: SignMode,
    ) -> ChangeView {
        ChangeView {
            before_shown: self.shown(change.before.as_ref(), sign),
            after_shown: self.shown(change.after.as_ref(), sign),
            change,
            derived_from,
        }
    }
}

/// The newest recorded state of an entity: the after state of its newest change, or the
/// before state if that change deleted it.
fn last_recorded(r: &dyn StoreRead, entity: &EntityRef) -> Result<Option<EntityState>, AppError> {
    Ok(r.history_for_page(entity, None, 1)?
        .into_iter()
        .next()
        .and_then(|(_, changes)| changes.into_iter().rev().find_map(|c| c.after.or(c.before))))
}
