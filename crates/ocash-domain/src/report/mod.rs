//! Basic reports (FEAT-REPORTS-BASIC): periods and buckets.

mod period;

pub use period::{
    Bucket, BucketKind, PeriodError, ReportPeriod, ResolvedPeriod, YearMonth, resolve_period,
};
