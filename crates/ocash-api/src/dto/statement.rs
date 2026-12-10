//! The bank statement import's requests and responses (FEAT-IMPORT-BANK). They mirror
//! `ocash_app::statement`: decimals and dates as text, ids as text, line ids as numbers.

use ocash_app::statement::{
    CategoryLabel, ClosingCheck, CommitOutcome, Comparison, FilterCounts, LineFilter, LineId,
    LinePage, LineRow, LineStatus, MatchChoice, MatchDetails, MatchOption, OpenOutcome,
    ReviewSummary, Score, StatementInfo, StatementTexts, Verdict,
};
use ocash_domain::ids::{AccountId, SplitId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText};

/// The catalog texts an import writes into the book, in the UI language
/// (FEAT-IMPORT-BANK 4.7, 4.8). `payments` holds `{n}`, `in_statement` holds `{field}` and
/// `{text}`, and `labels` are the three field labels: Description, Number, Memo.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementTextsDto {
    pub payments: String,
    pub in_statement: String,
    pub labels: Vec<String>,
}

impl TryFrom<StatementTextsDto> for StatementTexts {
    type Error = ApiError;

    fn try_from(t: StatementTextsDto) -> Result<StatementTexts, ApiError> {
        let labels: [String; 3] = t
            .labels
            .try_into()
            .map_err(|_| ApiError::bad_field("texts.labels"))?;
        let short = |s: &str| !s.trim().is_empty() && s.chars().count() <= 200;
        if !short(&t.payments)
            || !t.payments.contains("{n}")
            || !short(&t.in_statement)
            || !t.in_statement.contains("{field}")
            || !t.in_statement.contains("{text}")
            || !labels.iter().all(|l| short(l))
        {
            return Err(ApiError::bad_field("texts"));
        }
        Ok(StatementTexts {
            payments: t.payments,
            in_statement: t.in_statement,
            labels,
        })
    }
}

/// `statement_open`: read the source and start reviewing it into `account`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementOpenRequest {
    pub source: String,
    pub account: IdText,
    /// Which statement of a file with several.
    pub statement: Option<u32>,
    /// Review into `account` although another account remembers the file's number.
    pub keep_account: bool,
    pub texts: StatementTextsDto,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LineFilterDto {
    All,
    NeedsCategory,
    Matches,
    AlreadyImported,
    Skipped,
    Problems,
}

impl From<LineFilterDto> for LineFilter {
    fn from(f: LineFilterDto) -> LineFilter {
        match f {
            LineFilterDto::All => LineFilter::All,
            LineFilterDto::NeedsCategory => LineFilter::NeedsCategory,
            LineFilterDto::Matches => LineFilter::Matches,
            LineFilterDto::AlreadyImported => LineFilter::AlreadyImported,
            LineFilterDto::Skipped => LineFilter::Skipped,
            LineFilterDto::Problems => LineFilter::Problems,
        }
    }
}

/// `statement_lines`: a page of the review table.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementLinesRequest {
    pub source: String,
    pub filter: LineFilterDto,
    /// Matches description and memo; empty means no text filter.
    pub text: String,
    pub offset: u64,
    pub limit: u32,
}

/// `statement_match`: the details of one line's match.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementLineRequest {
    pub source: String,
    pub line: u32,
}

/// `statement_set_category`: `category` null clears it.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementSetCategoryRequest {
    pub source: String,
    pub lines: Vec<u32>,
    pub category: Option<IdText>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementSetSkippedRequest {
    pub source: String,
    pub lines: Vec<u32>,
    pub skipped: bool,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MatchChoiceDto {
    KeepMine,
    UseBank,
    NotAMatch,
}

impl From<MatchChoiceDto> for MatchChoice {
    fn from(c: MatchChoiceDto) -> MatchChoice {
        match c {
            MatchChoiceDto::KeepMine => MatchChoice::KeepMine,
            MatchChoiceDto::UseBank => MatchChoice::UseBank,
            MatchChoiceDto::NotAMatch => MatchChoice::NotAMatch,
        }
    }
}

impl From<MatchChoice> for MatchChoiceDto {
    fn from(c: MatchChoice) -> MatchChoiceDto {
        match c {
            MatchChoice::KeepMine => MatchChoiceDto::KeepMine,
            MatchChoice::UseBank => MatchChoiceDto::UseBank,
            MatchChoice::NotAMatch => MatchChoiceDto::NotAMatch,
        }
    }
}

/// `statement_set_choice`: `split` picks one of the line's candidate splits.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementSetChoiceRequest {
    pub source: String,
    pub line: u32,
    pub choice: MatchChoiceDto,
    pub split: Option<IdText>,
}

/// `choose_statement_file` (desktop): the open dialog's filter names, in the UI's language.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChooseStatementFileRequest {
    pub statement_files: String,
    pub all_files: String,
}

/// One statement of a file with several.
#[derive(Serialize, Deserialize, TS)]
pub struct StatementInfoDto {
    pub index: u32,
    pub account_ref: Option<String>,
    pub currency: Option<String>,
    pub period: Option<(DateText, DateText)>,
    pub lines: u64,
}

impl From<&StatementInfo> for StatementInfoDto {
    fn from(i: &StatementInfo) -> StatementInfoDto {
        StatementInfoDto {
            index: i.index,
            account_ref: i.account_ref.clone(),
            currency: i.currency.clone(),
            period: i.period.map(|(a, b)| (a.into(), b.into())),
            lines: i.lines,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct ClosingCheckDto {
    pub date: DateText,
    pub statement: DecimalText,
    pub after_import: DecimalText,
}

impl From<&ClosingCheck> for ClosingCheckDto {
    fn from(c: &ClosingCheck) -> ClosingCheckDto {
        ClosingCheckDto {
            date: c.date.into(),
            statement: c.statement.into(),
            after_import: c.after_import.into(),
        }
    }
}

/// The summary bar (FEAT-IMPORT-BANK 5.6). `money_in` and `money_out` are positive.
#[derive(Serialize, Deserialize, TS)]
pub struct ReviewSummaryDto {
    pub lines: u64,
    pub new: u64,
    pub matches: u64,
    pub already_imported: u64,
    pub skipped: u64,
    pub problems: u64,
    pub ready: u64,
    pub money_in: DecimalText,
    pub money_out: DecimalText,
    pub skipped_zero: u32,
    pub skipped_pending: u32,
    pub closing: Option<ClosingCheckDto>,
    /// Lines with a decision not imported yet; leaving asks first when there are any.
    pub decisions: u64,
}

impl From<&ReviewSummary> for ReviewSummaryDto {
    fn from(s: &ReviewSummary) -> ReviewSummaryDto {
        ReviewSummaryDto {
            lines: s.lines,
            new: s.new,
            matches: s.matches,
            already_imported: s.already_imported,
            skipped: s.skipped,
            problems: s.problems,
            ready: s.ready,
            money_in: s.money_in.into(),
            money_out: s.money_out.into(),
            skipped_zero: s.skipped_zero,
            skipped_pending: s.skipped_pending,
            closing: s.closing.as_ref().map(Into::into),
            decisions: s.decisions,
        }
    }
}

/// The result of `statement_open`.
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StatementOpenDto {
    Choose { statements: Vec<StatementInfoDto> },
    ProposeAccount { account: IdText },
    WrongCurrency { statement: String, account: String },
    Review { summary: ReviewSummaryDto },
}

impl From<&OpenOutcome> for StatementOpenDto {
    fn from(o: &OpenOutcome) -> StatementOpenDto {
        match o {
            OpenOutcome::ChooseStatement(list) => StatementOpenDto::Choose {
                statements: list.iter().map(Into::into).collect(),
            },
            OpenOutcome::ProposeAccount { account } => StatementOpenDto::ProposeAccount {
                account: account.as_uuid().into(),
            },
            OpenOutcome::WrongCurrency { statement, account } => StatementOpenDto::WrongCurrency {
                statement: statement.clone(),
                account: account.clone(),
            },
            OpenOutcome::Review { summary, .. } => StatementOpenDto::Review {
                summary: summary.into(),
            },
            // Task 8 gives the Columns step its own variant; the API sends no CSV hints
            // yet, so `open` refuses CSV sources before this can happen.
            OpenOutcome::CsvColumns(_) => StatementOpenDto::Choose { statements: vec![] },
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LineStatusDto {
    New,
    Match,
    AlreadyImported,
    Skipped,
    Problem,
}

impl From<LineStatus> for LineStatusDto {
    fn from(s: LineStatus) -> LineStatusDto {
        match s {
            LineStatus::New => LineStatusDto::New,
            LineStatus::Match => LineStatusDto::Match,
            LineStatus::AlreadyImported => LineStatusDto::AlreadyImported,
            LineStatus::Skipped => LineStatusDto::Skipped,
            LineStatus::Problem => LineStatusDto::Problem,
        }
    }
}

/// "{matching} of {available}".
#[derive(Serialize, Deserialize, TS)]
pub struct ScoreDto {
    pub matching: u8,
    pub available: u8,
}

impl From<Score> for ScoreDto {
    fn from(s: Score) -> ScoreDto {
        ScoreDto {
            matching: s.matching,
            available: s.available,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct LineRowDto {
    pub id: u32,
    pub status: LineStatusDto,
    /// A problem's code, or `duplicate:<date of the first line>`.
    pub reason: Option<String>,
    /// The parameters of the reason's text.
    pub reason_params: std::collections::BTreeMap<String, String>,
    /// Empty only for a line that couldn't be read.
    pub date: Option<DateText>,
    pub description: String,
    pub memo: String,
    pub number: Option<String>,
    pub bank_ref: Option<String>,
    /// Empty only for a line that couldn't be read.
    pub amount: Option<DecimalText>,
    pub category: Option<IdText>,
    pub choice: Option<MatchChoiceDto>,
    pub score: Option<ScoreDto>,
    pub ready: bool,
    pub reconciled_match: bool,
}

impl From<&LineRow> for LineRowDto {
    fn from(r: &LineRow) -> LineRowDto {
        LineRowDto {
            id: r.id.0,
            status: r.status.into(),
            reason: r.reason.clone(),
            reason_params: r.reason_params.iter().cloned().collect(),
            date: r.date.map(Into::into),
            description: r.description.clone(),
            memo: r.memo.clone(),
            number: r.number.clone(),
            bank_ref: r.bank_ref.clone(),
            amount: r.amount.map(Into::into),
            category: r.category.map(|c| c.as_uuid().into()),
            choice: r.choice.map(Into::into),
            score: r.score.map(Into::into),
            ready: r.ready,
            reconciled_match: r.reconciled_match,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct FilterCountsDto {
    pub all: u64,
    pub needs_category: u64,
    pub matches: u64,
    pub already_imported: u64,
    pub skipped: u64,
    pub problems: u64,
}

impl From<FilterCounts> for FilterCountsDto {
    fn from(c: FilterCounts) -> FilterCountsDto {
        FilterCountsDto {
            all: c.all,
            needs_category: c.needs_category,
            matches: c.matches,
            already_imported: c.already_imported,
            skipped: c.skipped,
            problems: c.problems,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct StatementLinesDto {
    pub total: u64,
    pub counts: FilterCountsDto,
    pub rows: Vec<LineRowDto>,
}

impl From<&LinePage> for StatementLinesDto {
    fn from(p: &LinePage) -> StatementLinesDto {
        StatementLinesDto {
            total: p.total,
            counts: p.counts.into(),
            rows: p.rows.iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VerdictDto {
    Matches,
    DoesNotMatch,
    NotAvailable,
}

impl From<Verdict> for VerdictDto {
    fn from(v: Verdict) -> VerdictDto {
        match v {
            Verdict::Matches => VerdictDto::Matches,
            Verdict::DoesNotMatch => VerdictDto::DoesNotMatch,
            Verdict::NotAvailable => VerdictDto::NotAvailable,
        }
    }
}

/// A range of characters (not bytes) of a text, `start` inclusive and `end` exclusive.
#[derive(Serialize, Deserialize, TS)]
pub struct CharRangeDto {
    pub start: u32,
    pub end: u32,
}

impl From<&std::ops::Range<usize>> for CharRangeDto {
    fn from(r: &std::ops::Range<usize>) -> CharRangeDto {
        CharRangeDto {
            start: u32::try_from(r.start).unwrap_or(u32::MAX),
            end: u32::try_from(r.end).unwrap_or(u32::MAX),
        }
    }
}

/// The shared description word, for highlighting.
#[derive(Serialize, Deserialize, TS)]
pub struct SharedWordDto {
    pub in_file: CharRangeDto,
    pub in_book: CharRangeDto,
}

/// One candidate split compared with the line. `verdicts` are amount, date, description
/// and number, in that order.
#[derive(Serialize, Deserialize, TS)]
pub struct ComparisonDto {
    pub split: IdText,
    pub score: ScoreDto,
    pub verdicts: Vec<VerdictDto>,
    /// The line's date minus the split's, in days.
    pub days_apart: i32,
    pub shared: Option<SharedWordDto>,
}

impl From<&Comparison> for ComparisonDto {
    fn from(c: &Comparison) -> ComparisonDto {
        ComparisonDto {
            split: c.split.as_uuid().into(),
            score: c.score.into(),
            verdicts: c.verdicts.iter().map(|v| (*v).into()).collect(),
            days_apart: c.days_apart,
            shared: c.shared.as_ref().map(|(file, ours)| SharedWordDto {
                in_file: file.into(),
                in_book: ours.into(),
            }),
        }
    }
}

/// The other split's account, or `split` when the transaction has more than two splits.
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CategoryLabelDto {
    Account { account: IdText },
    Split,
}

impl From<CategoryLabel> for CategoryLabelDto {
    fn from(c: CategoryLabel) -> CategoryLabelDto {
        match c {
            CategoryLabel::Account(a) => CategoryLabelDto::Account {
                account: a.as_uuid().into(),
            },
            CategoryLabel::Split => CategoryLabelDto::Split,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct MatchOptionDto {
    pub comparison: ComparisonDto,
    pub date: DateText,
    pub description: String,
    pub category: CategoryLabelDto,
    pub number: Option<String>,
    pub amount: DecimalText,
}

impl From<&MatchOption> for MatchOptionDto {
    fn from(o: &MatchOption) -> MatchOptionDto {
        MatchOptionDto {
            comparison: (&o.comparison).into(),
            date: o.date.into(),
            description: o.description.clone(),
            category: o.category.into(),
            number: o.number.clone(),
            amount: o.amount.into(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct MatchDetailsDto {
    pub line: u32,
    pub chosen: Option<IdText>,
    pub options: Vec<MatchOptionDto>,
}

impl From<&MatchDetails> for MatchDetailsDto {
    fn from(d: &MatchDetails) -> MatchDetailsDto {
        MatchDetailsDto {
            line: d.line.0,
            chosen: d.chosen.map(|s| s.as_uuid().into()),
            options: d.options.iter().map(Into::into).collect(),
        }
    }
}

/// The result of `import_bank_file`: saved, or the book changed meanwhile and the lines
/// were matched again (FEAT-IMPORT-BANK 7.4).
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ImportBankFileDto {
    Done {
        added: u64,
        matched: u64,
        left: u64,
        summary: ReviewSummaryDto,
    },
    Changed {
        summary: ReviewSummaryDto,
    },
}

impl From<&CommitOutcome> for ImportBankFileDto {
    fn from(o: &CommitOutcome) -> ImportBankFileDto {
        match o {
            CommitOutcome::Done {
                added,
                matched,
                left,
                summary,
            } => ImportBankFileDto::Done {
                added: *added,
                matched: *matched,
                left: *left,
                summary: summary.into(),
            },
            CommitOutcome::Changed(summary) => ImportBankFileDto::Changed {
                summary: summary.into(),
            },
        }
    }
}

/// The ids a request names, parsed.
#[must_use]
pub fn line_ids(lines: &[u32]) -> Vec<LineId> {
    lines.iter().map(|n| LineId(*n)).collect()
}

pub fn account_id(text: &IdText, field: &str) -> Result<AccountId, ApiError> {
    text.parse(field).map(AccountId::from_uuid)
}

pub fn split_id(text: &IdText, field: &str) -> Result<SplitId, ApiError> {
    text.parse(field).map(SplitId::from_uuid)
}
