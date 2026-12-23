//! The application's ports (`kuducash_app::ports`) implemented on an open book.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use jiff::civil::Date;
use kuducash_app::history::{
    BookMetaState, Change, ChangeCount, EntityRef, EntityState, EntryDetails, HistoryEntry,
    HistoryFilter, HistoryQuery, HistoryRow, NewEntry, Seq,
};
use kuducash_app::integrity::IntegrityReport;
use kuducash_app::ports::{
    BookStore, DescriptionStat, FlowSum, PastTransaction, RegisterRow, ScanRow, SearchRow,
    SearchScan, StateBalances, StoreRead, StoreWrite,
};
use kuducash_app::{AppError, BackupReason, Clock};
use kuducash_domain::account::Account;
use kuducash_domain::book::BookSettings;
use kuducash_domain::ids::{AccountId, CommodityId, PriceId, PriceProviderId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::{Price, PriceSource};
use kuducash_domain::price_provider::PriceProvider;
use kuducash_domain::transaction::Transaction;
use rust_decimal::Decimal;

use crate::book::{Book, BookReader, BookWriter};
use crate::history_json::Scales;
use crate::repo::{account_scale, commodity_scale, report};
use crate::sql::queries;
use crate::{
    StorageError, checkpoint, history, integrity, quickfill, scan_read, statement, text_index,
};

impl BookReader<'_> {
    fn meta_state(&self) -> Result<BookMetaState, StorageError> {
        let m = self.meta()?;
        Ok(BookMetaState {
            book_id: m.book_id,
            name: m.name,
            created_at: m.created_at,
            created_with: m.created_with,
        })
    }

    fn state_of(&self, entity: &EntityRef) -> Result<Option<EntityState>, StorageError> {
        Ok(match entity {
            EntityRef::Account(id) => self.account(*id)?.map(EntityState::Account),
            EntityRef::Commodity(id) => self
                .commodities()?
                .into_iter()
                .find(|c| c.id() == *id)
                .map(EntityState::Commodity),
            EntityRef::Transaction(id) => self.transaction(*id)?.map(EntityState::Transaction),
            EntityRef::Price(id) => self.price(*id)?.map(EntityState::Price),
            EntityRef::BookSettings => Some(EntityState::BookSettings(self.settings()?)),
            EntityRef::BookMeta => Some(EntityState::BookMeta(self.meta_state()?)),
        })
    }
}

// `StoreRead` for both the reader and the writer (which reads inside its transaction).
macro_rules! store_read {
    ($t:ty) => {
        impl StoreRead for $t {
            fn settings(&self) -> Result<BookSettings, AppError> {
                Ok(self.r().settings()?)
            }
            fn book_meta(&self) -> Result<BookMetaState, AppError> {
                Ok(self.r().meta_state()?)
            }
            fn commodities(&self) -> Result<Vec<Commodity>, AppError> {
                Ok(self.r().commodities()?)
            }
            fn accounts(&self) -> Result<Vec<Account>, AppError> {
                Ok(self.r().accounts()?)
            }
            fn accounts_by_id(&self, ids: &[AccountId]) -> Result<Vec<Account>, AppError> {
                let unique: HashSet<AccountId> = ids.iter().copied().collect();
                let mut out = Vec::with_capacity(unique.len());
                for id in unique {
                    if let Some(a) = self.r().account(id)? {
                        out.push(a);
                    }
                }
                Ok(out)
            }
            fn accounts_with_splits(&self) -> Result<Vec<AccountId>, AppError> {
                Ok(self.r().accounts_with_splits()?)
            }
            fn transactions_with_splits_in(
                &self,
                accounts: &[AccountId],
            ) -> Result<Vec<TransactionId>, AppError> {
                Ok(self.r().transactions_with_splits_in(accounts)?)
            }
            fn recent_transaction_ids(&self, limit: u32) -> Result<Vec<TransactionId>, AppError> {
                Ok(self.r().recent_transaction_ids(limit)?)
            }
            fn transaction_count(&self, account: AccountId) -> Result<u64, AppError> {
                Ok(self.r().transaction_count(account)?)
            }
            fn transaction(&self, id: TransactionId) -> Result<Option<Transaction>, AppError> {
                Ok(self.r().transaction(id)?)
            }
            fn price(&self, id: PriceId) -> Result<Option<Price>, AppError> {
                Ok(self.r().price(id)?)
            }
            fn prices(&self) -> Result<Vec<Price>, AppError> {
                Ok(self.r().prices()?)
            }
            fn price_providers(&self) -> Result<Vec<PriceProvider>, AppError> {
                Ok(self.r().price_providers()?)
            }
            fn price_provider(
                &self,
                id: PriceProviderId,
            ) -> Result<Option<PriceProvider>, AppError> {
                Ok(self.r().price_provider(id)?)
            }
            fn provider_use_counts(
                &self,
            ) -> Result<HashMap<PriceProviderId, (u32, u32)>, AppError> {
                Ok(self.r().provider_use_counts()?)
            }
            fn prices_for_transaction(&self, id: TransactionId) -> Result<Vec<Price>, AppError> {
                Ok(self.r().prices_for_transaction(id)?)
            }
            fn price_by_key(
                &self,
                commodity: CommodityId,
                currency: CommodityId,
                date: Date,
                source: PriceSource,
            ) -> Result<Option<Price>, AppError> {
                Ok(self.r().price_by_key(commodity, currency, date, source)?)
            }
            fn commodity_prices_len(
                &self,
                commodity: CommodityId,
                user_only: bool,
            ) -> Result<u64, AppError> {
                Ok(self.r().commodity_prices_len(commodity, user_only)?)
            }
            fn commodity_prices(
                &self,
                commodity: CommodityId,
                user_only: bool,
                offset: u64,
                limit: u32,
            ) -> Result<Vec<Price>, AppError> {
                Ok(self
                    .r()
                    .commodity_prices(commodity, user_only, offset, limit)?)
            }
            fn commodity_prices_on(
                &self,
                commodity: CommodityId,
                dates: &[Date],
            ) -> Result<Vec<Price>, AppError> {
                Ok(self.r().commodity_prices_on(commodity, dates)?)
            }
            fn commodity_in_use(
                &self,
                id: CommodityId,
                own_prices: bool,
            ) -> Result<bool, AppError> {
                Ok(self.r().commodity_in_use(id, own_prices)?)
            }
            fn commodity_amounts(
                &self,
                id: CommodityId,
            ) -> Result<Vec<(TransactionId, Decimal)>, AppError> {
                Ok(self.r().commodity_amounts(id)?)
            }
            fn register_len(&self, accounts: &[AccountId]) -> Result<u64, AppError> {
                Ok(checkpoint::register_len(self.r().conn(), accounts)?)
            }
            fn register_rows(
                &self,
                accounts: &[AccountId],
                offset: u64,
                limit: u32,
            ) -> Result<Vec<RegisterRow>, AppError> {
                Ok(
                    checkpoint::register_rows(self.r().conn(), accounts, offset, limit)?
                        .into_iter()
                        .map(|row| RegisterRow {
                            transaction: row.transaction,
                            amount: row.amount,
                            balance: row.balance,
                        })
                        .collect(),
                )
            }
            fn register_search_rows(
                &self,
                accounts: &[AccountId],
                from: Option<Date>,
                to: Option<Date>,
            ) -> Result<Vec<SearchRow>, AppError> {
                Ok(checkpoint::search_rows(
                    self.r().conn(),
                    accounts,
                    from,
                    to,
                )?)
            }
            fn text_part_candidates(&self, part: &str) -> Result<Vec<TransactionId>, AppError> {
                Ok(text_index::part_candidates(self.r().conn(), part)?)
            }
            fn index_words_by_length(
                &self,
                min: usize,
                max: usize,
            ) -> Result<Vec<String>, AppError> {
                Ok(text_index::words_by_length(self.r().conn(), min, max)?)
            }
            fn transactions_with_words(
                &self,
                words: &[String],
            ) -> Result<Vec<TransactionId>, AppError> {
                Ok(text_index::transactions_with_words(self.r().conn(), words)?)
            }
            fn trigram_word_counts(
                &self,
                trigrams: &[String],
            ) -> Result<Vec<(String, u64)>, AppError> {
                Ok(text_index::trigram_word_counts(self.r().conn(), trigrams)?)
            }
            fn transactions_with_trigrams(
                &self,
                trigrams: &[String],
            ) -> Result<Vec<TransactionId>, AppError> {
                Ok(text_index::transactions_with_trigrams(
                    self.r().conn(),
                    trigrams,
                )?)
            }
            fn past_transactions(
                &self,
                ids: &[TransactionId],
            ) -> Result<Vec<PastTransaction>, AppError> {
                Ok(scan_read::past_transactions(self.r().conn(), ids)?)
            }
            fn search_scan(&self, scan: &SearchScan) -> Result<Vec<ScanRow>, AppError> {
                Ok(scan_read::search_scan(self.r().conn(), scan)?)
            }
            fn register_rows_at(
                &self,
                accounts: &[AccountId],
                positions: &[u64],
            ) -> Result<Vec<RegisterRow>, AppError> {
                Ok(checkpoint::rows_at(self.r().conn(), accounts, positions)?
                    .into_iter()
                    .map(|row| RegisterRow {
                        transaction: row.transaction,
                        amount: row.amount,
                        balance: row.balance,
                    })
                    .collect())
            }
            fn register_position_of_date(
                &self,
                accounts: &[AccountId],
                date: Date,
            ) -> Result<Option<u64>, AppError> {
                Ok(checkpoint::position_of_date(
                    self.r().conn(),
                    accounts,
                    date,
                )?)
            }
            fn register_position_of_txn(
                &self,
                accounts: &[AccountId],
                txn: TransactionId,
            ) -> Result<Option<u64>, AppError> {
                Ok(checkpoint::position_of_txn(self.r().conn(), accounts, txn)?)
            }
            fn own_balance_as_of(
                &self,
                account: AccountId,
                date: Date,
            ) -> Result<Decimal, AppError> {
                Ok(checkpoint::own_balance_as_of(
                    self.r().conn(),
                    account,
                    date,
                )?)
            }
            fn state_balances(&self, account: AccountId) -> Result<StateBalances, AppError> {
                let (cleared, reconciled) = checkpoint::state_balances(self.r().conn(), account)?;
                Ok(StateBalances {
                    cleared,
                    reconciled,
                })
            }
            fn reconcile_rows(
                &self,
                account: AccountId,
            ) -> Result<Vec<kuducash_app::ports::ReconcileSplitRow>, AppError> {
                Ok(checkpoint::reconcile_rows(self.r().conn(), account)?)
            }
            fn has_rows_after(&self, accounts: &[AccountId], date: Date) -> Result<bool, AppError> {
                Ok(checkpoint::has_rows_after(self.r().conn(), accounts, date)?)
            }
            fn has_numbers(&self, accounts: &[AccountId]) -> Result<bool, AppError> {
                Ok(checkpoint::has_numbers(self.r().conn(), accounts)?)
            }
            fn description_stats(
                &self,
                account: AccountId,
            ) -> Result<Vec<DescriptionStat>, AppError> {
                Ok(quickfill::description_stats(self.r().conn(), account)?)
            }
            fn match_splits(
                &self,
                account: AccountId,
                from: Date,
                to: Date,
            ) -> Result<Vec<kuducash_app::statement::ExistingSplit>, AppError> {
                Ok(statement::match_splits(self.r().conn(), account, from, to)?)
            }
            fn bank_refs_in(
                &self,
                account: AccountId,
                refs: &[String],
            ) -> Result<HashSet<String>, AppError> {
                Ok(statement::bank_refs_in(self.r().conn(), account, refs)?)
            }
            fn latest_with_description(
                &self,
                description: &str,
                account: Option<AccountId>,
            ) -> Result<Option<TransactionId>, AppError> {
                Ok(quickfill::latest_with_description(
                    self.r().conn(),
                    description,
                    account,
                )?)
            }
            fn own_balances_as_of(
                &self,
                date: Date,
            ) -> Result<HashMap<AccountId, Decimal>, AppError> {
                Ok(checkpoint::own_balances_as_of(self.r().conn(), date)?)
            }
            fn category_flows(&self, from: Date, to: Date) -> Result<Vec<FlowSum>, AppError> {
                Ok(report::category_flows(self.r().conn(), from, to)?)
            }
            fn oldest_post_date(&self) -> Result<Option<Date>, AppError> {
                Ok(report::oldest_post_date(self.r().conn())?)
            }
            fn transaction_count_between(
                &self,
                from: Option<Date>,
                to: Date,
            ) -> Result<u64, AppError> {
                Ok(report::transaction_count_between(
                    self.r().conn(),
                    from,
                    to,
                )?)
            }
            fn transactions(&self, ids: &[TransactionId]) -> Result<Vec<Transaction>, AppError> {
                let mut out = Vec::with_capacity(ids.len());
                for id in ids {
                    if let Some(t) = self.r().transaction(*id)? {
                        out.push(t);
                    }
                }
                Ok(out)
            }
            fn entity_state(&self, entity: &EntityRef) -> Result<Option<EntityState>, AppError> {
                Ok(self.r().state_of(entity)?)
            }
            fn history_entry(&self, seq: Seq) -> Result<Option<HistoryEntry>, AppError> {
                Ok(history::entry(self.r().conn(), seq)?)
            }
            fn entry_details(&self, seq: Seq) -> Result<Option<EntryDetails>, AppError> {
                Ok(history::details(self.r().conn(), seq)?)
            }
            fn history_rows(&self, query: &HistoryQuery) -> Result<Vec<HistoryRow>, AppError> {
                Ok(history::rows(self.r().conn(), query)?)
            }
            fn history_newer_count(
                &self,
                after: Seq,
                filter: &HistoryFilter,
            ) -> Result<u64, AppError> {
                Ok(history::newer_count(self.r().conn(), after, filter)?)
            }
            fn history_count_before(&self, cutoff: jiff::Timestamp) -> Result<u64, AppError> {
                Ok(history::count_before(self.r().conn(), cutoff)?)
            }
            fn history_lowest_seq(&self) -> Result<Seq, AppError> {
                Ok(history::lowest_seq(self.r().conn())?)
            }
            fn history_row(&self, seq: Seq) -> Result<Option<HistoryRow>, AppError> {
                Ok(history::row(self.r().conn(), seq)?)
            }
            fn history_changes_page(
                &self,
                seq: Seq,
                offset: u64,
                limit: u32,
            ) -> Result<(u64, Vec<Change>), AppError> {
                Ok(history::changes_page(self.r().conn(), seq, offset, limit)?)
            }
            fn history_change_counts(&self, seq: Seq) -> Result<Vec<ChangeCount>, AppError> {
                Ok(history::change_counts(self.r().conn(), seq)?)
            }
            fn history_entry_touches(
                &self,
                seq: Seq,
                entity: &EntityRef,
            ) -> Result<bool, AppError> {
                Ok(history::entry_touches(self.r().conn(), seq, entity)?)
            }
            fn history_for_page(
                &self,
                entity: &EntityRef,
                before_seq: Option<Seq>,
                limit: u32,
            ) -> Result<Vec<(HistoryRow, Vec<Change>)>, AppError> {
                Ok(history::for_entity_page(
                    self.r().conn(),
                    entity,
                    before_seq,
                    limit,
                )?)
            }
            fn undo_target(&self) -> Result<Option<Seq>, AppError> {
                Ok(history::undo_target(self.r().conn())?)
            }
            fn redo_target(&self) -> Result<Option<Seq>, AppError> {
                Ok(history::redo_target(self.r().conn())?)
            }
        }
    };
}

impl<'a> BookReader<'a> {
    fn r(&self) -> &BookReader<'a> {
        self
    }
}

impl<'a> BookWriter<'a> {
    fn r(&self) -> &BookReader<'a> {
        self
    }
}

store_read!(BookReader<'_>);
store_read!(BookWriter<'_>);

impl BookWriter<'_> {
    fn apply(&self, change: &Change) -> Result<(), StorageError> {
        match (&change.before, &change.after) {
            (None, Some(state)) => match state {
                EntityState::Account(a) => self.insert_account(a),
                EntityState::Commodity(c) => self.insert_commodity(c),
                EntityState::Transaction(t) => self.insert_transaction(t),
                EntityState::Price(p) => self.insert_price(p),
                // Single-row entities exist from creation on.
                EntityState::BookSettings(_) | EntityState::BookMeta(_) => {
                    Err(StorageError::InvalidInput)
                }
            },
            (Some(_), Some(state)) => match state {
                EntityState::Account(a) => self.update_account(a),
                EntityState::Commodity(c) => self.update_commodity(c),
                EntityState::Transaction(t) => self.replace_transaction(t),
                EntityState::Price(p) => self.update_price(p),
                EntityState::BookSettings(s) => self.update_settings(s),
                EntityState::BookMeta(m) => {
                    self.conn()
                        .execute(queries::UPDATE_BOOK_NAME, [m.name.as_str()])?;
                    Ok(())
                }
            },
            (Some(state), None) => match state {
                EntityState::Account(a) => self.delete_account(a.id),
                EntityState::Commodity(c) => self.delete_commodity(c.id()),
                EntityState::Transaction(t) => self.delete_transaction(t.id),
                EntityState::Price(p) => self.delete_price(p.id),
                EntityState::BookSettings(_) | EntityState::BookMeta(_) => {
                    Err(StorageError::InvalidInput)
                }
            },
            (None, None) => Err(StorageError::InvalidInput),
        }
    }

    /// The scales every state in `changes` needs: taken from the states themselves first
    /// (a commodity or account created or deleted in this entry), then from the book.
    fn scales_for(&self, changes: &[Change]) -> Result<Scales, StorageError> {
        let states = || {
            changes
                .iter()
                .flat_map(|c| c.before.iter().chain(c.after.iter()))
        };
        let mut scales = Scales::default();
        for state in states() {
            if let EntityState::Commodity(c) = state {
                scales.commodities.insert(c.id(), c.scale());
            }
        }
        let mut need_commodities = Vec::new();
        let mut need_accounts = Vec::new();
        for state in states() {
            match state {
                EntityState::Account(a) => need_commodities.push(a.commodity),
                EntityState::Transaction(t) => {
                    need_commodities.push(t.currency);
                    need_accounts.extend(t.splits.iter().map(|s| s.account));
                }
                _ => {}
            }
        }
        for id in need_commodities {
            if let Entry::Vacant(slot) = scales.commodities.entry(id) {
                slot.insert(commodity_scale(self.conn(), &id.to_string())?);
            }
        }
        for state in states() {
            if let EntityState::Account(a) = state
                && let Some(scale) = scales.commodities.get(&a.commodity).copied()
            {
                scales.accounts.insert(a.id, scale);
            }
        }
        for id in need_accounts {
            if let Entry::Vacant(slot) = scales.accounts.entry(id) {
                slot.insert(account_scale(self.conn(), &id.to_string())?);
            }
        }
        Ok(scales)
    }
}

impl StoreWrite for BookWriter<'_> {
    fn put_price_provider(&self, p: &PriceProvider) -> Result<(), AppError> {
        Ok(BookWriter::put_price_provider(self, p)?)
    }

    fn delete_price_provider(&self, id: PriceProviderId) -> Result<(), AppError> {
        Ok(BookWriter::delete_price_provider(self, id)?)
    }

    fn record(&self, entry: &NewEntry, changes: &[Change]) -> Result<Seq, AppError> {
        for change in changes {
            self.apply(change)?;
        }
        let scales = self.scales_for(changes)?;
        Ok(history::append(self.conn(), entry, changes, &scales)?)
    }

    fn check_integrity(&self) -> Result<IntegrityReport, AppError> {
        let mut problems = integrity::check(self.conn())?;
        problems.extend(integrity::check_domain(self.conn())?);
        let repairs = integrity::repair_derived(self.conn())?;
        Ok(IntegrityReport { problems, repairs })
    }

    fn compact_before(
        &self,
        cutoff: jiff::Timestamp,
        keep_from: Seq,
    ) -> Result<(Seq, u64), AppError> {
        Ok(history::compact_before(self.conn(), cutoff, keep_from)?)
    }
}

impl BookStore for Book {
    fn read<T>(
        &self,
        f: impl FnOnce(&dyn StoreRead) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.read_with(|r| f(r))
    }

    fn write<T>(
        &self,
        f: impl FnOnce(&dyn StoreWrite) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.write_with(|w| f(w))
    }

    fn backup(&self, reason: BackupReason, clock: &dyn Clock) -> Result<PathBuf, AppError> {
        Ok(Book::backup(self, reason, clock)?)
    }

    fn vacuum(&self) -> Result<(), AppError> {
        Ok(Book::vacuum(self)?)
    }

    fn encrypted(&self) -> bool {
        self.raw_key().is_some()
    }

    fn format_version(&self) -> Result<u32, AppError> {
        self.read_with(|r| Ok::<_, AppError>(r.meta()?.format_version))
    }
}
