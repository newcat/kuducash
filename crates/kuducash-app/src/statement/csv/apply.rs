//! Reading a table with a layout (FEAT-IMPORT-CSV 3.2, 3.3, 2.6, 3.8, 7): one raw line
//! per row, in file order, with the problems of the rows that can't be read.

use jiff::civil::Date;
use kuducash_domain::account::{AmountForm, CsvLayout, CsvRole};
use rust_decimal::Decimal;

use super::CsvTable;
use super::reference::derived_refs;
use super::values::{read_amount, read_date};
use crate::statement::{LineProblem, RawLine, RawStatement};

/// What reading a cell needs to know about the account.
#[derive(Debug, Clone, Copy)]
pub struct CsvContext<'a> {
    /// The account's ISO currency code.
    pub currency: &'a str,
    /// The currency's decimal places.
    pub scale: u32,
    /// The device's date, for two-digit years.
    pub today: Date,
}

/// The lines of a table as read, with the column of each problem to mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvRead {
    pub statement: RawStatement,
    pub problems: u64,
    /// One entry per line: the column whose cell caused the line's problem.
    pub problem_columns: Vec<Option<usize>>,
}

/// One line as the preview's result table shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct CsvResultRow {
    pub date: Option<Date>,
    pub description: String,
    pub payment_text: String,
    pub amount: Option<Decimal>,
    pub problem: Option<LineProblem>,
    pub problem_column: Option<usize>,
}

impl std::fmt::Debug for CsvResultRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CsvResultRow([redacted])")
    }
}

/// The first `limit` lines of `read`, for the preview.
#[must_use]
pub fn result_rows(read: &CsvRead, limit: usize) -> Vec<CsvResultRow> {
    read.statement
        .lines
        .iter()
        .zip(&read.problem_columns)
        .take(limit)
        .map(|(l, column)| CsvResultRow {
            date: l.date,
            description: l.name.clone(),
            payment_text: l.payment_text.clone(),
            amount: l.amount,
            problem: l.problem.clone(),
            problem_column: *column,
        })
        .collect()
}

/// Reads every row of `table` with `layout`. Without a Bank reference column, each line
/// gets a derived reference. The closing balance is that of the latest line.
#[must_use]
pub fn apply_layout(table: &CsvTable, layout: &CsvLayout, ctx: &CsvContext<'_>) -> CsvRead {
    let reader = RowReader::new(layout, ctx);
    let mut lines = Vec::with_capacity(table.rows.len());
    let mut balances = Vec::with_capacity(table.rows.len());
    let mut problem_columns = Vec::with_capacity(table.rows.len());
    for row in &table.rows {
        let read = reader.read(row, table.header.as_deref());
        lines.push(read.line);
        balances.push(read.balance);
        problem_columns.push(read.problem_column);
    }
    let problems = lines.iter().filter(|l| l.problem.is_some()).count() as u64;
    let closing = closing_balance(&lines, &balances);
    if reader.bank_ref.is_none() {
        derived_refs(&mut lines, ctx.scale, &balances);
    }
    CsvRead {
        statement: RawStatement {
            account_ref: None,
            currency: None,
            period: None,
            closing,
            lines,
            skipped_pending: 0,
        },
        problems,
        problem_columns,
    }
}

/// The balance of the line with the latest date, the last one in file order on a tie. No
/// balance at all if that line's cell is empty or unreadable (7.1).
fn closing_balance(lines: &[RawLine], balances: &[Option<Decimal>]) -> Option<(Date, Decimal)> {
    let (index, date) = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| l.date.map(|d| (i, d)))
        .max_by_key(|(i, d)| (*d, *i))?;
    Some((date, balances[index]?))
}

struct RowRead {
    line: RawLine,
    balance: Option<Decimal>,
    problem_column: Option<usize>,
}

struct RowReader<'a> {
    layout: &'a CsvLayout,
    ctx: &'a CsvContext<'a>,
    date: Option<usize>,
    form: Option<AmountForm<'a>>,
    descriptions: Vec<usize>,
    payment_texts: Vec<usize>,
    number: Option<usize>,
    bank_ref: Option<usize>,
    balance: Option<usize>,
    currency: Option<usize>,
    /// Reverse signs negates the amount and the balance, with the Amount form only.
    reverse: bool,
}

/// A cell, or the empty text when the row is shorter (the column count is checked first).
fn cell(row: &[String], column: Option<usize>) -> &str {
    column
        .and_then(|c| row.get(c))
        .map_or("", |s| s.as_str())
        .trim()
}

impl<'a> RowReader<'a> {
    fn new(layout: &'a CsvLayout, ctx: &'a CsvContext<'a>) -> RowReader<'a> {
        let first = |role| layout.columns_with(role).first().copied();
        let form = layout.amount_form();
        RowReader {
            layout,
            ctx,
            date: first(CsvRole::Date),
            form,
            descriptions: layout.columns_with(CsvRole::Description),
            payment_texts: layout.columns_with(CsvRole::PaymentText),
            number: first(CsvRole::Number),
            bank_ref: first(CsvRole::BankRef),
            balance: first(CsvRole::Balance),
            currency: first(CsvRole::Currency),
            reverse: matches!(form, Some(AmountForm::Signed { reverse: true, .. })),
        }
    }

    fn amount(&self, text: &str) -> Option<Decimal> {
        read_amount(text, self.layout.decimal, self.ctx.currency)
    }

    fn join(row: &[String], columns: &[usize]) -> String {
        columns
            .iter()
            .map(|c| cell(row, Some(*c)))
            .filter(|c| !c.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn read(&self, row: &[String], header: Option<&[String]>) -> RowRead {
        let mut line = RawLine {
            date: None,
            amount: None,
            name: Self::join(row, &self.descriptions),
            payment_text: Self::join(row, &self.payment_texts),
            number: Some(cell(row, self.number).to_owned()).filter(|n| !n.is_empty()),
            bank_ref: Some(cell(row, self.bank_ref).to_owned())
                .filter(|r| !r.is_empty() && !r.eq_ignore_ascii_case("NOTPROVIDED")),
            payments: Vec::new(),
            fields: row
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let name = header
                        .and_then(|h| h.get(i))
                        .filter(|h| !h.trim().is_empty())
                        .cloned()
                        .unwrap_or_else(|| format!("Column {}", i + 1));
                    (name, c.clone())
                })
                .collect(),
            problem: None,
        };
        let balance = self
            .balance
            .and_then(|c| self.amount(cell(row, Some(c))))
            .map(|b| if self.reverse { -b } else { b });
        let mut problem_column = None;
        match self.read_values(row, &mut line) {
            Ok(()) => {}
            Err((problem, column)) => {
                line.problem = Some(problem);
                problem_column = column;
            }
        }
        RowRead {
            line,
            balance,
            problem_column,
        }
    }

    /// Fills `line.date` and `line.amount`; the first check that fails is the problem.
    fn read_values(
        &self,
        row: &[String],
        line: &mut RawLine,
    ) -> Result<(), (LineProblem, Option<usize>)> {
        let expected = self.layout.roles.len();
        if row.len() < expected {
            return Err((
                LineProblem::CsvColumns {
                    found: u32::try_from(row.len()).unwrap_or(u32::MAX),
                    expected: u32::try_from(expected).unwrap_or(u32::MAX),
                },
                None,
            ));
        }
        let text = cell(row, self.date);
        if text.is_empty() {
            return Err((LineProblem::CsvNoDate, self.date));
        }
        line.date = Some(
            read_date(text, self.layout.date_format, self.ctx.today).ok_or_else(|| {
                (
                    LineProblem::CsvDate {
                        text: text.to_owned(),
                        format: self.layout.date_format,
                    },
                    self.date,
                )
            })?,
        );
        let (amount, column) = self.read_amount_form(row)?;
        line.amount = Some(amount);
        // More decimals than the currency has (3.5): marked here, so the Columns step shows
        // it; the amount stays visible.
        if amount.normalize().scale() > self.ctx.scale {
            return Err((LineProblem::TooPrecise, Some(column)));
        }
        let found = cell(row, self.currency);
        if !found.is_empty() && !found.eq_ignore_ascii_case(self.ctx.currency) {
            return Err((
                LineProblem::CsvCurrency {
                    found: found.to_owned(),
                    currency: self.ctx.currency.to_owned(),
                },
                self.currency,
            ));
        }
        Ok(())
    }

    /// The amount and the column it was read from.
    fn read_amount_form(
        &self,
        row: &[String],
    ) -> Result<(Decimal, usize), (LineProblem, Option<usize>)> {
        let one = |column: usize| -> Result<Option<Decimal>, (LineProblem, Option<usize>)> {
            let text = cell(row, Some(column));
            if text.is_empty() {
                return Ok(None);
            }
            self.amount(text).map(Some).ok_or_else(|| {
                (
                    LineProblem::CsvAmount {
                        text: text.to_owned(),
                    },
                    Some(column),
                )
            })
        };
        match self.form {
            // The layout is incomplete: the Columns step says so, and no line can be read.
            None => Err((LineProblem::CsvNoAmount, None)),
            Some(AmountForm::Signed { column, reverse }) => {
                let a = one(column)?.ok_or((LineProblem::CsvNoAmount, Some(column)))?;
                Ok((if reverse { -a } else { a }, column))
            }
            Some(AmountForm::InOut {
                money_in,
                money_out,
            }) => match (one(money_in)?, one(money_out)?) {
                (None, None) => Err((LineProblem::CsvNoAmount, Some(money_in))),
                (Some(i), None) => Ok((i.abs(), money_in)),
                (None, Some(o)) => Ok((-o.abs(), money_out)),
                (Some(i), Some(o)) if i.is_zero() => Ok((-o.abs(), money_out)),
                (Some(i), Some(o)) if o.is_zero() => Ok((i.abs(), money_in)),
                (Some(_), Some(_)) => Err((LineProblem::CsvBothAmounts, Some(money_in))),
            },
            Some(AmountForm::WithDirection {
                amount,
                direction,
                money_in,
                money_out,
            }) => {
                let a = one(amount)?.ok_or((LineProblem::CsvNoAmount, Some(amount)))?;
                let d = cell(row, Some(direction));
                let d_key = d.to_lowercase();
                if d_key == money_in.to_lowercase() {
                    Ok((a.abs(), amount))
                } else if d_key == money_out.to_lowercase() {
                    Ok((-a.abs(), amount))
                } else {
                    Err((
                        LineProblem::CsvDirection { text: d.to_owned() },
                        Some(direction),
                    ))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statement::csv::test_support::{layout, table};
    use crate::statement::{StatementTexts, to_candidates};
    use jiff::civil::date;
    use kuducash_domain::account::{CsvDateFormat, DecimalSeparator};
    use rust_decimal_macros::dec;
    use sha2::{Digest, Sha256};

    const CTX: CsvContext<'static> = CsvContext {
        currency: "EUR",
        scale: 2,
        today: date(2026, 12, 10),
    };

    fn german(roles: &[CsvRole]) -> CsvLayout {
        let mut l = layout(roles);
        l.date_format = CsvDateFormat::DmyDot;
        l.decimal = DecimalSeparator::Comma;
        l
    }

    fn read(roles: &[CsvRole], rows: &[&[&str]]) -> CsvRead {
        apply_layout(&table(None, rows), &german(roles), &CTX)
    }

    fn amounts(r: &CsvRead) -> Vec<Option<Decimal>> {
        r.statement.lines.iter().map(|l| l.amount).collect()
    }

    fn problem_codes(r: &CsvRead) -> Vec<Option<&'static str>> {
        r.statement
            .lines
            .iter()
            .map(|l| l.problem.as_ref().map(LineProblem::code))
            .collect()
    }

    #[test]
    fn feat_import_csv_ac3_sparkasse_roles() {
        use CsvRole::*;
        let t = table(
            Some(&[
                "Buchungstag",
                "Empfänger",
                "Verwendungszweck",
                "Betrag",
                "Saldo",
            ]),
            &[
                &[
                    "03.11.2026",
                    "REWE Markt GmbH",
                    "REWE SAGT DANKE 4711",
                    "-42,50",
                    "1.234,56",
                ],
                &[
                    "02.11.2026",
                    "Stadtwerke",
                    "Abschlag Strom",
                    "-89,00",
                    "1.277,06",
                ],
            ],
        );
        let l = german(&[Date, Description, PaymentText, Amount, Balance]);
        let r = apply_layout(&t, &l, &CTX);
        let first = &r.statement.lines[0];
        assert_eq!(first.date, Some(date(2026, 11, 3)));
        assert_eq!(first.name, "REWE Markt GmbH");
        assert_eq!(first.payment_text, "REWE SAGT DANKE 4711");
        assert_eq!(first.amount, Some(dec!(-42.50)));
        assert_eq!(r.problems, 0);
        assert_eq!(
            r.statement.closing,
            Some((date(2026, 11, 3), dec!(1234.56)))
        );
        // The line details show every cell under its header text.
        assert_eq!(
            first.fields[1],
            ("Empfänger".to_owned(), "REWE Markt GmbH".to_owned())
        );
    }

    #[test]
    fn feat_import_csv_ac5_money_in_and_out() {
        use CsvRole::*;
        let r = read(
            &[Date, MoneyIn, MoneyOut],
            &[
                &["03.11.2026", "", "12,00"],
                &["03.11.2026", "100,00", ""],
                &["03.11.2026", "5,00", "5,00"],
                &["03.11.2026", "", ""],
                &["03.11.2026", "", "-42,50"],
            ],
        );
        assert_eq!(
            amounts(&r),
            [
                Some(dec!(-12.00)),
                Some(dec!(100.00)),
                None,
                None,
                Some(dec!(-42.50))
            ]
        );
        assert_eq!(
            problem_codes(&r),
            [
                None,
                None,
                Some("import.line.csv_both_amounts"),
                Some("import.line.csv_no_amount"),
                None
            ]
        );
        assert_eq!(r.problems, 2);
    }

    #[test]
    fn feat_import_csv_ac6_direction() {
        use CsvRole::*;
        let mut l = german(&[Date, Amount, Direction]);
        l.direction_in = "H".into();
        l.direction_out = "S".into();
        let t = table(
            None,
            &[
                &["03.11.2026", "42,50", "S"],
                &["03.11.2026", "42,50", "h"],
                &["03.11.2026", "42,50", " H "],
                &["03.11.2026", "42,50", "X"],
            ],
        );
        let r = apply_layout(&t, &l, &CTX);
        assert_eq!(
            amounts(&r),
            [
                Some(dec!(-42.50)),
                Some(dec!(42.50)),
                Some(dec!(42.50)),
                None
            ]
        );
        assert_eq!(
            r.statement.lines[3].problem,
            Some(LineProblem::CsvDirection { text: "X".into() })
        );
        assert_eq!(r.problem_columns[3], Some(2));
    }

    #[test]
    fn feat_import_csv_ac7_reverse_signs() {
        use CsvRole::*;
        let mut l = layout(&[Date, Amount, Balance]);
        l.reverse_signs = true;
        l.date_format = CsvDateFormat::Ymd;
        let t = table(None, &[&["2026-11-03", "19.99", "250.00"]]);
        let r = apply_layout(&t, &l, &CTX);
        assert_eq!(r.statement.lines[0].amount, Some(dec!(-19.99)));
        assert_eq!(
            r.statement.closing,
            Some((date(2026, 11, 3), dec!(-250.00)))
        );
    }

    #[test]
    fn feat_import_csv_ac12_currency_column() {
        use CsvRole::*;
        let r = read(
            &[Date, Amount, Currency],
            &[
                &["03.11.2026", "-1,00", "EUR"],
                &["03.11.2026", "-1,00", "usd"],
            ],
        );
        assert_eq!(r.statement.lines[0].problem, None);
        assert_eq!(
            r.statement.lines[1].problem,
            Some(LineProblem::CsvCurrency {
                found: "usd".into(),
                currency: "EUR".into()
            })
        );
        assert_eq!(r.problem_columns[1], Some(2));
    }

    #[test]
    fn feat_import_csv_ac17_identical_rows() {
        use CsvRole::*;
        let r = read(
            &[Date, Description, Amount],
            &[
                &["03.11.2026", "Café", "-3,20"],
                &["03.11.2026", "Café", "-3,20"],
                &["04.11.2026", "Café", "-3,20"],
            ],
        );
        let refs: Vec<_> = r
            .statement
            .lines
            .iter()
            .map(|l| l.bank_ref.clone().unwrap())
            .collect();
        let hash = hex_of("2026-11-03\u{1f}-3.20\u{1f}Café\u{1f}\u{1f}\u{1f}");
        assert_eq!(hash.len(), 32);
        assert_eq!(refs[0], format!("csv:{hash}#1"));
        assert_eq!(refs[1], format!("csv:{hash}#2"));
        // Another day is another hash, counted from 1 again.
        assert!(refs[2].ends_with("#1") && !refs[2].contains(&hash));
    }

    fn hex_of(text: &str) -> String {
        Sha256::digest(text.as_bytes())
            .iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn derived_references_use_cleaned_values_and_the_balance() {
        use CsvRole::*;
        let r = read(
            &[Date, Description, Number, Amount, Balance],
            &[&["03.11.2026", "  Café   Bar ", " 17 ", "-3,2", "10,5"]],
        );
        let expected = hex_of("2026-11-03\u{1f}-3.20\u{1f}Café Bar\u{1f}\u{1f}17\u{1f}10.50");
        assert_eq!(
            r.statement.lines[0].bank_ref.as_deref(),
            Some(format!("csv:{expected}#1").as_str())
        );
    }

    #[test]
    fn bank_ref_column_disables_derived_refs() {
        use CsvRole::*;
        let r = read(
            &[Date, Amount, BankRef],
            &[
                &["03.11.2026", "-1,00", "TX-1"],
                &["03.11.2026", "-1,00", ""],
                &["03.11.2026", "-1,00", "NOTPROVIDED"],
            ],
        );
        let refs: Vec<_> = r
            .statement
            .lines
            .iter()
            .map(|l| l.bank_ref.as_deref())
            .collect();
        assert_eq!(refs, [Some("TX-1"), None, None]);
    }

    #[test]
    fn short_row_is_a_problem() {
        use CsvRole::*;
        let r = read(
            &[Date, Description, PaymentText, Amount, Balance],
            &[
                &["03.11.2026", "x"],
                &["03.11.2026", "x", "y", "-1,00", "5,00", "extra"],
            ],
        );
        assert_eq!(
            r.statement.lines[0].problem,
            Some(LineProblem::CsvColumns {
                found: 2,
                expected: 5
            })
        );
        assert_eq!(r.statement.lines[0].bank_ref, None);
        assert_eq!(r.problem_columns[0], None);
        // Extra columns beyond the layout are ignored.
        assert_eq!(r.statement.lines[1].problem, None);
    }

    #[test]
    fn extra_columns_are_ignored() {
        use CsvRole::*;
        let r = read(&[Date, Amount], &[&["03.11.2026", "-1,00", "a", "b", "c"]]);
        assert_eq!(r.problems, 0);
    }

    #[test]
    fn date_and_amount_problems_name_the_cell() {
        use CsvRole::*;
        let r = read(
            &[Date, Amount],
            &[
                &["31.02.2026", "-1,00"],
                &["", "-1,00"],
                &["03.11.2026", "4x2"],
                &["03.11.2026", ""],
            ],
        );
        assert_eq!(
            r.statement.lines[0].problem,
            Some(LineProblem::CsvDate {
                text: "31.02.2026".into(),
                format: CsvDateFormat::DmyDot
            })
        );
        assert_eq!(
            problem_codes(&r),
            [
                Some("import.line.csv_date"),
                Some("import.line.csv_no_date"),
                Some("import.line.csv_amount"),
                Some("import.line.csv_no_amount")
            ]
        );
        assert_eq!(r.problem_columns, [Some(0), Some(0), Some(1), Some(1)]);
        let rows = result_rows(&r, 2);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].problem_column, Some(0));
    }

    #[test]
    fn an_incomplete_layout_reads_no_line() {
        use CsvRole::*;
        let r = read(&[Date, Ignore], &[&["03.11.2026", "-1,00"]]);
        assert_eq!(problem_codes(&r), [Some("import.line.csv_no_amount")]);
    }

    #[test]
    fn feat_import_csv_ac8_a_too_precise_amount_is_a_problem_in_the_preview_and_the_review() {
        use CsvRole::*;
        let r = read(&[Date, Amount], &[&["03.11.2026", "42,505"]]);
        // The Columns step marks and counts it (3.5, 3.6), with the amount still shown.
        assert_eq!(r.problems, 1);
        assert_eq!(problem_codes(&r), [Some("import.line.too_precise")]);
        assert_eq!(r.problem_columns, [Some(1)]);
        assert_eq!(amounts(&r), [Some(dec!(42.505))]);
        let c = to_candidates(&r.statement, 2, &StatementTexts::english());
        assert_eq!(c.lines[0].problem, Some(LineProblem::TooPrecise));
    }

    #[test]
    fn a_too_precise_amount_marks_the_column_it_came_from() {
        use CsvRole::*;
        let r = read(
            &[Date, MoneyIn, MoneyOut],
            &[&["03.11.2026", "", "1,234"], &["03.11.2026", "1,00", ""]],
        );
        assert_eq!(problem_codes(&r), [Some("import.line.too_precise"), None]);
        assert_eq!(r.problem_columns, [Some(2), None]);
    }

    #[test]
    fn latest_date_balance_wins_and_ties_take_the_last() {
        use CsvRole::*;
        let r = read(
            &[Date, Amount, Balance],
            &[
                &["30.11.2026", "-1,00", "10,00"],
                &["30.11.2026", "-1,00", "9,00"],
                &["01.11.2026", "-1,00", "99,00"],
            ],
        );
        assert_eq!(r.statement.closing, Some((date(2026, 11, 30), dec!(9.00))));
        // An unreadable balance on the latest line: no closing check, and no problem line.
        let r = read(
            &[Date, Amount, Balance],
            &[
                &["30.11.2026", "-1,00", "n/a"],
                &["01.11.2026", "-1,00", "99,00"],
            ],
        );
        assert_eq!(r.statement.closing, None);
        assert_eq!(r.problems, 0);
    }
}
