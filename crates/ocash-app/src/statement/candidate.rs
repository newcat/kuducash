//! From raw statement line to import candidate (FEAT-IMPORT-BANK 4.2–4.8).

use std::fmt;

use jiff::civil::{Date, date};
use ocash_domain::text::char_len;
use rust_decimal::Decimal;

use super::raw::{RawLine, RawStatement};

const FIRST_DATE: Date = date(1900, 1, 1);
const LAST_DATE: Date = date(9999, 12, 31);
const MAX_DESCRIPTION: usize = 500;
const MAX_NUMBER: usize = 32;
const MAX_MEMO: usize = 500;
const MAX_BANK_REF: usize = 255;

/// A line's place in the statement: its index in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LineId(pub u32);

/// Why a line can't be imported (FEAT-IMPORT-BANK 4.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineProblem {
    /// The amount has more decimal places than the account's currency allows.
    TooPrecise,
    /// The date is outside 1900-01-01 to 9999-12-31.
    DateOutOfRange,
}

impl LineProblem {
    /// Stable code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            LineProblem::TooPrecise => "import.line.too_precise",
            LineProblem::DateOutOfRange => "import.line.date_out_of_range",
        }
    }
}

/// A statement line ready for matching and review.
#[derive(Clone, PartialEq, Eq)]
pub struct ImportCandidate {
    pub id: LineId,
    pub date: Date,
    /// Debit-positive from the target account.
    pub amount: Decimal,
    pub description: String,
    pub memo: String,
    pub number: Option<String>,
    pub bank_ref: Option<String>,
    pub notes: Option<String>,
    pub problem: Option<LineProblem>,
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
    /// The labels of the fields that can be shortened: Description, Number, Memo.
    pub labels: [String; 3],
}

impl StatementTexts {
    #[must_use]
    pub fn english() -> StatementTexts {
        StatementTexts {
            payments: "{n} payments".into(),
            in_statement: "{field} in the statement: {text}".into(),
            labels: ["Description".into(), "Number".into(), "Memo".into()],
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
    let mut notes = Vec::new();
    let batch = raw.payments.len() >= 2;
    let name = clean(&raw.name);
    let memo = clean(&raw.memo);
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
        memo.clone()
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
    let memo = limit(memo, MAX_MEMO, 2, texts, &mut notes);
    let bank_ref = raw
        .bank_ref
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty() && !r.eq_ignore_ascii_case("NOTPROVIDED"))
        .map(|r| r.chars().take(MAX_BANK_REF).collect());
    let problem = if raw.amount.normalize().scale() > scale {
        Some(LineProblem::TooPrecise)
    } else if !(FIRST_DATE..=LAST_DATE).contains(&raw.date) {
        Some(LineProblem::DateOutOfRange)
    } else {
        None
    };
    ImportCandidate {
        id,
        date: raw.date,
        amount: raw.amount,
        description,
        memo,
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
        if line.amount.is_zero() {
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

    fn line(name: &str, memo: &str, amount: Decimal) -> RawLine {
        RawLine {
            date: date(2026, 11, 3),
            amount,
            name: name.into(),
            memo: memo.into(),
            number: None,
            bank_ref: None,
            payments: Vec::new(),
            fields: Vec::new(),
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
    fn feat_import_bank_ac6_description_and_memo() {
        let c = run(vec![
            line("  REWE  Markt\tGmbH ", "", dec!(-42.50)),
            line("", "Card fee", dec!(-1.00)),
        ]);
        assert_eq!(c.lines[0].description, "REWE Markt GmbH");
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
        assert_eq!(c.lines[0].amount, dec!(-89.40));
        assert_eq!(c.lines[0].description, "3 payments");
        assert_eq!(
            c.lines[0].notes.as_deref(),
            Some("Shop A: Order A\nShop B: Order B\nShop C: Order C")
        );
    }

    #[test]
    fn feat_import_bank_ac8_problems_and_skipped() {
        let mut early = line("Old", "", dec!(1.00));
        early.date = date(1899, 12, 31);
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
    fn long_number_and_memo_are_shortened_too() {
        let mut l = line("A", &"m".repeat(501), dec!(-1.00));
        l.number = Some("n".repeat(33));
        let c = run(vec![l]);
        assert_eq!(c.lines[0].number.as_deref().map(str::len), Some(32));
        assert_eq!(c.lines[0].memo.chars().count(), 500);
        let notes = c.lines[0].notes.as_deref().unwrap();
        assert!(notes.contains("Number in the statement: "));
        assert!(notes.contains("Memo in the statement: "));
    }

    #[test]
    fn feat_import_bank_ac4_amounts_keep_their_sign() {
        let c = run(vec![
            line("Out", "", dec!(-42.50)),
            line("In", "", dec!(1200.00)),
        ]);
        assert_eq!(c.lines[0].amount, dec!(-42.50));
        assert_eq!(c.lines[1].amount, dec!(1200.00));
    }
}
