//! Basic reports (FEAT-REPORTS-BASIC): the period, the four reports and their requests.
//! Every value is an `AggregateValuationDto` (decision 10); the UI formats labels from
//! the buckets' dates and flags (decision 12).

use std::collections::HashMap;

use kuducash_app::queries::report::{
    BalanceRow, Bar, BarKind, CategoryRow, FlowBucket, IncomeSpendingReport, LevelRow,
    MissingPrice, NetWorthPoint, NetWorthReport, ReportSide, SeriesRow, SpendingOverTimeReport,
    WhereMoneyGoesReport,
};
use kuducash_domain::ids::CommodityId;
use kuducash_domain::report::rank::Share;
use kuducash_domain::report::{Bucket, BucketKind, ReportPeriod, ResolvedPeriod, YearMonth};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::sidebar::{AggregateValuationDto, SignModeDto};
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText};

/// A calendar month, `YYYY-MM`.
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[serde(transparent)]
pub struct MonthText(pub String);

impl MonthText {
    /// Strict `YYYY-MM`; anything else is `report.invalid_month`.
    pub fn parse(&self) -> Result<YearMonth, ApiError> {
        let bad = || ApiError::new("report.invalid_month");
        let b = self.0.as_bytes();
        if b.len() != 7 || b[4] != b'-' {
            return Err(bad());
        }
        let digits = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
        let (y, m) = (&self.0[..4], &self.0[5..]);
        if !digits(y) || !digits(m) {
            return Err(bad());
        }
        let year = y.parse::<i16>().map_err(|_| bad())?;
        let month = m.parse::<i8>().map_err(|_| bad())?;
        YearMonth::new(year, month).map_err(|e| ApiError::new(e.code()))
    }
}

/// The period choices of the toolbar.
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportPeriodDto {
    #[serde(rename = "last_12_months")]
    Last12Months,
    ThisYear,
    LastYear,
    #[serde(rename = "last_3_years")]
    Last3Years,
    AllTime,
    ThisFiscalYear,
    LastFiscalYear,
    Custom {
        from: MonthText,
        to: MonthText,
    },
}

impl TryFrom<&ReportPeriodDto> for ReportPeriod {
    type Error = ApiError;

    fn try_from(p: &ReportPeriodDto) -> Result<ReportPeriod, ApiError> {
        Ok(match p {
            ReportPeriodDto::Last12Months => ReportPeriod::LastTwelveMonths,
            ReportPeriodDto::ThisYear => ReportPeriod::ThisYear,
            ReportPeriodDto::LastYear => ReportPeriod::LastYear,
            ReportPeriodDto::Last3Years => ReportPeriod::LastThreeYears,
            ReportPeriodDto::AllTime => ReportPeriod::AllTime,
            ReportPeriodDto::ThisFiscalYear => ReportPeriod::ThisFiscalYear,
            ReportPeriodDto::LastFiscalYear => ReportPeriod::LastFiscalYear,
            ReportPeriodDto::Custom { from, to } => ReportPeriod::Custom {
                from: from.parse()?,
                to: to.parse()?,
            },
        })
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReportSideDto {
    Spending,
    Income,
}

impl From<ReportSideDto> for ReportSide {
    fn from(s: ReportSideDto) -> ReportSide {
        match s {
            ReportSideDto::Spending => ReportSide::Spending,
            ReportSideDto::Income => ReportSide::Income,
        }
    }
}

impl From<ReportSide> for ReportSideDto {
    fn from(s: ReportSide) -> ReportSideDto {
        match s {
            ReportSide::Spending => ReportSideDto::Spending,
            ReportSide::Income => ReportSideDto::Income,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BucketKindDto {
    Month,
    Year,
}

impl From<BucketKind> for BucketKindDto {
    fn from(k: BucketKind) -> BucketKindDto {
        match k {
            BucketKind::Month => BucketKindDto::Month,
            BucketKind::Year => BucketKindDto::Year,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct BucketDto {
    pub first: DateText,
    pub last: DateText,
    pub so_far: bool,
    pub whole: bool,
}

impl From<&Bucket> for BucketDto {
    fn from(b: &Bucket) -> BucketDto {
        BucketDto {
            first: b.first.into(),
            last: b.last.into(),
            so_far: b.so_far,
            whole: b.whole,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct ResolvedPeriodDto {
    pub first: DateText,
    pub last: DateText,
    pub kind: BucketKindDto,
    pub buckets: Vec<BucketDto>,
}

impl From<&ResolvedPeriod> for ResolvedPeriodDto {
    fn from(p: &ResolvedPeriod) -> ResolvedPeriodDto {
        ResolvedPeriodDto {
            first: p.first.into(),
            last: p.last.into(),
            kind: p.kind.into(),
            buckets: p.buckets.iter().map(Into::into).collect(),
        }
    }
}

/// A run of consecutive buckets (inclusive indices).
#[derive(Serialize, Deserialize, TS)]
pub struct BucketRangeDto {
    pub first_bucket: u32,
    pub last_bucket: u32,
}

/// A commodity that couldn't be converted, and where (decision 10). `code` is the
/// commodity's symbol.
#[derive(Serialize, Deserialize, TS)]
pub struct MissingPriceDto {
    pub commodity: IdText,
    pub code: String,
    pub ranges: Vec<BucketRangeDto>,
}

/// The commodities' symbols, by id.
pub type Codes = HashMap<CommodityId, String>;

fn index(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

fn missing(m: &[MissingPrice], codes: &Codes) -> Vec<MissingPriceDto> {
    m.iter()
        .map(|m| MissingPriceDto {
            commodity: m.commodity.as_uuid().into(),
            code: codes.get(&m.commodity).cloned().unwrap_or_default(),
            ranges: m
                .ranges
                .iter()
                .map(|&(first, last)| BucketRangeDto {
                    first_bucket: index(first),
                    last_bucket: index(last),
                })
                .collect(),
        })
        .collect()
}

fn val(v: &kuducash_domain::price::AggregateValuation) -> AggregateValuationDto {
    v.into()
}

fn id(a: kuducash_domain::ids::AccountId) -> IdText {
    a.as_uuid().into()
}

/// A category's share of the level's net total.
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ShareDto {
    Percent { value: DecimalText },
    BelowOne { negative: bool },
}

impl From<Share> for ShareDto {
    fn from(s: Share) -> ShareDto {
        match s {
            Share::Percent(v) => ShareDto::Percent { value: v.into() },
            Share::BelowOne { negative } => ShareDto::BelowOne { negative },
        }
    }
}

// Net worth

#[derive(Serialize, Deserialize, TS)]
pub struct NetWorthPointDto {
    pub bucket: BucketDto,
    pub own: AggregateValuationDto,
    pub owe: AggregateValuationDto,
    pub net: AggregateValuationDto,
}

impl From<&NetWorthPoint> for NetWorthPointDto {
    fn from(p: &NetWorthPoint) -> NetWorthPointDto {
        NetWorthPointDto {
            bucket: (&p.bucket).into(),
            own: val(&p.own),
            owe: val(&p.owe),
            net: val(&p.net),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct BalanceRowDto {
    pub account: IdText,
    pub depth: u8,
    pub value: AggregateValuationDto,
}

impl From<&BalanceRow> for BalanceRowDto {
    fn from(r: &BalanceRow) -> BalanceRowDto {
        BalanceRowDto {
            account: id(r.account),
            depth: r.depth,
            value: val(&r.value),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct NetWorthReportDto {
    pub period: ResolvedPeriodDto,
    pub points: Vec<NetWorthPointDto>,
    pub today_net: AggregateValuationDto,
    pub change: AggregateValuationDto,
    pub balance_sheet: Vec<BalanceRowDto>,
    pub missing: Vec<MissingPriceDto>,
    pub empty_period: bool,
}

impl NetWorthReportDto {
    #[must_use]
    pub fn new(r: &NetWorthReport, codes: &Codes) -> NetWorthReportDto {
        NetWorthReportDto {
            period: (&r.period).into(),
            points: r.points.iter().map(Into::into).collect(),
            today_net: val(&r.today_net),
            change: val(&r.change),
            balance_sheet: r.balance_sheet.iter().map(Into::into).collect(),
            missing: missing(&r.missing, codes),
            empty_period: r.empty_period,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NetWorthResultDto {
    EmptyBook,
    Ready { report: Box<NetWorthReportDto> },
}

// Income and spending

#[derive(Serialize, Deserialize, TS)]
pub struct FlowBucketDto {
    pub bucket: BucketDto,
    pub income: AggregateValuationDto,
    pub spending: AggregateValuationDto,
    pub difference: AggregateValuationDto,
}

impl From<&FlowBucket> for FlowBucketDto {
    fn from(b: &FlowBucket) -> FlowBucketDto {
        FlowBucketDto {
            bucket: (&b.bucket).into(),
            income: val(&b.income),
            spending: val(&b.spending),
            difference: val(&b.difference),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct CategoryRowDto {
    pub account: IdText,
    pub depth: u8,
    pub total: AggregateValuationDto,
}

impl From<&CategoryRow> for CategoryRowDto {
    fn from(r: &CategoryRow) -> CategoryRowDto {
        CategoryRowDto {
            account: id(r.account),
            depth: r.depth,
            total: val(&r.total),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct IncomeSpendingReportDto {
    pub period: ResolvedPeriodDto,
    pub buckets: Vec<FlowBucketDto>,
    pub income: AggregateValuationDto,
    pub spending: AggregateValuationDto,
    pub difference: AggregateValuationDto,
    pub income_statement: Vec<CategoryRowDto>,
    pub missing: Vec<MissingPriceDto>,
    pub empty_period: bool,
}

impl IncomeSpendingReportDto {
    #[must_use]
    pub fn new(r: &IncomeSpendingReport, codes: &Codes) -> IncomeSpendingReportDto {
        IncomeSpendingReportDto {
            period: (&r.period).into(),
            buckets: r.buckets.iter().map(Into::into).collect(),
            income: val(&r.income),
            spending: val(&r.spending),
            difference: val(&r.difference),
            income_statement: r.income_statement.iter().map(Into::into).collect(),
            missing: missing(&r.missing, codes),
            empty_period: r.empty_period,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IncomeSpendingResultDto {
    EmptyBook,
    Ready {
        report: Box<IncomeSpendingReportDto>,
    },
}

// Where the money goes

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BarKindDto {
    Category { has_children: bool },
    Directly,
    Other { count: u32 },
}

impl From<BarKind> for BarKindDto {
    fn from(k: BarKind) -> BarKindDto {
        match k {
            BarKind::Category { has_children } => BarKindDto::Category { has_children },
            BarKind::Directly => BarKindDto::Directly,
            BarKind::Other { count } => BarKindDto::Other { count },
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct BarDto {
    pub kind: BarKindDto,
    pub account: Option<IdText>,
    pub total: AggregateValuationDto,
    pub share: Option<ShareDto>,
}

impl From<&Bar> for BarDto {
    fn from(b: &Bar) -> BarDto {
        BarDto {
            kind: b.kind.into(),
            account: b.account.map(id),
            total: val(&b.total),
            share: b.share.map(Into::into),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct LevelRowDto {
    pub account: IdText,
    pub depth: u8,
    pub directly: bool,
    pub total: AggregateValuationDto,
    pub share: Option<ShareDto>,
}

impl From<&LevelRow> for LevelRowDto {
    fn from(r: &LevelRow) -> LevelRowDto {
        LevelRowDto {
            account: id(r.account),
            depth: r.depth,
            directly: r.directly,
            total: val(&r.total),
            share: r.share.map(Into::into),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct WhereMoneyGoesReportDto {
    pub period: ResolvedPeriodDto,
    pub side: ReportSideDto,
    pub category: Option<IdText>,
    pub path: Vec<IdText>,
    pub bars: Vec<BarDto>,
    pub rows: Vec<LevelRowDto>,
    pub total: AggregateValuationDto,
    pub missing: Vec<MissingPriceDto>,
    pub empty_period: bool,
}

impl WhereMoneyGoesReportDto {
    #[must_use]
    pub fn new(r: &WhereMoneyGoesReport, codes: &Codes) -> WhereMoneyGoesReportDto {
        WhereMoneyGoesReportDto {
            period: (&r.period).into(),
            side: r.side.into(),
            category: r.category.map(id),
            path: r.path.iter().map(|a| id(*a)).collect(),
            bars: r.bars.iter().map(Into::into).collect(),
            rows: r.rows.iter().map(Into::into).collect(),
            total: val(&r.total),
            missing: missing(&r.missing, codes),
            empty_period: r.empty_period,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WhereMoneyGoesResultDto {
    EmptyBook,
    Ready {
        report: Box<WhereMoneyGoesReportDto>,
    },
}

// Spending over time

#[derive(Serialize, Deserialize, TS)]
pub struct SeriesRowDto {
    /// `null` = Other.
    pub account: Option<IdText>,
    pub colour: u8,
    pub cells: Vec<AggregateValuationDto>,
    /// What the chart stacks: each cell's positive known part (never negative).
    pub stack: Vec<AggregateValuationDto>,
    pub total: AggregateValuationDto,
}

impl From<&SeriesRow> for SeriesRowDto {
    fn from(r: &SeriesRow) -> SeriesRowDto {
        SeriesRowDto {
            account: r.account.map(id),
            colour: r.colour,
            cells: r.cells.iter().map(val).collect(),
            stack: r.stack.iter().map(val).collect(),
            total: val(&r.total),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct SpendingOverTimeReportDto {
    pub period: ResolvedPeriodDto,
    pub series: Vec<SeriesRowDto>,
    pub folded: Vec<SeriesRowDto>,
    pub column_totals: Vec<AggregateValuationDto>,
    pub total: AggregateValuationDto,
    pub missing: Vec<MissingPriceDto>,
    pub empty_period: bool,
}

impl SpendingOverTimeReportDto {
    #[must_use]
    pub fn new(r: &SpendingOverTimeReport, codes: &Codes) -> SpendingOverTimeReportDto {
        SpendingOverTimeReportDto {
            period: (&r.period).into(),
            series: r.series.iter().map(Into::into).collect(),
            folded: r.folded.iter().map(Into::into).collect(),
            column_totals: r.column_totals.iter().map(val).collect(),
            total: val(&r.total),
            missing: missing(&r.missing, codes),
            empty_period: r.empty_period,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpendingOverTimeResultDto {
    EmptyBook,
    Ready {
        report: Box<SpendingOverTimeReportDto>,
    },
}

// Requests; `today` is the device's local date (decision 16).

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NetWorthRequest {
    pub period: ReportPeriodDto,
    pub today: DateText,
    #[serde(default)]
    pub sign: Option<SignModeDto>,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ReportRequest {
    pub period: ReportPeriodDto,
    pub today: DateText,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct WhereMoneyGoesRequest {
    pub period: ReportPeriodDto,
    pub today: DateText,
    pub side: ReportSideDto,
    #[serde(default)]
    pub category: Option<IdText>,
}
