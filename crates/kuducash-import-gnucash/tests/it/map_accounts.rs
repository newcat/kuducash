//! Mapping commodities and accounts (FEAT-IMPORT-GNUCASH 4, 5).

use crate::support;

use kuducash_app::import::{AdjustmentKind as K, ItemRef, ProblemKind, TextField};
use kuducash_domain::account::{AccountClass, AccountKind};
use kuducash_domain::money::Namespace;
use support::*;

#[test]
fn feat_import_gnucash_ac5_types_map_to_class_and_kind() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    let table = [
        ("Bank", "BANK", AccountClass::Asset, AccountKind::Bank),
        ("Cash", "CASH", AccountClass::Asset, AccountKind::Cash),
        ("Asset", "ASSET", AccountClass::Asset, AccountKind::Other),
        (
            "Currency",
            "CURRENCY",
            AccountClass::Asset,
            AccountKind::Other,
        ),
        (
            "Stock",
            "STOCK",
            AccountClass::Asset,
            AccountKind::Investment,
        ),
        (
            "Mutual",
            "MUTUAL",
            AccountClass::Asset,
            AccountKind::Investment,
        ),
        (
            "Receivable",
            "RECEIVABLE",
            AccountClass::Asset,
            AccountKind::Receivable,
        ),
        (
            "Credit",
            "CREDIT",
            AccountClass::Liability,
            AccountKind::CreditCard,
        ),
        (
            "Liability",
            "LIABILITY",
            AccountClass::Liability,
            AccountKind::Other,
        ),
        (
            "Payable",
            "PAYABLE",
            AccountClass::Liability,
            AccountKind::Payable,
        ),
        ("Equity", "EQUITY", AccountClass::Equity, AccountKind::Other),
        (
            "Opening",
            "EQUITY",
            AccountClass::Equity,
            AccountKind::OpeningBalance,
        ),
        (
            "Trading",
            "TRADING",
            AccountClass::Equity,
            AccountKind::Other,
        ),
        (
            "Income",
            "INCOME",
            AccountClass::Income,
            AccountKind::Category,
        ),
        (
            "Expense",
            "EXPENSE",
            AccountClass::Expense,
            AccountKind::Category,
        ),
    ];
    for (name, ty, _, _) in table {
        let a = f.account(name, ty, "EUR");
        if name == "Opening" {
            f.acct(a).opening_balance = true;
        }
    }
    f.scheduled(1);
    let book = ready(&f);
    assert_eq!(book.accounts.len(), table.len());
    for (name, _, class, kind) in table {
        let a = acct(&book, name);
        assert_eq!((a.class, a.kind), (class, kind), "{name}");
        assert_eq!(a.parent, None, "{name} is top level");
    }
    let trading = adjustments(&book.report, K::TradingAccount);
    assert_eq!(trading.len(), 1);
    assert!(matches!(&trading[0].item, ItemRef::Account { path: p } if *p == path(&["Trading"])));
    assert_eq!(book.report.counts.accounts, 13);
    assert_eq!(book.report.counts.categories, 2);
}

#[test]
fn feat_import_gnucash_ac6_one_opening_balance_per_currency() {
    let mut f = GncFixture::new();
    f.currency("EUR").currency("USD");
    f.account("Equity", "EQUITY", "EUR");
    for (name, cur) in [
        ("Equity:Starting Balances", "EUR"),
        ("Equity:Opening Balances", "EUR"),
        ("Equity:Opening Balances USD", "USD"),
    ] {
        let a = f.account(name, "EQUITY", cur);
        f.acct(a).opening_balance = true;
    }
    let book = ready(&f);
    assert_eq!(
        acct(&book, "Opening Balances").kind,
        AccountKind::OpeningBalance
    );
    assert_eq!(acct(&book, "Starting Balances").kind, AccountKind::Other);
    assert_eq!(
        acct(&book, "Opening Balances USD").kind,
        AccountKind::OpeningBalance
    );
    let second = adjustments(&book.report, K::SecondOpeningBalance);
    assert_eq!(second.len(), 1);
    assert!(
        matches!(&second[0].item, ItemRef::Account { path: p } if *p == path(&["Equity", "Starting Balances"]))
    );
}

#[test]
fn feat_import_gnucash_ac7_class_mismatch_moves_subtree() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.account("Car", "ASSET", "EUR");
    f.account("Car:Car loan", "LIABILITY", "EUR");
    f.account("Car:Car loan:Interest", "LIABILITY", "EUR");
    let book = ready(&f);
    let car = acct(&book, "Car");
    let loan = acct(&book, "Car loan");
    let interest = acct(&book, "Interest");
    assert_eq!((car.class, car.parent), (AccountClass::Asset, None));
    assert_eq!((loan.class, loan.parent), (AccountClass::Liability, None));
    assert_eq!(interest.parent, Some(loan.id));
    let moved = adjustments(&book.report, K::MovedToTop);
    assert_eq!(moved.len(), 1);
    assert!(
        matches!(&moved[0].item, ItemRef::Account { path: p } if *p == path(&["Car", "Car loan"]))
    );
    // The classes it moved between, for the plain-language text (UX notes).
    assert_eq!(moved[0].from.as_deref(), Some("asset"));
    assert_eq!(moved[0].to.as_deref(), Some("liability"));
    // Parents come before their children.
    let pos = |id| book.accounts.iter().position(|a| a.id == id).unwrap();
    assert!(pos(loan.id) < pos(interest.id));
}

#[test]
fn feat_import_gnucash_ac8_names() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.account("Groceries", "EXPENSE", "EUR");
    f.account("groceries ", "EXPENSE", "EUR");
    f.account("", "EXPENSE", "EUR");
    f.account("Tab\there", "EXPENSE", "EUR");
    let book = ready(&f);
    acct(&book, "Groceries");
    acct(&book, "groceries (2)");
    acct(&book, "Unnamed account");
    acct(&book, "Tab here");
    let cleaned = adjustments(&book.report, K::NameCleaned);
    assert_eq!(cleaned.len(), 2);
    assert!(
        cleaned.iter().any(
            |a| a.from.as_deref() == Some("groceries ") && a.to.as_deref() == Some("groceries")
        )
    );
    let dedup = adjustments(&book.report, K::NameDeduplicated);
    assert_eq!(dedup.len(), 1);
    assert_eq!(dedup[0].to.as_deref(), Some("groceries (2)"));
    assert_eq!(adjustments(&book.report, K::NameEmpty).len(), 1);
}

#[test]
fn feat_import_gnucash_ac9_placeholder_with_splits() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    let assets = f.account("Assets", "ASSET", "EUR");
    f.acct(assets).placeholder = true;
    let other = f.account("Other", "ASSET", "EUR");
    f.acct(other).placeholder = true;
    let checking = f.account("Assets:Checking", "BANK", "EUR");
    f.txn(
        "2020-01-01",
        "Move",
        "EUR",
        &[(assets, "-5/1", "-5/1"), (checking, "5/1", "5/1")],
    );
    f.txn(
        "2020-01-02",
        "Back",
        "EUR",
        &[(assets, "5/1", "5/1"), (checking, "-5/1", "-5/1")],
    );
    let book = ready(&f);
    assert!(!acct(&book, "Assets").placeholder);
    assert!(acct(&book, "Other").placeholder);
    let adj = adjustments(&book.report, K::PlaceholderWithSplits);
    assert_eq!(adj.len(), 1);
    assert!(matches!(&adj[0].item, ItemRef::Account { path: p } if *p == path(&["Assets"])));
}

#[test]
fn feat_import_gnucash_ac10_account_text_limits() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    let long_name = "N".repeat(210);
    let a = f.account(&long_name, "BANK", "EUR");
    let code = "C".repeat(40);
    let desc = "D".repeat(600);
    f.acct(a).code = code.clone();
    f.acct(a).description = desc.clone();
    f.acct(a).notes = Some("Own notes".into());
    let book = ready(&f);
    let a = &book.accounts[0];
    assert_eq!(a.name.as_str(), "N".repeat(200));
    assert_eq!(a.code.as_deref(), Some("C".repeat(32).as_str()));
    assert_eq!(a.description.as_deref(), Some("D".repeat(500).as_str()));
    let notes = a.notes.as_deref().unwrap();
    let lines: Vec<&str> = notes.lines().collect();
    assert_eq!(lines[0], "Own notes");
    assert!(lines.contains(&format!("Name in GnuCash: {long_name}").as_str()));
    assert!(lines.contains(&format!("Code in GnuCash: {code}").as_str()));
    assert!(lines.contains(&format!("Description in GnuCash: {desc}").as_str()));
    for field in [
        TextField::AccountName,
        TextField::AccountCode,
        TextField::AccountDescription,
    ] {
        assert_eq!(adjustments(&book.report, K::TextShortened(field)).len(), 1);
    }
}

#[test]
fn feat_import_gnucash_ac17_security_namespace_and_symbol() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.security("Fonds", "DWS", "DWS Top", 100);
    f.security("NYSE Arca", "SPY", "SPDR", 100);
    f.security("FUND", "abc", "Fund abc", 1000);
    f.security("FUND", "ABC", "Fund ABC", 1000);
    let book = ready(&f);
    let sec = |sym: &str| {
        book.commodities
            .iter()
            .find(|c| c.symbol() == sym)
            .unwrap_or_else(|| panic!("no security {sym}"))
    };
    assert_eq!(sec("DWS").namespace(), &Namespace::Custom("FONDS".into()));
    assert_eq!(
        sec("SPY").namespace(),
        &Namespace::Custom("NYSE_ARCA".into())
    );
    assert_eq!(sec("abc").name(), "Fund abc");
    assert_eq!(sec("ABC_2").name(), "Fund ABC");
    assert_eq!(adjustments(&book.report, K::NamespaceChanged).len(), 2);
    assert_eq!(adjustments(&book.report, K::SymbolDeduplicated).len(), 1);
    assert_eq!(book.report.adjustments.len(), 3);
    assert_eq!(book.report.counts.securities, 4);
}

#[test]
fn security_without_name_and_with_odd_symbol() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.security("FUND", "A B", "", 100);
    let book = ready(&f);
    let s = book.commodities.iter().find(|c| !c.is_currency()).unwrap();
    assert_eq!(s.symbol(), "A_B");
    assert_eq!(s.name(), "A_B");
    assert_eq!(adjustments(&book.report, K::SymbolChanged).len(), 1);
    assert_eq!(adjustments(&book.report, K::SecurityNameMissing).len(), 1);
}

#[test]
fn feat_import_gnucash_ac18_unsupported_currency_blocks_only_when_used() {
    let mut f = GncFixture::new();
    f.currency("EUR").currency("DEM").currency("FRF");
    let eur = f.account("Checking", "BANK", "EUR");
    let _ = eur;
    let dem = f.account("Old", "BANK", "DEM");
    let dem2 = f.account("Old cash", "CASH", "DEM");
    f.txn(
        "1998-01-01",
        "Mark",
        "DEM",
        &[(dem, "100/1", "100/1"), (dem2, "-100/1", "-100/1")],
    );
    let (problems, _) = blocked(&f);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(matches!(
        &problems[0].kind,
        ProblemKind::UnsupportedCurrencies { codes } if *codes == vec!["DEM".to_owned()]
    ));

    let mut g = GncFixture::new();
    g.currency("EUR").currency("FRF");
    g.account("Checking", "BANK", "EUR");
    let book = ready(&g);
    assert!(book.report.adjustments.is_empty());
    assert!(book.commodities.iter().all(|c| c.symbol() != "FRF"));
}

#[test]
fn iso4217_namespace_is_a_currency() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.commodities[0].namespace = "ISO4217".into();
    let a = f.account("Checking", "BANK", "ISO4217:EUR");
    let _ = a;
    let book = ready(&f);
    let checking = acct(&book, "Checking");
    let c = commodity_of(&book, checking);
    assert!(c.is_currency());
    assert_eq!(c.symbol(), "EUR");
}

#[test]
fn security_account_kind_needing_currency_becomes_other() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.security("NASDAQ", "ACME", "Acme", 100);
    f.account("Shares", "BANK", "NASDAQ:ACME");
    f.account("Depot", "STOCK", "NASDAQ:ACME");
    let book = ready(&f);
    let shares = acct(&book, "Shares");
    assert_eq!(
        (shares.class, shares.kind),
        (AccountClass::Asset, AccountKind::Other)
    );
    assert_eq!(acct(&book, "Depot").kind, AccountKind::Investment);
    assert_eq!(adjustments(&book.report, K::KindToOther).len(), 1);
}

#[test]
fn income_account_in_security_blocks() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.security("NASDAQ", "ACME", "Acme", 100);
    f.account("Dividends", "INCOME", "NASDAQ:ACME");
    let (problems, _) = blocked(&f);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::IncomeExpenseInSecurity);
    assert!(
        matches!(&problems[0].item, ItemRef::Account { path: p } if *p == path(&["Dividends"]))
    );
}

#[test]
fn account_with_missing_parent_or_commodity_blocks() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    let a = f.account("Lost", "BANK", "EUR");
    f.acct(a).commodity = ("NASDAQ".into(), "NOPE".into());
    let (problems, _) = blocked(&f);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::MissingReference);
}

#[test]
fn legacy_account_types_map_to_modern_ones() {
    // Section 5.2: types GnuCash still reads but no longer creates.
    let mut f = GncFixture::new();
    f.currency("EUR");
    let table = [
        (
            "Checking",
            "CHECKING",
            AccountClass::Asset,
            AccountKind::Bank,
        ),
        ("Savings", "SAVINGS", AccountClass::Asset, AccountKind::Bank),
        (
            "Money market",
            "MONEYMRKT",
            AccountClass::Asset,
            AccountKind::Bank,
        ),
        (
            "Credit line",
            "CREDITLINE",
            AccountClass::Liability,
            AccountKind::CreditCard,
        ),
    ];
    for (name, ty, _, _) in table {
        f.account(name, ty, "EUR");
    }
    let book = ready(&f);
    for (name, _, class, kind) in table {
        let a = acct(&book, name);
        assert_eq!((a.class, a.kind), (class, kind), "{name}");
    }
}

#[test]
fn unknown_account_type_blocks_as_damaged() {
    let mut f = GncFixture::new();
    f.currency("EUR");
    f.account("Odd", "WALLET", "EUR");
    let (problems, _) = blocked(&f);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::MissingReference);
}
