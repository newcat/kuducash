use crate::common;

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use common::*;
use kuducash_app::history::{EntityRef, HistoryFilter, HistoryQuery};
use kuducash_app::session::BookSession;
use kuducash_app::{Origin, RandomIds, SystemClock};
use kuducash_domain::ids::{AccountId, TransactionId};
use kuducash_storage_sqlite::{Book, DumpScope, OpenOutcome, open_book};
use rust_decimal_macros::dec;
use uuid::Uuid;

fn open(path: &Path) -> Book {
    match open_book(path, None).unwrap() {
        OpenOutcome::Opened(b) => b,
        _ => panic!("expected Opened"),
    }
}

fn payment(book: &Book) -> kuducash_app::session::TransactionDraft {
    let eur = book.read(|r| r.commodities()).unwrap()[0].id();
    let acct = |n| AccountId::from_uuid(Uuid::from_u128(n));
    draft(
        eur,
        d(2026, 3, 1),
        "Crash test",
        &[
            (acct(2), dec!(1.00), dec!(1.00)),
            (acct(1), dec!(-1.00), dec!(-1.00)),
        ],
    )
}

/// A helper process: with KUDUCASH_CRASH_MODE set, it opens KUDUCASH_CRASH_BOOK and creates
/// transactions until it is killed. Otherwise it returns at once.
#[test]
fn crash_helper() {
    let (Ok(mode), Ok(path)) = (
        std::env::var("KUDUCASH_CRASH_MODE"),
        std::env::var("KUDUCASH_CRASH_BOOK"),
    ) else {
        return;
    };
    let book = open(Path::new(&path));
    let session = BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));
    let draft = payment(session.store());
    if mode == "once" {
        let t = session
            .create_transaction(Origin::Desktop, draft)
            .unwrap()
            .value;
        println!("KUDUCASH_CRASH_COMMITTED {}", t.id);
        std::io::stdout().flush().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(120));
    } else {
        println!("KUDUCASH_CRASH_READY");
        std::io::stdout().flush().unwrap();
        loop {
            session
                .create_transaction(Origin::Desktop, draft.clone())
                .unwrap();
        }
    }
}

struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts the helper and returns it with the rest of its marker line.
fn spawn(mode: &str, path: &Path, marker: &str) -> (Helper, String) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "crash::crash_helper",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("KUDUCASH_CRASH_MODE", mode)
        .env("KUDUCASH_CRASH_BOOK", path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let helper = Helper(child);
    for line in BufReader::new(stdout).lines() {
        let line = line.unwrap();
        if let Some(at) = line.find(marker) {
            return (helper, line[at + marker.len()..].trim().to_owned());
        }
    }
    panic!("the helper ended before printing {marker}");
}

fn kill(mut helper: Helper) {
    helper.0.kill().unwrap();
    helper.0.wait().unwrap();
}

fn closed_fixture() -> (tempfile::TempDir, PathBuf) {
    let f = Fixture::new();
    let path = f.dir.path().join("Test.kuducash");
    let Fixture { dir, session, .. } = f;
    session.into_store().close().unwrap();
    (dir, path)
}

#[test]
fn dom_book_ac9_a_committed_transaction_survives_a_kill() {
    let (_dir, path) = closed_fixture();
    let (helper, id) = spawn("once", &path, "KUDUCASH_CRASH_COMMITTED");
    kill(helper);
    let book = open(&path);
    let id = TransactionId::parse(&id).unwrap();
    assert!(book.read(|r| r.transaction(id)).unwrap().is_some());
}

#[test]
fn dom_history_ac14_a_kill_mid_command_keeps_changes_and_entries_together() {
    let (_dir, path) = closed_fixture();
    for round in 0..5_u64 {
        let (helper, _) = spawn("loop", &path, "KUDUCASH_CRASH_READY");
        std::thread::sleep(std::time::Duration::from_millis(20 + (round * 37) % 100));
        kill(helper);
        let book = open(&path);
        let txns: Vec<TransactionId> = book
            .logical_dump_for_tests(DumpScope::Data)
            .unwrap()
            .lines()
            .filter_map(|l| l.strip_prefix("txn|"))
            .map(|rest| TransactionId::parse(rest.split('|').next().unwrap()).unwrap())
            .collect();
        assert!(
            !txns.is_empty(),
            "round {round}: nothing was committed before the kill"
        );
        let session = BookSession::new(book, Arc::new(SystemClock), Arc::new(RandomIds));
        let mut creates = 0;
        let mut before_seq = None;
        loop {
            let page = session
                .history(&HistoryQuery {
                    before_seq,
                    limit: 500,
                    filter: HistoryFilter {
                        command: Some("create_transaction".into()),
                        ..HistoryFilter::default()
                    },
                })
                .unwrap();
            let Some(last) = page.last() else { break };
            before_seq = Some(last.seq);
            creates += page.len();
        }
        // Every transaction has exactly its creation entry, and every creation entry its
        // transaction: no change without its entry, no entry without its change.
        assert_eq!(txns.len(), creates, "round {round}");
        for id in &txns {
            let entries = session
                .history_for(&EntityRef::Transaction(*id), None, 500)
                .unwrap();
            assert_eq!(entries.len(), 1, "round {round}");
        }
        session.into_store().close().unwrap();
    }
}
