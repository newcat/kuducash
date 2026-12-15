use std::sync::Arc;
use std::time::Instant;

use kuducash_app::history::{EntityRef, HistoryFilter, HistoryQuery};
use kuducash_app::ports::BookStore;
use kuducash_app::queries::sidebar::SignMode;
use kuducash_app::session::BookSession;
use kuducash_app::{RandomIds, SystemClock};
use kuducash_devtools::refbook::{
    DEFAULT_SEED, Profile, cached_reference_book, generate, matches, measure,
};
use kuducash_storage_sqlite::{DumpScope, Encryption, OpenOutcome, open_book};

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
    let (a, b) = (dir.path().join("a.kuducash"), dir.path().join("b.kuducash"));
    generate(&a, &Profile::small(), 7, Encryption::None).unwrap();
    generate(&b, &Profile::small(), 7, Encryption::None).unwrap();
    let (da, db) = (dump(&a), dump(&b));
    assert!(da.lines().count() > 5_000);
    assert!(da == db, "two generations with the same seed differ");
    let c = dir.path().join("c.kuducash");
    generate(&c, &Profile::small(), 8, Encryption::None).unwrap();
    assert!(dump(&c) != da, "another seed gives the same book");
}

#[test]
fn the_small_profile_matches_its_counts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("small.kuducash");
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
    let (a, b) = (dir.path().join("a.kuducash"), dir.path().join("b.kuducash"));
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
    let path = dir.path().join("reference.kuducash");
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

/// FEAT-RECONCILE-AC15 on the reference book: 5,000 unreconciled transactions in its busiest
/// bank account, with a pending statement. The targets (first rows within 1 s, the summary
/// after a tick within 300 ms) are printed, not asserted (NFR-PERFORMANCE §4).
#[test]
#[ignore = "run by just perf"]
fn feat_reconcile_ac15_reconcile_list_on_the_reference_book() {
    use kuducash_app::Origin;
    use kuducash_app::reconcile::{ReconcileQuery, StatementInput, reconcilable};
    use kuducash_app::session::{SplitDraft, TransactionDraft};
    use kuducash_domain::account::AccountClass;
    use kuducash_domain::transaction::ReconcileState;
    use rust_decimal::Decimal;

    let source = cached_reference_book(DEFAULT_SEED).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reference.kuducash");
    std::fs::copy(source, &path).unwrap();
    let OpenOutcome::Opened(book) = open_book(&path, None).unwrap() else {
        panic!("expected Opened");
    };
    let s = BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));

    // The busiest reconcilable account, and a category in its currency.
    let (account, currency, category) = BookStore::read(s.store(), |r| {
        let commodities = r.commodities()?;
        let accounts = r.accounts()?;
        let mut best = (0, None);
        for a in &accounts {
            let Some(c) = commodities.iter().find(|c| c.id() == a.commodity) else {
                continue;
            };
            if !reconcilable(a, c) {
                continue;
            }
            let n = r.register_len(&[a.id])?;
            if n > best.0 {
                best = (n, Some(a.clone()));
            }
        }
        let a = best.1.unwrap();
        let category = accounts
            .iter()
            .find(|c| {
                c.class == AccountClass::Expense && !c.placeholder && c.commodity == a.commodity
            })
            .map(|c| c.id)
            .unwrap();
        Ok((a.id, a.commodity, category))
    })
    .unwrap();

    let split = |account, value: Decimal| SplitDraft {
        id: None,
        account,
        value,
        amount: value,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
    };
    let drafts = (0..5_000)
        .map(|i| TransactionDraft {
            currency,
            post_date: jiff::civil::date(2026, 11, 1 + (i % 28) as i8),
            number: None,
            description: format!("Statement line {i}"),
            notes: None,
            splits: vec![
                split(account, Decimal::new(-(i64::from(i) + 1), 2)),
                split(category, Decimal::new(i64::from(i) + 1, 2)),
            ],
        })
        .collect();
    s.create_transactions(Origin::Desktop, drafts).unwrap();
    s.start_reconciliation(
        Origin::Desktop,
        account,
        StatementInput {
            date: jiff::civil::date(2026, 11, 30),
            balance: Decimal::ZERO,
            sign: SignMode::Plain,
        },
    )
    .unwrap();
    let query = ReconcileQuery {
        account,
        sign: SignMode::Plain,
        include_later: false,
        terms: Vec::new(),
    };

    let started = Instant::now();
    let page = s.reconcile_page(&query, 0, 500).unwrap();
    println!(
        "FEAT-RECONCILE-AC15: first page of {} rows (of {}) in {:.0} ms (target 1000 ms)",
        page.rows.len(),
        page.matched,
        started.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(page.rows.len(), 500);
    assert!(page.matched >= 5_000);

    let started = Instant::now();
    s.reconcile_summary(account, false).unwrap();
    println!(
        "FEAT-RECONCILE-AC15: summary in {:.0} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );

    let first = page.rows[0].entry.transaction.id;
    let started = Instant::now();
    s.set_cleared(Origin::Desktop, account, &[first], true)
        .unwrap();
    let summary = s.reconcile_summary(account, false).unwrap();
    println!(
        "FEAT-RECONCILE-AC15: a tick and the summary after it in {:.0} ms (target 300 ms)",
        started.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(summary.balanced, summary.difference.is_zero());
}

#[test]
#[ignore = "run by just perf"]
fn feat_prices_ac13_reference_book() {
    use kuducash_app::Origin;
    use kuducash_app::queries::prices::{PriceListQuery, PriceUpdateQuery};
    use kuducash_app::session::PriceDraft;
    use kuducash_domain::price::PriceSource;
    use rust_decimal::Decimal;

    let source = cached_reference_book(DEFAULT_SEED).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reference.kuducash");
    std::fs::copy(source, &path).unwrap();
    let OpenOutcome::Opened(book) = open_book(&path, None).unwrap() else {
        panic!("expected Opened");
    };
    let s = BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));

    // Update prices on the reference book opens within a second.
    let today = jiff::civil::date(2026, 12, 9);
    let started = Instant::now();
    let page = s
        .price_update_page(
            &PriceUpdateQuery {
                date: today,
                show_all: true,
            },
            0,
            100,
        )
        .unwrap();
    let update_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "FEAT-PRICES-AC13: first {} Update prices rows (of {}) in {update_ms:.0} ms (target 1000 ms)",
        page.rows.len(),
        page.total
    );
    assert!(update_ms < 1000.0);

    // A currency with 7,300 daily prices: its list shows its first rows within a second.
    let (commodity, currency) = BookStore::read(s.store(), |r| {
        let default = r.settings()?.default_currency;
        let all = r.commodities()?;
        let other = all
            .iter()
            .find(|c| c.is_currency() && c.id() != default)
            .expect("the reference book has a foreign currency")
            .id();
        Ok((other, default))
    })
    .unwrap();
    for i in 0..7_300_i64 {
        let day = jiff::civil::date(2006, 1, 1)
            .checked_add(jiff::Span::new().days(i))
            .unwrap();
        s.set_price(
            Origin::System,
            PriceDraft {
                commodity,
                currency,
                date: day,
                value: Decimal::new(100 + i % 50, 2),
                source: PriceSource::Import,
            },
            None,
        )
        .unwrap();
    }
    let query = PriceListQuery {
        commodity,
        user_only: false,
    };
    let started = Instant::now();
    let list = s.price_list(&query, 0, 100).unwrap();
    let list_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "FEAT-PRICES-AC13: first {} of {} prices in {list_ms:.0} ms (target 1000 ms)",
        list.rows.len(),
        list.total
    );
    assert!(list.total >= 7_300);
    assert_eq!(list.rows.len(), 100);
    assert!(list_ms < 1000.0);
    assert!(s.price_list(&query, 0, 501).is_err());
}
