//! The OFX 1.x, 2.x and QFX reader (FEAT-IMPORT-BANK 3, 4).

use crate::support;

use jiff::civil::date;
use kuducash_app::import::ImportError;
use kuducash_app::statement::StatementFormat;
use rust_decimal_macros::dec;
use support::*;

/// A minimal OFX 1.x file around `transactions`.
fn sgml(transactions: &str) -> Vec<u8> {
    format!(
        "OFXHEADER:100\r\nDATA:OFXSGML\r\nVERSION:102\r\nENCODING:USASCII\r\nCHARSET:1252\r\n\r\n\
         <OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>EUR\r\n\
         <BANKACCTFROM><ACCTID>A1</BANKACCTFROM>\r\n<BANKTRANLIST>\r\n{transactions}\r\n\
         </BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>\r\n"
    )
    .into_bytes()
}

fn first_line(bytes: &[u8]) -> kuducash_app::statement::RawLine {
    read_bytes(bytes).unwrap().statements[0].lines[0].clone()
}

#[test]
fn feat_import_bank_ac2_ofx_1_2_and_qfx_give_the_same_12_lines() {
    for (name, format) in [
        ("twelve/ofx1-cp1252.ofx", StatementFormat::Ofx1),
        ("twelve/ofx2.ofx", StatementFormat::Ofx2),
        ("twelve/qfx.qfx", StatementFormat::Ofx1),
    ] {
        let file = read_fixture(name);
        assert_eq!(file.format, format, "{name}");
        assert_eq!(file.statements.len(), 1, "{name}");
        assert_twelve(&file);
        let s = &file.statements[0];
        assert_eq!(s.account_ref.as_deref(), Some("DE89370400440532013000"));
        assert_eq!(s.currency.as_deref(), Some("EUR"));
        assert_eq!(s.period, Some((date(2026, 11, 1), date(2026, 11, 30))));
        assert_eq!(
            s.closing,
            Some((date(2026, 11, 30), dec!(1234.56))),
            "{name}"
        );
    }
}

#[test]
fn feat_import_bank_ac4_ofx_signs_are_kept() {
    let checking = candidates(&read_fixture("twelve/ofx1-cp1252.ofx"), 0);
    assert_eq!(checking.lines[0].amount, Some(dec!(-42.50)));
    assert_eq!(checking.lines[1].amount, Some(dec!(1200.00)));
    let card = read_fixture("ofx-card.ofx");
    let card = candidates(&card, 0);
    assert_eq!(card.lines[0].amount, Some(dec!(-19.99)));
    assert_eq!(card.lines[1].amount, Some(dec!(300.00)));
}

#[test]
fn feat_import_bank_ac5_dtposted_date_is_as_written() {
    // In UTC the first would be 2026-11-04 and the second 2026-11-02: no conversion.
    for (posted, expected) in [
        ("20261103230000[-5:EST]", date(2026, 11, 3)),
        ("20261103003000[+13:NZDT]", date(2026, 11, 3)),
        ("20261103", date(2026, 11, 3)),
    ] {
        let line = first_line(&sgml(&format!(
            "<STMTTRN><DTPOSTED>{posted}<TRNAMT>-1.00<FITID>X<NAME>N</STMTTRN>"
        )));
        assert_eq!(line.date, Some(expected), "{posted}");
    }
}

#[test]
fn feat_import_bank_ac6_ofx_without_name_uses_the_memo() {
    let file = read_bytes(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>-2.00<FITID>X<MEMO>Card fee</STMTTRN>",
    ))
    .unwrap();
    let c = candidates(&file, 0);
    assert_eq!(c.lines[0].description, "Card fee");
    let payee = first_line(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>-2.00<FITID>X<PAYEE><NAME>Shop</PAYEE></STMTTRN>",
    ));
    assert_eq!(payee.name, "Shop");
    let number = first_line(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>-2.00<FITID>X<NAME>N<REFNUM>R9<CHECKNUM>C1</STMTTRN>",
    ));
    assert_eq!(number.number.as_deref(), Some("C1"));
    let refnum = first_line(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>-2.00<FITID>X<NAME>N<REFNUM>R9</STMTTRN>",
    ));
    assert_eq!(refnum.number.as_deref(), Some("R9"));
}

#[test]
fn feat_import_bank_ac10_two_statements_are_listed() {
    let file = read_fixture("ofx-two-statements.ofx");
    assert_eq!(file.statements.len(), 2);
    let (a, b) = (&file.statements[0], &file.statements[1]);
    assert_eq!(a.account_ref.as_deref(), Some("DE89370400440532013000"));
    assert_eq!((a.currency.as_deref(), a.lines.len()), (Some("EUR"), 2));
    assert_eq!(b.account_ref.as_deref(), Some("US-4455"));
    assert_eq!((b.currency.as_deref(), b.lines.len()), (Some("USD"), 1));
    assert_eq!(b.period, Some((date(2026, 11, 1), date(2026, 11, 15))));
}

#[test]
fn feat_import_bank_ac28_doctype_and_entities_are_unreadable() {
    let xml = read_fixture_bytes("twelve/ofx2.ofx");
    let with_doctype = String::from_utf8(xml.clone()).unwrap().replacen(
        "<OFX>",
        "<!DOCTYPE OFX [<!ENTITY x \"boom\">]>\n<OFX>",
        1,
    );
    assert_eq!(
        read_bytes(with_doctype.as_bytes()).unwrap_err(),
        ImportError::Unreadable
    );
    let unknown_entity =
        String::from_utf8(xml)
            .unwrap()
            .replacen("<MEMO>Coffee", "<MEMO>&x;Coffee", 1);
    assert_eq!(
        read_bytes(unknown_entity.as_bytes()).unwrap_err(),
        ImportError::Unreadable
    );
    let sgml_entity = "OFXHEADER:100\r\nDATA:OFXSGML\r\n\r\n<!ENTITY x \"y\">\r\n<OFX></OFX>";
    assert_eq!(
        read_bytes(sgml_entity.as_bytes()).unwrap_err(),
        ImportError::Unreadable
    );
    let sgml_unknown =
        sgml("<STMTTRN><DTPOSTED>20261103<TRNAMT>-1.00<FITID>X<NAME>A &nbsp; B</STMTTRN>");
    assert_eq!(
        read_bytes(&sgml_unknown).unwrap_err(),
        ImportError::Unreadable
    );
}

fn read_fixture_bytes(relative: &str) -> Vec<u8> {
    std::fs::read(fixture(relative)).unwrap()
}

#[test]
fn mixed_closed_and_unclosed_leaves_read_the_same() {
    let unclosed = first_line(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>-5.00<FITID>X1<NAME>Tom &amp; Jerry &lt;3<MEMO>Cheese</STMTTRN>",
    ));
    let closed = first_line(&sgml(
        "<STMTTRN><DTPOSTED>20261103</DTPOSTED><TRNAMT>-5.00</TRNAMT><FITID>X1</FITID>\
         <NAME>Tom &amp; Jerry &lt;3</NAME><MEMO>Cheese</MEMO></STMTTRN>",
    ));
    let mixed = first_line(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>-5.00</TRNAMT>\r\n<FITID>X1\r\n\
         <NAME>Tom &amp; Jerry &lt;3</NAME>\r\n<MEMO>Cheese\r\n</STMTTRN>",
    ));
    assert_eq!(unclosed.name, "Tom & Jerry <3");
    assert_eq!(
        (unclosed.name.as_str(), unclosed.payment_text.as_str()),
        ("Tom & Jerry <3", "Cheese")
    );
    for other in [&closed, &mixed] {
        assert_eq!(other.name, unclosed.name);
        assert_eq!(other.payment_text, unclosed.payment_text);
        assert_eq!(other.bank_ref, unclosed.bank_ref);
        assert_eq!(other.amount, unclosed.amount);
        assert_eq!(other.date, unclosed.date);
    }
}

#[test]
fn feat_import_bank_ac4_a_decimal_comma_reads_in_ofx() {
    let line = first_line(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>-42,50<FITID>X<NAME>N</STMTTRN>",
    ));
    assert_eq!(line.amount, Some(dec!(-42.50)));
    // The closing balance follows the same rule.
    let bytes = String::from_utf8(sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>+1200,00<FITID>X</STMTTRN>",
    ))
    .unwrap()
    .replace(
        "</BANKTRANLIST>",
        "</BANKTRANLIST><LEDGERBAL><BALAMT>1234,56<DTASOF>20261130</LEDGERBAL>",
    );
    let s = &read_bytes(bytes.as_bytes()).unwrap().statements[0];
    assert_eq!(s.lines[0].amount, Some(dec!(1200.00)));
    assert_eq!(s.closing, Some((date(2026, 11, 30), dec!(1234.56))));
}

#[test]
fn an_ofx_amount_with_both_separators_or_two_commas_is_unreadable() {
    for amount in ["-1,200.50", "-1.200,50", "-1,200,50", ",", "-"] {
        let bytes = sgml(&format!(
            "<STMTTRN><DTPOSTED>20261103<TRNAMT>{amount}<FITID>X<NAME>N</STMTTRN>"
        ));
        assert_eq!(
            read_bytes(&bytes).unwrap_err(),
            ImportError::Unreadable,
            "{amount}"
        );
    }
}

#[test]
fn plus_amount_reads() {
    let line = first_line(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>+1200.00<FITID>X<NAME>N</STMTTRN>",
    ));
    assert_eq!(line.amount, Some(dec!(1200.00)));
}

#[test]
fn a_malformed_date_or_amount_is_unreadable() {
    for body in [
        "<STMTTRN><DTPOSTED>2026-11-03<TRNAMT>-1.00<FITID>X</STMTTRN>",
        "<STMTTRN><DTPOSTED>20261303<TRNAMT>-1.00<FITID>X</STMTTRN>",
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>abc<FITID>X</STMTTRN>",
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>1_000.00<FITID>X</STMTTRN>",
        "<STMTTRN><TRNAMT>-1.00<FITID>X</STMTTRN>",
    ] {
        assert_eq!(
            read_bytes(&sgml(body)).unwrap_err(),
            ImportError::Unreadable,
            "{body}"
        );
    }
}

#[test]
fn ofx_dup_fitid_keeps_both_lines() {
    let file = read_fixture("ofx-dup-fitid.ofx");
    let lines = &file.statements[0].lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].bank_ref, lines[1].bank_ref);
}

#[test]
fn investment_statements_and_unknown_elements_are_ignored() {
    let bytes = "OFXHEADER:100\r\nDATA:OFXSGML\r\n\r\n<OFX><INVSTMTMSGSRSV1><INVSTMTTRNRS><INVSTMTRS>\
        <CURDEF>EUR<INVBANKTRAN><STMTTRN><DTPOSTED>20261103<TRNAMT>-1.00<FITID>I</STMTTRN></INVBANKTRAN>\
        </INVSTMTRS></INVSTMTTRNRS></INVSTMTMSGSRSV1></OFX>";
    assert!(read_bytes(bytes.as_bytes()).unwrap().statements.is_empty());
    let line = first_line(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>-1.00<FITID>X<NAME>N<INTU.PAYEEID>77</STMTTRN>",
    ));
    assert!(
        line.fields
            .contains(&("INTU.PAYEEID".to_owned(), "77".to_owned()))
    );
}

#[test]
fn too_deep_nesting_is_unreadable() {
    let deep = format!(
        "OFXHEADER:100\r\nDATA:OFXSGML\r\n\r\n<OFX>{}{}</OFX>",
        "<A>".repeat(70),
        "</A>".repeat(70)
    );
    assert_eq!(
        read_bytes(deep.as_bytes()).unwrap_err(),
        ImportError::Unreadable
    );
}

#[test]
fn utf8_header_and_invalid_bytes() {
    let ok = "OFXHEADER:100\r\nDATA:OFXSGML\r\nENCODING:UTF-8\r\nCHARSET:NONE\r\n\r\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>EUR\
        <BANKTRANLIST><STMTTRN><DTPOSTED>20261103<TRNAMT>-1.00<FITID>X<NAME>Café</STMTTRN></BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";
    assert_eq!(first_line(ok.as_bytes()).name, "Café");
    let mut bad = ok.replace("Café", "Caf").into_bytes();
    let at = bad.windows(3).position(|w| w == b"Caf").unwrap() + 3;
    bad.insert(at, 0xE9); // a lone Latin-1 byte is invalid UTF-8
    assert_eq!(read_bytes(&bad).unwrap_err(), ImportError::Unreadable);
}

#[test]
fn empty_unclosed_leaves_end_at_the_next_tag() {
    // An empty MEMO or NAME left open, and an unknown empty extension element.
    let line = first_line(&sgml(
        "<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261103<MEMO><NAME>\
         <INTU.BID><TRNAMT>-42.50<FITID>F-1</STMTTRN>",
    ));
    assert_eq!(line.amount, Some(dec!(-42.50)));
    assert_eq!(line.bank_ref.as_deref(), Some("F-1"));
    assert_eq!((line.name.as_str(), line.payment_text.as_str()), ("", ""));
    // A leaf closed elsewhere in the file is still a leaf where it is left open and empty.
    let file = read_bytes(&sgml(
        "<STMTTRN><DTPOSTED>20261103<TRNAMT>-1.00<MEMO>Fee</MEMO><FITID>F-1</STMTTRN>\
         <STMTTRN><DTPOSTED>20261104<TRNAMT>-2.00<MEMO><FITID>F-2</STMTTRN>",
    ))
    .unwrap();
    let lines = &file.statements[0].lines;
    assert_eq!(lines[0].payment_text, "Fee");
    assert_eq!(lines[1].amount, Some(dec!(-2.00)));
    assert_eq!(lines[1].bank_ref.as_deref(), Some("F-2"));
}

#[test]
fn a_truncated_file_with_empty_leaves_is_unreadable() {
    let bytes = sgml("<STMTTRN><DTPOSTED>20261103<MEMO><TRNAMT>-1.00<FITID>F-1</STMTTRN>");
    let text = String::from_utf8(bytes).unwrap();
    let cut = text.find("</BANKTRANLIST>").unwrap();
    assert_eq!(
        read_bytes(&text.as_bytes()[..cut]).unwrap_err(),
        ImportError::Unreadable
    );
}

#[test]
fn feat_import_bank_ac8_ofx_pending_transactions_are_counted() {
    let bytes = "OFXHEADER:100\r\nDATA:OFXSGML\r\nVERSION:211\r\nENCODING:USASCII\r\nCHARSET:1252\r\n\r\n\
         <OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>EUR\r\n\
         <BANKACCTFROM><ACCTID>A1</BANKACCTFROM>\r\n<BANKTRANLIST>\r\n\
         <STMTTRN><DTPOSTED>20261103<TRNAMT>-1.00<FITID>F-1</STMTTRN>\r\n\
         </BANKTRANLIST>\r\n<BANKTRANLISTP><DTASOF>20261130\r\n\
         <STMTTRNP><TRNTYPE>DEBIT<DTTRAN>20261129<TRNAMT>-5.00<NAME>Pending A</STMTTRNP>\r\n\
         <STMTTRNP><TRNTYPE>DEBIT<DTTRAN>20261130<TRNAMT>-6.00<NAME>Pending B</STMTTRNP>\r\n\
         </BANKTRANLISTP></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>\r\n";
    let file = read_bytes(bytes.as_bytes()).unwrap();
    let s = &file.statements[0];
    assert_eq!(s.lines.len(), 1);
    assert_eq!(s.skipped_pending, 2);
}
