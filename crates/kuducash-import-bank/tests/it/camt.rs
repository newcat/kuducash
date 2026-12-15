//! The CAMT.053 reader (FEAT-IMPORT-BANK 3, 4).

use crate::support;

use jiff::civil::date;
use kuducash_app::import::ImportError;
use kuducash_app::statement::StatementFormat;
use rust_decimal_macros::dec;
use support::*;

#[test]
fn feat_import_bank_ac2_camt_02_08_and_13_give_the_same_12_lines_as_ofx() {
    for (name, version) in [
        ("twelve/camt053-02.xml", 2),
        ("twelve/camt053-08.xml", 8),
        ("twelve/camt053-13.xml", 13),
    ] {
        let file = read_fixture(name);
        assert_eq!(file.format, StatementFormat::Camt053 { version }, "{name}");
        assert_eq!(file.statements.len(), 1, "{name}");
        assert_twelve(&file);
        let s = &file.statements[0];
        assert_eq!(s.account_ref.as_deref(), Some("DE89370400440532013000"));
        assert_eq!(s.currency.as_deref(), Some("EUR"));
        assert_eq!(s.period, Some((date(2026, 11, 1), date(2026, 11, 30))));
        assert_eq!(s.skipped_pending, 0);
    }
    // The CAMT and OFX fixtures describe the same twelve lines.
    let ofx = candidates(&read_fixture("twelve/ofx2.ofx"), 0);
    let camt = candidates(&read_fixture("twelve/camt053-13.xml"), 0);
    let key = |c: &kuducash_app::statement::Candidates| {
        c.lines
            .iter()
            .map(|l| {
                (
                    l.date,
                    l.amount,
                    l.description.clone(),
                    l.payment_text.clone(),
                    l.bank_ref.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(key(&ofx), key(&camt));
}

#[test]
fn feat_import_bank_ac4_camt_signs() {
    let c = candidates(&read_fixture("twelve/camt053-08.xml"), 0);
    assert_eq!(c.lines[0].amount, Some(dec!(-42.50))); // 42.50 DBIT
    assert_eq!(c.lines[1].amount, Some(dec!(1200.00))); // 1200.00 CRDT
}

#[test]
fn feat_import_bank_ac5_booking_date_else_value_date() {
    let file = read_fixture("camt-dates.xml");
    let dates: Vec<_> = file.statements[0].lines.iter().map(|l| l.date).collect();
    // The date-time values keep the calendar date as written: no time-zone conversion.
    assert_eq!(
        dates,
        [
            Some(date(2026, 11, 3)),
            Some(date(2026, 11, 3)),
            Some(date(2026, 11, 4)),
            Some(date(2026, 11, 5))
        ]
    );
}

#[test]
fn feat_import_bank_ac6_camt_debit_creditor_and_ustrd() {
    let line = &read_fixture("twelve/camt053-08.xml").statements[0].lines[0];
    assert_eq!(line.name, "REWE Markt GmbH");
    assert_eq!(line.payment_text, "REWE SAGT DANKE 4711");
    let credit = &read_fixture("twelve/camt053-08.xml").statements[0].lines[1];
    assert_eq!(credit.name, "Acme Corp"); // a credit shows the debtor
}

#[test]
fn feat_import_bank_ac7_batch_entry() {
    let file = read_fixture("camt-batch.xml");
    let line = &file.statements[0].lines[0];
    assert_eq!(line.amount, Some(dec!(-89.40)));
    assert_eq!(line.payments.len(), 3);
    assert_eq!(line.payments[1].counterparty, "Shop B");
    assert_eq!(line.payments[1].text, "Order B");
    let c = candidates(&file, 0);
    assert_eq!(c.lines[0].description, "3 payments");
}

#[test]
fn feat_import_bank_ac8_pending_entries_are_counted() {
    let file = read_fixture("camt-pending.xml");
    assert_eq!(file.statements[0].lines.len(), 1);
    assert_eq!(file.statements[0].skipped_pending, 2);
}

#[test]
fn feat_import_bank_ac25_closing_balance() {
    let twelve = read_fixture("twelve/camt053-08.xml");
    assert_eq!(
        twelve.statements[0].closing,
        Some((date(2026, 11, 30), dec!(1234.56)))
    );
    // A debit balance is owed money: the sign is the bank's CdtDbtInd, and only CLBD counts.
    let owed = read_fixture("camt-closing.xml");
    assert_eq!(
        owed.statements[0].closing,
        Some((date(2026, 11, 30), dec!(-250.00)))
    );
}

#[test]
fn feat_import_bank_ac3_truncated_camt_is_unreadable() {
    assert_eq!(
        read_path(&fixture("camt-truncated.xml")).unwrap_err(),
        ImportError::Unreadable
    );
}

#[test]
fn feat_import_bank_ac28_camt_with_doctype_is_unreadable() {
    assert_eq!(
        read_path(&fixture("camt-doctype.xml")).unwrap_err(),
        ImportError::Unreadable
    );
}

#[test]
fn usd_statement_currency() {
    let file = read_fixture("camt-usd.xml");
    assert_eq!(file.statements[0].currency.as_deref(), Some("USD"));
    assert_eq!(file.statements[0].account_ref.as_deref(), Some("US-4455"));
}

#[test]
fn currency_falls_back_to_the_first_amount() {
    let xml = std::fs::read_to_string(fixture("camt-usd.xml"))
        .unwrap()
        .replace("<Ccy>USD</Ccy>", "");
    assert_eq!(
        read_bytes(xml.as_bytes()).unwrap().statements[0]
            .currency
            .as_deref(),
        Some("USD")
    );
}

#[test]
fn prefixed_namespaces_read_the_same() {
    let xml = std::fs::read_to_string(fixture("twelve/camt053-08.xml")).unwrap();
    let prefixed = xml
        .replace("<Document xmlns=", "<Document xmlns:c=")
        .replace(
            "<Document xmlns:c=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.08\">",
            "<c:Document xmlns:c=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.08\">",
        )
        .replace("</Document>", "</c:Document>");
    // Only the root is prefixed here; elements stay in no namespace, as many banks write.
    assert_twelve(&read_bytes(prefixed.as_bytes()).unwrap());
}

#[test]
fn a_malformed_amount_or_date_is_unreadable() {
    let xml = std::fs::read_to_string(fixture("twelve/camt053-08.xml")).unwrap();
    for bad in [
        xml.replacen(
            "<Amt Ccy=\"EUR\">42.50</Amt>",
            "<Amt Ccy=\"EUR\">42,50</Amt>",
            1,
        ),
        xml.replacen("<Dt>2026-11-02</Dt>", "<Dt>02.11.2026</Dt>", 1),
        xml.replacen(
            "<CdtDbtInd>DBIT</CdtDbtInd>",
            "<CdtDbtInd>XXXX</CdtDbtInd>",
            1,
        ),
    ] {
        assert_eq!(
            read_bytes(bad.as_bytes()).unwrap_err(),
            ImportError::Unreadable
        );
    }
}
