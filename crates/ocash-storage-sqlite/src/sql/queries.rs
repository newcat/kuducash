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

pub(crate) const SELECT_COMMODITIES: &str =
    "SELECT id, namespace, symbol, name, scale FROM commodity ORDER BY id";

pub(crate) const SELECT_COMMODITY_SCALE: &str = "SELECT scale FROM commodity WHERE id = ?1";

// --- account ---

pub(crate) const INSERT_ACCOUNT: &str = "INSERT INTO account
    (id, parent_id, name, name_key, class, kind, commodity_id, placeholder, hidden, code,
     description, notes, last_statement_date, last_statement_balance, pending_statement_date,
     pending_statement_balance)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)";

pub(crate) const UPDATE_ACCOUNT: &str = "UPDATE account SET
    parent_id = ?2, name = ?3, name_key = ?4, class = ?5, kind = ?6, commodity_id = ?7,
    placeholder = ?8, hidden = ?9, code = ?10, description = ?11, notes = ?12,
    last_statement_date = ?13, last_statement_balance = ?14, pending_statement_date = ?15,
    pending_statement_balance = ?16
    WHERE id = ?1";

pub(crate) const DELETE_ACCOUNT: &str = "DELETE FROM account WHERE id = ?1";

pub(crate) const SELECT_ACCOUNTS: &str = "SELECT a.id, a.parent_id, a.name, a.class, a.kind,
    a.commodity_id, a.placeholder, a.hidden, a.code, a.description, a.notes,
    a.last_statement_date, a.last_statement_balance, a.pending_statement_date,
    a.pending_statement_balance, c.scale
    FROM account a JOIN commodity c ON c.id = a.commodity_id ORDER BY a.id";

pub(crate) const SELECT_ACCOUNT_SCALE: &str =
    "SELECT c.scale FROM account a JOIN commodity c ON c.id = a.commodity_id WHERE a.id = ?1";

// --- txn and split ---

pub(crate) const INSERT_TXN: &str = "INSERT INTO txn
    (id, currency_id, post_date, entered_at, number, description, notes, void_reason, voided_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";

pub(crate) const UPDATE_TXN: &str = "UPDATE txn SET
    currency_id = ?2, post_date = ?3, entered_at = ?4, number = ?5, description = ?6,
    notes = ?7, void_reason = ?8, voided_at = ?9
    WHERE id = ?1";

pub(crate) const DELETE_TXN: &str = "DELETE FROM txn WHERE id = ?1";

pub(crate) const SELECT_TXN: &str = "SELECT t.currency_id, t.post_date, t.entered_at, t.number,
    t.description, t.notes, t.void_reason, t.voided_at, c.scale
    FROM txn t JOIN commodity c ON c.id = t.currency_id WHERE t.id = ?1";

/// The ordering copies are written with every split (DOM-DATA-MODEL 3.2).
pub(crate) const INSERT_SPLIT: &str = "INSERT INTO split
    (id, txn_id, position, account_id, value, amount, memo, action, reconcile_state,
     reconciled_on, void_value, void_amount, ord_post_date, ord_entered_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)";

pub(crate) const DELETE_SPLITS_OF_TXN: &str = "DELETE FROM split WHERE txn_id = ?1";

pub(crate) const SELECT_SPLITS_OF_TXN: &str = "SELECT s.id, s.account_id, s.value, s.amount,
    s.memo, s.action, s.reconcile_state, s.reconciled_on, s.void_value, s.void_amount, c.scale
    FROM split s JOIN account a ON a.id = s.account_id JOIN commodity c ON c.id = a.commodity_id
    WHERE s.txn_id = ?1 ORDER BY s.position";

/// One account's split amounts in canonical order, using the register index.
pub(crate) const SELECT_ACCOUNT_SPLIT_AMOUNTS: &str = "SELECT s.ord_post_date, s.amount, c.scale
    FROM split s JOIN account a ON a.id = s.account_id JOIN commodity c ON c.id = a.commodity_id
    WHERE s.account_id = ?1
    ORDER BY s.ord_post_date, s.ord_entered_at, s.txn_id, s.position";

/// Compares dates and timestamps (text), never decimals.
pub(crate) const COUNT_ORDERING_MISMATCHES: &str = "SELECT count(*) FROM split s
    JOIN txn t ON t.id = s.txn_id
    WHERE s.ord_post_date <> t.post_date OR s.ord_entered_at <> t.entered_at";

// --- price ---

pub(crate) const INSERT_PRICE: &str = "INSERT INTO price
    (id, commodity_id, currency_id, date, value, source, txn_id, entered_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";

pub(crate) const DELETE_PRICE: &str = "DELETE FROM price WHERE id = ?1";

pub(crate) const SELECT_PRICES: &str =
    "SELECT id, commodity_id, currency_id, date, value, source, txn_id, entered_at
     FROM price ORDER BY id";

pub(crate) const SELECT_PRICES_FOR_TXN: &str =
    "SELECT id, commodity_id, currency_id, date, value, source, txn_id, entered_at
     FROM price WHERE txn_id = ?1 ORDER BY id";

pub(crate) const SELECT_BOOK_ID: &str = "SELECT book_id FROM book_meta WHERE id = 1";
