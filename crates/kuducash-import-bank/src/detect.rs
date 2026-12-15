//! Recognising a statement from its content, never from its extension
//! (FEAT-IMPORT-BANK 3.1), and loading it within the size limit.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use kuducash_app::import::ImportError;
use kuducash_app::statement::StatementFormat;
use quick_xml::Reader;
use quick_xml::events::Event;

/// How much of the start of a file recognition looks at.
const HEAD_BYTES: usize = 4096;
const CAMT_NAMESPACE: &str = "urn:iso:std:iso:20022:tech:xsd:camt.053.001.";

fn open(path: &Path, max: u64) -> Result<(File, u64), ImportError> {
    let file = File::open(path).map_err(|_| ImportError::Unreadable)?;
    let size = file.metadata().map_err(|_| ImportError::Unreadable)?.len();
    if size > max {
        return Err(ImportError::TooLarge);
    }
    Ok((file, size))
}

/// The first bytes of the file. The size is checked before anything is read.
pub(crate) fn load_head(path: &Path, max: u64) -> Result<Vec<u8>, ImportError> {
    let (file, _) = open(path, max)?;
    let mut head = Vec::with_capacity(HEAD_BYTES);
    file.take(HEAD_BYTES as u64)
        .read_to_end(&mut head)
        .map_err(|_| ImportError::Unreadable)?;
    Ok(head)
}

/// The whole file, opened read-only. The size is checked before it is read, and again
/// while reading in case the file grows.
pub(crate) fn load(path: &Path, max: u64) -> Result<Vec<u8>, ImportError> {
    let (file, size) = open(path, max)?;
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ImportError::Unreadable)?;
    if bytes.len() as u64 > max {
        return Err(ImportError::TooLarge);
    }
    Ok(bytes)
}

/// The format of a file from its first 4 KiB, or `None` if it isn't a statement.
pub(crate) fn detect(bytes: &[u8]) -> Option<StatementFormat> {
    let head = &bytes[..bytes.len().min(HEAD_BYTES)];
    let head = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    let text = String::from_utf8_lossy(head);
    let trimmed = text.trim_start();
    if trimmed.starts_with("OFXHEADER:100") {
        return Some(StatementFormat::Ofx1);
    }
    if trimmed.starts_with("<?xml") || trimmed.starts_with("<?OFX") || trimmed.starts_with('<') {
        if let Some(format) = detect_ofx2(trimmed) {
            return Some(format);
        }
        if let Some(format) = detect_camt(head) {
            return Some(format);
        }
    }
    readable_as_text(&bytes[..bytes.len().min(HEAD_BYTES)]).then_some(StatementFormat::Csv)
}

/// Whether a file's head is text for the CSV import (FEAT-IMPORT-CSV 2.1): it has a
/// UTF-16 byte order mark, or contains no NUL byte. A NUL found later while splitting
/// refuses the file too.
fn readable_as_text(head: &[u8]) -> bool {
    !head.is_empty()
        && (head.starts_with(b"\xFF\xFE") || head.starts_with(b"\xFE\xFF") || !head.contains(&0))
}

/// OFX 2.x: the `<?OFX ...?>` processing instruction and an `<OFX>` root.
fn detect_ofx2(text: &str) -> Option<StatementFormat> {
    let pi = text.find("<?OFX")?;
    let after = &text[pi..];
    (after.contains("<OFX>") || after.contains("<OFX ")).then_some(StatementFormat::Ofx2)
}

/// CAMT.053: an XML root `Document` in the namespace `camt.053.001.NN`, NN in 02..=13.
fn detect_camt(head: &[u8]) -> Option<StatementFormat> {
    let mut reader = Reader::from_reader(head);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf).ok()? {
            Event::Start(e) | Event::Empty(e) => {
                if e.local_name().as_ref() != "Document" {
                    return None;
                }
                for attr in e.attributes().flatten() {
                    let key = attr.key.as_ref();
                    if key != "xmlns" && !key.starts_with("xmlns:") {
                        continue;
                    }
                    let value = &attr.value;
                    if let Some(version) = value.strip_prefix(CAMT_NAMESPACE)
                        && let Ok(version) = version.parse::<u8>()
                        && (2..=13).contains(&version)
                    {
                        return Some(StatementFormat::Camt053 { version });
                    }
                }
                return None;
            }
            Event::Eof => return None,
            _ => {}
        }
        buf.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ofx_1_is_recognised_after_a_bom_and_blank_lines() {
        let bytes = b"\xEF\xBB\xBF\r\n  OFXHEADER:100\r\nDATA:OFXSGML\r\n";
        assert_eq!(detect(bytes), Some(StatementFormat::Ofx1));
    }

    #[test]
    fn ofx_2_needs_the_processing_instruction_and_root() {
        let ok = b"<?xml version=\"1.0\"?>\n<?OFX OFXHEADER=\"200\" VERSION=\"220\"?>\n<OFX></OFX>";
        assert_eq!(detect(ok), Some(StatementFormat::Ofx2));
        // Without them it is just text.
        assert_eq!(
            detect(b"<?xml version=\"1.0\"?>\n<OFX></OFX>"),
            Some(StatementFormat::Csv)
        );
    }

    #[test]
    fn camt_053_versions_02_to_13() {
        for v in 2..=13_u8 {
            let xml = format!(
                "<?xml version=\"1.0\"?><Document xmlns=\"{CAMT_NAMESPACE}{v:02}\"></Document>"
            );
            assert_eq!(
                detect(xml.as_bytes()),
                Some(StatementFormat::Camt053 { version: v })
            );
        }
        for v in ["01", "14", "xx"] {
            let xml = format!("<Document xmlns=\"{CAMT_NAMESPACE}{v}\"></Document>");
            // Another schema version is just text.
            assert_eq!(detect(xml.as_bytes()), Some(StatementFormat::Csv), "{v}");
        }
    }

    #[test]
    fn camt_with_a_doctype_is_still_recognised() {
        let xml = format!(
            "<?xml version=\"1.0\"?><!DOCTYPE Document [<!ENTITY x \"y\">]><Document xmlns=\"{CAMT_NAMESPACE}02\"></Document>"
        );
        assert_eq!(
            detect(xml.as_bytes()),
            Some(StatementFormat::Camt053 { version: 2 })
        );
    }

    #[test]
    fn text_is_csv_and_a_utf_16_bom_counts_as_text() {
        assert_eq!(detect(b"a;b\n1;2\n"), Some(StatementFormat::Csv));
        assert_eq!(
            detect(b"<xml>not a statement</xml>"),
            Some(StatementFormat::Csv)
        );
        assert_eq!(detect(b"\xFF\xFEa\0,\0b\0"), Some(StatementFormat::Csv));
        assert_eq!(detect(b"a\0b"), None);
    }

    #[test]
    fn other_documents_are_not_statements() {
        assert_eq!(detect(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n1 0 obj\0"), None);
        assert_eq!(detect(b"SQLite format 3\0"), None);
        assert_eq!(detect(b"PK\x03\x04\0\0"), None);
        assert_eq!(detect(b""), None);
    }
}
