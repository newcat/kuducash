//! The setup flow's commands (FEAT-BOOK-CREATE 2 steps 3 and 4, FEAT-ACCOUNTS 4).

use std::sync::Arc;

use kuducash_app::ports::{BookStore, StoreRead};
use kuducash_app::session::{BookSession, SetUpAccountRow, StartingBalanceLabels};
use kuducash_app::templates::{TemplateKey, template};
use kuducash_app::{AppError, Origin, RandomIds, SystemClock};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName, own_balance};
use kuducash_domain::ids::AccountId;
use kuducash_storage_sqlite::{Book, Encryption, NewBook, create_book};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use tempfile::TempDir;

struct Empty {
    _dir: TempDir,
    session: BookSession<Book>,
}

fn empty_book() -> Empty {
    let dir = tempfile::tempdir().unwrap();
    let book = create_book(
        NewBook {
            path: &dir.path().join("Setup.kuducash"),
            name: None,
            default_currency: "EUR",
            encryption: Encryption::None,
            origin: Origin::Desktop,
        },
        &SystemClock,
    )
    .unwrap();
    Empty {
        _dir: dir,
        session: BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds)),
    }
}

fn row(
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    cur: &str,
    bal: Option<Decimal>,
) -> SetUpAccountRow {
    SetUpAccountRow {
        name: AccountName::parse(name).unwrap(),
        class,
        kind,
        currency: cur.to_owned(),
        starting_balance: bal,
    }
}

fn labels() -> StartingBalanceLabels {
    StartingBalanceLabels {
        account_name: "Starting balances".into(),
        description: "Starting balance".into(),
    }
}

fn today() -> jiff::civil::Date {
    jiff::civil::date(2026, 12, 7)
}

impl Empty {
    fn accounts(&self) -> Vec<Account> {
        self.session.store().read(|r| r.accounts()).unwrap()
    }
    fn named(&self, name: &str) -> Account {
        self.accounts()
            .into_iter()
            .find(|a| a.name.as_str() == name)
            .unwrap_or_else(|| panic!("no account {name}"))
    }
    fn balance(&self, id: AccountId) -> Decimal {
        let splits = self
            .session
            .store()
            .read(|r| r.account_split_amounts(id))
            .unwrap();
        own_balance(splits, today()).unwrap()
    }
    fn port<T>(&self, f: impl FnOnce(&dyn StoreRead) -> Result<T, AppError>) -> T {
        BookStore::read(self.session.store(), f).unwrap()
    }
    fn history_count(&self) -> i64 {
        self.session.store().history_count_for_tests().unwrap()
    }
}

#[test]
fn feat_book_create_ac6_accounts_with_and_without_starting_balance_in_one_entry() {
    let b = empty_book();
    let before = b.history_count();
    let created = b
        .session
        .set_up_accounts(
            Origin::Desktop,
            vec![
                row(
                    "Checking",
                    AccountClass::Asset,
                    AccountKind::Bank,
                    "EUR",
                    Some(dec!(1250.00)),
                ),
                row("Cash", AccountClass::Asset, AccountKind::Cash, "EUR", None),
            ],
            today(),
            labels(),
        )
        .unwrap();
    assert_eq!(created.value.len(), 2);
    assert_eq!(b.history_count(), before + 1);
    let checking = b.named("Checking");
    let cash = b.named("Cash");
    let equity = b.named("Starting balances");
    assert_eq!(equity.class, AccountClass::Equity);
    assert_eq!(equity.kind, AccountKind::OpeningBalance);
    assert_eq!(equity.commodity, checking.commodity);
    assert_eq!(b.balance(checking.id), dec!(1250.00));
    assert_eq!(b.balance(equity.id), dec!(-1250.00));
    assert_eq!(b.balance(cash.id), Decimal::ZERO);
    let rows = b.port(|r| r.register_rows(&[checking.id], 0, 10));
    assert_eq!(rows.len(), 1);
    let txn = b.port(|r| r.transaction(rows[0].transaction)).unwrap();
    assert_eq!(txn.post_date, today());
    assert_eq!(txn.description, "Starting balance");
    assert_eq!(b.port(|r| r.register_len(&[cash.id])), 0);

    b.session.undo(Origin::Desktop).unwrap();
    assert!(b.accounts().is_empty(), "one undo removes everything");
}

#[test]
fn feat_book_create_ac7_credit_card_charge_is_negative_balance() {
    let b = empty_book();
    b.session
        .set_up_accounts(
            Origin::Desktop,
            vec![row(
                "Visa",
                AccountClass::Liability,
                AccountKind::CreditCard,
                "EUR",
                Some(dec!(-312.40)),
            )],
            today(),
            labels(),
        )
        .unwrap();
    assert_eq!(b.balance(b.named("Visa").id), dec!(-312.40));
}

#[test]
fn feat_accounts_ac3_other_currency_gets_its_own_starting_balances_account() {
    let b = empty_book();
    b.session
        .set_up_accounts(
            Origin::Desktop,
            vec![
                row(
                    "Checking",
                    AccountClass::Asset,
                    AccountKind::Bank,
                    "EUR",
                    Some(dec!(10)),
                ),
                row(
                    "Savings US",
                    AccountClass::Asset,
                    AccountKind::Bank,
                    "USD",
                    Some(dec!(500.00)),
                ),
                row(
                    "Brokerage cash",
                    AccountClass::Asset,
                    AccountKind::Bank,
                    "USD",
                    Some(dec!(1.00)),
                ),
            ],
            today(),
            labels(),
        )
        .unwrap();
    let usd = b.named("Starting balances (USD)");
    assert_eq!(usd.commodity, b.named("Savings US").commodity);
    assert_eq!(b.balance(usd.id), dec!(-501.00));
    assert_eq!(b.balance(b.named("Starting balances").id), dec!(-10));
    assert_eq!(
        b.accounts()
            .iter()
            .filter(|a| a.kind == AccountKind::OpeningBalance)
            .count(),
        2
    );
}

#[test]
fn set_up_accounts_reuses_an_existing_starting_balances_account() {
    let b = empty_book();
    let one = vec![row(
        "A",
        AccountClass::Asset,
        AccountKind::Bank,
        "EUR",
        Some(dec!(1)),
    )];
    b.session
        .set_up_accounts(Origin::Desktop, one, today(), labels())
        .unwrap();
    let two = vec![row(
        "B",
        AccountClass::Asset,
        AccountKind::Bank,
        "EUR",
        Some(dec!(2)),
    )];
    b.session
        .set_up_accounts(Origin::Desktop, two, today(), labels())
        .unwrap();
    assert_eq!(b.balance(b.named("Starting balances").id), dec!(-3));
}

#[test]
fn set_up_accounts_duplicate_name_names_the_row() {
    let b = empty_book();
    let err = b
        .session
        .set_up_accounts(
            Origin::Desktop,
            vec![
                row("Cash", AccountClass::Asset, AccountKind::Cash, "EUR", None),
                row(
                    "Cash",
                    AccountClass::Asset,
                    AccountKind::Cash,
                    "EUR",
                    Some(dec!(5)),
                ),
            ],
            today(),
            labels(),
        )
        .unwrap_err();
    match err {
        AppError::Batch { index, error } => {
            assert_eq!(index, 1);
            assert_eq!(error.code(), "account.duplicate_name");
        }
        other => panic!("{other:?}"),
    }
    assert!(b.accounts().is_empty());
}

#[test]
fn set_up_accounts_zero_balance_creates_no_transaction() {
    let b = empty_book();
    b.session
        .set_up_accounts(
            Origin::Desktop,
            vec![row(
                "Cash",
                AccountClass::Asset,
                AccountKind::Cash,
                "EUR",
                Some(dec!(0.00)),
            )],
            today(),
            labels(),
        )
        .unwrap();
    assert!(
        b.accounts()
            .iter()
            .all(|a| a.kind != AccountKind::OpeningBalance)
    );
}

fn names_for(key: TemplateKey, skip: &[&str]) -> Vec<(String, AccountName)> {
    template(key)
        .iter()
        .filter(|n| !skip.contains(&n.slug))
        .map(|n| {
            (
                n.slug.to_owned(),
                AccountName::parse(&format!("N:{}", n.slug)).unwrap(),
            )
        })
        .collect()
}

#[test]
fn feat_book_create_ac8_everyday_without_education_and_leisure() {
    let b = empty_book();
    let before = b.history_count();
    let skip = [
        "education",
        "leisure",
        "hobbies",
        "holidays",
        "subscriptions",
    ];
    b.session
        .set_up_categories(
            Origin::Desktop,
            TemplateKey::Everyday,
            names_for(TemplateKey::Everyday, &skip),
        )
        .unwrap();
    assert_eq!(b.history_count(), before + 1);
    let accounts = b.accounts();
    assert_eq!(accounts.len(), 30 - skip.len());
    for n in template(TemplateKey::Everyday) {
        let found = accounts
            .iter()
            .find(|a| a.name.as_str() == format!("N:{}", n.slug));
        if skip.contains(&n.slug) {
            assert!(found.is_none(), "{} should not exist", n.slug);
            continue;
        }
        let a = found.unwrap();
        assert_eq!(a.class, n.class);
        assert_eq!(a.kind, AccountKind::Category);
        assert!(!a.placeholder);
        let parent = a.parent.map(|p| {
            accounts
                .iter()
                .find(|x| x.id == p)
                .unwrap()
                .name
                .as_str()
                .to_owned()
        });
        assert_eq!(parent, n.parent.map(|p| format!("N:{p}")));
    }
}

#[test]
fn feat_book_create_ac9_names_are_stored_as_given() {
    let b = empty_book();
    let names = vec![
        ("salary".to_owned(), AccountName::parse("Gehalt").unwrap()),
        (
            "groceries".to_owned(),
            AccountName::parse("Lebensmittel").unwrap(),
        ),
    ];
    b.session
        .set_up_categories(Origin::Desktop, TemplateKey::Minimal, names)
        .unwrap();
    let mut got: Vec<String> = b
        .accounts()
        .into_iter()
        .map(|a| a.name.as_str().to_owned())
        .collect();
    got.sort();
    assert_eq!(got, vec!["Gehalt", "Lebensmittel"]);
}

#[test]
fn set_up_categories_refuses_unknown_slug_and_orphans() {
    let b = empty_book();
    let unknown = vec![(
        "rent_mortgage".to_owned(),
        AccountName::parse("Rent").unwrap(),
    )];
    // rent_mortgage isn't in Minimal.
    let err = b
        .session
        .set_up_categories(Origin::Desktop, TemplateKey::Minimal, unknown)
        .unwrap_err();
    assert_eq!(err.code(), "setup.unknown_category");
    let orphan = vec![(
        "rent_mortgage".to_owned(),
        AccountName::parse("Rent").unwrap(),
    )];
    let err = b
        .session
        .set_up_categories(Origin::Desktop, TemplateKey::Everyday, orphan)
        .unwrap_err();
    assert_eq!(err.code(), "setup.parent_missing");
    assert!(b.accounts().is_empty());
}
