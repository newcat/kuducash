//! Bank statement import (FEAT-IMPORT-BANK): the reader port, the raw statement model,
//! matching and the review state.

mod candidate;
pub mod csv;
mod matching;
mod raw;
mod review;
mod sources;
mod suggest;

use std::path::Path;

use kuducash_domain::account::{Account, AccountKind, CsvFileSettings};
use kuducash_domain::money::Commodity;

use crate::import::{ImportError, ImportJob};

pub use crate::commands::bank_import::{
    BankFields, BankImportDone, BankImportPlan, MatchLine, NewLine,
};
pub use candidate::{
    Candidates, ImportCandidate, LineId, LineProblem, StatementTexts, to_candidates,
};
pub use csv::{
    CSV_PREVIEW_ROWS, CsvColumns, CsvGuess, CsvHints, CsvOpen, CsvPreview, CsvReviewed, CsvTable,
};
pub use matching::{
    Comparison, Criterion, ExistingSplit, LineMatch, MatchStatus, Score, Verdict, compare,
    match_lines,
};
pub use raw::{RawLine, RawPayment, RawStatement, RawStatementFile};
pub use review::{
    CategoryLabel, ClosingCheck, FilterCounts, LineFilter, LinePage, LineRow, LineStatus,
    MatchChoice, MatchDetails, MatchOption, ReviewSummary,
};
pub use sources::{CommitOutcome, OpenOutcome, OpenRequest, StatementInfo, StatementSources};

/// The largest statement file read (FEAT-IMPORT-BANK 3.4).
pub const MAX_STATEMENT_BYTES: u64 = 64 * 1024 * 1024;
/// The most lines one statement may have (FEAT-IMPORT-BANK 3.4).
pub const MAX_STATEMENT_LINES: usize = 100_000;
/// How many days apart a line and an existing transaction may be to match (6.2).
pub const MATCH_WINDOW_DAYS: i32 = 7;

/// The file formats KuduCash reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementFormat {
    /// OFX 1.x (SGML) and QFX.
    Ofx1,
    /// OFX 2.x (XML).
    Ofx2,
    /// CAMT.053, with the version number of its schema (`camt.053.001.NN`).
    Camt053 { version: u8 },
    /// A CSV file: any other file readable as text (FEAT-IMPORT-CSV 1.1).
    Csv,
}

impl StatementFormat {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            StatementFormat::Ofx1 => "ofx1",
            StatementFormat::Ofx2 => "ofx2",
            StatementFormat::Camt053 { .. } => "camt053",
            StatementFormat::Csv => "csv",
        }
    }

    /// The name recorded in the history entry's origin (`import:<name>`).
    #[must_use]
    pub fn origin_name(self) -> &'static str {
        match self {
            StatementFormat::Ofx1 | StatementFormat::Ofx2 => "ofx",
            StatementFormat::Camt053 { .. } => "camt053",
            StatementFormat::Csv => "csv",
        }
    }
}

/// Reads statement files. The implementation lives in `kuducash-import-bank`.
pub trait StatementReader: Send + Sync {
    /// The file's format, or `None` if it isn't a statement. Reads only what detection
    /// needs and never changes the file.
    fn identify(&self, path: &Path) -> Result<Option<StatementFormat>, ImportError>;

    /// Reads every statement of the file.
    fn read(&self, path: &Path, job: &ImportJob) -> Result<RawStatementFile, ImportError>;

    /// The whole file's bytes, within the size limit (FEAT-IMPORT-BANK 3.4). A CSV source
    /// keeps them, because the encoding is a setting the user can change.
    fn load(&self, _path: &Path) -> Result<Vec<u8>, ImportError> {
        Err(ImportError::Unreadable)
    }

    /// Decodes and splits a CSV file with the given settings (FEAT-IMPORT-CSV 2).
    fn csv_table(
        &self,
        _bytes: &[u8],
        _settings: &CsvFileSettings,
        _job: &ImportJob,
    ) -> Result<CsvTable, ImportError> {
        Err(ImportError::Unreadable)
    }

    /// Guesses the file settings of a CSV file (FEAT-IMPORT-CSV 4).
    fn csv_guess(
        &self,
        _bytes: &[u8],
        _hints: &CsvHints,
        _job: &ImportJob,
    ) -> Result<CsvGuess, ImportError> {
        Err(ImportError::Unreadable)
    }
}

/// Whether statements can be imported into `account` (FEAT-IMPORT-BANK 1.3): a
/// non-placeholder bank, cash, card or loan account in a currency. `commodity` is the
/// account's commodity.
#[must_use]
pub fn statement_eligible(account: &Account, commodity: &Commodity) -> bool {
    !account.placeholder
        && commodity.is_currency()
        && matches!(
            account.kind,
            AccountKind::Bank | AccountKind::Cash | AccountKind::CreditCard | AccountKind::Loan
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
    use kuducash_domain::ids::{AccountId, CommodityId};
    use kuducash_domain::money::Commodity;
    use uuid::Uuid;

    fn eur() -> Commodity {
        Commodity::currency(CommodityId::from_uuid(Uuid::from_u128(1)), "EUR").unwrap()
    }

    fn account(class: AccountClass, kind: AccountKind, commodity: &Commodity) -> Account {
        Account::new(
            AccountId::from_uuid(Uuid::from_u128(9)),
            AccountName::parse("Test").unwrap(),
            class,
            Some(kind),
            commodity,
            None,
        )
        .unwrap()
    }

    #[test]
    fn feat_import_bank_ac1_eligible_accounts() {
        let eur = eur();
        for (class, kind) in [
            (AccountClass::Asset, AccountKind::Bank),
            (AccountClass::Asset, AccountKind::Cash),
            (AccountClass::Liability, AccountKind::CreditCard),
            (AccountClass::Liability, AccountKind::Loan),
        ] {
            assert!(
                statement_eligible(&account(class, kind, &eur), &eur),
                "{kind:?}"
            );
        }
        let investment = account(AccountClass::Asset, AccountKind::Investment, &eur);
        assert!(!statement_eligible(&investment, &eur));
        let groceries = account(AccountClass::Expense, AccountKind::Category, &eur);
        assert!(!statement_eligible(&groceries, &eur));
        let mut placeholder = account(AccountClass::Asset, AccountKind::Bank, &eur);
        placeholder.placeholder = true;
        assert!(!statement_eligible(&placeholder, &eur));
        let acme = Commodity::security(
            CommodityId::from_uuid(Uuid::from_u128(2)),
            "NASDAQ",
            "ACME",
            "Acme",
            4,
        )
        .unwrap();
        let mut in_security = account(AccountClass::Asset, AccountKind::Bank, &eur);
        in_security.commodity = acme.id();
        assert!(!statement_eligible(&in_security, &acme));
    }
}
