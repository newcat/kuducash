//! Format versions and migrations (DOM-DATA-MODEL §5).

use rusqlite::{Connection, Transaction};

use crate::StorageError;
use crate::sql::SCHEMA_V1;

/// `PRAGMA application_id` of every book: "OCAS" (DOM-BOOK rule 6).
pub const APPLICATION_ID: i32 = 0x4F43_4153;

/// The highest format version this build reads and writes.
pub const VMAX: u32 = 1;

/// Whether a migration step rewrites the JSON states stored in the history (§5.3).
#[expect(dead_code, reason = "steps declare it once migrations exist")]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum HistoryStates {
    Unaffected,
    Transformed,
}

/// One step from format version `to - 1` to `to`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "read by migrate_book, added with backups")
)]
pub(crate) struct Migration {
    pub to: u32,
    #[allow(
        dead_code,
        reason = "a declaration each step must make (§5.3); not read yet"
    )]
    pub history: HistoryStates,
    pub apply: fn(&Transaction<'_>) -> Result<(), StorageError>,
}

/// The schema of the newest version and the steps that lead to it.
pub(crate) struct Schema {
    pub create: &'static str,
    pub migrations: &'static [Migration],
}

impl Schema {
    pub(crate) fn vmax(&self) -> u32 {
        1 + u32::try_from(self.migrations.len()).unwrap_or(u32::MAX - 1)
    }
}

pub(crate) const SCHEMA: Schema = Schema {
    create: SCHEMA_V1,
    migrations: &[],
};

/// Creates the newest schema in an empty database and stamps its version.
pub(crate) fn create_schema(tx: &Transaction<'_>, schema: &Schema) -> Result<(), StorageError> {
    tx.execute_batch(schema.create)?;
    tx.pragma_update(None, "application_id", APPLICATION_ID)?;
    tx.pragma_update(None, "user_version", schema.vmax())?;
    Ok(())
}

/// Runs every step after `from` in one SQL transaction and sets `user_version` inside
/// it, so a failing step leaves the book exactly as it was (§5.4).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "called by migrate_book, added with backups")
)]
pub(crate) fn run_migrations(
    conn: &mut Connection,
    schema: &Schema,
    from: u32,
) -> Result<(), StorageError> {
    let tx = conn.transaction()?;
    for step in schema.migrations.iter().filter(|m| m.to > from) {
        (step.apply)(&tx)?;
        tx.pragma_update(None, "user_version", step.to)?;
    }
    tx.commit()?;
    Ok(())
}

/// Applies the current schema to an empty connection, for tests of the schema itself.
#[doc(hidden)]
pub fn apply_schema_for_tests(conn: &mut Connection) -> Result<(), StorageError> {
    let tx = conn.transaction()?;
    create_schema(&tx, &SCHEMA)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_t2(tx: &Transaction<'_>) -> Result<(), StorageError> {
        tx.execute_batch("CREATE TABLE t2 (id INTEGER) STRICT")?;
        Ok(())
    }

    fn fail(_: &Transaction<'_>) -> Result<(), StorageError> {
        Err(StorageError::InvalidInput)
    }

    const V1: Schema = Schema {
        create: "CREATE TABLE t1 (id INTEGER) STRICT",
        migrations: &[],
    };

    const TO_V2: Schema = Schema {
        create: "CREATE TABLE t1 (id INTEGER) STRICT",
        migrations: &[Migration {
            to: 2,
            history: HistoryStates::Unaffected,
            apply: create_t2,
        }],
    };

    const TO_V3_FAILING: Schema = Schema {
        create: "CREATE TABLE t1 (id INTEGER) STRICT",
        migrations: &[
            Migration {
                to: 2,
                history: HistoryStates::Unaffected,
                apply: create_t2,
            },
            Migration {
                to: 3,
                history: HistoryStates::Unaffected,
                apply: fail,
            },
        ],
    };

    fn v1_db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        let tx = conn.transaction().unwrap();
        create_schema(&tx, &V1).unwrap();
        tx.commit().unwrap();
        conn
    }

    fn version(conn: &Connection) -> u32 {
        conn.pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    }

    fn has_t2(conn: &Connection) -> bool {
        conn.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name = 't2'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
            == 1
    }

    #[test]
    fn vmax_matches_the_schema() {
        assert_eq!(VMAX, SCHEMA.vmax());
    }

    #[test]
    fn migration_steps_run_in_one_transaction_and_set_user_version() {
        let mut conn = v1_db();
        run_migrations(&mut conn, &TO_V2, 1).unwrap();
        assert_eq!(version(&conn), 2);
        assert!(has_t2(&conn));
    }

    #[test]
    fn failed_migration_rolls_back_everything() {
        let mut conn = v1_db();
        assert!(run_migrations(&mut conn, &TO_V3_FAILING, 1).is_err());
        assert_eq!(version(&conn), 1);
        assert!(!has_t2(&conn));
    }
}
