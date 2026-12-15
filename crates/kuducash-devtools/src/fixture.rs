//! The v1 fixture book (DOM-DATA-MODEL 5.6): synthetic data covering every table, voids,
//! prices of every source, undo, redo and audit entries. Built once, committed, and
//! never changed afterwards.

use std::path::Path;
use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::{Date, date};
use kuducash_app::session::{
    AccountDraft, BookSession, CommodityChoice, PriceDraft, SecurityDraft, SplitDraft,
    TransactionDraft,
};
use kuducash_app::{AppError, Origin};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::book::{BookName, FiscalYearStart};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::price::PriceSource;
use kuducash_domain::transaction::ReconcileState;
use kuducash_storage_sqlite::{Book, Encryption, NewBook, create_book_with_ids};
use rust_decimal::Decimal;

use crate::seeded::{SeededIds, StepClock};

fn cents(n: i64) -> Decimal {
    Decimal::new(n, 2)
}

fn name(s: &str) -> AccountName {
    // The names below are fixed and valid.
    AccountName::parse(s).unwrap_or_else(|_| unreachable!())
}

fn account(
    n: &str,
    class: AccountClass,
    kind: AccountKind,
    commodity: CommodityChoice,
    parent: Option<AccountId>,
) -> AccountDraft {
    AccountDraft {
        name: name(n),
        class,
        kind: Some(kind),
        commodity,
        parent,
        placeholder: false,
        hidden: false,
        code: None,
        description: None,
        notes: None,
        statement_ref: None,
    }
}

fn split(account: AccountId, value: Decimal, amount: Decimal) -> SplitDraft {
    SplitDraft {
        id: None,
        account,
        value,
        amount,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
    }
}

fn txn(
    currency: CommodityId,
    day: Date,
    description: &str,
    splits: Vec<SplitDraft>,
) -> TransactionDraft {
    TransactionDraft {
        currency,
        post_date: day,
        number: None,
        description: description.to_owned(),
        notes: None,
        splits,
    }
}

fn price(
    commodity: CommodityId,
    currency: CommodityId,
    day: Date,
    value: Decimal,
    source: PriceSource,
) -> PriceDraft {
    PriceDraft {
        commodity,
        currency,
        date: day,
        value,
        source,
    }
}

/// Builds the v1 fixture at `path`, which must not exist yet.
pub fn build_v1(path: &Path) -> Result<(), AppError> {
    let start: Timestamp = "2026-01-01T09:00:00Z"
        .parse()
        .map_err(|_| AppError::RandomSource)?;
    let clock = Arc::new(StepClock::new(start));
    let ids = Arc::new(SeededIds::new(1));
    let book = create_book_with_ids(
        NewBook {
            path,
            name: Some(BookName::parse("Fixture v1")?),
            default_currency: "EUR",
            encryption: Encryption::None,
            origin: Origin::Desktop,
        },
        clock.as_ref(),
        ids.as_ref(),
    )?;
    let s = BookSession::new(book, clock, ids);
    let o = || Origin::Desktop;
    use AccountClass::*;
    use AccountKind::*;
    let eur = s.store().read(|r| r.commodities())?[0].id();
    let eur_choice = || CommodityChoice::Existing(eur);

    let mut assets = account("Assets", Asset, Other, eur_choice(), None);
    assets.placeholder = true;
    let assets = s.create_account(o(), assets)?.value.id;
    let mut checking = account("Checking", Asset, Bank, eur_choice(), Some(assets));
    checking.code = Some("1000".into());
    checking.description = Some("Main account".into());
    checking.notes = Some("Synthetic data".into());
    let checking = s.create_account(o(), checking)?.value.id;
    let savings = s
        .create_account(
            o(),
            account(
                "Savings US",
                Asset,
                Bank,
                CommodityChoice::Currency("USD".into()),
                None,
            ),
        )?
        .value;
    let usd = savings.commodity;
    let savings = savings.id;
    let acme = s
        .create_security(
            o(),
            SecurityDraft {
                namespace: "NASDAQ".into(),
                symbol: "ACME".into(),
                name: "Acme Corp.".into(),
                scale: 4,
            },
        )?
        .value
        .id();
    let brokerage = s
        .create_account(
            o(),
            account(
                "Brokerage ACME",
                Asset,
                Investment,
                CommodityChoice::Existing(acme),
                None,
            ),
        )?
        .value
        .id;
    let opening = s
        .create_account(
            o(),
            account(
                "Opening Balances",
                Equity,
                OpeningBalance,
                eur_choice(),
                None,
            ),
        )?
        .value
        .id;
    let groceries = s
        .create_account(
            o(),
            account("Groceries", Expense, Category, eur_choice(), None),
        )?
        .value
        .id;
    let salary = s
        .create_account(o(), account("Salary", Income, Category, eur_choice(), None))?
        .value
        .id;
    let old = s
        .create_account(
            o(),
            account("Old category", Expense, Category, eur_choice(), None),
        )?
        .value
        .id;
    s.delete_account(o(), old)?;

    let pay = |from: AccountId, to: AccountId, n: i64| {
        vec![
            split(to, cents(n), cents(n)),
            split(from, -cents(n), -cents(n)),
        ]
    };
    s.create_transaction(
        o(),
        txn(
            eur,
            date(2026, 1, 1),
            "Opening balance",
            pay(opening, checking, 100_000),
        ),
    )?;
    s.create_transaction(
        o(),
        txn(
            eur,
            date(2026, 1, 15),
            "Salary",
            pay(salary, checking, 250_000),
        ),
    )?;
    let mut rewe = pay(checking, groceries, 4250);
    rewe[1].reconcile = ReconcileState::Reconciled {
        on: date(2026, 1, 31),
    };
    s.create_transaction(o(), txn(eur, date(2026, 1, 20), "REWE", rewe))?;
    s.create_transaction(
        o(),
        txn(
            eur,
            date(2026, 2, 1),
            "Transfer to US",
            vec![
                split(checking, -cents(92_000), -cents(92_000)),
                split(savings, cents(92_000), cents(100_000)),
            ],
        ),
    )?;
    s.create_transaction(
        o(),
        txn(
            eur,
            date(2026, 2, 1),
            "Buy ACME",
            vec![
                split(brokerage, cents(100_000), Decimal::new(50_000, 4)),
                split(checking, -cents(100_000), -cents(100_000)),
            ],
        ),
    )?;
    let duplicate = s
        .create_transaction(
            o(),
            txn(
                eur,
                date(2026, 2, 5),
                "Duplicate",
                pay(checking, groceries, 1000),
            ),
        )?
        .value
        .id;
    s.void_transaction(o(), duplicate, "Entered twice")?;
    let mistake = s
        .create_transaction(
            o(),
            txn(
                eur,
                date(2026, 2, 6),
                "Mistake",
                pay(checking, groceries, 500),
            ),
        )?
        .value
        .id;
    s.delete_transaction(o(), mistake)?;

    s.set_price(
        o(),
        price(
            acme,
            eur,
            date(2026, 2, 1),
            Decimal::new(205, 0),
            PriceSource::User,
        ),
        None,
    )?;
    s.set_price(
        Origin::Import("csv".into()),
        price(usd, eur, date(2026, 2, 1), cents(93), PriceSource::Import),
        None,
    )?;
    s.set_price(
        Origin::System,
        price(
            acme,
            eur,
            date(2026, 2, 2),
            Decimal::new(210, 0),
            PriceSource::Online,
        ),
        None,
    )?;
    let mut settings = s.store().read(|r| r.settings())?;
    settings.fiscal_year_start = FiscalYearStart::parse("04-01")?;
    s.update_settings(o(), settings)?;

    let bakery = s
        .create_transaction(
            o(),
            txn(
                eur,
                date(2026, 2, 7),
                "Bakery",
                pay(checking, groceries, 320),
            ),
        )?
        .value;
    let mut edit = txn(
        eur,
        date(2026, 2, 7),
        "Bakery",
        pay(checking, groceries, 340),
    );
    for (draft, old) in edit.splits.iter_mut().zip(&bakery.splits) {
        draft.id = Some(old.id);
    }
    s.update_transaction(o(), bakery.id, edit)?;
    s.undo(o())?;
    s.redo(o())?;
    s.check_book(o())?;
    // Last: a command that a test of this fixture can undo.
    s.set_price(
        o(),
        price(
            acme,
            eur,
            date(2026, 2, 3),
            Decimal::new(215, 0),
            PriceSource::User,
        ),
        None,
    )?;
    let book: Book = s.into_store();
    book.close()?;
    Ok(())
}
