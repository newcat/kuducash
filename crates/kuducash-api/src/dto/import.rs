//! The import flow's requests and responses (FEAT-IMPORT-GNUCASH; ADR 0012). They mirror
//! `kuducash_app::import` one to one: kinds travel as their stable codes, decimals and dates
//! as text.

use kuducash_app::import::{
    Adjustment, CheckSummary, ImportCounts, ImportItem, ImportPhase, ImportReport, ImportTexts,
    ItemList, ItemPage, ItemRef, Problem, ProblemKind,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::dto::lifecycle::{BookInfoDto, ProtectionDto};
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, RecoveryKeyText, TimestampText};

/// Names an import source.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ImportSourceRequest {
    pub source: String,
}

/// The catalog texts an import writes into the book, in the UI language
/// (FEAT-IMPORT-GNUCASH 5.6, 5.7, 6.7). `in_gnucash` holds `{field}` and `{text}`;
/// `labels` are the seven field labels, the last two with `{account}`.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ImportTextsDto {
    pub unnamed_account: String,
    pub voided_in_gnucash: String,
    pub in_gnucash: String,
    pub labels: Vec<String>,
}

impl TryFrom<ImportTextsDto> for ImportTexts {
    type Error = ApiError;

    fn try_from(t: ImportTextsDto) -> Result<ImportTexts, ApiError> {
        let labels: [String; 7] = t
            .labels
            .try_into()
            .map_err(|_| ApiError::bad_field("texts.labels"))?;
        let short = |s: &str| !s.trim().is_empty() && s.chars().count() <= 200;
        if !short(&t.unnamed_account)
            || !short(&t.voided_in_gnucash)
            || !t.in_gnucash.contains("{field}")
            || !t.in_gnucash.contains("{text}")
            || !labels.iter().all(|l| short(l))
        {
            return Err(ApiError::bad_field("texts"));
        }
        Ok(ImportTexts {
            unnamed_account: t.unnamed_account,
            voided_in_gnucash: t.voided_in_gnucash,
            in_gnucash: t.in_gnucash,
            labels,
        })
    }
}

/// `import_check`: read and check the source.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ImportCheckRequest {
    pub source: String,
    pub texts: ImportTextsDto,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum ImportListDto {
    Problems,
    Adjustments,
}

impl From<ImportListDto> for ItemList {
    fn from(l: ImportListDto) -> ItemList {
        match l {
            ImportListDto::Problems => ItemList::Problems,
            ImportListDto::Adjustments => ItemList::Adjustments,
        }
    }
}

/// A page of the last check's problems or adjustments.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ImportItemsRequest {
    pub source: String,
    pub list: ImportListDto,
    pub offset: u64,
    pub limit: u32,
}

/// `import_gnucash`: write the source as a new book. `folder` is the desktop's chosen
/// folder; web mode uses the books folder and requires protection.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ImportGnucashRequest {
    pub source: String,
    pub folder: Option<String>,
    pub name: String,
    pub default_currency: String,
    pub protection: ProtectionDto,
    pub remember: bool,
    pub texts: ImportTextsDto,
}

/// `choose_import_file`: the open dialog's filter names, in the UI's language.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChooseImportFileRequest {
    pub gnucash_files: String,
    pub all_files: String,
}

/// Desktop: open the import flow in a new window, optionally with a dropped file.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OpenImportWindowRequest {
    pub path: Option<String>,
}

/// A registered source.
#[derive(Serialize, Deserialize, TS)]
pub struct ImportSourceDto {
    pub source: String,
    pub file_name: String,
    /// `gnucash_xml`, `gnucash_xml_compressed` or `gnucash_sqlite`.
    pub format: String,
}

#[derive(Serialize, Deserialize, TS)]
pub struct KindCountDto {
    pub kind: String,
    pub count: u64,
}

impl From<&(String, u64)> for KindCountDto {
    fn from((kind, count): &(String, u64)) -> KindCountDto {
        KindCountDto {
            kind: kind.clone(),
            count: *count,
        }
    }
}

/// What a problem, adjustment or price refers to.
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ItemRefDto {
    Account {
        path: Vec<String>,
    },
    Transaction {
        date: Option<DateText>,
        description: String,
    },
    Security {
        namespace: String,
        symbol: String,
    },
    Price {
        commodity: String,
        currency: String,
        date: DateText,
    },
    Commodity {
        code: String,
    },
    Book,
}

impl From<&ItemRef> for ItemRefDto {
    fn from(i: &ItemRef) -> ItemRefDto {
        match i.clone() {
            ItemRef::Account { path } => ItemRefDto::Account { path },
            ItemRef::Transaction { date, description } => ItemRefDto::Transaction {
                date: date.map(Into::into),
                description,
            },
            ItemRef::Security { namespace, symbol } => ItemRefDto::Security { namespace, symbol },
            ItemRef::Price {
                commodity,
                currency,
                date,
            } => ItemRefDto::Price {
                commodity,
                currency,
                date: date.into(),
            },
            ItemRef::Commodity { code } => ItemRefDto::Commodity { code },
            ItemRef::Book => ItemRefDto::Book,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct ImportAmountDto {
    pub amount: DecimalText,
    pub commodity: String,
}

#[derive(Serialize, Deserialize, TS)]
pub struct AdjustmentDto {
    pub kind: String,
    pub item: ItemRefDto,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl From<&Adjustment> for AdjustmentDto {
    fn from(a: &Adjustment) -> AdjustmentDto {
        AdjustmentDto {
            kind: a.kind.code().to_owned(),
            item: (&a.item).into(),
            from: a.from.clone(),
            to: a.to.clone(),
        }
    }
}

/// A problem of a blocked check (FEAT-IMPORT-GNUCASH 9.3). `codes` lists the unsupported
/// currencies; `off` is how far an unbalanced transaction is off.
#[derive(Serialize, Deserialize, TS)]
pub struct ProblemDto {
    pub kind: String,
    pub item: ItemRefDto,
    pub account: Option<Vec<String>>,
    pub amount: Option<ImportAmountDto>,
    pub codes: Vec<String>,
    pub off: Option<ImportAmountDto>,
}

impl From<&Problem> for ProblemDto {
    fn from(p: &Problem) -> ProblemDto {
        let (codes, off) = match &p.kind {
            ProblemKind::UnsupportedCurrencies { codes } => (codes.clone(), None),
            ProblemKind::Unbalanced { off, currency } => (
                Vec::new(),
                Some(ImportAmountDto {
                    amount: (*off).into(),
                    commodity: currency.clone(),
                }),
            ),
            _ => (Vec::new(), None),
        };
        ProblemDto {
            kind: p.kind.code().to_owned(),
            item: (&p.item).into(),
            account: p.account.clone(),
            amount: p.amount.as_ref().map(|(a, c)| ImportAmountDto {
                amount: (*a).into(),
                commodity: c.clone(),
            }),
            codes,
            off,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct ImportCountsDto {
    pub accounts: u64,
    pub categories: u64,
    pub transactions: u64,
    pub prices: u64,
    pub securities: u64,
    pub first_date: Option<DateText>,
    pub last_date: Option<DateText>,
}

impl From<ImportCounts> for ImportCountsDto {
    fn from(c: ImportCounts) -> ImportCountsDto {
        ImportCountsDto {
            accounts: c.accounts,
            categories: c.categories,
            transactions: c.transactions,
            prices: c.prices,
            securities: c.securities,
            first_date: c.first_date.map(Into::into),
            last_date: c.last_date.map(Into::into),
        }
    }
}

/// The import report (FEAT-IMPORT-GNUCASH 13), with every adjustment.
#[derive(Serialize, Deserialize, TS)]
pub struct ImportReportDto {
    pub file_name: String,
    pub format: String,
    pub imported_at: Option<TimestampText>,
    pub counts: ImportCountsDto,
    pub suggested_name: String,
    pub suggested_currency: Option<String>,
    pub adjustments: Vec<AdjustmentDto>,
    pub not_imported: Vec<KindCountDto>,
    pub split_action_as_number: bool,
    pub may_be_open: bool,
    pub balances_checked: Option<u64>,
}

impl From<&ImportReport> for ImportReportDto {
    fn from(r: &ImportReport) -> ImportReportDto {
        ImportReportDto {
            file_name: r.file_name.clone(),
            format: r.format.as_str().to_owned(),
            imported_at: r.imported_at.map(Into::into),
            counts: r.counts.into(),
            suggested_name: r.suggested_name.clone(),
            suggested_currency: r.suggested_currency.clone(),
            adjustments: r.adjustments.iter().map(Into::into).collect(),
            not_imported: r
                .not_imported
                .iter()
                .map(|(k, n)| KindCountDto {
                    kind: k.code().to_owned(),
                    count: *n,
                })
                .collect(),
            split_action_as_number: r.split_action_as_number,
            may_be_open: r.may_be_open,
            balances_checked: r.balances_checked,
        }
    }
}

/// Step 2: ready or blocked, the report, and the problems (blocked) or adjustments
/// (ready) counted by kind.
#[derive(Serialize, Deserialize, TS)]
pub struct ImportCheckDto {
    pub ready: bool,
    pub report: ImportReportDto,
    pub counts_by_kind: Vec<KindCountDto>,
}

impl From<&CheckSummary> for ImportCheckDto {
    fn from(s: &CheckSummary) -> ImportCheckDto {
        ImportCheckDto {
            ready: s.ready,
            report: (&s.report).into(),
            counts_by_kind: s.counts_by_kind.iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ImportItemDto {
    Problem { problem: ProblemDto },
    Adjustment { adjustment: AdjustmentDto },
}

#[derive(Serialize, Deserialize, TS)]
pub struct ImportItemsDto {
    pub total: u64,
    pub items: Vec<ImportItemDto>,
}

impl From<&ItemPage> for ImportItemsDto {
    fn from(p: &ItemPage) -> ImportItemsDto {
        ImportItemsDto {
            total: p.total,
            items: p
                .items
                .iter()
                .map(|i| match i {
                    ImportItem::Problem(p) => ImportItemDto::Problem { problem: p.into() },
                    ImportItem::Adjustment(a) => ImportItemDto::Adjustment {
                        adjustment: a.into(),
                    },
                })
                .collect(),
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportPhaseDto {
    Reading,
    Checking,
    Writing,
    CheckingBalances,
    Done,
}

impl From<ImportPhase> for ImportPhaseDto {
    fn from(p: ImportPhase) -> ImportPhaseDto {
        match p {
            ImportPhase::Reading => ImportPhaseDto::Reading,
            ImportPhase::Checking => ImportPhaseDto::Checking,
            ImportPhase::Writing => ImportPhaseDto::Writing,
            ImportPhase::CheckingBalances => ImportPhaseDto::CheckingBalances,
            ImportPhase::Done => ImportPhaseDto::Done,
        }
    }
}

/// The phase and how far it got; `total` is 0 while unknown.
#[derive(Serialize, Deserialize, TS)]
pub struct ImportProgressDto {
    pub phase: ImportPhaseDto,
    pub done: u64,
    pub total: u64,
}

/// The result of `import_gnucash`: the new book, open (with the recovery key of a
/// protected book, shown once); the check blocked by a file changed since step 2
/// (FEAT-IMPORT-GNUCASH-AC29); or the written book didn't match the file (12.3).
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ImportGnucashDto {
    Done {
        book: BookInfoDto,
        file_name: String,
        recovery_key: Option<RecoveryKeyText>,
        report: ImportReportDto,
    },
    Blocked {
        check: ImportCheckDto,
    },
    Mismatch {
        accounts: Vec<Vec<String>>,
        expected_transactions: u64,
        imported_transactions: u64,
    },
}
