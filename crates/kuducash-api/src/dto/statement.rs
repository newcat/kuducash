//! The bank statement import's requests and responses (FEAT-IMPORT-BANK). They mirror
//! `kuducash_app::statement`: decimals and dates as text, ids as text, line ids as numbers.

use kuducash_app::statement::{
    CategoryLabel, ClosingCheck, CommitOutcome, Comparison, CsvColumns, CsvHints, CsvOpen,
    CsvPreview, CsvReviewed, FilterCounts, LineFilter, LineId, LinePage, LineRow, LineStatus,
    MatchChoice, MatchDetails, MatchOption, OpenOutcome, ReviewSummary, Score, StatementInfo,
    StatementTexts, Verdict,
};
use kuducash_domain::account::{
    CsvDateFormat, CsvEncoding, CsvFileSettings, CsvLayout, CsvMissing, CsvRole, CsvSeparator,
    DecimalSeparator,
};
use kuducash_domain::ids::{AccountId, SplitId};
use kuducash_domain::suggestion::SuggestionLevel;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText};

/// The catalog texts an import writes into the book, in the UI language
/// (FEAT-IMPORT-BANK 4.7, 4.8). `payments` holds `{n}`, `in_statement` holds `{field}` and
/// `{text}`, and `labels` are the two field labels: Description, Number.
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
        let labels: [String; 2] = t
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
    /// The layout and hints of a CSV file; required for CSV, ignored for other formats.
    pub csv: Option<CsvOpenDto>,
}

macro_rules! dto_enum {
    ($dto:ident <-> $dom:ident { $($v:ident),* $(,)? }) => {
        impl From<$dto> for $dom {
            fn from(d: $dto) -> $dom {
                match d { $($dto::$v => $dom::$v),* }
            }
        }
        impl From<$dom> for $dto {
            fn from(d: $dom) -> $dto {
                match d { $($dom::$v => $dto::$v),* }
            }
        }
    };
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CsvEncodingDto {
    Utf8,
    Utf16le,
    Utf16be,
    Windows1252,
    #[serde(rename = "iso8859_1")]
    #[ts(rename = "iso8859_1")]
    Iso8859_1,
    #[serde(rename = "iso8859_15")]
    #[ts(rename = "iso8859_15")]
    Iso8859_15,
}

impl From<CsvEncodingDto> for CsvEncoding {
    fn from(d: CsvEncodingDto) -> CsvEncoding {
        match d {
            CsvEncodingDto::Utf8 => CsvEncoding::Utf8,
            CsvEncodingDto::Utf16le => CsvEncoding::Utf16Le,
            CsvEncodingDto::Utf16be => CsvEncoding::Utf16Be,
            CsvEncodingDto::Windows1252 => CsvEncoding::Windows1252,
            CsvEncodingDto::Iso8859_1 => CsvEncoding::Iso8859_1,
            CsvEncodingDto::Iso8859_15 => CsvEncoding::Iso8859_15,
        }
    }
}

impl From<CsvEncoding> for CsvEncodingDto {
    fn from(d: CsvEncoding) -> CsvEncodingDto {
        match d {
            CsvEncoding::Utf8 => CsvEncodingDto::Utf8,
            CsvEncoding::Utf16Le => CsvEncodingDto::Utf16le,
            CsvEncoding::Utf16Be => CsvEncodingDto::Utf16be,
            CsvEncoding::Windows1252 => CsvEncodingDto::Windows1252,
            CsvEncoding::Iso8859_1 => CsvEncodingDto::Iso8859_1,
            CsvEncoding::Iso8859_15 => CsvEncodingDto::Iso8859_15,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CsvSeparatorDto {
    Comma,
    Semicolon,
    Tab,
    Pipe,
}
dto_enum!(CsvSeparatorDto <-> CsvSeparator { Comma, Semicolon, Tab, Pipe });

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CsvDateFormatDto {
    Ymd,
    DmyDot,
    DmySlash,
    MdySlash,
    DmyDash,
    YmdCompact,
    DmyDotShort,
    DmySlashShort,
    MdySlashShort,
}
dto_enum!(CsvDateFormatDto <-> CsvDateFormat {
    Ymd, DmyDot, DmySlash, MdySlash, DmyDash, YmdCompact, DmyDotShort, DmySlashShort,
    MdySlashShort
});

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DecimalSeparatorDto {
    Point,
    Comma,
}
dto_enum!(DecimalSeparatorDto <-> DecimalSeparator { Point, Comma });

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CsvRoleDto {
    Ignore,
    Date,
    Amount,
    MoneyIn,
    MoneyOut,
    Direction,
    Description,
    PaymentText,
    Number,
    BankRef,
    Balance,
    Currency,
}
dto_enum!(CsvRoleDto <-> CsvRole {
    Ignore, Date, Amount, MoneyIn, MoneyOut, Direction, Description, PaymentText, Number, BankRef,
    Balance, Currency
});

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CsvMissingDto {
    Date,
    Amount,
}
dto_enum!(CsvMissingDto <-> CsvMissing { Date, Amount });

/// How a CSV file is read (FEAT-IMPORT-CSV 3).
#[derive(Serialize, Deserialize, TS, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CsvLayoutDto {
    pub encoding: CsvEncodingDto,
    pub separator: CsvSeparatorDto,
    pub skip_top: u8,
    pub skip_bottom: u8,
    pub header: bool,
    /// One role per column.
    pub roles: Vec<CsvRoleDto>,
    /// One text per column when the file has a header.
    pub header_texts: Option<Vec<String>>,
    pub reverse_signs: bool,
    pub direction_in: String,
    pub direction_out: String,
    pub date_format: CsvDateFormatDto,
    pub decimal: DecimalSeparatorDto,
}

impl From<CsvLayoutDto> for CsvLayout {
    fn from(d: CsvLayoutDto) -> CsvLayout {
        CsvLayout {
            settings: CsvFileSettings {
                encoding: d.encoding.into(),
                separator: d.separator.into(),
                skip_top: d.skip_top,
                skip_bottom: d.skip_bottom,
                header: d.header,
            },
            roles: d.roles.into_iter().map(Into::into).collect(),
            header_texts: d.header_texts,
            reverse_signs: d.reverse_signs,
            direction_in: d.direction_in,
            direction_out: d.direction_out,
            date_format: d.date_format.into(),
            decimal: d.decimal.into(),
        }
    }
}

impl From<&CsvLayout> for CsvLayoutDto {
    fn from(l: &CsvLayout) -> CsvLayoutDto {
        CsvLayoutDto {
            encoding: l.settings.encoding.into(),
            separator: l.settings.separator.into(),
            skip_top: l.settings.skip_top,
            skip_bottom: l.settings.skip_bottom,
            header: l.settings.header,
            roles: l.roles.iter().map(|r| (*r).into()).collect(),
            header_texts: l.header_texts.clone(),
            reverse_signs: l.reverse_signs,
            direction_in: l.direction_in.clone(),
            direction_out: l.direction_out.clone(),
            date_format: l.date_format.into(),
            decimal: l.decimal.into(),
        }
    }
}

/// What the UI knows that the file doesn't say: today (for two-digit years) and the
/// number format of the user's locale (tie-breaks of the guesses).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CsvHintsDto {
    pub today: DateText,
    pub date_format: Option<CsvDateFormatDto>,
    pub decimal: DecimalSeparatorDto,
}

/// The CSV part of `statement_open`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CsvOpenDto {
    /// The layout chosen in the Columns step; null to use the saved layout or the guesses.
    pub layout: Option<CsvLayoutDto>,
    pub hints: CsvHintsDto,
}

impl CsvOpenDto {
    pub fn into_domain(self) -> Result<CsvOpen, ApiError> {
        Ok(CsvOpen {
            layout: self.layout.map(Into::into),
            hints: CsvHints {
                today: self.hints.today.parse("csv.hints.today")?,
                date_format: self.hints.date_format.map(Into::into),
                decimal: self.hints.decimal.into(),
            },
        })
    }
}

/// `statement_csv_preview`: the Columns step's preview for `layout`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementCsvPreviewRequest {
    pub source: String,
    pub layout: CsvLayoutDto,
    pub today: DateText,
}

/// A problem of one CSV line: the stable code and the parameters of its text.
#[derive(Serialize, Deserialize, TS)]
pub struct CsvProblemDto {
    pub code: String,
    pub params: std::collections::BTreeMap<String, String>,
}

/// One line as the Columns step's result table shows it.
#[derive(Serialize, Deserialize, TS)]
pub struct CsvResultRowDto {
    pub date: Option<DateText>,
    pub description: String,
    pub payment_text: String,
    pub amount: Option<DecimalText>,
    pub problem: Option<CsvProblemDto>,
    /// The column the problem is in, counted from 0.
    pub problem_column: Option<u32>,
}

#[derive(Serialize, Deserialize, TS)]
pub struct CsvPreviewDto {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub results: Vec<CsvResultRowDto>,
    pub total: u64,
    pub problems: u64,
    pub missing: Option<CsvMissingDto>,
}

impl From<&CsvPreview> for CsvPreviewDto {
    fn from(p: &CsvPreview) -> CsvPreviewDto {
        CsvPreviewDto {
            columns: p.columns.clone(),
            rows: p.rows.clone(),
            results: p
                .results
                .iter()
                .map(|r| CsvResultRowDto {
                    date: r.date.map(Into::into),
                    description: r.description.clone(),
                    payment_text: r.payment_text.clone(),
                    amount: r.amount.map(Into::into),
                    problem: r.problem.as_ref().map(|p| CsvProblemDto {
                        code: p.code().to_owned(),
                        params: p
                            .params()
                            .into_iter()
                            .map(|(k, v)| (k.to_owned(), v))
                            .collect(),
                    }),
                    problem_column: r.problem_column.and_then(|c| u32::try_from(c).ok()),
                })
                .collect(),
            total: p.total,
            problems: p.problems,
            missing: p.missing.map(Into::into),
        }
    }
}

/// The Columns step to show.
#[derive(Serialize, Deserialize, TS)]
pub struct CsvColumnsDto {
    pub layout: CsvLayoutDto,
    /// A saved layout was pre-filled, but the file doesn't fit it.
    pub looks_different: bool,
    /// Several date formats fit the file.
    pub date_ambiguous: bool,
    pub preview: CsvPreviewDto,
}

impl From<&CsvColumns> for CsvColumnsDto {
    fn from(c: &CsvColumns) -> CsvColumnsDto {
        CsvColumnsDto {
            layout: (&c.layout).into(),
            looks_different: c.looks_different,
            date_ambiguous: c.date_ambiguous,
            preview: (&c.preview).into(),
        }
    }
}

/// The layout a CSV review was read with.
#[derive(Serialize, Deserialize, TS)]
pub struct CsvReviewedDto {
    pub layout: CsvLayoutDto,
    /// It is the account's saved layout.
    pub saved: bool,
}

impl From<&CsvReviewed> for CsvReviewedDto {
    fn from(c: &CsvReviewed) -> CsvReviewedDto {
        CsvReviewedDto {
            layout: (&c.layout).into(),
            saved: c.saved,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LineFilterDto {
    All,
    NeedsCategory,
    Suggested,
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
            LineFilterDto::Suggested => LineFilter::Suggested,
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

/// `statement_accept_suggestions`: turns the suggestions of these lines into the user's
/// choice (FEAT-IMPORT-RULES 4.4).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatementLinesIdsRequest {
    pub source: String,
    pub lines: Vec<u32>,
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
    /// New lines whose category is a suggestion, and of those the ones to check.
    pub suggested: u64,
    pub to_check: u64,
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
            suggested: s.suggested,
            to_check: s.to_check,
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
    Choose {
        statements: Vec<StatementInfoDto>,
    },
    ProposeAccount {
        account: IdText,
    },
    WrongCurrency {
        statement: String,
        account: String,
    },
    Review {
        summary: ReviewSummaryDto,
        /// How a CSV file was read.
        csv: Option<CsvReviewedDto>,
    },
    CsvColumns {
        columns: CsvColumnsDto,
    },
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
            OpenOutcome::Review { summary, csv } => StatementOpenDto::Review {
                summary: summary.into(),
                csv: csv.as_ref().map(Into::into),
            },
            OpenOutcome::CsvColumns(c) => StatementOpenDto::CsvColumns { columns: c.into() },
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

/// How sure a suggestion is; the confidence itself never leaves the core.
#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionLevelDto {
    Confident,
    Check,
}

impl From<SuggestionLevel> for SuggestionLevelDto {
    fn from(l: SuggestionLevel) -> SuggestionLevelDto {
        match l {
            SuggestionLevel::Confident => SuggestionLevelDto::Confident,
            SuggestionLevel::Check => SuggestionLevelDto::Check,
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
    pub payment_text: String,
    pub number: Option<String>,
    pub bank_ref: Option<String>,
    /// Empty only for a line that couldn't be read.
    pub amount: Option<DecimalText>,
    /// The effective category: the user's, else the suggestion's.
    pub category: Option<IdText>,
    /// Set exactly when `category` is still a suggestion.
    pub suggested: Option<SuggestionLevelDto>,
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
            payment_text: r.payment_text.clone(),
            number: r.number.clone(),
            bank_ref: r.bank_ref.clone(),
            amount: r.amount.map(Into::into),
            category: r.category.map(|c| c.as_uuid().into()),
            suggested: r.suggested.map(Into::into),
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
    pub suggested: u64,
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
            suggested: c.suggested,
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
