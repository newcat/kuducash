//! From raw statement line to import candidate (FEAT-IMPORT-BANK 4.2–4.8).

use std::fmt;

use jiff::civil::{Date, date};
use kuducash_domain::account::CsvDateFormat;
use kuducash_domain::text::char_len;
use rust_decimal::Decimal;

use super::raw::{RawLine, RawStatement};

const FIRST_DATE: Date = date(1900, 1, 1);
const LAST_DATE: Date = date(9999, 12, 31);
const MAX_DESCRIPTION: usize = 500;
const MAX_NUMBER: usize = 32;
const MAX_BANK_REF: usize = 255;

/// A line's place in the statement: its index in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LineId(pub u32);

/// Why a line can't be imported (FEAT-IMPORT-BANK 4.8).
#[derive(Clone, PartialEq, Eq)]
pub enum LineProblem {
    /// The amount has more decimal places than the account's currency allows.
    TooPrecise,
    /// The date is outside 1900-01-01 to 9999-12-31.
    DateOutOfRange,
    /// A CSV date cell that isn't a date in the chosen format (FEAT-IMPORT-CSV 3.6).
    CsvDate {
        text: String,
        format: CsvDateFormat,
    },
    CsvNoDate,
    CsvAmount {
        text: String,
    },
    CsvNoAmount,
    CsvBothAmounts,
    CsvDirection {
        text: String,
    },
    CsvColumns {
        found: u32,
        expected: u32,
    },
    /// A CSV line in another currency than the account's (FEAT-IMPORT-CSV 2.6).
    CsvCurrency {
        found: String,
        currency: String,
    },
}

impl LineProblem {
    /// Stable code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            LineProblem::TooPrecise => "import.line.too_precise",
            LineProblem::DateOutOfRange => "import.line.date_out_of_range",
            LineProblem::CsvDate { .. } => "import.line.csv_date",
            LineProblem::CsvNoDate => "import.line.csv_no_date",
            LineProblem::CsvAmount { .. } => "import.line.csv_amount",
            LineProblem::CsvNoAmount => "import.line.csv_no_amount",
            LineProblem::CsvBothAmounts => "import.line.csv_both_amounts",
            LineProblem::CsvDirection { .. } => "import.line.csv_direction",
            LineProblem::CsvColumns { .. } => "import.line.csv_columns",
            LineProblem::CsvCurrency { .. } => "import.line.csv_currency",
        }
    }

    /// The parameters of the catalog text. `CsvCurrency`'s `account` is added by the
    /// review from the account's name.
    #[must_use]
    pub fn params(&self) -> Vec<(&'static str, String)> {
        match self {
            LineProblem::CsvDate { text, format } => vec![
                ("text", text.clone()),
                ("format", format.pattern().to_owned()),
            ],
            LineProblem::CsvAmount { text } | LineProblem::CsvDirection { text } => {
                vec![("text", text.clone())]
            }
            LineProblem::CsvColumns { found, expected } => vec![
                ("found", found.to_string()),
                ("expected", expected.to_string()),
            ],
            LineProblem::CsvCurrency { found, currency } => vec![
                ("found", found.to_uppercase()),
                ("currency", currency.clone()),
            ],
            _ => Vec::new(),
        }
    }
}

// The texts come from the user's file (NFR-SECURITY 9).
impl fmt::Debug for LineProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// A statement line ready for matching and review.
#[derive(Clone, PartialEq, Eq)]
pub struct ImportCandidate {
    pub id: LineId,
    /// `None` only on a line with a `problem`.
    pub date: Option<Date>,
    /// Debit-positive from the target account; `None` only on a line with a `problem`.
    pub amount: Option<Decimal>,
    pub description: String,
    /// The bank's payment text, whole; the first line of `notes` (FEAT-IMPORT-BANK 4.4).
    pub payment_text: String,
    pub number: Option<String>,
    pub bank_ref: Option<String>,
    pub notes: Option<String>,
    pub problem: Option<LineProblem>,
}

impl ImportCandidate {
    /// The date and amount of a line that was read; `None` for a line with a problem
    /// the reader set.
    #[must_use]
    pub fn dated(&self) -> Option<(Date, Decimal)> {
        Some((self.date?, self.amount?))
    }
}

impl fmt::Debug for ImportCandidate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportCandidate")
            .field("id", &self.id)
            .field("problem", &self.problem)
            .finish_non_exhaustive()
    }
}

/// The catalog texts candidates need, passed in by the caller (NFR-I18N).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementTexts {
    /// "{n} payments"
    pub payments: String,
    /// "{field} in the statement: {text}"
    pub in_statement: String,
    /// The labels of the fields that can be shortened: Description, Number.
    pub labels: [String; 2],
}

impl StatementTexts {
    #[must_use]
    pub fn english() -> StatementTexts {
        StatementTexts {
            payments: "{n} payments".into(),
            in_statement: "{field} in the statement: {text}".into(),
            labels: ["Description".into(), "Number".into()],
        }
    }

    fn in_statement_line(&self, label: usize, text: &str) -> String {
        self.in_statement
            .replace("{field}", &self.labels[label])
            .replace("{text}", text)
    }
}

/// The candidates of one statement, and what was left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidates {
    pub lines: Vec<ImportCandidate>,
    pub skipped_zero: u32,
    pub skipped_pending: u32,
}

/// Whitespace runs become one space; the ends are trimmed.
fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` cut to `max` characters, with the full text in `notes` as `label`.
fn limit(
    text: String,
    max: usize,
    label: usize,
    texts: &StatementTexts,
    notes: &mut Vec<String>,
) -> String {
    if char_len(&text) <= max {
        return text;
    }
    notes.push(texts.in_statement_line(label, &text));
    text.chars().take(max).collect()
}

fn candidate(id: LineId, raw: &RawLine, scale: u32, texts: &StatementTexts) -> ImportCandidate {
    // The notes in the order of FEAT-IMPORT-BANK 4.4, 4.7 and 4.8: the payment text, a
    // batch's payments, then the full texts of shortened fields.
    let mut notes = Vec::new();
    let batch = raw.payments.len() >= 2;
    let name = clean(&raw.name);
    let payment_text = clean(&raw.payment_text);
    if !payment_text.is_empty() {
        notes.push(payment_text.clone());
    }
    let description = if batch {
        notes.extend(
            raw.payments
                .iter()
                .map(|p| format!("{}: {}", clean(&p.counterparty), clean(&p.text))),
        );
        texts
            .payments
            .replace("{n}", &raw.payments.len().to_string())
    } else if name.is_empty() {
        payment_text.clone()
    } else {
        name
    };
    let description = limit(description, MAX_DESCRIPTION, 0, texts, &mut notes);
    let number = raw
        .number
        .as_deref()
        .map(clean)
        .filter(|n| !n.is_empty())
        .map(|n| limit(n, MAX_NUMBER, 1, texts, &mut notes));
    let bank_ref = raw
        .bank_ref
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty() && !r.eq_ignore_ascii_case("NOTPROVIDED"))
        .map(|r| r.chars().take(MAX_BANK_REF).collect());
    // A problem of the reader stays; the checks below only concern lines it could read.
    let problem = raw
        .problem
        .clone()
        .or_else(|| match (raw.date, raw.amount) {
            (Some(date), Some(amount)) => {
                if amount.normalize().scale() > scale {
                    Some(LineProblem::TooPrecise)
                } else if !(FIRST_DATE..=LAST_DATE).contains(&date) {
                    Some(LineProblem::DateOutOfRange)
                } else {
                    None
                }
            }
            _ => None,
        });
    ImportCandidate {
        id,
        date: raw.date,
        amount: raw.amount,
        description,
        payment_text,
        number,
        bank_ref,
        notes: (!notes.is_empty()).then(|| notes.join("\n")),
        problem,
    }
}

/// The candidates of `raw` for an account whose currency has `scale` decimal places.
/// Zero-amount lines are left out and counted; every other line keeps its file-order id.
#[must_use]
pub fn to_candidates(raw: &RawStatement, scale: u32, texts: &StatementTexts) -> Candidates {
    let mut lines = Vec::with_capacity(raw.lines.len());
    let mut skipped_zero = 0;
    for (index, line) in raw.lines.iter().enumerate() {
        // Only a line that was read can be a zero line.
        if line.problem.is_none() && line.amount.is_some_and(|a| a.is_zero()) {
            skipped_zero += 1;
            continue;
        }
        // A statement has at most MAX_STATEMENT_LINES lines, far below u32::MAX.
        let id = LineId(u32::try_from(index).unwrap_or(u32::MAX));
        lines.push(candidate(id, line, scale, texts));
    }
    Candidates {
        lines,
        skipped_zero,
        skipped_pending: raw.skipped_pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statement::raw::RawPayment;
    use jiff::civil::date;
    use rust_decimal_macros::dec;

    fn line(name: &str, payment_text: &str, amount: Decimal) -> RawLine {
        RawLine {
            date: Some(date(2026, 11, 3)),
            amount: Some(amount),
            name: name.into(),
            payment_text: payment_text.into(),
            number: None,
            bank_ref: None,
            payments: Vec::new(),
            fields: Vec::new(),
            problem: None,
        }
    }

    fn statement(lines: Vec<RawLine>) -> RawStatement {
        RawStatement {
            account_ref: None,
            currency: Some("EUR".into()),
            period: None,
            closing: None,
            lines,
            skipped_pending: 0,
        }
    }

    fn run(lines: Vec<RawLine>) -> Candidates {
        to_candidates(&statement(lines), 2, &StatementTexts::english())
    }

    #[test]
    fn feat_import_bank_ac6_description_and_payment_text() {
        let c = run(vec![
            line(
                "  REWE  Markt\tGmbH ",
                "REWE SAGT  DANKE 4711",
                dec!(-42.50),
            ),
            line("", "Card fee", dec!(-1.00)),
        ]);
        assert_eq!(c.lines[0].description, "REWE Markt GmbH");
        assert_eq!(c.lines[0].payment_text, "REWE SAGT DANKE 4711");
        // The payment text is the first line of the transaction's notes (4.4).
        assert_eq!(c.lines[0].notes.as_deref(), Some("REWE SAGT DANKE 4711"));
        assert_eq!(c.lines[1].description, "Card fee");
    }

    #[test]
    fn feat_import_bank_ac7_batch_is_one_candidate() {
        let mut batch = line("", "", dec!(-89.40));
        batch.payments = ["A", "B", "C"]
            .into_iter()
            .map(|n| RawPayment {
                counterparty: format!("Shop {n}"),
                text: format!("Order {n}"),
            })
            .collect();
        let c = run(vec![batch]);
        assert_eq!(c.lines.len(), 1);
        assert_eq!(c.lines[0].amount, Some(dec!(-89.40)));
        assert_eq!(c.lines[0].description, "3 payments");
        assert_eq!(
            c.lines[0].notes.as_deref(),
            Some("Shop A: Order A\nShop B: Order B\nShop C: Order C")
        );
    }

    #[test]
    fn feat_import_bank_ac7_batch_notes_follow_the_payment_text() {
        let mut batch = line("", "Collective debit", dec!(-89.40));
        batch.payments = ["A", "B", "C"]
            .into_iter()
            .map(|n| RawPayment {
                counterparty: format!("Shop {n}"),
                text: format!("Order {n}"),
            })
            .collect();
        let c = run(vec![batch]);
        assert_eq!(
            c.lines[0].notes.as_deref(),
            Some("Collective debit\nShop A: Order A\nShop B: Order B\nShop C: Order C")
        );
    }

    #[test]
    fn feat_import_bank_ac8_problems_and_skipped() {
        let mut early = line("Old", "", dec!(1.00));
        early.date = Some(date(1899, 12, 31));
        let mut raw = statement(vec![
            line("Precise", "", dec!(42.505)),
            early,
            line("Zero", "", dec!(0.00)),
            line("Fine", "", dec!(42.50)),
        ]);
        raw.skipped_pending = 2;
        let c = to_candidates(&raw, 2, &StatementTexts::english());
        assert_eq!(c.lines.len(), 3);
        assert_eq!(c.lines[0].problem, Some(LineProblem::TooPrecise));
        assert_eq!(c.lines[1].problem, Some(LineProblem::DateOutOfRange));
        assert_eq!(c.lines[2].problem, None);
        assert_eq!(c.skipped_zero, 1);
        assert_eq!(c.skipped_pending, 2);
        // Ids follow file order, including the skipped zero line.
        assert_eq!(
            c.lines.iter().map(|l| l.id.0).collect::<Vec<_>>(),
            [0, 1, 3]
        );
        assert_eq!(LineProblem::TooPrecise.code(), "import.line.too_precise");
        assert_eq!(
            LineProblem::DateOutOfRange.code(),
            "import.line.date_out_of_range"
        );
    }

    #[test]
    fn trailing_zeros_are_not_extra_precision() {
        let c = run(vec![line("A", "", dec!(42.500)), line("B", "", dec!(7))]);
        assert!(c.lines.iter().all(|l| l.problem.is_none()));
    }

    #[test]
    fn notprovided_is_no_reference() {
        let mut a = line("A", "", dec!(-1.00));
        a.bank_ref = Some("NOTPROVIDED".into());
        let mut b = line("B", "", dec!(-1.00));
        b.bank_ref = Some("  ".into());
        let mut c = line("C", "", dec!(-1.00));
        c.bank_ref = Some("F-1".into());
        let mut d = line("D", "", dec!(-1.00));
        d.bank_ref = Some("x".repeat(300));
        let out = run(vec![a, b, c, d]);
        assert_eq!(out.lines[0].bank_ref, None);
        assert_eq!(out.lines[1].bank_ref, None);
        assert_eq!(out.lines[2].bank_ref.as_deref(), Some("F-1"));
        assert_eq!(out.lines[3].bank_ref.as_deref().map(str::len), Some(255));
    }

    #[test]
    fn long_description_is_shortened_with_full_text_in_notes() {
        let long = "d".repeat(600);
        let c = run(vec![line(&long, "", dec!(-1.00))]);
        assert_eq!(c.lines[0].description.chars().count(), 500);
        assert_eq!(
            c.lines[0].notes,
            Some(format!("Description in the statement: {long}"))
        );
    }

    #[test]
    fn a_long_number_is_shortened_after_the_payment_text() {
        let mut l = line("A", "Rent", dec!(-1.00));
        l.number = Some("n".repeat(33));
        let c = run(vec![l]);
        assert_eq!(c.lines[0].number.as_deref().map(str::len), Some(32));
        assert_eq!(
            c.lines[0].notes,
            Some(format!("Rent\nNumber in the statement: {}", "n".repeat(33)))
        );
    }

    #[test]
    fn a_long_payment_text_is_kept_whole_in_the_notes() {
        let long = "m".repeat(600);
        let c = run(vec![line("A", &long, dec!(-1.00))]);
        assert_eq!(c.lines[0].payment_text, long);
        assert_eq!(c.lines[0].notes.as_deref(), Some(long.as_str()));
    }

    #[test]
    fn a_description_taken_from_a_long_payment_text_is_shortened_after_it() {
        let long = "m".repeat(600);
        let c = run(vec![line("", &long, dec!(-1.00))]);
        assert_eq!(c.lines[0].description.chars().count(), 500);
        assert_eq!(
            c.lines[0].notes,
            Some(format!("{long}\nDescription in the statement: {long}"))
        );
    }

    #[test]
    fn feat_import_bank_ac4_amounts_keep_their_sign() {
        let c = run(vec![
            line("Out", "", dec!(-42.50)),
            line("In", "", dec!(1200.00)),
        ]);
        assert_eq!(c.lines[0].amount, Some(dec!(-42.50)));
        assert_eq!(c.lines[1].amount, Some(dec!(1200.00)));
    }

    #[test]
    fn raw_problem_is_kept() {
        let mut broken = line("Broken", "", dec!(0));
        broken.date = None;
        broken.amount = None;
        broken.problem = Some(LineProblem::CsvNoAmount);
        // Even a date-and-amount line keeps the reader's problem, and a zero line with a
        // problem isn't skipped as zero.
        let mut currency = line("Dollar", "", dec!(0));
        currency.problem = Some(LineProblem::CsvBothAmounts);
        let c = run(vec![broken, currency, line("Zero", "", dec!(0.00))]);
        assert_eq!(c.skipped_zero, 1);
        assert_eq!(c.lines.len(), 2);
        assert_eq!(c.lines[0].problem, Some(LineProblem::CsvNoAmount));
        assert_eq!((c.lines[0].date, c.lines[0].amount), (None, None));
        assert_eq!(c.lines[1].problem, Some(LineProblem::CsvBothAmounts));
    }
}
