use ocash_devtools::refbook::{DEFAULT_SEED, Profile, generate, matches, measure};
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
