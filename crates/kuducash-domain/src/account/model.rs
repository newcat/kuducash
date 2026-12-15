//! The account entity and its attributes (DOM-ACCOUNT 1–3).

use std::fmt;

use jiff::civil::Date;
use rust_decimal::Decimal;

use super::{AccountError, CsvLayout};
use crate::ids::{AccountId, CommodityId};
use crate::money::Commodity;
use crate::text::{char_len, check_name, normalized_key};

/// The five account classes. Signs and report membership follow the class only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountClass {
    Asset,
    Liability,
    Equity,
    Income,
    Expense,
}

/// The kind refines presentation within a class; it never affects balances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountKind {
    Bank,
    Cash,
    Investment,
    Receivable,
    CreditCard,
    Loan,
    Payable,
    OpeningBalance,
    Category,
    Other,
}

impl AccountClass {
    /// The kinds allowed for this class (DOM-ACCOUNT rule 2).
    #[must_use]
    pub fn allowed_kinds(self) -> &'static [AccountKind] {
        use AccountKind::*;
        match self {
            AccountClass::Asset => &[Bank, Cash, Investment, Receivable, Other],
            AccountClass::Liability => &[CreditCard, Loan, Payable, Other],
            AccountClass::Equity => &[OpeningBalance, Other],
            AccountClass::Income | AccountClass::Expense => &[Category],
        }
    }

    #[must_use]
    pub fn default_kind(self) -> AccountKind {
        match self {
            AccountClass::Income | AccountClass::Expense => AccountKind::Category,
            _ => AccountKind::Other,
        }
    }
}

impl AccountKind {
    /// Kinds whose accounts must use a currency (DOM-ACCOUNT rule 3).
    fn requires_currency(self) -> bool {
        !matches!(self, AccountKind::Investment | AccountKind::Other)
    }
}

/// A validated account name: trimmed, 1–200 code points, no control characters.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountName(String);

impl AccountName {
    pub fn parse(text: &str) -> Result<AccountName, AccountError> {
        check_name(text)
            .map(AccountName)
            .ok_or(AccountError::InvalidName)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The key under which sibling names compare (case-insensitive, NFC).
    #[must_use]
    pub fn key(&self) -> String {
        normalized_key(&self.0)
    }
}

impl fmt::Debug for AccountName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccountName([redacted])")
    }
}

/// A statement's date and ending balance (debit-positive, in the account's commodity).
#[derive(Clone, PartialEq, Eq)]
pub struct Statement {
    pub date: Date,
    pub ending_balance: Decimal,
}

impl fmt::Debug for Statement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Statement")
            .field("date", &self.date)
            .field("ending_balance", &format_args!("[redacted]"))
            .finish()
    }
}

/// An account (DOM-ACCOUNT rule 1).
#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    pub id: AccountId,
    pub name: AccountName,
    pub class: AccountClass,
    pub kind: AccountKind,
    pub commodity: CommodityId,
    pub parent: Option<AccountId>,
    pub placeholder: bool,
    pub hidden: bool,
    pub code: Option<String>,
    pub description: Option<String>,
    pub notes: Option<String>,
    pub last_statement: Option<Statement>,
    pub pending_statement: Option<Statement>,
    /// The account number the bank's statements name (an IBAN, say); 1–64 chars when set.
    pub statement_ref: Option<String>,
    /// How this account's bank CSV files are read, saved by a CSV import (FEAT-IMPORT-CSV 5).
    pub csv_layout: Option<CsvLayout>,
}

impl Account {
    /// A new account with default attributes. `kind: None` means the class's default.
    pub fn new(
        id: AccountId,
        name: AccountName,
        class: AccountClass,
        kind: Option<AccountKind>,
        commodity: &Commodity,
        parent: Option<AccountId>,
    ) -> Result<Account, AccountError> {
        let account = Account {
            id,
            name,
            class,
            kind: kind.unwrap_or(class.default_kind()),
            commodity: commodity.id(),
            parent,
            placeholder: false,
            hidden: false,
            code: None,
            description: None,
            notes: None,
            last_statement: None,
            pending_statement: None,
            statement_ref: None,
            csv_layout: None,
        };
        account.validate_fields(commodity)?;
        Ok(account)
    }

    /// The rules that concern this account alone: kind fits class, currency requirement,
    /// field lengths. `commodity` is the account's commodity.
    pub fn validate_fields(&self, commodity: &Commodity) -> Result<(), AccountError> {
        if !self.class.allowed_kinds().contains(&self.kind) {
            return Err(AccountError::KindNotAllowed);
        }
        if self.kind.requires_currency() && !commodity.is_currency() {
            return Err(AccountError::CommodityMustBeCurrency);
        }
        if self.code.as_deref().is_some_and(|c| char_len(c) > 32) {
            return Err(AccountError::FieldTooLong { field: "code" });
        }
        if self
            .description
            .as_deref()
            .is_some_and(|d| char_len(d) > 500)
        {
            return Err(AccountError::FieldTooLong {
                field: "description",
            });
        }
        if self
            .statement_ref
            .as_deref()
            .is_some_and(|r| char_len(r) > 64)
        {
            return Err(AccountError::FieldTooLong {
                field: "statement_ref",
            });
        }
        Ok(())
    }
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Account")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("class", &self.class)
            .field("kind", &self.kind)
            .field("commodity", &self.commodity)
            .field("parent", &self.parent)
            .field("placeholder", &self.placeholder)
            .field("hidden", &self.hidden)
            .finish_non_exhaustive()
    }
}
