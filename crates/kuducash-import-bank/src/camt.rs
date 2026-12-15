//! The CAMT.053 reader: one streaming pass with a path stack and no DOM
//! (FEAT-IMPORT-BANK 3, 4). Elements are matched by local name, so the namespace prefix
//! and the schema version (02 to 13) don't matter.

use jiff::civil::Date;
use kuducash_app::import::{ImportError, ImportJob};
use kuducash_app::statement::{
    MAX_STATEMENT_LINES, RawLine, RawPayment, RawStatement, RawStatementFile, StatementFormat,
};
use quick_xml::Reader;
use quick_xml::events::Event;
use rust_decimal::Decimal;

use crate::ofx::parse_amount;
use crate::sgml::MAX_DEPTH;

/// How often a long file checks for cancellation.
const CHECK_EVERY: usize = 1000;

/// What one `TxDtls` says.
#[derive(Default)]
struct Tx {
    creditor: String,
    debtor: String,
    texts: Vec<String>,
}

/// One `Ntry` while it is read.
#[derive(Default)]
struct Entry {
    amount: Option<String>,
    credit: Option<bool>,
    booked: bool,
    booking: Option<Date>,
    booking_time: Option<Date>,
    value: Option<Date>,
    value_time: Option<Date>,
    reference: Option<String>,
    additional: String,
    txs: Vec<Tx>,
    fields: Vec<(String, String)>,
}

/// One `Bal` while it is read.
#[derive(Default)]
struct Balance {
    closing: bool,
    amount: Option<String>,
    credit: Option<bool>,
    date: Option<Date>,
}

/// One `Stmt` while it is read.
#[derive(Default)]
struct Statement {
    iban: Option<String>,
    other_id: Option<String>,
    currency: Option<String>,
    first_amount_currency: Option<String>,
    from: Option<Date>,
    to: Option<Date>,
    closing: Option<(Date, Decimal)>,
    lines: Vec<RawLine>,
    skipped_pending: u32,
}

/// Reads CAMT.053 text.
pub(crate) fn read_camt(text: &str, job: &ImportJob) -> Result<RawStatementFile, ImportError> {
    let version = match crate::detect::detect(text.as_bytes()) {
        Some(StatementFormat::Camt053 { version }) => version,
        _ => return Err(ImportError::Unreadable),
    };
    let mut reader = Reader::from_str(text);
    let config = reader.config_mut();
    config.trim_text(false);
    config.check_end_names = true;
    config.expand_empty_elements = true;
    job.set_total(text.len() as u64);

    let mut p = Parser::default();
    let mut done = 0_usize;
    loop {
        match reader.read_event().map_err(|_| ImportError::Unreadable)? {
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_owned();
                let currency = if name == "Amt" {
                    e.try_get_attribute("Ccy")
                        .map_err(|_| ImportError::Unreadable)?
                        .map(|a| a.value.into_owned())
                } else {
                    None
                };
                p.start(name, currency)?;
            }
            Event::End(_) => {
                p.end()?;
                if p.entries % CHECK_EVERY == 0 && p.entries != 0 {
                    job.check().map_err(|_| ImportError::Cancelled)?;
                }
                let position = reader.buffer_position() as usize;
                job.advance((position - done) as u64);
                done = position;
            }
            Event::Text(t) => p.text.push_str(&t.xml10_content()),
            Event::CData(c) => p.text.push_str(&c.into_inner()),
            Event::GeneralRef(r) => {
                let ch = if r.is_char_ref() {
                    r.resolve_char_ref()
                        .ok()
                        .flatten()
                        .ok_or(ImportError::Unreadable)?
                } else {
                    match r.xml10_content().as_ref() {
                        "amp" => '&',
                        "lt" => '<',
                        "gt" => '>',
                        "quot" => '"',
                        "apos" => '\'',
                        // Any other entity would need a DTD, which is refused.
                        _ => return Err(ImportError::Unreadable),
                    }
                };
                p.text.push(ch);
            }
            Event::DocType(_) => return Err(ImportError::Unreadable),
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::Empty(_) => {}
        }
    }
    if !p.path.is_empty() {
        return Err(ImportError::Unreadable);
    }
    Ok(RawStatementFile {
        format: StatementFormat::Camt053 { version },
        statements: p.statements,
    })
}

#[derive(Default)]
struct Parser {
    path: Vec<String>,
    text: String,
    amount_currency: Option<String>,
    statement: Option<Statement>,
    entry: Option<Entry>,
    balance: Option<Balance>,
    statements: Vec<RawStatement>,
    entries: usize,
}

impl Parser {
    fn start(&mut self, name: String, currency: Option<String>) -> Result<(), ImportError> {
        if self.path.len() >= MAX_DEPTH {
            return Err(ImportError::Unreadable);
        }
        self.text.clear();
        if currency.is_some() {
            self.amount_currency = currency;
        }
        match name.as_str() {
            "Stmt" => self.statement = Some(Statement::default()),
            "Ntry" if self.statement.is_some() => self.entry = Some(Entry::default()),
            "Bal" if self.statement.is_some() && self.entry.is_none() => {
                self.balance = Some(Balance::default());
            }
            "TxDtls" => {
                if let Some(entry) = &mut self.entry {
                    entry.txs.push(Tx::default());
                }
            }
            _ => {}
        }
        self.path.push(name);
        Ok(())
    }

    fn end(&mut self) -> Result<(), ImportError> {
        let text = std::mem::take(&mut self.text);
        let text = text.trim();
        if !text.is_empty() {
            self.leaf(text)?;
        }
        let name = self.path.pop().ok_or(ImportError::Unreadable)?;
        match name.as_str() {
            "Ntry" => self.finish_entry()?,
            "Bal" => self.finish_balance()?,
            "Stmt" => self.finish_statement()?,
            _ => {}
        }
        Ok(())
    }

    /// The path below the innermost element named `container`, if one is open.
    fn below(&self, container: &str) -> Option<&[String]> {
        let at = self.path.iter().rposition(|n| n == container)?;
        Some(&self.path[at + 1..])
    }

    fn leaf(&mut self, text: &str) -> Result<(), ImportError> {
        let amount_currency = self.amount_currency.clone();
        if let Some(rel) = self.below("Ntry").map(<[String]>::to_vec)
            && let Some(entry) = &mut self.entry
        {
            entry.fields.push((rel.join("/"), text.to_owned()));
            if let Some(tx_at) = rel.iter().position(|n| n == "TxDtls") {
                if let Some(tx) = entry.txs.last_mut() {
                    tx_leaf(tx, &rel[tx_at + 1..], text);
                }
                return Ok(());
            }
            let r: Vec<&str> = rel.iter().map(String::as_str).collect();
            match r.as_slice() {
                ["Amt"] => {
                    entry.amount = Some(text.to_owned());
                    if let Some(s) = &mut self.statement
                        && s.first_amount_currency.is_none()
                    {
                        s.first_amount_currency = amount_currency;
                    }
                }
                ["CdtDbtInd"] => entry.credit = Some(credit_or_debit(text)?),
                ["Sts"] | ["Sts", "Cd"] => entry.booked = text.eq_ignore_ascii_case("BOOK"),
                ["BookgDt", "Dt"] => entry.booking = Some(camt_date(text)?),
                ["BookgDt", "DtTm"] => entry.booking_time = Some(camt_date(text)?),
                ["ValDt", "Dt"] => entry.value = Some(camt_date(text)?),
                ["ValDt", "DtTm"] => entry.value_time = Some(camt_date(text)?),
                ["AcctSvcrRef"] => entry.reference = Some(text.to_owned()),
                ["AddtlNtryInf"] => entry.additional = text.to_owned(),
                _ => {}
            }
            return Ok(());
        }
        if let Some(rel) = self.below("Bal").map(<[String]>::to_vec)
            && let Some(balance) = &mut self.balance
        {
            let r: Vec<&str> = rel.iter().map(String::as_str).collect();
            match r.as_slice() {
                ["Tp", "CdOrPrtry", "Cd"] => balance.closing = text == "CLBD",
                ["Amt"] => {
                    balance.amount = Some(text.to_owned());
                    if let Some(s) = &mut self.statement
                        && s.first_amount_currency.is_none()
                    {
                        s.first_amount_currency = amount_currency;
                    }
                }
                ["CdtDbtInd"] => balance.credit = Some(credit_or_debit(text)?),
                ["Dt", "Dt"] | ["Dt", "DtTm"] => balance.date = Some(camt_date(text)?),
                _ => {}
            }
            return Ok(());
        }
        if let Some(rel) = self.below("Stmt").map(<[String]>::to_vec)
            && let Some(s) = &mut self.statement
        {
            let r: Vec<&str> = rel.iter().map(String::as_str).collect();
            match r.as_slice() {
                ["Acct", "Id", "IBAN"] => s.iban = Some(text.to_owned()),
                ["Acct", "Id", "Othr", "Id"] => s.other_id = Some(text.to_owned()),
                ["Acct", "Ccy"] => s.currency = Some(text.to_owned()),
                ["FrToDt", "FrDtTm"] => s.from = Some(camt_date(text)?),
                ["FrToDt", "ToDtTm"] => s.to = Some(camt_date(text)?),
                _ => {}
            }
        }
        Ok(())
    }

    fn finish_balance(&mut self) -> Result<(), ImportError> {
        let Some(b) = self.balance.take() else {
            return Ok(());
        };
        if !b.closing {
            return Ok(());
        }
        if let (Some(amount), Some(credit), Some(date), Some(s)) =
            (b.amount, b.credit, b.date, &mut self.statement)
        {
            s.closing = Some((date, signed(&amount, credit)?));
        }
        Ok(())
    }

    fn finish_entry(&mut self) -> Result<(), ImportError> {
        let Some(e) = self.entry.take() else {
            return Ok(());
        };
        self.entries += 1;
        let Some(s) = &mut self.statement else {
            return Ok(());
        };
        if !e.booked {
            s.skipped_pending += 1;
            return Ok(());
        }
        if s.lines.len() >= MAX_STATEMENT_LINES {
            return Err(ImportError::TooLarge);
        }
        let credit = e.credit.ok_or(ImportError::Unreadable)?;
        let amount = signed(e.amount.as_deref().ok_or(ImportError::Unreadable)?, credit)?;
        let date = e
            .booking
            .or(e.booking_time)
            .or(e.value)
            .or(e.value_time)
            .ok_or(ImportError::Unreadable)?;
        let counterparty = |tx: &Tx| {
            if credit {
                tx.debtor.clone()
            } else {
                tx.creditor.clone()
            }
        };
        let (name, mut payment_text, payments) = match e.txs.as_slice() {
            [only] => (counterparty(only), only.texts.join(" "), Vec::new()),
            [] => (String::new(), String::new(), Vec::new()),
            many => (
                String::new(),
                String::new(),
                many.iter()
                    .map(|tx| RawPayment {
                        counterparty: counterparty(tx),
                        text: tx.texts.join(" "),
                    })
                    .collect(),
            ),
        };
        if payment_text.is_empty() {
            payment_text = e.additional;
        }
        s.lines.push(RawLine {
            date: Some(date),
            amount: Some(amount),
            name,
            payment_text,
            number: None,
            bank_ref: e.reference,
            payments,
            fields: e.fields,
            problem: None,
        });
        Ok(())
    }

    fn finish_statement(&mut self) -> Result<(), ImportError> {
        let Some(s) = self.statement.take() else {
            return Ok(());
        };
        self.statements.push(RawStatement {
            account_ref: s.iban.or(s.other_id),
            currency: s.currency.or(s.first_amount_currency),
            period: s.from.zip(s.to),
            closing: s.closing,
            lines: s.lines,
            skipped_pending: s.skipped_pending,
        });
        Ok(())
    }
}

fn tx_leaf(tx: &mut Tx, rel: &[String], text: &str) {
    let r: Vec<&str> = rel.iter().map(String::as_str).collect();
    match r.as_slice() {
        ["RltdPties", "Cdtr", "Nm"] | ["RltdPties", "Cdtr", "Pty", "Nm"] => {
            text.clone_into(&mut tx.creditor);
        }
        ["RltdPties", "Dbtr", "Nm"] | ["RltdPties", "Dbtr", "Pty", "Nm"] => {
            text.clone_into(&mut tx.debtor);
        }
        ["RmtInf", "Ustrd"] => tx.texts.push(text.to_owned()),
        _ => {}
    }
}

/// `CRDT` is money in and `DBIT` money out; anything else is unreadable.
fn credit_or_debit(text: &str) -> Result<bool, ImportError> {
    match text {
        "CRDT" => Ok(true),
        "DBIT" => Ok(false),
        _ => Err(ImportError::Unreadable),
    }
}

/// A CAMT amount (always unsigned) signed by its credit/debit indicator.
fn signed(amount: &str, credit: bool) -> Result<Decimal, ImportError> {
    let value = parse_amount(amount)?;
    Ok(if credit { value } else { -value })
}

/// The calendar date of `YYYY-MM-DD` or the start of a date-time, as written.
fn camt_date(text: &str) -> Result<Date, ImportError> {
    let day = text.trim().get(..10).ok_or(ImportError::Unreadable)?;
    day.parse().map_err(|_| ImportError::Unreadable)
}
