//! The hot-path tests P1–P4 of NFR-PERFORMANCE 4, at API level, against the reference
//! book. Run by `just perf`, never by `just check`. A test fails above twice its budget.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jiff::civil::{Date, date};
use kuducash_app::ports::BookStore;
use kuducash_app::queries::register::{
    RegisterFilter, RegisterOrder, RegisterPage, RegisterQuery, RegisterScope,
};
use kuducash_app::queries::sidebar::{CategoryPeriod, SignMode};
use kuducash_app::session::{BookSession, SplitDraft, TransactionDraft};
use kuducash_app::{Origin, RandomIds, SystemClock};
use kuducash_devtools::refbook::{DEFAULT_SEED, cached_reference_book};
use kuducash_domain::account::own_balance;
use kuducash_domain::ids::AccountId;
use kuducash_domain::transaction::ReconcileState;
use kuducash_storage_sqlite::{Book, OpenOutcome, open_book};
use rust_decimal::Decimal;

/// The last day of the generated span.
fn today() -> Date {
    date(2025, 12, 31)
}

/// A private copy of the cached reference book.
fn copy() -> (tempfile::TempDir, PathBuf) {
    let source = cached_reference_book(DEFAULT_SEED).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reference.kuducash");
    std::fs::copy(source, &path).unwrap();
    (dir, path)
}

fn open(path: &std::path::Path) -> BookSession<Book> {
    let OpenOutcome::Opened(book) = open_book(path, None).unwrap() else {
        panic!("expected Opened");
    };
    BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds))
}

fn largest(s: &BookSession<Book>) -> AccountId {
    BookStore::read(s.store(), |r| {
        let mut best = (0, None);
        for a in r.accounts()? {
            let n = r.register_len(&[a.id])?;
            if n > best.0 {
                best = (n, Some(a.id));
            }
        }
        Ok(best.1.unwrap())
    })
    .unwrap()
}

fn timed<T>(name: &str, budget_ms: u64, f: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let value = f();
    let took = started.elapsed();
    println!("{name}: {} ms (budget {budget_ms} ms)", took.as_millis());
    assert!(
        took <= Duration::from_millis(2 * budget_ms),
        "{name} took {} ms, more than twice its budget of {budget_ms} ms",
        took.as_millis()
    );
    value
}

/// Running balances step by the row amounts (newest first).
fn assert_consistent(page: &RegisterPage) {
    for pair in page.rows.windows(2) {
        let (a, b) = (pair[0].balance.unwrap(), pair[1].balance.unwrap());
        assert_eq!(a - pair[0].amounts[0].amount(), b);
    }
}

#[test]
#[ignore = "run by just perf"]
fn p1_largest_register_opens_and_jumps_15_years_back() {
    let (_dir, path) = copy();
    let s = open(&path);
    let account = largest(&s);
    // Raw signs, so the balances compare with the naive debit-positive sums below.
    let q = RegisterQuery {
        scope: RegisterScope {
            account,
            include_subaccounts: false,
        },
        order: RegisterOrder::NewestFirst,
        sign: SignMode::Expert,
        filter: None,
    };
    let newest = timed("P1 open largest register", 1000, || {
        s.register_page(&q, 0, 100).unwrap()
    });
    let back = date(2010, 12, 31);
    let earlier = timed("P1 go to date 15 years back", 1000, || {
        let position = s.register_go_to_date(&q, back).unwrap();
        s.register_page(&q, position, 100).unwrap()
    });
    assert!(newest.total >= 39_000);
    assert_consistent(&newest);
    assert_consistent(&earlier);
    assert!(earlier.rows[0].transaction.post_date <= back);
    let splits = s
        .store()
        .read(|r| r.account_split_amounts(account))
        .unwrap();
    let naive = own_balance(splits.clone(), date(9999, 12, 31)).unwrap();
    assert_eq!(newest.rows[0].balance, Some(naive));
    let naive_back = own_balance(splits, earlier.rows[0].transaction.post_date).unwrap();
    assert_eq!(earlier.rows[0].balance, Some(naive_back));
}

/// NFR-PERFORMANCE "first search results ≤ 1 s", for the register's filter (FEAT-REGISTER
/// 7): what the UI asks for after one debounced keystroke in the largest register — the
/// first page and the Upcoming divider's position — with a text filter that matches.
#[test]
#[ignore = "run by just perf"]
fn p1_filtered_largest_register_first_results() {
    let (_dir, path) = copy();
    let s = open(&path);
    let account = largest(&s);
    let unfiltered = RegisterQuery {
        scope: RegisterScope {
            account,
            include_subaccounts: false,
        },
        order: RegisterOrder::NewestFirst,
        sign: SignMode::Expert,
        filter: None,
    };
    let first = s.register_page(&unfiltered, 0, 1).unwrap();
    let word: String = first.rows[0]
        .transaction
        .description
        .chars()
        .take(4)
        .collect();
    let q = RegisterQuery {
        filter: Some(RegisterFilter {
            from: None,
            to: None,
            terms: vec![kuducash_domain::search::SearchTerm::word(&word)],
            status: None,
        }),
        ..unfiltered
    };
    let page = timed(
        "P1 filtered largest register, first page and divider",
        1000,
        || {
            let page = s.register_page(&q, 0, 200).unwrap();
            s.register_go_to_date(&q, today()).unwrap();
            page
        },
    );
    assert!(page.matched >= 1);
}

#[test]
#[ignore = "run by just perf"]
fn p2_saving_a_two_split_transaction_in_the_largest_account() {
    let (_dir, path) = copy();
    let s = open(&path);
    let account = largest(&s);
    let eur = s.store().read(|r| r.settings()).unwrap().default_currency;
    let other = s
        .store()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.name.as_str() == "Category 01.1")
        .unwrap()
        .id;
    let split = |account, v: Decimal| SplitDraft {
        id: None,
        account,
        value: v,
        amount: v,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
    };
    let draft = TransactionDraft {
        currency: eur,
        post_date: today(),
        number: None,
        description: "Hot path".into(),
        notes: None,
        splits: vec![
            split(other, Decimal::new(4250, 2)),
            split(account, Decimal::new(-4250, 2)),
        ],
    };
    timed("P2 save a transaction", 300, || {
        s.create_transaction(Origin::Desktop, draft).unwrap()
    });
}

#[test]
#[ignore = "run by just perf"]
fn p3_all_sidebar_balances() {
    let (_dir, path) = copy();
    let s = open(&path);
    let b = timed("P3 sidebar balances", 1000, || {
        s.sidebar_balances(today(), CategoryPeriod::ThisMonth, SignMode::Plain)
            .unwrap()
    });
    assert_eq!(b.rows.len(), 300);
}

#[test]
#[ignore = "run by just perf"]
fn p4_opening_the_reference_book() {
    let (_dir, path) = copy();
    let accounts = timed("P4 open the book", 2000, || {
        let s = open(&path);
        BookStore::read(s.store(), |r| r.accounts()).unwrap().len()
    });
    assert_eq!(accounts, 300);
}

// FEAT-OVERVIEW AC13: Needs attention and Recently added on the reference book.
#[test]
#[ignore = "run by just perf"]
fn feat_overview_ac13_attention_and_recent() {
    let (_dir, path) = copy();
    let s = open(&path);
    let (attention, recent) = timed("overview attention + recent", 1000, || {
        let attention = s.overview_attention(today()).unwrap();
        let recent = s.recent_transactions(today(), 10).unwrap();
        (attention, recent)
    });
    assert_eq!(recent.len(), 10);
    assert!(attention.coming_up.len() <= 3);
}

// FEAT-SEARCH 6.5 and AC15: search over the whole book, whatever the criteria. The words
// come from the generator's descriptions ("Shopping 12", "Payment 7", ...).
mod search {
    use super::*;
    use kuducash_app::queries::search::{SearchCriteria, SearchSort, SearchSortKey};
    use kuducash_domain::search::SearchTerm;

    /// The page size of the UI's first request; no response holds more than 500 rows.
    const PAGE: u32 = 100;

    fn criteria(terms: Vec<SearchTerm>, key: SearchSortKey) -> SearchCriteria {
        SearchCriteria {
            terms,
            close_matches: false,
            from: None,
            to: None,
            account: None,
            amount_from: None,
            amount_to: None,
            status: None,
            sort: SearchSort {
                key,
                descending: key == SearchSortKey::Date,
            },
            language: "en".into(),
            sign: SignMode::Plain,
        }
    }

    fn first_page(name: &str, budget_ms: u64, c: &SearchCriteria, limit: u32) {
        let (_dir, path) = copy();
        let s = open(&path);
        let page = timed(name, budget_ms, || {
            s.search_page(c, today(), 0, limit).unwrap()
        });
        assert!(page.total > 0, "{name}: the search matched nothing");
        assert!(!page.rows.is_empty() && page.rows.len() <= 500);
        println!("{name}: {} results", page.total);
    }

    #[test]
    #[ignore = "run by just perf"]
    fn feat_search_ac15_one_word_search() {
        let c = criteria(vec![SearchTerm::word("shopping")], SearchSortKey::Date);
        first_page("AC15 one word", 1000, &c, PAGE);
    }

    #[test]
    #[ignore = "run by just perf"]
    fn feat_search_ac15_search_with_an_amount() {
        let (_dir, path) = copy();
        let s = open(&path);
        // An amount the book holds: that of the newest "shopping" result.
        let probe = criteria(vec![SearchTerm::word("shopping")], SearchSortKey::Date);
        let amount = s.search_page(&probe, today(), 0, 1).unwrap().rows[0]
            .amount
            .amount();
        let c = criteria(
            vec![
                SearchTerm::word("shopping"),
                SearchTerm::amount_word(&amount.to_string(), amount),
            ],
            SearchSortKey::Date,
        );
        let page = timed("AC15 word and amount", 1000, || {
            s.search_page(&c, today(), 0, PAGE).unwrap()
        });
        assert!(page.total > 0 && page.rows.len() <= 500);
        println!("AC15 word and amount: {} results", page.total);
    }

    #[test]
    #[ignore = "run by just perf"]
    fn feat_search_ac15_sort_by_description() {
        let c = criteria(vec![], SearchSortKey::Description);
        first_page("AC15 sort by description", 1000, &c, PAGE);
    }

    #[test]
    #[ignore = "run by just perf"]
    fn feat_search_ac15_one_letter_search() {
        let c = criteria(vec![SearchTerm::word("e")], SearchSortKey::Date);
        first_page("AC15 one letter", 1000, &c, PAGE);
    }

    #[test]
    #[ignore = "run by just perf"]
    fn feat_search_ac15_total() {
        let (_dir, path) = copy();
        let s = open(&path);
        let mut c = criteria(vec![], SearchSortKey::Date);
        // This year: from 1 January to today.
        c.from = Some(date(today().year(), 1, 1));
        c.to = Some(today());
        timed("AC15 total, this year", 2000, || {
            s.search_total(&c, today()).unwrap()
        });
    }

    #[test]
    #[ignore = "run by just perf"]
    fn feat_search_p5_palette_query() {
        let c = criteria(vec![SearchTerm::word("payment")], SearchSortKey::Date);
        first_page("P5 palette query", 1000, &c, 5);
    }
}
