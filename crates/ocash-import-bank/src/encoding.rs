//! Decoding statement text. Windows-1252 and ISO-8859-1 are decoded with a small table,
//! so no encoding crate is needed.

use ocash_app::import::ImportError;

/// The character sets an OFX 1.x header can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Charset {
    Utf8,
    Ascii,
    Windows1252,
    Latin1,
}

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
    fn ascii_refuses_high_bytes() {
        assert_eq!(decode(b"abc", Charset::Ascii).unwrap(), "abc");
        assert_eq!(
            decode(&[0xE9], Charset::Ascii),
            Err(ImportError::Unreadable)
        );
    }
}
