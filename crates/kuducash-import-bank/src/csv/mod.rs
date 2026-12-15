//! The file half of CSV statements (FEAT-IMPORT-CSV 2, 4): recognising, decoding and
//! splitting a file into cells. No accounting and no roles; those are the application's.

mod guess;
mod split;

pub(crate) use guess::guess;
pub(crate) use split::split_table;

use kuducash_domain::account::CsvEncoding;

use crate::encoding::Charset;

pub(crate) fn charset(encoding: CsvEncoding) -> Charset {
    match encoding {
        CsvEncoding::Utf8 => Charset::Utf8,
        CsvEncoding::Utf16Le => Charset::Utf16Le,
        CsvEncoding::Utf16Be => Charset::Utf16Be,
        CsvEncoding::Windows1252 => Charset::Windows1252,
        CsvEncoding::Iso8859_1 => Charset::Latin1,
        CsvEncoding::Iso8859_15 => Charset::Latin9,
    }
}
