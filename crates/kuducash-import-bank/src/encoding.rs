//! Decoding statement text. Windows-1252 and ISO-8859-1 are decoded with a small table,
//! so no encoding crate is needed.

use kuducash_app::import::ImportError;

/// The character sets an OFX 1.x header can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Charset {
    Utf8,
    Ascii,
    Windows1252,
    Latin1,
    /// ISO-8859-15: Latin-1 with eight other characters (CSV files).
    Latin9,
    /// UTF-16 with or without its byte order mark (CSV files).
    Utf16Le,
    Utf16Be,
}

/// ISO-8859-15's differences from ISO-8859-1.
const LATIN9_DIFFERENCES: [(u8, char); 8] = [
    (0xA4, '\u{20AC}'),
    (0xA6, '\u{0160}'),
    (0xA8, '\u{0161}'),
    (0xB4, '\u{017D}'),
    (0xB8, '\u{017E}'),
    (0xBC, '\u{0152}'),
    (0xBD, '\u{0153}'),
    (0xBE, '\u{0178}'),
];

/// Windows-1252 code points for the bytes 0x80..=0x9F; `None` marks the five unassigned.
const WINDOWS_1252_HIGH: [Option<char>; 32] = [
    Some('\u{20AC}'),
    None,
    Some('\u{201A}'),
    Some('\u{0192}'),
    Some('\u{201E}'),
    Some('\u{2026}'),
    Some('\u{2020}'),
    Some('\u{2021}'),
    Some('\u{02C6}'),
    Some('\u{2030}'),
    Some('\u{0160}'),
    Some('\u{2039}'),
    Some('\u{0152}'),
    None,
    Some('\u{017D}'),
    None,
    None,
    Some('\u{2018}'),
    Some('\u{2019}'),
    Some('\u{201C}'),
    Some('\u{201D}'),
    Some('\u{2022}'),
    Some('\u{2013}'),
    Some('\u{2014}'),
    Some('\u{02DC}'),
    Some('\u{2122}'),
    Some('\u{0161}'),
    Some('\u{203A}'),
    Some('\u{0153}'),
    None,
    Some('\u{017E}'),
    Some('\u{0178}'),
];

/// `bytes` as text. A byte sequence that isn't valid in the character set is
/// `Unreadable`.
pub(crate) fn decode(bytes: &[u8], charset: Charset) -> Result<String, ImportError> {
    match charset {
        Charset::Utf8 => {
            let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
            std::str::from_utf8(bytes)
                .map(str::to_owned)
                .map_err(|_| ImportError::Unreadable)
        }
        Charset::Ascii => {
            if bytes.is_ascii() {
                Ok(bytes.iter().map(|&b| char::from(b)).collect())
            } else {
                Err(ImportError::Unreadable)
            }
        }
        Charset::Latin1 => Ok(bytes.iter().map(|&b| char::from(b)).collect()),
        Charset::Latin9 => Ok(bytes
            .iter()
            .map(|&b| {
                LATIN9_DIFFERENCES
                    .iter()
                    .find(|(from, _)| *from == b)
                    .map_or(char::from(b), |(_, c)| *c)
            })
            .collect()),
        Charset::Utf16Le | Charset::Utf16Be => {
            let little = charset == Charset::Utf16Le;
            let bom: &[u8] = if little { b"\xFF\xFE" } else { b"\xFE\xFF" };
            let bytes = bytes.strip_prefix(bom).unwrap_or(bytes);
            if !bytes.len().is_multiple_of(2) {
                return Err(ImportError::Unreadable);
            }
            let units = bytes.as_chunks::<2>().0.iter().map(|p| {
                if little {
                    u16::from_le_bytes([p[0], p[1]])
                } else {
                    u16::from_be_bytes([p[0], p[1]])
                }
            });
            char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .map_err(|_| ImportError::Unreadable)
        }
        Charset::Windows1252 => bytes
            .iter()
            .map(|&b| match b {
                0x80..=0x9F => {
                    WINDOWS_1252_HIGH[usize::from(b - 0x80)].ok_or(ImportError::Unreadable)
                }
                _ => Ok(char::from(b)),
            })
            .collect(),
    }
}

/// The character set an OFX 1.x header names (FEAT-IMPORT-BANK 3.3): `ENCODING:UTF-8`, or
/// `USASCII` with `CHARSET` 1252, 8859-1 or none.
pub(crate) fn sgml_charset(bytes: &[u8]) -> Charset {
    let header_end = bytes.iter().position(|&b| b == b'<').unwrap_or(bytes.len());
    let header = String::from_utf8_lossy(&bytes[..header_end]).to_ascii_uppercase();
    let value = |key: &str| {
        header
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim().to_owned())
    };
    if value("ENCODING").as_deref() == Some("UTF-8") {
        return Charset::Utf8;
    }
    match value("CHARSET").as_deref() {
        Some("1252") => Charset::Windows1252,
        Some("8859-1" | "ISO-8859-1") => Charset::Latin1,
        _ => Charset::Ascii,
    }
}

/// The character set an XML declaration names; UTF-8 without one.
pub(crate) fn xml_charset(bytes: &[u8]) -> Result<Charset, ImportError> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_ascii_lowercase();
    let Some(decl) = head
        .strip_prefix('\u{feff}')
        .unwrap_or(&head)
        .trim_start()
        .strip_prefix("<?xml")
    else {
        return Ok(Charset::Utf8);
    };
    let decl = &decl[..decl.find("?>").unwrap_or(decl.len())];
    let Some(at) = decl.find("encoding") else {
        return Ok(Charset::Utf8);
    };
    let value: String = decl[at + 8..]
        .trim_start_matches([' ', '='])
        .trim_start_matches(['"', '\''])
        .chars()
        .take_while(|c| *c != '"' && *c != '\'')
        .collect();
    match value.as_str() {
        "utf-8" | "utf8" => Ok(Charset::Utf8),
        "us-ascii" | "ascii" => Ok(Charset::Ascii),
        "iso-8859-1" | "latin1" => Ok(Charset::Latin1),
        "windows-1252" | "cp1252" => Ok(Charset::Windows1252),
        _ => Err(ImportError::Unreadable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_1252_decodes() {
        assert_eq!(
            decode(&[0x80, 0xE9, b'a'], Charset::Windows1252).unwrap(),
            "€éa"
        );
        assert_eq!(decode(&[0x93, 0x94], Charset::Windows1252).unwrap(), "“”");
        assert_eq!(
            decode(&[0x81], Charset::Windows1252),
            Err(ImportError::Unreadable)
        );
    }

    #[test]
    fn latin1_keeps_the_c1_controls() {
        assert_eq!(decode(&[0xE9, 0x80], Charset::Latin1).unwrap(), "é\u{80}");
    }

    #[test]
    fn invalid_utf8_is_unreadable() {
        assert_eq!(
            decode(&[0xC3, 0x28], Charset::Utf8),
            Err(ImportError::Unreadable)
        );
        assert_eq!(decode(b"\xEF\xBB\xBFab", Charset::Utf8).unwrap(), "ab");
    }

    #[test]
    fn the_ofx_1_header_names_the_charset() {
        let cp = |h: &str| sgml_charset(format!("OFXHEADER:100\r\n{h}\r\n\r\n<OFX>").as_bytes());
        assert_eq!(cp("ENCODING:UTF-8\r\nCHARSET:NONE"), Charset::Utf8);
        assert_eq!(cp("ENCODING:USASCII\r\nCHARSET:1252"), Charset::Windows1252);
        assert_eq!(cp("ENCODING:USASCII\r\nCHARSET:8859-1"), Charset::Latin1);
        assert_eq!(cp("ENCODING:USASCII\r\nCHARSET:NONE"), Charset::Ascii);
        assert_eq!(cp("DATA:OFXSGML"), Charset::Ascii);
    }

    #[test]
    fn the_xml_declaration_names_the_charset() {
        assert_eq!(
            xml_charset(b"<?xml version=\"1.0\"?><a/>"),
            Ok(Charset::Utf8)
        );
        assert_eq!(
            xml_charset(b"<?xml version='1.0' encoding='ISO-8859-1'?>"),
            Ok(Charset::Latin1)
        );
        assert_eq!(
            xml_charset(b"<?xml version=\"1.0\" encoding=\"windows-1252\"?>"),
            Ok(Charset::Windows1252)
        );
        assert_eq!(
            xml_charset(b"<?xml version=\"1.0\" encoding=\"shift_jis\"?>"),
            Err(ImportError::Unreadable)
        );
    }

    #[test]
    fn ascii_refuses_high_bytes() {
        assert_eq!(decode(b"abc", Charset::Ascii).unwrap(), "abc");
        assert_eq!(
            decode(&[0xE9], Charset::Ascii),
            Err(ImportError::Unreadable)
        );
    }
}
