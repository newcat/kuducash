//! Every SQL statement of the crate besides the schema. The static check of
//! DOM-DATA-MODEL-AC6 scans this file and `schema_v1.sql`.

// --- book_meta and book_settings ---

pub(crate) const INSERT_BOOK_META: &str = "INSERT INTO book_meta
    (id, book_id, name, created_at, created_with, clean_close, history_floor_seq)
    VALUES (1, ?1, ?2, ?3, ?4, 1, 0)";

pub(crate) const SELECT_BOOK_META: &str =
    "SELECT book_id, name, created_at, created_with, history_floor_seq FROM book_meta WHERE id = 1";

pub(crate) const COUNT_BOOK_META_TABLE: &str =
    "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = 'book_meta'";

pub(crate) const SELECT_CLEAN_CLOSE: &str = "SELECT clean_close FROM book_meta WHERE id = 1";

pub(crate) const SET_CLEAN_CLOSE: &str = "UPDATE book_meta SET clean_close = ?1 WHERE id = 1";

pub(crate) const INSERT_BOOK_SETTINGS: &str = "INSERT INTO book_settings
    (id, default_currency_id, fiscal_year_start, price_policy,
     stale_threshold_securities_days, stale_threshold_currencies_days)
    VALUES (1, ?1, ?2, ?3, ?4, ?5)";

pub(crate) const SELECT_BOOK_SETTINGS: &str = "SELECT default_currency_id, fiscal_year_start,
    price_policy, stale_threshold_securities_days, stale_threshold_currencies_days
    FROM book_settings WHERE id = 1";

pub(crate) const UPDATE_BOOK_SETTINGS: &str = "UPDATE book_settings SET
    default_currency_id = ?1, fiscal_year_start = ?2, price_policy = ?3,
    stale_threshold_securities_days = ?4, stale_threshold_currencies_days = ?5
    WHERE id = 1";

// --- commodity ---

pub(crate) const INSERT_COMMODITY: &str = "INSERT INTO commodity
    (id, namespace, symbol, symbol_key, name, scale) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
