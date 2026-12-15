//! The importer-neutral parts of importing a book from another program
//! (FEAT-IMPORT-GNUCASH, ADR 0012): the import model, the `ForeignBookReader` port,
//! progress and cancel. Importer crates implement the port; `Library::import_book`
//! writes, proves and records the result.

mod job;
mod model;
mod pending;
mod sources;
pub(crate) mod write;

pub use job::{ImportJob, ImportPhase};
pub use model::{
    Adjustment, AdjustmentKind, CheckOutcome, ExpectedTotals, ForeignBookReader, ImportCounts,
    ImportEnv, ImportReport, ImportTexts, ImportedBook, ItemRef, NotImportedKind, Problem,
    ProblemKind, TextField,
};
pub use pending::PendingImports;
pub use sources::{CheckSummary, ImportItem, ImportSourceId, ImportSources, ItemList, ItemPage};
pub use write::{ImportDone, ImportMismatch, ImportWrite};

/// The format of a foreign book file, detected from its content (FEAT-IMPORT-GNUCASH 3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ForeignFormat {
    GnucashXml { compressed: bool },
    GnucashSqlite,
}

impl ForeignFormat {
    /// The format with this `as_str` text.
    #[must_use]
    pub fn from_str_code(text: &str) -> Option<ForeignFormat> {
        [
            ForeignFormat::GnucashXml { compressed: true },
            ForeignFormat::GnucashXml { compressed: false },
            ForeignFormat::GnucashSqlite,
        ]
        .into_iter()
        .find(|f| f.as_str() == text)
    }

    /// The stable name used in the API and in the import report.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ForeignFormat::GnucashXml { compressed: true } => "gnucash_xml_compressed",
            ForeignFormat::GnucashXml { compressed: false } => "gnucash_xml",
            ForeignFormat::GnucashSqlite => "gnucash_sqlite",
        }
    }
}

/// Why a foreign file couldn't be read. Carries no file content (FEAT-IMPORT-GNUCASH 3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    #[error("not a GnuCash book")]
    NotAGnucashBook,
    #[error("not a bank statement")]
    NotAStatement,
    #[error("the file couldn't be read")]
    Unreadable,
    #[error("the file is too large")]
    TooLarge,
    #[error("the import was cancelled")]
    Cancelled,
    /// The import source is unknown, discarded, or another owner's.
    #[error("the import source is gone")]
    SourceGone,
    /// Too many uploads are waiting (ADR 0012 decision 4).
    #[error("too many imports at once")]
    Busy,
}

impl ImportError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            ImportError::NotAGnucashBook => "import.not_a_gnucash_book",
            ImportError::NotAStatement => "import.not_a_statement",
            ImportError::Unreadable => "import.unreadable",
            ImportError::TooLarge => "import.too_large",
            ImportError::Cancelled => "import.cancelled",
            ImportError::SourceGone => "import.source_gone",
            ImportError::Busy => "import.busy",
        }
    }

    /// The import error an I/O error carries (readers wrap their own errors with
    /// `io::Error::other`); any other I/O failure means the file couldn't be read.
    #[must_use]
    pub fn from_io(e: &std::io::Error) -> ImportError {
        e.get_ref()
            .and_then(|inner| inner.downcast_ref::<ImportError>())
            .copied()
            .unwrap_or(ImportError::Unreadable)
    }

    /// This error as an I/O error, for readers that must return `io::Result`.
    #[must_use]
    pub fn into_io(self) -> std::io::Error {
        std::io::Error::other(self)
    }
}
