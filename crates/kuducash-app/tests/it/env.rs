use kuducash_app::{BackupReason, IdSource, Origin, RandomIds};

#[test]
fn random_ids_are_v7_and_carry_the_clock_millisecond() {
    let now = jiff::Timestamp::from_millisecond(1_764_000_000_123).unwrap();
    let a = RandomIds.new_uuid(now).unwrap();
    let b = RandomIds.new_uuid(now).unwrap();
    assert_eq!(a.get_version_num(), 7);
    assert_ne!(a, b);
    let (secs, nanos) = a.get_timestamp().unwrap().to_unix();
    assert_eq!(
        secs * 1000 + u64::from(nanos / 1_000_000),
        1_764_000_000_123
    );
}

#[test]
fn origins_round_trip_as_text() {
    for (o, t) in [
        (Origin::Desktop, "desktop"),
        (Origin::Web, "web"),
        (Origin::System, "system"),
        (Origin::Import("csv".into()), "import:csv"),
    ] {
        assert_eq!(o.as_text(), t);
        assert_eq!(Origin::parse(t), Some(o));
    }
    assert_eq!(Origin::parse("import:"), None);
    assert_eq!(Origin::parse("mobile"), None);
}

#[test]
fn backup_reasons_use_the_spec_names() {
    assert_eq!(BackupReason::Migration.as_text(), "migration");
    assert_eq!(BackupReason::BulkUndo.as_text(), "bulk-undo");
    assert_eq!(BackupReason::Compaction.as_text(), "compaction");
    assert_eq!(
        BackupReason::from_text("compaction"),
        Some(BackupReason::Compaction)
    );
    assert_eq!(
        BackupReason::from_text("bulk-undo"),
        Some(BackupReason::BulkUndo)
    );
    assert_eq!(BackupReason::from_text("other"), None);
}
