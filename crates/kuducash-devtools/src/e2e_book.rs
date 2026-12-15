//! The end-to-end test book (M5 plan, Task 11): an encrypted book "Household" whose account
//! ids are `Uuid::from_u128(n)`, so the Playwright tests can name them.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use jiff::Timestamp;
use jiff::civil::{Date, date};
use kuducash_app::session::{
    AccountDraft, BookSession, CommodityChoice, SplitDraft, TransactionDraft,
};
use kuducash_app::{AppError, IdSource, Origin};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::book::BookName;
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::transaction::ReconcileState;
use kuducash_storage_sqlite::{Encryption, NewBook, Passphrase, create_book_with_ids};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::seeded::StepClock;

/// The accounts, in creation order; account `n` (from 1) has the id `Uuid::from_u128(n)`.
/// `e2e/helpers/ids.ts` lists the same numbers.
pub const ACCOUNTS: &[(&str, AccountClass, AccountKind)] = {
    use AccountClass::*;
    use AccountKind::*;
    &[
        ("Checking", Asset, Bank),
        ("Savings", Asset, Bank),
        ("Cash", Asset, AccountKind::Cash),
        ("Ärzte", Asset, Bank),
        ("Auto", Asset, Bank),
        ("Bank 10", Asset, Bank),
        ("Bank 2", Asset, Bank),
        ("Credit card", Liability, CreditCard),
        ("Salary", Income, Category),
        ("Food", Expense, Category),
        ("Groceries", Expense, Category),
        ("Old savings", Asset, Bank),
        ("Adjustments", Equity, Other),
        ("Opening balances", Equity, OpeningBalance),
    ]
};

/// Ids: the one set by `fix_next`, otherwise a counter far above the account numbers.
struct FixedIds(Mutex<(Option<Uuid>, u128)>);

impl FixedIds {
    fn fix_next(&self, id: Uuid) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).0 = Some(id);
    }
}

impl IdSource for FixedIds {
    fn new_uuid(&self, _now: Timestamp) -> Result<Uuid, AppError> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(id) = state.0.take() {
            return Ok(id);
        }
        state.1 += 1;
        Ok(Uuid::from_u128(state.1))
    }
}

/// The id of account `n` (1-based, in `ACCOUNTS` order).
#[must_use]
pub fn account_id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn cents(n: i64) -> Decimal {
    Decimal::new(n, 2)
}

fn transfer(
    currency: CommodityId,
    day: Date,
    text: &str,
    from: AccountId,
    to: AccountId,
    amount: i64,
) -> TransactionDraft {
    let split = |account, value: Decimal| SplitDraft {
        id: None,
        account,
        value,
        amount: value,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
    };
    TransactionDraft {
        currency,
        post_date: day,
        number: None,
        description: text.to_owned(),
        notes: None,
        splits: vec![split(to, cents(amount)), split(from, -cents(amount))],
    }
}

/// Builds the book at `path`, which must not exist yet.
pub fn build(path: &Path, passphrase: Passphrase) -> Result<(), AppError> {
    let start: Timestamp = "2026-11-01T09:00:00Z"
        .parse()
        .map_err(|_| AppError::RandomSource)?;
    let clock = Arc::new(StepClock::new(start));
    let ids = Arc::new(FixedIds(Mutex::new((None, 1_000_000))));
    let book = create_book_with_ids(
        NewBook {
            path,
            name: Some(BookName::parse("Household")?),
            default_currency: "EUR",
            encryption: Encryption::Passphrase(passphrase),
            origin: Origin::Web,
        },
        clock.as_ref(),
        ids.as_ref(),
    )?;
    let s = BookSession::new(book, clock, ids.clone());
    let eur = s.store().read(|r| r.commodities())?[0].id();

    let mut created: Vec<AccountId> = Vec::new();
    for (n, (name, class, kind)) in (1_u128..).zip(ACCOUNTS) {
        let parent = (*name == "Groceries").then(|| created[9]);
        ids.fix_next(account_id(n));
        let draft = AccountDraft {
            // The names above are fixed and valid.
            name: AccountName::parse(name).unwrap_or_else(|_| unreachable!()),
            class: *class,
            kind: Some(*kind),
            commodity: CommodityChoice::Existing(eur),
            parent,
            placeholder: *name == "Food",
            hidden: *name == "Old savings",
            code: None,
            description: None,
            notes: None,
            statement_ref: None,
        };
        created.push(s.create_account(Origin::Web, draft)?.value.id);
    }
    let [
        checking,
        _,
        _,
        _,
        _,
        _,
        _,
        card,
        salary,
        _,
        groceries,
        _,
        _,
        opening,
    ] = created[..]
    else {
        unreachable!()
    };
    let o = || Origin::Web;
    s.create_transaction(
        o(),
        transfer(
            eur,
            date(2026, 11, 1),
            "Opening balance",
            opening,
            checking,
            300_000,
        ),
    )?;
    s.create_transaction(
        o(),
        transfer(eur, date(2026, 11, 2), "Salary", salary, checking, 250_000),
    )?;
    s.create_transaction(
        o(),
        transfer(eur, date(2026, 11, 3), "Groceries", card, groceries, 4_250),
    )?;
    // The register journey (FEAT-REGISTER): a purchase from Checking it can find with
    // "rewe", and a payment far in the future, so the "Upcoming" divider always shows.
    s.create_transaction(
        o(),
        transfer(
            eur,
            date(2026, 11, 4),
            "REWE Markt",
            checking,
            groceries,
            4_250,
        ),
    )?;
    s.create_transaction(
        o(),
        transfer(
            eur,
            date(2090, 1, 15),
            "Card payment",
            checking,
            card,
            20_000,
        ),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use kuducash_storage_sqlite::{BookKey, OpenOutcome, open_book};

    use super::*;

    #[test]
    fn the_book_opens_with_its_passphrase_and_has_the_fixed_account_ids() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Household.kuducash");
        build(&path, Passphrase::new("e2e-passphrase-1").unwrap()).unwrap();
        assert!(matches!(open_book(&path, None), Ok(OpenOutcome::NeedsKey)));
        let key = BookKey::Passphrase(Passphrase::new("e2e-passphrase-1").unwrap());
        let Ok(OpenOutcome::Opened(book)) = open_book(&path, Some(key)) else {
            panic!("the book doesn't open");
        };
        let accounts = book.read(|r| r.accounts()).unwrap();
        for (n, (name, _, _)) in (1_u128..).zip(ACCOUNTS) {
            let a = accounts
                .iter()
                .find(|a| a.id.as_uuid() == account_id(n))
                .unwrap();
            assert_eq!(a.name.as_str(), *name);
        }
    }
}
