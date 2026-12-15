//! The change history (DOM-HISTORY), integrity reports and compaction.

use kuducash_app::Compaction;
use kuducash_app::Origin;
use kuducash_app::Preview;
use kuducash_app::history::{
    Change, ChangeCount, ChangePage, ChangeView, DeletedRef, EntityRef, EntityState, EntryHeader,
    HistoryEntry, HistoryFilter, HistoryFloor, HistoryKind, HistoryQuery, HistoryRow, HistoryType,
    ItemHistory, ReconciliationPoint, ShownLine,
};
use kuducash_app::integrity::{IntegrityProblem, IntegrityReport, Repair};
use kuducash_domain::ids::{AccountId, CommodityId, PriceId, TransactionId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::account::AccountDto;
use super::book::{BookMetaDto, BookSettingsDto};
use super::commodity::CommodityDto;
use super::price::PriceDto;
use super::sidebar::SignModeDto;
use super::transaction::TransactionDto;
use super::{SummaryDto, id};
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText, TimestampText};

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum HistoryKindDto {
    Command,
    Undo,
    Redo,
    Audit,
}

impl From<HistoryKind> for HistoryKindDto {
    fn from(k: HistoryKind) -> Self {
        match k {
            HistoryKind::Command => HistoryKindDto::Command,
            HistoryKind::Undo => HistoryKindDto::Undo,
            HistoryKind::Redo => HistoryKindDto::Redo,
            HistoryKind::Audit => HistoryKindDto::Audit,
        }
    }
}

/// Which entity a change or query is about.
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EntityRefDto {
    Account { id: IdText },
    Commodity { id: IdText },
    Transaction { id: IdText },
    Price { id: IdText },
    BookSettings,
    BookMeta,
}

impl From<&EntityRef> for EntityRefDto {
    fn from(e: &EntityRef) -> Self {
        match e {
            EntityRef::Account(i) => EntityRefDto::Account {
                id: i.as_uuid().into(),
            },
            EntityRef::Commodity(i) => EntityRefDto::Commodity {
                id: i.as_uuid().into(),
            },
            EntityRef::Transaction(i) => EntityRefDto::Transaction {
                id: i.as_uuid().into(),
            },
            EntityRef::Price(i) => EntityRefDto::Price {
                id: i.as_uuid().into(),
            },
            EntityRef::BookSettings => EntityRefDto::BookSettings,
            EntityRef::BookMeta => EntityRefDto::BookMeta,
        }
    }
}

impl TryFrom<&EntityRefDto> for EntityRef {
    type Error = ApiError;

    fn try_from(e: &EntityRefDto) -> Result<EntityRef, ApiError> {
        Ok(match e {
            EntityRefDto::Account { id: i } => {
                EntityRef::Account(id(i, "id", AccountId::from_uuid)?)
            }
            EntityRefDto::Commodity { id: i } => {
                EntityRef::Commodity(id(i, "id", CommodityId::from_uuid)?)
            }
            EntityRefDto::Transaction { id: i } => {
                EntityRef::Transaction(id(i, "id", TransactionId::from_uuid)?)
            }
            EntityRefDto::Price { id: i } => EntityRef::Price(id(i, "id", PriceId::from_uuid)?),
            EntityRefDto::BookSettings => EntityRef::BookSettings,
            EntityRefDto::BookMeta => EntityRef::BookMeta,
        })
    }
}

/// The full state of one entity. Adjacently tagged, because an account has a `kind`
/// field of its own.
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "entity", content = "state", rename_all = "snake_case")]
pub enum EntityStateDto {
    Account(AccountDto),
    Commodity(CommodityDto),
    Transaction(TransactionDto),
    Price(PriceDto),
    BookSettings(BookSettingsDto),
    BookMeta(BookMetaDto),
}

impl From<&EntityState> for EntityStateDto {
    fn from(s: &EntityState) -> Self {
        match s {
            EntityState::Account(a) => EntityStateDto::Account(a.into()),
            EntityState::Commodity(c) => EntityStateDto::Commodity(c.into()),
            EntityState::Transaction(t) => EntityStateDto::Transaction(t.into()),
            EntityState::Price(p) => EntityStateDto::Price(p.into()),
            EntityState::BookSettings(b) => EntityStateDto::BookSettings(b.into()),
            EntityState::BookMeta(m) => EntityStateDto::BookMeta(m.into()),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct ChangeDto {
    pub entity: EntityRefDto,
    pub before: Option<EntityStateDto>,
    pub after: Option<EntityStateDto>,
}

impl From<&Change> for ChangeDto {
    fn from(c: &Change) -> Self {
        ChangeDto {
            entity: (&c.entity).into(),
            before: c.before.as_ref().map(EntityStateDto::from),
            after: c.after.as_ref().map(EntityStateDto::from),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct HistoryEntryDto {
    pub seq: i64,
    pub id: IdText,
    pub recorded_at: TimestampText,
    pub kind: HistoryKindDto,
    pub command: String,
    /// `desktop`, `web`, `import:<name>` or `system`.
    pub origin: String,
    pub summary: SummaryDto,
    pub target: Option<i64>,
    pub changes: Vec<ChangeDto>,
}

impl From<HistoryEntry> for HistoryEntryDto {
    fn from(e: HistoryEntry) -> Self {
        HistoryEntryDto {
            seq: e.seq,
            id: e.id.into(),
            recorded_at: e.recorded_at.into(),
            kind: e.kind.into(),
            command: e.command,
            origin: e.origin.as_text(),
            summary: e.summary.into(),
            target: e.target,
            changes: e.changes.iter().map(ChangeDto::from).collect(),
        }
    }
}

/// The Type filter of the book-wide history (FEAT-HISTORY 3.2).
#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum HistoryTypeDto {
    Transactions,
    Accounts,
    Prices,
    Book,
}

impl From<HistoryTypeDto> for HistoryType {
    fn from(t: HistoryTypeDto) -> Self {
        match t {
            HistoryTypeDto::Transactions => HistoryType::Transactions,
            HistoryTypeDto::Accounts => HistoryType::Accounts,
            HistoryTypeDto::Prices => HistoryType::Prices,
            HistoryTypeDto::Book => HistoryType::Book,
        }
    }
}

/// Filters of the book-wide history; they combine with AND. `from` is inclusive, `to`
/// exclusive. `reconciled_since` needs `account` (FEAT-HISTORY 6).
#[derive(Serialize, Deserialize, TS, Default)]
#[serde(deny_unknown_fields)]
pub struct HistoryFilterDto {
    #[serde(default)]
    pub from: Option<TimestampText>,
    #[serde(default)]
    pub to: Option<TimestampText>,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub entity_type: Option<HistoryTypeDto>,
    #[serde(default)]
    pub account: Option<IdText>,
    #[serde(default)]
    pub reconciled_since: Option<i64>,
}

impl TryFrom<&HistoryFilterDto> for HistoryFilter {
    type Error = ApiError;

    fn try_from(f: &HistoryFilterDto) -> Result<HistoryFilter, ApiError> {
        Ok(HistoryFilter {
            from: f.from.as_ref().map(|t| t.parse("from")).transpose()?,
            to: f.to.as_ref().map(|t| t.parse("to")).transpose()?,
            origin: f
                .origin
                .as_deref()
                .map(|o| Origin::parse(o).ok_or_else(|| ApiError::bad_field("origin")))
                .transpose()?,
            command: f.command.clone(),
            entity_type: f.entity_type.map(Into::into),
            account: f
                .account
                .as_ref()
                .map(|a| id(a, "account", AccountId::from_uuid))
                .transpose()?,
            reconciled_since: f.reconciled_since,
        })
    }
}

/// A page of the book-wide history, newest first, older than `before_seq`.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HistoryQueryDto {
    pub before_seq: Option<i64>,
    pub limit: u32,
    #[serde(default)]
    pub filter: HistoryFilterDto,
}

impl TryFrom<HistoryQueryDto> for HistoryQuery {
    type Error = ApiError;

    fn try_from(q: HistoryQueryDto) -> Result<HistoryQuery, ApiError> {
        Ok(HistoryQuery {
            before_seq: q.before_seq,
            limit: q.limit,
            filter: HistoryFilter::try_from(&q.filter)?,
        })
    }
}

/// The number of entries newer than `after_seq` that match `filter` (FEAT-HISTORY 3.6).
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HistoryNewerCountRequest {
    pub after_seq: i64,
    #[serde(default)]
    pub filter: HistoryFilterDto,
}

/// One row of the book-wide history: an entry without its states (FEAT-HISTORY 8.1).
#[derive(Serialize, Deserialize, TS)]
pub struct HistoryRowDto {
    pub seq: i64,
    pub recorded_at: TimestampText,
    pub kind: HistoryKindDto,
    pub command: String,
    /// `desktop`, `web`, `import:<name>` or `system`.
    pub origin: String,
    pub summary: SummaryDto,
    pub target: Option<i64>,
    pub change_count: u64,
    /// A command entry that is undone and not redone.
    pub undone: bool,
    /// The entry keeps details (an import's report): `history_entry_details` reads them.
    pub has_details: bool,
}

impl From<HistoryRow> for HistoryRowDto {
    fn from(r: HistoryRow) -> Self {
        HistoryRowDto {
            seq: r.seq,
            recorded_at: r.recorded_at.into(),
            kind: r.kind.into(),
            command: r.command,
            origin: r.origin.as_text(),
            summary: r.summary.into(),
            target: r.target,
            change_count: r.change_count,
            undone: r.undone,
            has_details: r.has_details,
        }
    }
}

/// How many entities of one type an entry added, changed and removed.
#[derive(Serialize, Deserialize, TS)]
pub struct ChangeCountDto {
    /// `account`, `commodity`, `transaction`, `price`, `book_settings` or `book_meta`.
    pub entity: String,
    pub added: u64,
    pub changed: u64,
    pub removed: u64,
}

impl From<&ChangeCount> for ChangeCountDto {
    fn from(c: &ChangeCount) -> Self {
        ChangeCountDto {
            entity: c.entity.as_text().to_owned(),
            added: c.added,
            changed: c.changed,
            removed: c.removed,
        }
    }
}

/// The header of one entry's view (FEAT-HISTORY 4.1).
#[derive(Serialize, Deserialize, TS)]
pub struct EntryHeaderDto {
    pub row: HistoryRowDto,
    pub target_exists: bool,
    pub counts: Vec<ChangeCountDto>,
}

impl From<EntryHeader> for EntryHeaderDto {
    fn from(h: EntryHeader) -> Self {
        EntryHeaderDto {
            counts: h.counts.iter().map(Into::into).collect(),
            row: h.row.into(),
            target_exists: h.target_exists,
        }
    }
}

/// A split's amount with the sign of its account's register in the asked sign mode.
#[derive(Serialize, Deserialize, TS)]
pub struct ShownLineDto {
    pub split: IdText,
    pub amount: DecimalText,
}

impl From<&ShownLine> for ShownLineDto {
    fn from(l: &ShownLine) -> Self {
        ShownLineDto {
            split: l.split.as_uuid().into(),
            amount: l.amount.into(),
        }
    }
}

/// One change as the history views show it.
#[derive(Serialize, Deserialize, TS)]
pub struct ChangeViewDto {
    pub entity: EntityRefDto,
    pub before: Option<EntityStateDto>,
    pub after: Option<EntityStateDto>,
    /// A transaction price saved from this transaction, changed in the same entry.
    pub derived_from: Option<IdText>,
    pub before_shown: Vec<ShownLineDto>,
    pub after_shown: Vec<ShownLineDto>,
}

impl From<&ChangeView> for ChangeViewDto {
    fn from(v: &ChangeView) -> Self {
        ChangeViewDto {
            entity: (&v.change.entity).into(),
            before: v.change.before.as_ref().map(EntityStateDto::from),
            after: v.change.after.as_ref().map(EntityStateDto::from),
            derived_from: v.derived_from.map(|t| t.as_uuid().into()),
            before_shown: v.before_shown.iter().map(Into::into).collect(),
            after_shown: v.after_shown.iter().map(Into::into).collect(),
        }
    }
}

/// An item that no longer exists, by its last recorded name.
#[derive(Serialize, Deserialize, TS)]
pub struct DeletedRefDto {
    pub entity: EntityRefDto,
    pub name: String,
    /// A deleted account's last recorded state (its commodity and class).
    pub account: Option<AccountDto>,
}

impl From<&DeletedRef> for DeletedRefDto {
    fn from(d: &DeletedRef) -> Self {
        DeletedRefDto {
            entity: (&d.entity).into(),
            name: d.name.clone(),
            account: d.account.as_ref().map(AccountDto::from),
        }
    }
}

/// A page of one entry's changes (at most 100).
#[derive(Serialize, Deserialize, TS)]
pub struct ChangePageDto {
    pub total: u64,
    pub offset: u64,
    pub changes: Vec<ChangeViewDto>,
    pub deleted: Vec<DeletedRefDto>,
}

impl From<ChangePage> for ChangePageDto {
    fn from(p: ChangePage) -> Self {
        ChangePageDto {
            total: p.total,
            offset: p.offset,
            changes: p.changes.iter().map(Into::into).collect(),
            deleted: p.deleted.iter().map(Into::into).collect(),
        }
    }
}

/// One entry of an item's history, with only that item's changes.
#[derive(Serialize, Deserialize, TS)]
pub struct ItemEntryDto {
    pub row: HistoryRowDto,
    pub changes: Vec<ChangeViewDto>,
}

/// The history of one transaction, account or price, newest first (FEAT-HISTORY 5).
#[derive(Serialize, Deserialize, TS)]
pub struct ItemHistoryDto {
    /// The current state, or the last recorded one if the item was deleted.
    pub state: EntityStateDto,
    pub deleted_at: Option<TimestampText>,
    pub entries: Vec<ItemEntryDto>,
    /// The page reaches the item's creation.
    pub complete: bool,
    /// Older entries exist beyond this page.
    pub more: bool,
    pub deleted: Vec<DeletedRefDto>,
}

impl From<ItemHistory> for ItemHistoryDto {
    fn from(h: ItemHistory) -> Self {
        ItemHistoryDto {
            state: (&h.state).into(),
            deleted_at: h.deleted_at.map(Into::into),
            entries: h
                .entries
                .into_iter()
                .map(|e| ItemEntryDto {
                    changes: e.changes.iter().map(Into::into).collect(),
                    row: e.row.into(),
                })
                .collect(),
            complete: h.complete,
            more: h.more,
            deleted: h.deleted.iter().map(Into::into).collect(),
        }
    }
}

/// When the history was last shortened, and before which date.
#[derive(Serialize, Deserialize, TS)]
pub struct HistoryFloorDto {
    pub before: DateText,
    pub removed_at: TimestampText,
}

impl From<HistoryFloor> for HistoryFloorDto {
    fn from(f: HistoryFloor) -> Self {
        HistoryFloorDto {
            before: f.before.into(),
            removed_at: f.removed_at.into(),
        }
    }
}

/// Where the changes since an account's last reconciliation start (FEAT-HISTORY 6).
#[derive(Serialize, Deserialize, TS)]
pub struct ReconciliationPointDto {
    pub since: i64,
    pub statement_date: DateText,
    /// The entry that finished it was removed by shortening.
    pub shortened: bool,
}

impl From<ReconciliationPoint> for ReconciliationPointDto {
    fn from(p: ReconciliationPoint) -> Self {
        ReconciliationPointDto {
            since: p.since,
            statement_date: p.statement_date.into(),
            shortened: p.shortened,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HistoryEntryRequest {
    pub seq: i64,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HistoryEntryChangesRequest {
    pub seq: i64,
    pub offset: u64,
    pub limit: u32,
    pub sign: SignModeDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HistoryItemRequest {
    pub entity: EntityRefDto,
    pub before_seq: Option<i64>,
    pub limit: u32,
    pub sign: SignModeDto,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HistoryCountBeforeRequest {
    pub before: DateText,
    /// The start of `before` in the user's time zone.
    pub cutoff: TimestampText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LastReconciliationRequest {
    pub account: IdText,
}

/// What undo or redo would do.
#[derive(Serialize, Deserialize, TS)]
pub struct PreviewDto {
    pub seq: i64,
    pub command: String,
    pub summary: SummaryDto,
}

impl From<Preview> for PreviewDto {
    fn from(p: Preview) -> Self {
        PreviewDto {
            seq: p.seq,
            command: p.command,
            summary: p.summary.into(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IntegrityProblemDto {
    Sqlite {
        message: String,
    },
    ForeignKey {
        table: String,
        rowid: i64,
    },
    MissingBookMeta,
    Invariant {
        entity: String,
        id: String,
        code: String,
    },
}

impl From<&IntegrityProblem> for IntegrityProblemDto {
    fn from(p: &IntegrityProblem) -> Self {
        match p {
            IntegrityProblem::Sqlite(m) => IntegrityProblemDto::Sqlite { message: m.clone() },
            IntegrityProblem::ForeignKey { table, rowid } => IntegrityProblemDto::ForeignKey {
                table: table.clone(),
                rowid: *rowid,
            },
            IntegrityProblem::MissingBookMeta => IntegrityProblemDto::MissingBookMeta,
            IntegrityProblem::Invariant { entity, id, code } => IntegrityProblemDto::Invariant {
                entity: entity.as_text().to_owned(),
                id: id.clone(),
                code: (*code).to_owned(),
            },
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RepairDto {
    OrderingCopies { splits: u64 },
    Checkpoints { account: IdText },
    TextIndex,
}

#[derive(Serialize, Deserialize, TS)]
pub struct IntegrityReportDto {
    pub problems: Vec<IntegrityProblemDto>,
    pub repairs: Vec<RepairDto>,
}

impl From<IntegrityReport> for IntegrityReportDto {
    fn from(r: IntegrityReport) -> Self {
        IntegrityReportDto {
            problems: r.problems.iter().map(IntegrityProblemDto::from).collect(),
            repairs: r
                .repairs
                .iter()
                .map(|x| match x {
                    Repair::OrderingCopies { splits } => {
                        RepairDto::OrderingCopies { splits: *splits }
                    }
                    Repair::Checkpoints { account } => RepairDto::Checkpoints {
                        account: account.as_uuid().into(),
                    },
                    Repair::TextIndex => RepairDto::TextIndex,
                })
                .collect(),
        }
    }
}

/// The result of compacting the history: the backup written first, and how many entries
/// were removed.
#[derive(Serialize, Deserialize, TS)]
pub struct CompactionDto {
    pub backup: String,
    pub removed: u64,
}

impl From<Compaction> for CompactionDto {
    fn from(c: Compaction) -> Self {
        CompactionDto {
            backup: c.backup.display().to_string(),
            removed: c.removed,
        }
    }
}
