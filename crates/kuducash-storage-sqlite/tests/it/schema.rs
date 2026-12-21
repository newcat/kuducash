use kuducash_storage_sqlite::apply_schema_for_tests;
use rusqlite::{Connection, params};

const TABLES: &[(&str, &[&str])] = &[
    (
        "book_meta",
        &[
            "id",
            "book_id",
            "name",
            "created_at",
            "created_with",
            "clean_close",
            "history_floor_seq",
        ],
    ),
    (
        "book_settings",
        &[
            "id",
            "default_currency_id",
            "fiscal_year_start",
            "price_policy",
            "stale_threshold_securities_days",
            "stale_threshold_currencies_days",
        ],
    ),
    (
        "commodity",
        &[
            "id",
            "namespace",
            "symbol",
            "symbol_key",
            "name",
            "scale",
            "isin",
            "price_provider_id",
            "provider_params",
        ],
    ),
    (
        "price_provider",
        &[
            "id",
            "name",
            "name_key",
            "source",
            "allowed_hosts",
            "created_at",
            "updated_at",
        ],
    ),
    (
        "account",
        &[
            "id",
            "parent_id",
            "name",
            "name_key",
            "class",
            "kind",
            "commodity_id",
            "placeholder",
            "hidden",
            "code",
            "description",
            "notes",
            "last_statement_date",
            "last_statement_balance",
            "pending_statement_date",
            "pending_statement_balance",
            "statement_ref",
            "csv_layout",
        ],
    ),
    (
        "txn",
        &[
            "id",
            "currency_id",
            "post_date",
            "entered_at",
            "number",
            "description",
            "notes",
            "void_reason",
            "voided_at",
        ],
    ),
    (
        "split",
        &[
            "id",
            "txn_id",
            "position",
            "account_id",
            "value",
            "amount",
            "memo",
            "action",
            "reconcile_state",
            "reconciled_on",
            "void_value",
            "void_amount",
            "ord_post_date",
            "ord_entered_at",
            "bank_ref",
        ],
    ),
    (
        "price",
        &[
            "id",
            "commodity_id",
            "currency_id",
            "date",
            "value",
            "source",
            "txn_id",
            "entered_at",
        ],
    ),
    (
        "history_entry",
        &[
            "seq",
            "id",
            "recorded_at",
            "kind",
            "command",
            "origin",
            "summary_key",
            "summary_params",
            "target_seq",
            "details",
        ],
    ),
    (
        "history_change",
        &[
            "entry_seq",
            "position",
            "entity_type",
            "entity_id",
            "before",
            "after",
        ],
    ),
    (
        "history_entry_account",
        &["entry_seq", "account_id", "reconciled"],
    ),
    (
        "account_checkpoint",
        &["account_id", "ordinal", "txn_id", "split_id", "balance"],
    ),
    ("text_word", &["id", "word"]),
    ("text_trigram", &["trigram", "word_id"]),
    ("text_posting", &["word_id", "txn_id"]),
];

const EUR: &str = "00000000-0000-0000-0000-000000000001";
const CHECKING: &str = "00000000-0000-0000-0000-000000000101";
const T1: &str = "00000000-0000-0000-0000-000000000201";
const TS: &str = "2026-03-01T10:00:00.000Z";

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    apply_schema_for_tests(&mut c).unwrap();
    c.pragma_update(None, "foreign_keys", true).unwrap();
    c
}

fn insert_account(
    c: &Connection,
    id: &str,
    parent: Option<&str>,
    name: &str,
    kind: &str,
) -> rusqlite::Result<usize> {
    let class = if kind == "opening_balance" {
        "equity"
    } else {
        "asset"
    };
    c.execute(
        "INSERT INTO account (id, parent_id, name, name_key, class, kind, commodity_id, placeholder, hidden)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0)",
        params![id, parent, name, name.to_lowercase(), class, kind, EUR],
    )
}

fn seed_minimal(c: &Connection) {
    c.execute(
        "INSERT INTO commodity (id, namespace, symbol, symbol_key, name, scale) VALUES (?1, 'CURRENCY', 'EUR', 'eur', 'Euro', 2)",
        [EUR],
    )
    .unwrap();
    insert_account(c, CHECKING, None, "Checking", "bank").unwrap();
    c.execute(
        "INSERT INTO txn (id, currency_id, post_date, entered_at, description) VALUES (?1, ?2, '2026-03-01', ?3, '')",
        params![T1, EUR, TS],
    )
    .unwrap();
}

fn insert_split(
    c: &Connection,
    id: &str,
    account: &str,
    value: &dyn rusqlite::ToSql,
    state: &str,
) -> rusqlite::Result<usize> {
    c.execute(
        "INSERT INTO split (id, txn_id, position, account_id, value, amount, memo, reconcile_state, ord_post_date, ord_entered_at)
         VALUES (?1, ?2, 0, ?3, ?4, '1.00', '', ?5, '2026-03-01', ?6)",
        params![id, T1, account, value, state, TS],
    )
}

#[test]
fn every_table_is_strict_with_the_spec_columns() {
    let c = db();
    for (table, columns) in TABLES {
        let strict: i64 = c
            .query_row(
                "SELECT strict FROM pragma_table_list WHERE name = ?1",
                [table],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| panic!("table {table} missing"));
        assert_eq!(strict, 1, "{table} is not STRICT");
        let mut stmt = c
            .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
            .unwrap();
        let names: Vec<String> = stmt
            .query_map([table], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(names, *columns, "{table} columns");
    }
    let user_tables: i64 = c
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(user_tables, i64::try_from(TABLES.len()).unwrap());
}

#[test]
fn format_version_and_application_id_are_set() {
    let c = db();
    assert_eq!(
        c.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        c.pragma_query_value(None, "application_id", |r| r.get::<_, i64>(0))
            .unwrap(),
        0x4B55_4455
    );
}

#[test]
fn dom_data_model_ac3_sqlite_rejects_unknown_accounts_and_unknown_states() {
    let c = db();
    seed_minimal(&c);
    let fk = insert_split(
        &c,
        "s-fk",
        "00000000-0000-0000-0000-00000000dead",
        &"1.00",
        "not_reconciled",
    );
    assert!(fk.unwrap_err().to_string().contains("FOREIGN KEY"));
    let state = insert_split(&c, "s-state", CHECKING, &"1.00", "done");
    assert!(state.unwrap_err().to_string().contains("CHECK"));
    insert_split(&c, "s-ok", CHECKING, &"1.00", "not_reconciled").unwrap();
}

/// SQLite STRICT converts an INTEGER bound to a TEXT column into text before CHECKs and
/// triggers run, so the value can't be rejected; it must never be stored as a number.
/// The core rejects the non-canonical text when reading it.
#[test]
fn dom_data_model_ac3_integer_in_a_decimal_column_is_stored_as_text() {
    let c = db();
    seed_minimal(&c);
    insert_split(&c, "s-int", CHECKING, &10_i64, "not_reconciled").unwrap();
    let kind: String = c
        .query_row(
            "SELECT typeof(value) FROM split WHERE id = 's-int'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kind, "text");
}

#[test]
fn dom_data_model_ac4_unique_indexes() {
    let c = db();
    seed_minimal(&c);
    insert_account(&c, "a-cash", None, "Cash", "cash").unwrap();
    assert!(
        insert_account(&c, "a-cash2", None, "cash", "cash").is_err(),
        "top-level duplicate accepted"
    );
    insert_account(&c, "a-ob1", None, "Opening balances", "opening_balance").unwrap();
    assert!(insert_account(&c, "a-ob2", None, "Opening balances 2", "opening_balance").is_err());
    insert_account(&c, "a-p1", None, "Parent one", "bank").unwrap();
    insert_account(&c, "a-p2", None, "Parent two", "bank").unwrap();
    insert_account(&c, "a-c1", Some("a-p1"), "cash", "cash").unwrap();
    insert_account(&c, "a-c2", Some("a-p2"), "cash", "cash").unwrap();
    assert!(
        insert_account(&c, "a-c3", Some("a-p1"), "Cash", "cash").is_err(),
        "sibling duplicate accepted"
    );
}

#[test]
fn present_exactly_when_checks() {
    let c = db();
    seed_minimal(&c);
    let half_void = c.execute(
        "INSERT INTO txn (id, currency_id, post_date, entered_at, description, void_reason) VALUES ('t2', ?1, '2026-03-01', ?2, '', 'dup')",
        params![EUR, TS],
    );
    assert!(half_void.is_err());
    let linked_user_price = c.execute(
        "INSERT INTO price (id, commodity_id, currency_id, date, value, source, txn_id, entered_at)
         VALUES ('p1', ?1, ?1, '2026-03-01', '1', 'user', ?2, ?3)",
        params![EUR, T1, TS],
    );
    assert!(linked_user_price.is_err());
    let reconciled_without_date = insert_split(&c, "s-r", CHECKING, &"1.00", "reconciled");
    assert!(reconciled_without_date.is_err());
}

#[test]
fn single_row_tables_and_date_ranges() {
    let c = db();
    seed_minimal(&c);
    let early = c.execute(
        "INSERT INTO txn (id, currency_id, post_date, entered_at, description) VALUES ('t3', ?1, '1899-12-31', ?2, '')",
        params![EUR, TS],
    );
    assert!(early.is_err());
    let feb29 = c.execute(
        "INSERT INTO book_settings VALUES (1, ?1, '02-29', 'nearest_in_time', 7, 3)",
        [EUR],
    );
    assert!(feb29.is_err());
    c.execute(
        "INSERT INTO book_settings VALUES (1, ?1, '01-01', 'nearest_in_time', 7, 3)",
        [EUR],
    )
    .unwrap();
    assert!(
        c.execute(
            "INSERT INTO book_settings VALUES (2, ?1, '01-01', 'nearest_in_time', 7, 3)",
            [EUR]
        )
        .is_err()
    );
}
