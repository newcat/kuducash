//! The raw, format-neutral statement a reader returns (FEAT-IMPORT-BANK 4). It does no
//! accounting: no scale checks and no matching.

use std::fmt;

use jiff::civil::Date;
use rust_decimal::Decimal;

/// Everything read from one statement file.
#[derive(Clone, PartialEq, Eq)]
pub struct RawStatementFile {
    pub format: super::StatementFormat,
    pub statements: Vec<RawStatement>,
}

/// One statement of a file: an account's lines for a period.
#[derive(Clone, PartialEq, Eq)]
pub struct RawStatement {
    /// The bank's name for the account (IBAN, account number).
    pub account_ref: Option<String>,
    pub currency: Option<String>,
    pub period: Option<(Date, Date)>,
    /// The statement's closing balance and its date, signed as the bank gives it.
    pub closing: Option<(Date, Decimal)>,
    pub lines: Vec<RawLine>,
    /// Entries the file lists that aren't booked yet (CAMT `PDNG`, `INFO`).
    pub skipped_pending: u32,
}

/// One statement line. Amounts are debit-positive from the statement's account.
#[derive(Clone, PartialEq, Eq)]
pub struct RawLine {
    /// `None` only on a line whose `problem` is set (a CSV cell that couldn't be read).
    pub date: Option<Date>,
    /// `None` only on a line whose `problem` is set.
    pub amount: Option<Decimal>,
    pub name: String,
    /// The bank's free text about the payment (OFX `MEMO`, CAMT `RmtInf/Ustrd`).
    pub payment_text: String,
    pub number: Option<String>,
    pub bank_ref: Option<String>,
    /// A CAMT batch's payments (`TxDtls`).
    pub payments: Vec<RawPayment>,
    /// The line's elements as (path, text), for the line details (5.8).
    pub fields: Vec<(String, String)>,
    /// Why the reader couldn't read the line; the readers of OFX and CAMT never set it.
    pub problem: Option<super::LineProblem>,
}

/// One payment of a batch entry.
#[derive(Clone, PartialEq, Eq)]
pub struct RawPayment {
    pub counterparty: String,
    pub text: String,
}

// File content never appears in logs or errors (NFR-SECURITY 9): Debug shows counts only.

impl fmt::Debug for RawStatementFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawStatementFile")
            .field("format", &self.format)
            .field("statements", &self.statements.len())
            .finish()
    }
}

impl fmt::Debug for RawStatement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawStatement")
            .field("lines", &self.lines.len())
            .field("skipped_pending", &self.skipped_pending)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for RawLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RawLine([redacted])")
    }
}

impl fmt::Debug for RawPayment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RawPayment([redacted])")
    }
}
