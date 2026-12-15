//! Mapping an OFX element tree to raw statements (FEAT-IMPORT-BANK 4).

use std::str::FromStr;

use jiff::civil::Date;
use kuducash_app::import::{ImportError, ImportJob};
use kuducash_app::statement::{
    MAX_STATEMENT_LINES, RawLine, RawStatement, RawStatementFile, StatementFormat,
};
use rust_decimal::Decimal;

use crate::sgml::{Node, parse_sgml, parse_xml};

/// How often a long file checks for cancellation.
const CHECK_EVERY: usize = 1000;

/// Reads OFX text: `xml` for OFX 2.x, else OFX 1.x with its header still in front.
pub(crate) fn read_ofx(
    text: &str,
    xml: bool,
    job: &ImportJob,
) -> Result<RawStatementFile, ImportError> {
    let root = if xml {
        parse_xml(text)?
    } else {
        parse_sgml(text)?
    };
    let ofx = root.child("OFX").ok_or(ImportError::Unreadable)?;
    let mut nodes = Vec::new();
    collect_statements(ofx, &mut nodes);
    let total: usize = nodes
        .iter()
        .map(|s| s.children.iter().map(|t| t.children.len()).sum::<usize>())
        .sum();
    job.set_total(total as u64);
    let mut statements = Vec::with_capacity(nodes.len());
    for node in nodes {
        statements.push(statement(node, job)?);
    }
    Ok(RawStatementFile {
        format: if xml {
            StatementFormat::Ofx2
        } else {
            StatementFormat::Ofx1
        },
        statements,
    })
}

/// The bank and credit card statements. Investment statements aren't read.
fn collect_statements<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
    for child in &node.children {
        match child.name.as_str() {
            "STMTRS" | "CCSTMTRS" => out.push(child),
            "INVSTMTRS" => {}
            _ => collect_statements(child, out),
        }
    }
}

fn statement(node: &Node, job: &ImportJob) -> Result<RawStatement, ImportError> {
    let account_ref = node
        .text_at("BANKACCTFROM/ACCTID")
        .or_else(|| node.text_at("CCACCTFROM/ACCTID"))
        .map(str::to_owned);
    let period = match (
        node.text_at("BANKTRANLIST/DTSTART"),
        node.text_at("BANKTRANLIST/DTEND"),
    ) {
        (Some(from), Some(to)) => Some((ofx_date(from)?, ofx_date(to)?)),
        _ => None,
    };
    let closing = match (
        node.text_at("LEDGERBAL/DTASOF"),
        node.text_at("LEDGERBAL/BALAMT"),
    ) {
        (Some(on), Some(amount)) => Some((ofx_date(on)?, ofx_amount(amount)?)),
        _ => None,
    };
    let mut lines = Vec::new();
    if let Some(list) = node.child("BANKTRANLIST") {
        for (index, txn) in list
            .children
            .iter()
            .filter(|c| c.name == "STMTTRN")
            .enumerate()
        {
            if index % CHECK_EVERY == 0 {
                job.check().map_err(|_| ImportError::Cancelled)?;
            }
            if lines.len() >= MAX_STATEMENT_LINES {
                return Err(ImportError::TooLarge);
            }
            lines.push(line(txn)?);
            job.advance(1);
        }
    }
    // Pending transactions (OFX 2.1 `BANKTRANLISTP`) aren't read, only counted (4.9).
    let pending = node.child("BANKTRANLISTP").map_or(0, |list| {
        list.children
            .iter()
            .filter(|c| c.name == "STMTTRNP")
            .count()
    });
    Ok(RawStatement {
        account_ref,
        currency: node.text_at("CURDEF").map(str::to_owned),
        period,
        closing,
        lines,
        skipped_pending: u32::try_from(pending).unwrap_or(u32::MAX),
    })
}

fn line(txn: &Node) -> Result<RawLine, ImportError> {
    let date = ofx_date(txn.text_at("DTPOSTED").ok_or(ImportError::Unreadable)?)?;
    let amount = ofx_amount(txn.text_at("TRNAMT").ok_or(ImportError::Unreadable)?)?;
    let mut fields = Vec::new();
    leaves(txn, "", &mut fields);
    let text = |path: &str| txn.text_at(path).map(str::to_owned);
    Ok(RawLine {
        date: Some(date),
        amount: Some(amount),
        name: text("NAME")
            .or_else(|| text("PAYEE/NAME"))
            .unwrap_or_default(),
        payment_text: text("MEMO").unwrap_or_default(),
        number: text("CHECKNUM").or_else(|| text("REFNUM")),
        bank_ref: text("FITID"),
        payments: Vec::new(),
        fields,
        problem: None,
    })
}

/// Every element with text below `node`, as (path, text).
fn leaves(node: &Node, prefix: &str, out: &mut Vec<(String, String)>) {
    for child in &node.children {
        let path = if prefix.is_empty() {
            child.name.clone()
        } else {
            format!("{prefix}/{}", child.name)
        };
        if !child.text.is_empty() {
            out.push((path.clone(), child.text.clone()));
        }
        leaves(child, &path, out);
    }
}

/// The calendar date as written: the first 8 digits, never converted by the zone that
/// may follow (FEAT-IMPORT-BANK 4.2).
fn ofx_date(text: &str) -> Result<Date, ImportError> {
    let digits = text.trim().get(..8).ok_or(ImportError::Unreadable)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ImportError::Unreadable);
    }
    let part = |range: std::ops::Range<usize>| -> Result<i16, ImportError> {
        digits[range].parse().map_err(|_| ImportError::Unreadable)
    };
    let (y, m, d) = (part(0..4)?, part(4..6)?, part(6..8)?);
    let month = i8::try_from(m).map_err(|_| ImportError::Unreadable)?;
    let day = i8::try_from(d).map_err(|_| ImportError::Unreadable)?;
    Date::new(y, month, day).map_err(|_| ImportError::Unreadable)
}

/// An OFX amount (FEAT-IMPORT-BANK 4.1): OFX allows `,` as the decimal separator, so one
/// `,` in an amount without `.` is read as it. Two commas, or both separators, could be
/// thousands separators and are refused like anything else [`parse_amount`] refuses.
fn ofx_amount(text: &str) -> Result<Decimal, ImportError> {
    if !text.contains('.') && text.bytes().filter(|b| *b == b',').count() == 1 {
        return parse_amount(&text.replace(',', "."));
    }
    parse_amount(text)
}

/// An amount with `.` as the decimal separator and an optional sign. A comma, a
/// thousands separator or anything else is refused: guessing would risk a wrong balance.
pub(crate) fn parse_amount(text: &str) -> Result<Decimal, ImportError> {
    let text = text.trim();
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let valid = !unsigned.is_empty()
        && unsigned.bytes().filter(|b| *b == b'.').count() <= 1
        && unsigned.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && unsigned.bytes().any(|b| b.is_ascii_digit());
    if !valid {
        return Err(ImportError::Unreadable);
    }
    Decimal::from_str(text.strip_prefix('+').unwrap_or(text)).map_err(|_| ImportError::Unreadable)
}
