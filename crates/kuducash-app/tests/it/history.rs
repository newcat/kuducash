use crate::common;

use common::*;
use kuducash_app::history::{EntityRef, EntityState, HistoryFilter, HistoryKind, HistoryQuery};
use kuducash_app::session::TransactionDraft;
use kuducash_app::{AppError, Origin};
use kuducash_storage_sqlite::DumpScope;
use rust_decimal_macros::dec;

fn payment(f: &Fixture, description: &str) -> TransactionDraft {
    draft(
        f.eur,
        d(2026, 3, 1),
        description,
        &[
            (f.groceries, dec!(1.00), dec!(1.00)),
            (f.checking, dec!(-1.00), dec!(-1.00)),
        ],
    )
}

fn query(limit: u32) -> HistoryQuery {
    HistoryQuery {
        before_seq: None,
        limit,
        filter: HistoryFilter::default(),
    }
}

#[test]
fn dom_history_ac10_history_for_lists_create_two_edits_and_the_void() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(Origin::Desktop, payment(&f, "A"))
        .unwrap()
        .value;
    for name in ["B", "C"] {
        let mut edit = payment(&f, name);
        for (s, old) in edit.splits.iter_mut().zip(&t.splits) {
            s.id = Some(old.id);
        }
        f.session
            .update_transaction(Origin::Desktop, t.id, edit)
            .unwrap();
    }
    f.session
        .void_transaction(Origin::Desktop, t.id, "wrong")
        .unwrap();
    let entries = f
        .session
        .history_for(&EntityRef::Transaction(t.id), None, 500)
        .unwrap();
    let commands: Vec<&str> = entries.iter().map(|e| e.command.as_str()).collect();
    assert_eq!(
        commands,
        [
            "create_transaction",
            "update_transaction",
            "update_transaction",
            "void_transaction"
        ]
    );
    let states: Vec<_> = entries
        .iter()
        .map(|e| {
            e.changes
                .iter()
                .find(|c| c.entity == EntityRef::Transaction(t.id))
                .unwrap()
                .clone()
        })
        .collect();
    assert_eq!(states[0].before, None);
    for pair in states.windows(2) {
        assert_eq!(pair[1].before, pair[0].after);
    }
    match &states[3].after {
        Some(EntityState::Transaction(v)) => assert!(v.void.is_some()),
        other => panic!("expected a voided transaction, got {other:?}"),
    }
}

#[test]
fn dom_history_ac7_undo_skips_audit_entries() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(Origin::Desktop, payment(&f, "A"))
        .unwrap()
        .value;
    // A file-level operation (the passphrase change of M6 behaves the same way).
    f.session.check_book(Origin::Desktop).unwrap();
    f.session.undo(Origin::Desktop).unwrap();
    assert!(f.book().read(|r| r.transaction(t.id)).unwrap().is_none());
    let recent = f.session.history(&query(3)).unwrap();
    let kinds: Vec<_> = recent
        .iter()
        .map(|e| (e.kind, e.command.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            (HistoryKind::Undo, "undo"),
            (HistoryKind::Audit, "check_book"),
            (HistoryKind::Command, "create_transaction")
        ]
    );
}

#[test]
fn history_pages_and_filters() {
    let f = Fixture::new();
    f.clock.set("2026-03-02T08:00:00Z");
    for i in 0..7 {
        let origin = if i % 3 == 0 {
            Origin::Import("csv".into())
        } else {
            Origin::Desktop
        };
        f.session
            .create_transaction(origin, payment(&f, "x"))
            .unwrap();
    }
    f.clock.set("2026-03-03T08:00:00Z");
    f.session.check_book(Origin::Desktop).unwrap();
    let page = f.session.history(&query(3)).unwrap();
    assert_eq!(page.len(), 3);
    assert!(page[0].seq > page[1].seq && page[1].seq > page[2].seq);
    let next = f
        .session
        .history(&HistoryQuery {
            before_seq: Some(page[2].seq),
            ..query(500)
        })
        .unwrap();
    assert_eq!(next.len(), 9 - 3); // 7 commands, the check and the creation entry
    let imports = f
        .session
        .history(&HistoryQuery {
            filter: HistoryFilter {
                origin: Some(Origin::Import("csv".into())),
                ..HistoryFilter::default()
            },
            ..query(500)
        })
        .unwrap();
    assert_eq!(imports.len(), 3);
    let checks = f
        .session
        .history(&HistoryQuery {
            filter: HistoryFilter {
                command: Some("check_book".into()),
                ..HistoryFilter::default()
            },
            ..query(500)
        })
        .unwrap();
    assert_eq!(checks.len(), 1);
    let day = f
        .session
        .history(&HistoryQuery {
            filter: HistoryFilter {
                from: Some("2026-03-02T00:00:00Z".parse().unwrap()),
                to: Some("2026-03-03T00:00:00Z".parse().unwrap()),
                ..HistoryFilter::default()
            },
            ..query(500)
        })
        .unwrap();
    assert_eq!(day.len(), 7);
    let err = f.session.history(&query(501)).unwrap_err();
    assert_eq!(err.code(), "app.page_size");
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn dom_history_ac11_and_dom_data_model_ac14_compaction_removes_old_history_for_good() {
    let f = Fixture::new();
    let secret = "Zq7-unique-2025-description";
    f.clock.set("2025-06-01T08:00:00Z");
    let old = f
        .session
        .create_transaction(Origin::Desktop, payment(&f, secret))
        .unwrap()
        .value;
    f.session
        .delete_transaction(Origin::Desktop, old.id)
        .unwrap();
    f.clock.set("2026-02-01T08:00:00Z");
    f.session
        .create_transaction(Origin::Desktop, payment(&f, "Kept"))
        .unwrap();
    let before = f.book().logical_dump_for_tests(DumpScope::Data).unwrap();
    let c = f
        .session
        .compact_history(Origin::Desktop, d(2026, 1, 1), utc(d(2026, 1, 1)))
        .unwrap();
    // The fixture's creation entry (recorded 2026-03-01, before the clock was set back)
    // comes before the 2025 entries, so the removed prefix holds it too.
    assert_eq!(c.value.removed, 3);
    assert!(c.value.backup.exists());
    assert!(
        c.value
            .backup
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("-compaction.kuducash")
    );
    assert_eq!(
        f.book().logical_dump_for_tests(DumpScope::Data).unwrap(),
        before
    );
    let audit = f.entry(c.seq);
    assert_eq!(
        (audit.kind, audit.command.as_str()),
        (HistoryKind::Audit, "compact_history")
    );
    assert_eq!(audit.summary.params["before"], "2026-01-01");
    assert_eq!(
        f.session.undo(Origin::Desktop).unwrap().value.params["description"],
        "Kept"
    );
    assert!(matches!(
        f.session.undo(Origin::Desktop),
        Err(AppError::NothingToUndo)
    ));
    let path = f.dir.path().join("Test.kuducash");
    let wal = f.dir.path().join("Test.kuducash-wal");
    f.session.into_store().close().unwrap();
    assert!(!contains(&std::fs::read(&path).unwrap(), secret.as_bytes()));
    if wal.exists() {
        assert!(!contains(&std::fs::read(&wal).unwrap(), secret.as_bytes()));
    }
}

#[test]
fn compacting_everything_leaves_only_the_audit_entry() {
    let f = Fixture::new();
    f.session
        .create_transaction(Origin::Desktop, payment(&f, "A"))
        .unwrap();
    f.clock.set("2026-03-02T08:00:00Z");
    let c = f
        .session
        .compact_history(Origin::Desktop, d(2026, 3, 2), utc(d(2026, 3, 2)))
        .unwrap();
    let all = f.session.history(&query(500)).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].seq, c.seq);
    assert_eq!(
        f.book().read(|r| r.meta()).unwrap().history_floor_seq,
        c.seq
    );
    assert!(matches!(
        f.session.undo(Origin::Desktop),
        Err(AppError::NothingToUndo)
    ));
}

#[test]
fn compaction_in_the_future_is_rejected() {
    let f = Fixture::new();
    let n = f.history_count();
    let err = f
        .session
        .compact_history(Origin::Desktop, d(2026, 3, 2), utc(d(2026, 3, 2)))
        .unwrap_err();
    assert_eq!(err.code(), "app.compaction_in_future");
    assert_eq!(f.history_count(), n);
}

#[test]
fn compaction_removes_a_prefix_of_the_history_even_after_the_clock_went_backwards() {
    let f = Fixture::new();
    f.clock.set("2026-02-01T08:00:00Z");
    f.session
        .create_transaction(Origin::Desktop, payment(&f, "T"))
        .unwrap();
    f.clock.set("2025-12-15T08:00:00Z");
    f.session.undo(Origin::Desktop).unwrap();
    f.clock.set("2026-03-01T08:00:00Z");
    f.session
        .compact_history(Origin::Desktop, d(2026, 1, 1), utc(d(2026, 1, 1)))
        .unwrap();
    // The command and its undo go together: nothing is left to undo, and undo isn't stuck.
    assert_eq!(f.session.peek_undo().unwrap(), None);
    assert!(matches!(
        f.session.undo(Origin::Desktop),
        Err(AppError::NothingToUndo)
    ));
    let remaining = f.session.history(&query(500)).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].command, "compact_history");
}
