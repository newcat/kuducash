use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_domain::book::{BookName, FiscalYearStart};

#[test]
fn settings_and_book_name_changes_are_recorded_and_undoable() {
    let f = Fixture::new();
    let mut s = f.book().read(|r| r.settings()).unwrap();
    let before = s.clone();
    s.fiscal_year_start = FiscalYearStart::parse("04-01").unwrap();
    f.session
        .update_settings(Origin::Desktop, s.clone())
        .unwrap();
    assert_eq!(f.book().read(|r| r.settings()).unwrap(), s);
    f.session
        .rename_book(Origin::Desktop, BookName::parse("Household").unwrap())
        .unwrap();
    assert_eq!(
        f.book().read(|r| r.meta()).unwrap().name.as_str(),
        "Household"
    );
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(f.book().read(|r| r.meta()).unwrap().name.as_str(), "Test");
    f.session.undo(Origin::Desktop).unwrap();
    assert_eq!(f.book().read(|r| r.settings()).unwrap(), before);
}

#[test]
fn a_security_cannot_be_the_default_currency() {
    let f = Fixture::new();
    let mut s = f.book().read(|r| r.settings()).unwrap();
    s.default_currency = f.acme;
    let err = f.session.update_settings(Origin::Desktop, s).unwrap_err();
    assert_eq!(err.code(), "book.default_currency_not_a_currency");
}
