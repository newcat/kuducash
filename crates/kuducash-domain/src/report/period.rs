//! Report periods and their buckets (FEAT-REPORTS-BASIC 2).

use jiff::civil::Date;

use crate::book::FiscalYearStart;

/// Why a period could not be resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PeriodError {
    #[error("month out of range")]
    InvalidMonth,
    #[error("the period ends before it starts")]
    Reversed,
    #[error("the period starts in the future")]
    Future,
    #[error("fiscal year periods are not offered when the fiscal year is the calendar year")]
    FiscalNotOffered,
}

impl PeriodError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            PeriodError::InvalidMonth => "report.invalid_month",
            PeriodError::Reversed => "report.period_reversed",
            PeriodError::Future => "report.period_future",
            PeriodError::FiscalNotOffered => "report.fiscal_not_offered",
        }
    }
}

/// A calendar month. Report periods are whole months (FEAT-REPORTS-BASIC 2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct YearMonth {
    year: i16,
    month: i8,
}

impl YearMonth {
    pub fn new(year: i16, month: i8) -> Result<YearMonth, PeriodError> {
        // The year must be one jiff can represent for a whole month.
        if !(1..=12).contains(&month) || Date::new(year, month, 1).is_err() {
            return Err(PeriodError::InvalidMonth);
        }
        Ok(YearMonth { year, month })
    }

    #[must_use]
    pub fn year(&self) -> i16 {
        self.year
    }

    #[must_use]
    pub fn month(&self) -> i8 {
        self.month
    }

    #[must_use]
    pub fn first_day(&self) -> Date {
        Date::constant(self.year, self.month, 1)
    }

    #[must_use]
    pub fn last_day(&self) -> Date {
        self.first_day().last_of_month()
    }

    /// Months since year 0, so months can be counted and shifted with plain integers.
    fn index(self) -> i32 {
        i32::from(self.year) * 12 + i32::from(self.month) - 1
    }

    fn from_index(index: i32) -> Option<YearMonth> {
        let year = i16::try_from(index.div_euclid(12)).ok()?;
        let month = i8::try_from(index.rem_euclid(12) + 1).ok()?;
        YearMonth::new(year, month).ok()
    }

    fn of(date: Date) -> YearMonth {
        YearMonth {
            year: date.year(),
            month: date.month(),
        }
    }
}

/// The period choices of the report toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportPeriod {
    LastTwelveMonths,
    ThisYear,
    LastYear,
    LastThreeYears,
    AllTime,
    ThisFiscalYear,
    LastFiscalYear,
    Custom { from: YearMonth, to: YearMonth },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BucketKind {
    Month,
    Year,
}

/// One column of a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bucket {
    pub first: Date,
    pub last: Date,
    /// The bucket contains today, so it covers only part of its month or year.
    pub so_far: bool,
    /// The bucket covers its whole month or year (not cut by the period or by today).
    pub whole: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPeriod {
    pub first: Date,
    pub last: Date,
    pub kind: BucketKind,
    pub buckets: Vec<Bucket>,
}

/// Longest period that still gets monthly buckets (FEAT-REPORTS-BASIC 2.3).
const MAX_MONTHLY_BUCKETS: i32 = 36;

/// Resolves a period choice to whole months and buckets. `today` is a parameter because
/// the domain has no clock. `oldest` is the date of the oldest transaction, used by
/// `AllTime`; `Ok(None)` means an empty book has no All time period.
pub fn resolve_period(
    period: ReportPeriod,
    today: Date,
    fiscal: FiscalYearStart,
    oldest: Option<Date>,
) -> Result<Option<ResolvedPeriod>, PeriodError> {
    let now = YearMonth::of(today);
    let now_index = now.index();
    let (from, to) = match period {
        ReportPeriod::LastTwelveMonths => (now_index - 11, now_index),
        ReportPeriod::LastThreeYears => (now_index - 35, now_index),
        ReportPeriod::ThisYear => (now.index() - i32::from(now.month) + 1, now_index),
        ReportPeriod::LastYear => {
            let start = now.index() - i32::from(now.month) + 1 - 12;
            (start, start + 11)
        }
        ReportPeriod::AllTime => match oldest {
            None => return Ok(None),
            // Transactions dated in the future don't move the start past this month.
            Some(oldest) => (YearMonth::of(oldest).index().min(now_index), now_index),
        },
        ReportPeriod::ThisFiscalYear | ReportPeriod::LastFiscalYear => {
            // Only the month counts: periods are whole months (decision 1).
            let start_month = i32::from(fiscal.month());
            if start_month == 1 && fiscal.day() == 1 {
                return Err(PeriodError::FiscalNotOffered);
            }
            let this_year_start = now.index() - i32::from(now.month) + start_month;
            let start = if this_year_start <= now_index {
                this_year_start
            } else {
                this_year_start - 12
            };
            if period == ReportPeriod::ThisFiscalYear {
                (start, now_index)
            } else {
                (start - 12, start - 1)
            }
        }
        ReportPeriod::Custom { from, to } => {
            if from > to {
                return Err(PeriodError::Reversed);
            }
            if from.index() > now_index {
                return Err(PeriodError::Future);
            }
            (from.index(), to.index().min(now_index))
        }
    };

    let to = to.min(now_index);
    // Every index derives from a valid date by small shifts; failure means the date
    // range of the calendar is exhausted.
    let (Some(first_month), Some(last_month)) =
        (YearMonth::from_index(from), YearMonth::from_index(to))
    else {
        return Err(PeriodError::InvalidMonth);
    };
    let first = first_month.first_day();
    let last = if to == now_index {
        today
    } else {
        last_month.last_day()
    };
    let kind = if to - from + 1 > MAX_MONTHLY_BUCKETS {
        BucketKind::Year
    } else {
        BucketKind::Month
    };
    let buckets = match kind {
        BucketKind::Month => (from..=to)
            .filter_map(YearMonth::from_index)
            .map(|m| bucket(m.first_day(), m.last_day(), first, last, today))
            .collect(),
        // Year buckets are calendar years (decision 2).
        BucketKind::Year => (first_month.year..=last_month.year)
            .map(|y| {
                bucket(
                    Date::constant(y, 1, 1),
                    Date::constant(y, 12, 31),
                    first,
                    last,
                    today,
                )
            })
            .collect(),
    };
    Ok(Some(ResolvedPeriod {
        first,
        last,
        kind,
        buckets,
    }))
}

/// Cuts a full month or year (`full_first..=full_last`) to the period.
fn bucket(full_first: Date, full_last: Date, first: Date, last: Date, today: Date) -> Bucket {
    let cut_first = full_first.max(first);
    let cut_last = full_last.min(last);
    Bucket {
        first: cut_first,
        last: cut_last,
        so_far: cut_first <= today && today <= cut_last,
        whole: cut_first == full_first && cut_last == full_last,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i16, m: i8, day: i8) -> Date {
        Date::new(y, m, day).unwrap()
    }
    fn today() -> Date {
        d(2026, 12, 9)
    }
    fn cal() -> FiscalYearStart {
        FiscalYearStart::default()
    }
    fn fy(text: &str) -> FiscalYearStart {
        FiscalYearStart::parse(text).unwrap()
    }
    fn resolve(p: ReportPeriod) -> ResolvedPeriod {
        resolve_period(p, today(), cal(), Some(d(2020, 1, 1)))
            .unwrap()
            .unwrap()
    }
    fn ym(y: i16, m: i8) -> YearMonth {
        YearMonth::new(y, m).unwrap()
    }

    #[test]
    fn last_12_months_is_jan_to_dec_with_dec_so_far() {
        let r = resolve(ReportPeriod::LastTwelveMonths);
        assert_eq!(r.kind, BucketKind::Month);
        assert_eq!(r.buckets.len(), 12);
        assert_eq!(r.first, d(2026, 1, 1));
        assert_eq!(r.last, today());
        let last = r.buckets.last().unwrap();
        assert_eq!((last.first, last.last), (d(2026, 12, 1), today()));
        assert!(last.so_far && !last.whole);
        assert!(r.buckets[..11].iter().all(|b| b.whole && !b.so_far));
    }

    #[test]
    fn feat_reports_basic_ac17_this_fiscal_year_from_april() {
        let r = resolve_period(ReportPeriod::ThisFiscalYear, today(), fy("04-01"), None)
            .unwrap()
            .unwrap();
        assert_eq!(r.buckets.len(), 9);
        assert_eq!(r.first, d(2026, 4, 1));
        assert!(r.buckets[8].so_far);
        let r = resolve_period(ReportPeriod::LastFiscalYear, today(), fy("04-01"), None)
            .unwrap()
            .unwrap();
        assert_eq!((r.first, r.last), (d(2025, 4, 1), d(2026, 3, 31)));
        assert_eq!(r.buckets.len(), 12);
        assert!(r.buckets.iter().all(|b| b.whole && !b.so_far));
    }

    #[test]
    fn fiscal_year_not_yet_started_this_year_uses_previous_year() {
        let r = resolve_period(
            ReportPeriod::ThisFiscalYear,
            d(2026, 2, 10),
            fy("04-01"),
            None,
        )
        .unwrap()
        .unwrap();
        assert_eq!(r.first, d(2025, 4, 1));
        assert_eq!(r.buckets.len(), 11);
    }

    #[test]
    fn fiscal_day_is_ignored() {
        let r = resolve_period(ReportPeriod::ThisFiscalYear, today(), fy("04-06"), None)
            .unwrap()
            .unwrap();
        assert_eq!(r.first, d(2026, 4, 1));
    }

    #[test]
    fn fiscal_start_jan_15_is_offered() {
        let r = resolve_period(ReportPeriod::ThisFiscalYear, today(), fy("01-15"), None)
            .unwrap()
            .unwrap();
        assert_eq!(
            (r.first, r.last, r.buckets.len()),
            (d(2026, 1, 1), today(), 12)
        );
    }

    #[test]
    fn fiscal_periods_refused_for_calendar_fiscal_year() {
        for p in [ReportPeriod::ThisFiscalYear, ReportPeriod::LastFiscalYear] {
            assert_eq!(
                resolve_period(p, today(), cal(), None),
                Err(PeriodError::FiscalNotOffered)
            );
        }
    }

    #[test]
    fn feat_reports_basic_ac11_last_3_years_is_36_months() {
        let r = resolve(ReportPeriod::LastThreeYears);
        assert_eq!(r.kind, BucketKind::Month);
        assert_eq!(r.buckets.len(), 36);
        assert_eq!(r.first, d(2024, 1, 1));
    }

    #[test]
    fn feat_reports_basic_ac11_all_time_2006_is_yearly() {
        let r = resolve_period(ReportPeriod::AllTime, today(), cal(), Some(d(2006, 3, 15)))
            .unwrap()
            .unwrap();
        assert_eq!(r.kind, BucketKind::Year);
        assert_eq!(r.buckets.len(), 21);
        let f = &r.buckets[0];
        assert_eq!((f.first, f.last), (d(2006, 3, 1), d(2006, 12, 31)));
        assert!(!f.whole && !f.so_far);
        let l = r.buckets.last().unwrap();
        assert_eq!((l.first, l.last), (d(2026, 1, 1), today()));
        assert!(l.so_far && !l.whole);
    }

    #[test]
    fn custom_37_months_is_yearly() {
        let r = resolve(ReportPeriod::Custom {
            from: ym(2023, 12),
            to: ym(2026, 12),
        });
        assert_eq!(r.kind, BucketKind::Year);
        assert_eq!(r.buckets.len(), 4);
    }

    #[test]
    fn custom_36_months_is_monthly() {
        let r = resolve(ReportPeriod::Custom {
            from: ym(2024, 1),
            to: ym(2026, 12),
        });
        assert_eq!(r.kind, BucketKind::Month);
        assert_eq!(r.buckets.len(), 36);
    }

    #[test]
    fn custom_reversed_is_refused() {
        let p = ReportPeriod::Custom {
            from: ym(2026, 5),
            to: ym(2026, 4),
        };
        assert_eq!(
            resolve_period(p, today(), cal(), None),
            Err(PeriodError::Reversed)
        );
    }

    #[test]
    fn custom_future_from_is_refused() {
        let p = ReportPeriod::Custom {
            from: ym(2027, 1),
            to: ym(2027, 3),
        };
        assert_eq!(
            resolve_period(p, today(), cal(), None),
            Err(PeriodError::Future)
        );
    }

    #[test]
    fn custom_future_to_is_clamped() {
        let r = resolve(ReportPeriod::Custom {
            from: ym(2026, 10),
            to: ym(2027, 3),
        });
        assert_eq!(r.last, today());
        assert_eq!(r.buckets.len(), 3);
    }

    #[test]
    fn all_time_with_only_future_transactions_starts_this_month() {
        let r = resolve_period(ReportPeriod::AllTime, today(), cal(), Some(d(2027, 2, 1)))
            .unwrap()
            .unwrap();
        assert_eq!(r.buckets.len(), 1);
        assert_eq!(r.first, d(2026, 12, 1));
    }

    #[test]
    fn empty_book_all_time_is_none() {
        assert_eq!(
            resolve_period(ReportPeriod::AllTime, today(), cal(), None),
            Ok(None)
        );
    }

    #[test]
    fn this_year_and_last_year() {
        let r = resolve(ReportPeriod::ThisYear);
        assert_eq!(
            (r.first, r.last, r.buckets.len()),
            (d(2026, 1, 1), today(), 12)
        );
        assert!(r.buckets[11].so_far && !r.buckets[11].whole);
        let r = resolve(ReportPeriod::LastYear);
        assert_eq!((r.first, r.last), (d(2025, 1, 1), d(2025, 12, 31)));
        assert!(r.buckets.iter().all(|b| b.whole));
    }

    #[test]
    fn invalid_month_is_refused() {
        assert_eq!(YearMonth::new(2026, 13), Err(PeriodError::InvalidMonth));
        assert_eq!(YearMonth::new(2026, 0), Err(PeriodError::InvalidMonth));
    }
}
