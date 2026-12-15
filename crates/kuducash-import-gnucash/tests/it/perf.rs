//! The performance check of FEAT-IMPORT-GNUCASH (UX notes, Loading): checking and
//! importing a GnuCash book the size of the NFR-PERFORMANCE reference book (20 years,
//! 100,000 transactions, about 230,000 splits, 300 accounts, 15 securities, 4 currencies,
//! 10,000 prices). The guide is under a minute to check and a few minutes to import.
//! Times are logged, not asserted (NFR-PERFORMANCE 4.1). Run with `just perf`.

use crate::support;

use std::sync::Arc;
use std::time::Instant;

use jiff::civil::date;
use kuducash_app::import::{CheckOutcome, ForeignBookReader, ImportJob, PendingImports};
use kuducash_app::library::Library;
use kuducash_app::secret::{NewEncryption, Passphrase};
use kuducash_app::{Origin, RandomIds, SystemClock};
use kuducash_domain::book::BookName;
use kuducash_import_gnucash::GnucashReader;
use kuducash_storage_sqlite::SqliteBookFiles;
use support::*;

/// A deterministic book of the reference size, written by the test builder.
fn reference_sized() -> GncFixture {
    let mut f = GncFixture::new();
    f.currency("EUR")
        .currency("USD")
        .currency("GBP")
        .currency("CHF");
    let securities: Vec<String> = (0..15).map(|i| format!("SEC{i:02}")).collect();
    for s in &securities {
        f.security("NASDAQ", s, s, 10_000);
    }
    let depots: Vec<_> = securities
        .iter()
        .map(|s| f.account(&format!("Depot {s}"), "STOCK", &format!("NASDAQ:{s}")))
        .collect();
    let banks: Vec<_> = (0..45)
        .map(|i| f.account(&format!("Bank {i:02}"), "BANK", "EUR"))
        .collect();
    let categories: Vec<_> = (0..240)
        .map(|i| f.account(&format!("Category {i:03}"), "EXPENSE", "EUR"))
        .collect();

    let first = date(2006, 1, 1);
    let span = i64::from((date(2025, 12, 31) - first).get_days());
    let n: i64 = 100_000;
    for i in 0..n {
        let day = first + jiff::Span::new().days(i * span / (n - 1));
        let k = usize::try_from(i).unwrap();
        // Most transactions in the largest account, as in the reference book.
        let bank = if k % 5 < 2 { banks[0] } else { banks[k % 45] };
        let t = match k % 10 {
            // A purchase of shares: 2 splits.
            0 => {
                let depot = depots[k % 15];
                f.txn(
                    &day.to_string(),
                    "Buy",
                    "EUR",
                    &[
                        (depot, "100000/100", "50000/10000"),
                        (bank, "-100000/100", "-100000/100"),
                    ],
                )
            }
            // Split over three: 3 splits.
            1..=3 => f.txn(
                &day.to_string(),
                "Shop",
                "EUR",
                &[
                    (bank, "-5000/100", "-5000/100"),
                    (categories[k % 240], "3000/100", "3000/100"),
                    (categories[(k + 1) % 240], "2000/100", "2000/100"),
                ],
            ),
            _ => f.txn(
                &day.to_string(),
                "Payment",
                "EUR",
                &[
                    (bank, "-1250/100", "-1250/100"),
                    (categories[k % 240], "1250/100", "1250/100"),
                ],
            ),
        };
        f.tx(t).splits[0].memo = format!("Memo {k}");
    }
    for i in 0..10_000_usize {
        let day = first + jiff::Span::new().days(i64::try_from(i / 18).unwrap());
        let commodity = match i % 18 {
            15 => "USD".to_owned(),
            16 => "GBP".to_owned(),
            17 => "CHF".to_owned(),
            s => format!("NASDAQ:{}", securities[s]),
        };
        f.price(&commodity, "EUR", &day.to_string(), "12345/100");
    }
    f
}

#[test]
#[ignore = "performance check, run by `just perf`"]
fn import_reference_sized_book() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Reference.gnucash");
    let started = Instant::now();
    reference_sized().write_xml(&path, true);
    let size = std::fs::metadata(&path).unwrap().len();
    println!(
        "built {} KiB of compressed GnuCash XML in {:.1?}",
        size / 1024,
        started.elapsed()
    );

    let started = Instant::now();
    let outcome = GnucashReader
        .check(&path, "Reference.gnucash", &env(), &ImportJob::new())
        .unwrap();
    let checked = started.elapsed();
    let CheckOutcome::Ready(book) = outcome else {
        panic!("expected ready");
    };
    let c = book.report.counts;
    assert_eq!(c.transactions, 100_000);
    println!(
        "check: {checked:.1?} ({} accounts and categories)",
        c.accounts + c.categories
    );

    let books = dir.path().join("books");
    std::fs::create_dir(&books).unwrap();
    let library = Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds));
    let started = Instant::now();
    let done = library
        .import_book(
            &books,
            BookName::parse("Reference").unwrap(),
            "EUR",
            NewEncryption::Passphrase(Passphrase::new("correct horse battery").unwrap()),
            Origin::Import("gnucash".into()),
            *book,
            &ImportJob::new(),
            &PendingImports::new(dir.path().join("pending")),
        )
        .unwrap();
    println!(
        "import (encrypted, with balance proof of {} accounts): {:.1?}",
        done.report.balances_checked.unwrap_or(0),
        started.elapsed()
    );
}
