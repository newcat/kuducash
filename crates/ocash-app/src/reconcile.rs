//! Reconciling an account against a statement (FEAT-RECONCILE): who can reconcile, the
//! statement as typed, and what the dialog, the list and the summary show.

use jiff::civil::Date;
use ocash_domain::account::{Account, AccountClass, Statement};
use ocash_domain::money::Commodity;
use rust_decimal::Decimal;

use crate::history::Seq;
use crate::queries::sidebar::SignMode;

/// Whether `account` can be reconciled (FEAT-RECONCILE 1.1): a non-placeholder Asset or
/// Liability account whose commodity is a currency. `commodity` is the account's.
#[must_use]
pub fn reconcilable(account: &Account, commodity: &Commodity) -> bool {
    !account.placeholder
        && matches!(account.class, AccountClass::Asset | AccountClass::Liability)
        && commodity.is_currency()
}

/// A statement as the user typed it (FEAT-RECONCILE 3.1, 7.1). In plain mode a
/// Liability's balance is the amount owed, so a positive number means debt.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct StatementInput {
    pub date: Date,
    pub balance: Decimal,
    pub sign: SignMode,
}

impl std::fmt::Debug for StatementInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The balance is financial data (NFR-SECURITY 9).
        f.debug_struct("StatementInput")
            .field("date", &self.date)
            .field("sign", &self.sign)
            .finish_non_exhaustive()
    }
}

/// Between the ending-balance field's terms and the stored debit-positive balance
/// (DOM-ACCOUNT rule 17): a Liability in plain mode is negated. Its own inverse.
pub(crate) fn field_to_stored(class: AccountClass, sign: SignMode, value: Decimal) -> Decimal {
    if class == AccountClass::Liability && sign == SignMode::Plain {
        -value
    } else {
        value
    }
}

/// The reconciled balance no longer matches the last statement (FEAT-RECONCILE 3.2).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ChangedStart {
    pub was: Decimal,
    pub now: Decimal,
}

impl std::fmt::Debug for ChangedStart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ChangedStart([redacted])")
    }
}

/// What the statement dialog shows (FEAT-RECONCILE 3.1 and 3.2; M7d plan decision 3).
#[derive(Clone, PartialEq, Eq)]
pub struct ReconcileStart {
    /// The pending statement's date; otherwise the last day of the previous month, if
    /// that is after the last statement's date; otherwise today.
    pub default_date: Date,
    /// The pending statement's balance in the field's terms (decision 2).
    pub field_balance: Option<Decimal>,
    /// Stored sign.
    pub reconciled_balance: Decimal,
    /// Stored sign.
    pub last: Option<Statement>,
    pub changed: Option<ChangedStart>,
    /// The entry the changes since the last reconciliation start after (FEAT-HISTORY 6.1).
    pub since: Option<Seq>,
}

impl std::fmt::Debug for ReconcileStart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReconcileStart")
            .field("default_date", &self.default_date)
            .field("since", &self.since)
            .finish_non_exhaustive()
    }
}
