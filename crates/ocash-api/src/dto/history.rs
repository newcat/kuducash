//! The change history (DOM-HISTORY), integrity reports and compaction.

use ocash_app::Compaction;
use ocash_app::Origin;
use ocash_app::Preview;
use ocash_app::history::{
    Change, EntityRef, EntityState, HistoryEntry, HistoryFilter, HistoryKind, HistoryQuery,
    HistoryRow, HistoryType,
};
use ocash_app::integrity::{IntegrityProblem, IntegrityReport, Repair};
use ocash_domain::ids::{AccountId, CommodityId, PriceId, TransactionId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::account::AccountDto;
use super::book::{BookMetaDto, BookSettingsDto};
use super::commodity::CommodityDto;
use super::price::PriceDto;
use super::transaction::TransactionDto;
use super::{SummaryDto, id};
use crate::error::ApiError;
use crate::wire::{IdText, TimestampText};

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
        }
    }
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
