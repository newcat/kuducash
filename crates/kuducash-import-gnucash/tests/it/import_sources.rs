//! The import-source registry (FEAT-IMPORT-GNUCASH 2.6, 11.4; ADR 0012 decision 2).

use crate::support;

use std::path::PathBuf;
use std::sync::Arc;

use kuducash_app::import::{ImportItem, ImportSources, ItemList};
use support::*;

fn sources() -> ImportSources {
    ImportSources::new(Arc::new(kuducash_import_gnucash::GnucashReader))
}

fn balanced() -> GncFixture {
    let mut f = GncFixture::new();
    f.currency("EUR");
    let checking = f.account("Checking", "BANK", "EUR");
    let groceries = f.account("Groceries", "EXPENSE", "EUR");
    f.txn(
        "2020-01-01",
        "Shop",
        "EUR",
        &[
            (checking, "-1000/100", "-1000/100"),
            (groceries, "1000/100", "1000/100"),
        ],
    );
    f
}

fn written(f: &GncFixture, dir: &tempfile::TempDir) -> PathBuf {
    let path = dir.path().join("Household.gnucash");
    f.write_xml(&path, false);
    path
}

#[test]
fn feat_import_gnucash_ac29_file_changed_before_import() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = balanced();
    let path = written(&f, &dir);
    let s = sources();
    let (id, format) = s
        .add("w1", path.clone(), "Household.gnucash".into(), false)
        .unwrap();
    assert_eq!(format.as_str(), "gnucash_xml");
    assert!(s.check("w1", &id, &env()).unwrap().ready);

    let checking = f.find("Checking");
    f.txn(
        "2020-02-01",
        "Rent",
        "EUR",
        &[(checking, "-50/100", "-50/100")],
    );
    f.write_xml(&path, false);
    let Err(summary) = s.ready_for_import("w1", &id, &env()).unwrap() else {
        panic!("expected blocked")
    };
    assert!(!summary.ready);
    assert_eq!(summary.counts_by_kind, vec![("unbalanced".to_owned(), 1)]);
    let page = s.items("w1", &id, ItemList::Problems, 0, 10).unwrap();
    assert_eq!(page.total, 1);
}

#[test]
fn import_source_deleted_before_import_is_unreadable() {
    let dir = tempfile::tempdir().unwrap();
    let path = written(&balanced(), &dir);
    let s = sources();
    let (id, _) = s
        .add("w1", path.clone(), "Household.gnucash".into(), false)
        .unwrap();
    assert!(s.check("w1", &id, &env()).unwrap().ready);
    std::fs::remove_file(&path).unwrap();
    let err = s.ready_for_import("w1", &id, &env()).unwrap_err();
    assert_eq!(err.code(), "import.unreadable");
}

#[test]
fn import_items_pages_in_sort_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = GncFixture::new();
    f.currency("EUR");
    let checking = f.account("Checking", "BANK", "EUR");
    for i in 0..5000 {
        f.txn(
            &format!("20{:02}-{:02}-{:02}", 10 + i % 10, 1 + i % 12, 1 + i % 28),
            &format!("T{i}"),
            "EUR",
            &[(checking, "100/100", "100/100")],
        );
    }
    let (expected, _) = blocked(&f);
    let path = written(&f, &dir);
    let s = sources();
    let (id, _) = s
        .add("w1", path, "Household.gnucash".into(), false)
        .unwrap();
    let summary = s.check("w1", &id, &env()).unwrap();
    assert!(!summary.ready);
    assert_eq!(
        summary.counts_by_kind,
        vec![("unbalanced".to_owned(), 5000)]
    );
    let mut all = Vec::new();
    for page in 0..10 {
        let p = s
            .items("w1", &id, ItemList::Problems, page * 500, 500)
            .unwrap();
        assert_eq!(p.total, 5000);
        all.extend(p.items.into_iter().map(|i| match i {
            ImportItem::Problem(p) => p,
            ImportItem::Adjustment(_) => panic!("expected problems"),
        }));
    }
    assert_eq!(all, expected);
    assert!(
        s.items("w1", &id, ItemList::Problems, 5000, 500)
            .unwrap()
            .items
            .is_empty()
    );
}

#[test]
fn owned_source_file_removed_on_discard() {
    let dir = tempfile::tempdir().unwrap();
    let s = sources();
    let owned = written(&balanced(), &dir);
    let kept = dir.path().join("Kept.gnucash");
    balanced().write_xml(&kept, false);
    let (a, _) = s
        .add("w1", owned.clone(), "Household.gnucash".into(), true)
        .unwrap();
    let (b, _) = s
        .add("w1", kept.clone(), "Kept.gnucash".into(), false)
        .unwrap();
    s.discard("w1", &a);
    assert!(!owned.exists());
    assert_eq!(
        s.check("w1", &a, &env()).unwrap_err().code(),
        "import.source_gone"
    );
    s.discard_owner("w1");
    assert!(kept.exists());
    assert_eq!(
        s.check("w1", &b, &env()).unwrap_err().code(),
        "import.source_gone"
    );
}

#[test]
fn another_owner_cannot_use_a_source() {
    let dir = tempfile::tempdir().unwrap();
    let s = sources();
    let (id, _) = s
        .add(
            "w1",
            written(&balanced(), &dir),
            "Household.gnucash".into(),
            false,
        )
        .unwrap();
    assert_eq!(
        s.check("w2", &id, &env()).unwrap_err().code(),
        "import.source_gone"
    );
    s.discard("w2", &id);
    assert!(s.check("w1", &id, &env()).unwrap().ready);
}

#[test]
fn a_file_that_is_not_a_book_is_refused_and_an_owned_one_removed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.gnucash");
    std::fs::write(&path, "hello").unwrap();
    let s = sources();
    let err = s
        .add("w1", path.clone(), "notes.gnucash".into(), true)
        .unwrap_err();
    assert_eq!(err.code(), "import.not_a_gnucash_book");
    assert!(!path.exists());
}
