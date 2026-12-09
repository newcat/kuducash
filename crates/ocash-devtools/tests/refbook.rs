use std::sync::Arc;
use std::time::Instant;

use ocash_app::history::{EntityRef, HistoryFilter, HistoryQuery};
use ocash_app::ports::BookStore;
use ocash_app::queries::sidebar::SignMode;
use ocash_app::session::BookSession;
use ocash_app::{RandomIds, SystemClock};
use ocash_devtools::refbook::{
    DEFAULT_SEED, Profile, cached_reference_book, generate, matches, measure,
};
use ocash_storage_sqlite::{DumpScope, Encryption, OpenOutcome, open_book};

fn dump(path: &std::path::Path) -> String {
    let OpenOutcome::Opened(book) = open_book(path, None).unwrap() else {
        panic!("expected Opened");
    };
    let text = book.logical_dump_for_tests(DumpScope::All).unwrap();
    book.close().unwrap();
    text
}

#[test]
fn the_small_profile_is_deterministic() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.ocash"), dir.path().join("b.ocash"));
    generate(&a, &Profile::small(), 7, Encryption::None).unwrap();
    generate(&b, &Profile::small(), 7, Encryption::None).unwrap();
    let (da, db) = (dump(&a), dump(&b));
    assert!(da.lines().count() > 5_000);
    assert!(da == db, "two generations with the same seed differ");
    let c = dir.path().join("c.ocash");
    generate(&c, &Profile::small(), 8, Encryption::None).unwrap();
    assert!(dump(&c) != da, "another seed gives the same book");
}

#[test]
fn the_small_profile_matches_its_counts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("small.ocash");
    generate(&path, &Profile::small(), 7, Encryption::None).unwrap();
    let counts = measure(&path).unwrap();
    assert_eq!(
        matches(&counts, &Profile::small()),
        Vec::<String>::new(),
        "{counts:?}"
    );
}

#[test]
#[ignore = "run by just perf"]
fn nfr_performance_ac1_the_reference_book_is_deterministic_and_matches_the_profile() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.ocash"), dir.path().join("b.ocash"));
    let started = std::time::Instant::now();
    generate(&a, &Profile::reference(), DEFAULT_SEED, Encryption::None).unwrap();
    println!(
        "reference book generated in {:.1} s",
        started.elapsed().as_secs_f64()
    );
    generate(&b, &Profile::reference(), DEFAULT_SEED, Encryption::None).unwrap();
    assert!(
        dump(&a) == dump(&b),
        "two generations with the default seed differ"
    );
    let counts = measure(&a).unwrap();
    println!("{counts:?}");
    assert_eq!(
        matches(&counts, &Profile::reference()),
        Vec::<String>::new()
    );
}

/// FEAT-HISTORY-AC19 on the reference book. The 1 s targets are printed, not asserted:
/// NFR-PERFORMANCE §4 keeps the timed tests to its five hot paths.
#[test]
#[ignore = "run by just perf"]
fn feat_history_ac19_history_pages_on_the_reference_book() {
    let source = cached_reference_book(DEFAULT_SEED).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reference.ocash");
    std::fs::copy(source, &path).unwrap();
    let OpenOutcome::Opened(book) = open_book(&path, None).unwrap() else {
        panic!("expected Opened");
    };
    let s = BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));
    let page = |filter: HistoryFilter| HistoryQuery {
        before_seq: None,
        limit: 100,
        filter,
    };

    let started = Instant::now();
    let first = s.history(&page(HistoryFilter::default())).unwrap();
    println!(
        "FEAT-HISTORY-AC19: first book-wide page in {:.0} ms (target 1000 ms)",
        started.elapsed().as_secs_f64() * 1000.0
    );
    assert!(!first.is_empty() && first.len() <= 500);

    let busiest = BookStore::read(s.store(), |r| {
        let mut best = (0, None);
        for a in r.accounts()? {
            let n = r.register_len(&[a.id])?;
            if n > best.0 {
                best = (n, Some(a.id));
            }
        }
        Ok(best.1.unwrap())
    })
    .unwrap();
    let started = Instant::now();
    let filtered = s
        .history(&page(HistoryFilter {
            account: Some(busiest),
            ..HistoryFilter::default()
        }))
        .unwrap();
    println!(
        "FEAT-HISTORY-AC19: first page filtered by the busiest account in {:.0} ms (target 1000 ms)",
        started.elapsed().as_secs_f64() * 1000.0
    );
    assert!(!filtered.is_empty() && filtered.len() <= 500);

    // The history of the transaction changed last in that account.
    let changes = s
        .history_entry_changes(filtered[0].seq, 0, 100, SignMode::Plain)
        .unwrap();
    assert!(changes.changes.len() <= 100);
    let transaction = changes
        .changes
        .iter()
        .find_map(|c| match c.change.entity {
            EntityRef::Transaction(id) => Some(EntityRef::Transaction(id)),
            _ => None,
        })
        .expect("the newest entry of the busiest account changed a transaction");
    let started = Instant::now();
    let item = s
        .history_item(&transaction, None, 500, SignMode::Plain)
        .unwrap();
    println!(
        "FEAT-HISTORY-AC19: a transaction history of {} entries in {:.0} ms (target 1000 ms)",
        item.entries.len(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    assert!(item.entries.len() <= 500);
}
