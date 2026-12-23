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

pub(crate) const UPDATE_BOOK_NAME: &str = "UPDATE book_meta SET name = ?1 WHERE id = 1";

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
    (id, namespace, symbol, symbol_key, name, scale, isin, price_provider_id, provider_params)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";

pub(crate) const SELECT_COMMODITIES: &str =
    "SELECT id, namespace, symbol, name, scale, isin, price_provider_id, provider_params
     FROM commodity ORDER BY id";

pub(crate) const SELECT_COMMODITY_SCALE: &str = "SELECT scale FROM commodity WHERE id = ?1";

pub(crate) const UPDATE_COMMODITY: &str = "UPDATE commodity SET
    namespace = ?2, symbol = ?3, symbol_key = ?4, name = ?5, scale = ?6,
    isin = ?7, price_provider_id = ?8, provider_params = ?9 WHERE id = ?1";

pub(crate) const DELETE_COMMODITY: &str = "DELETE FROM commodity WHERE id = ?1";

/// Whether anything refers to a commodity (DOM-MONEY rule 5). `?2` is 1 to count its own
/// prices too, not only those in it.
pub(crate) const COMMODITY_IN_USE: &str = "SELECT
       EXISTS (SELECT 1 FROM account WHERE commodity_id = ?1)
    OR EXISTS (SELECT 1 FROM txn WHERE currency_id = ?1)
    OR EXISTS (SELECT 1 FROM price WHERE currency_id = ?1 OR (?2 AND commodity_id = ?1))
    OR EXISTS (SELECT 1 FROM book_settings WHERE default_currency_id = ?1)";

/// Every stored amount and value in a commodity, with its transaction (DOM-MONEY rule 4):
/// split amounts (and voided originals) in its accounts, split values (and voided
/// originals) in transactions in it as currency.
pub(crate) const SELECT_AMOUNTS_IN_COMMODITY: &str = "
    SELECT s.txn_id, s.amount, s.void_amount FROM split s
    JOIN account a ON a.id = s.account_id WHERE a.commodity_id = ?1
    UNION ALL
    SELECT s.txn_id, s.value, s.void_value FROM split s
    JOIN txn t ON t.id = s.txn_id WHERE t.currency_id = ?1";

pub(crate) const SELECT_SPLIT_AMOUNTS_IN_COMMODITY: &str = "SELECT s.id, s.amount, s.void_amount
    FROM split s JOIN account a ON a.id = s.account_id WHERE a.commodity_id = ?1";

pub(crate) const UPDATE_SPLIT_AMOUNT: &str =
    "UPDATE split SET amount = ?2, void_amount = ?3 WHERE id = ?1";

pub(crate) const SELECT_STATEMENTS_IN_COMMODITY: &str =
    "SELECT id, last_statement_balance, pending_statement_balance FROM account
     WHERE commodity_id = ?1";

pub(crate) const UPDATE_STATEMENT_BALANCES: &str = "UPDATE account SET
    last_statement_balance = ?2, pending_statement_balance = ?3 WHERE id = ?1";

pub(crate) const DELETE_CHECKPOINTS_IN_COMMODITY: &str = "DELETE FROM account_checkpoint
    WHERE account_id IN (SELECT id FROM account WHERE commodity_id = ?1)";

// --- price provider ---

pub(crate) const SELECT_PRICE_PROVIDERS: &str = "SELECT id, name, source, allowed_hosts,
    created_at, updated_at FROM price_provider ORDER BY id";

pub(crate) const SELECT_PRICE_PROVIDER: &str = "SELECT id, name, source, allowed_hosts,
    created_at, updated_at FROM price_provider WHERE id = ?1";

pub(crate) const UPSERT_PRICE_PROVIDER: &str = "INSERT INTO price_provider
    (id, name, name_key, source, allowed_hosts, created_at, updated_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
    ON CONFLICT (id) DO UPDATE SET name = excluded.name, name_key = excluded.name_key,
        source = excluded.source, allowed_hosts = excluded.allowed_hosts,
        updated_at = excluded.updated_at";

pub(crate) const DELETE_PRICE_PROVIDER: &str = "DELETE FROM price_provider WHERE id = ?1";

/// Per provider id and kind (currency or not), how many commodities name it.
pub(crate) const COUNT_PROVIDER_USES: &str = "SELECT price_provider_id, namespace = ?1, count(*)
    FROM commodity WHERE price_provider_id IS NOT NULL GROUP BY 1, 2";

// --- account ---

pub(crate) const INSERT_ACCOUNT: &str = "INSERT INTO account
    (id, parent_id, name, name_key, class, kind, commodity_id, placeholder, hidden, code,
     description, notes, last_statement_date, last_statement_balance, pending_statement_date,
     pending_statement_balance, statement_ref, csv_layout)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)";

pub(crate) const UPDATE_ACCOUNT: &str = "UPDATE account SET
    parent_id = ?2, name = ?3, name_key = ?4, class = ?5, kind = ?6, commodity_id = ?7,
    placeholder = ?8, hidden = ?9, code = ?10, description = ?11, notes = ?12,
    last_statement_date = ?13, last_statement_balance = ?14, pending_statement_date = ?15,
    pending_statement_balance = ?16, statement_ref = ?17, csv_layout = ?18
    WHERE id = ?1";

pub(crate) const DELETE_ACCOUNT: &str = "DELETE FROM account WHERE id = ?1";

pub(crate) const SELECT_ACCOUNTS: &str = "SELECT a.id, a.parent_id, a.name, a.class, a.kind,
    a.commodity_id, a.placeholder, a.hidden, a.code, a.description, a.notes,
    a.last_statement_date, a.last_statement_balance, a.pending_statement_date,
    a.pending_statement_balance, c.scale, a.statement_ref, a.csv_layout
    FROM account a JOIN commodity c ON c.id = a.commodity_id ORDER BY a.id";

pub(crate) const SELECT_ACCOUNT: &str = "SELECT a.id, a.parent_id, a.name, a.class, a.kind,
    a.commodity_id, a.placeholder, a.hidden, a.code, a.description, a.notes,
    a.last_statement_date, a.last_statement_balance, a.pending_statement_date,
    a.pending_statement_balance, c.scale, a.statement_ref, a.csv_layout
    FROM account a JOIN commodity c ON c.id = a.commodity_id WHERE a.id = ?1";

pub(crate) const SELECT_ACCOUNTS_WITH_SPLITS: &str =
    "SELECT DISTINCT account_id FROM split ORDER BY account_id";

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
     reconciled_on, void_value, void_amount, ord_post_date, ord_entered_at, bank_ref)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)";

pub(crate) const DELETE_SPLITS_OF_TXN: &str = "DELETE FROM split WHERE txn_id = ?1";

pub(crate) const SELECT_SPLITS_OF_TXN: &str = "SELECT s.id, s.account_id, s.value, s.amount,
    s.memo, s.action, s.reconcile_state, s.reconciled_on, s.void_value, s.void_amount, c.scale,
    s.bank_ref
    FROM split s JOIN account a ON a.id = s.account_id JOIN commodity c ON c.id = a.commodity_id
    WHERE s.txn_id = ?1 ORDER BY s.position";

/// One account's split amounts in canonical order, using the register index.
pub(crate) const SELECT_ACCOUNT_SPLIT_AMOUNTS: &str = "SELECT s.ord_post_date, s.amount, c.scale
    FROM split s JOIN account a ON a.id = s.account_id JOIN commodity c ON c.id = a.commodity_id
    WHERE s.account_id = ?1
    ORDER BY s.ord_post_date, s.ord_entered_at, s.txn_id, s.position";

/// The transactions with a split in one account, with their canonical order keys.
pub(crate) const SELECT_ACCOUNT_TXNS: &str =
    "SELECT DISTINCT s.ord_post_date, s.ord_entered_at, s.txn_id
    FROM split s WHERE s.account_id = ?1";

pub(crate) const COUNT_ACCOUNT_TXNS: &str =
    "SELECT count(DISTINCT txn_id) FROM split WHERE account_id = ?1";

/// Compares dates and timestamps (text), never decimals.
pub(crate) const COUNT_ORDERING_MISMATCHES: &str = "SELECT count(*) FROM split s
    JOIN txn t ON t.id = s.txn_id
    WHERE s.ord_post_date <> t.post_date OR s.ord_entered_at <> t.entered_at";

// --- price ---

pub(crate) const INSERT_PRICE: &str = "INSERT INTO price
    (id, commodity_id, currency_id, date, value, source, txn_id, entered_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";

pub(crate) const UPDATE_PRICE: &str = "UPDATE price SET
    commodity_id = ?2, currency_id = ?3, date = ?4, value = ?5, source = ?6, txn_id = ?7,
    entered_at = ?8 WHERE id = ?1";

pub(crate) const DELETE_PRICE: &str = "DELETE FROM price WHERE id = ?1";

pub(crate) const SELECT_PRICE: &str =
    "SELECT id, commodity_id, currency_id, date, value, source, txn_id, entered_at
     FROM price WHERE id = ?1";

pub(crate) const SELECT_PRICE_BY_KEY: &str =
    "SELECT id, commodity_id, currency_id, date, value, source, txn_id, entered_at
     FROM price WHERE commodity_id = ?1 AND currency_id = ?2 AND date = ?3 AND source = ?4
     ORDER BY id";

pub(crate) const SELECT_PRICES: &str =
    "SELECT id, commodity_id, currency_id, date, value, source, txn_id, entered_at
     FROM price ORDER BY id";

pub(crate) const SELECT_PRICES_FOR_TXN: &str =
    "SELECT id, commodity_id, currency_id, date, value, source, txn_id, entered_at
     FROM price WHERE txn_id = ?1 ORDER BY id";

/// The prices a commodity's list shows (FEAT-PRICES 4.3): its own, and those of a
/// currency against it. `?2` is 1 to keep only `User` prices.
pub(crate) const COUNT_COMMODITY_PRICES: &str =
    "SELECT count(*) FROM price WHERE (commodity_id = ?1
         OR (currency_id = ?1
             AND commodity_id IN (SELECT id FROM commodity WHERE namespace = 'CURRENCY')))
     AND (?2 = 0 OR source = 'user')";

pub(crate) const SELECT_COMMODITY_PRICES: &str =
    "SELECT id, commodity_id, currency_id, date, value, source, txn_id, entered_at
     FROM price WHERE (commodity_id = ?1
         OR (currency_id = ?1
             AND commodity_id IN (SELECT id FROM commodity WHERE namespace = 'CURRENCY')))
     AND (?2 = 0 OR source = 'user')
     ORDER BY date DESC, (commodity_id <> ?1),
         CASE source WHEN 'user' THEN 0 WHEN 'transaction' THEN 1 WHEN 'import' THEN 2 ELSE 3 END,
         entered_at DESC, id
     LIMIT ?3 OFFSET ?4";

/// Every price of the list on one date (`?2`), all sources.
pub(crate) const SELECT_COMMODITY_PRICES_ON: &str =
    "SELECT id, commodity_id, currency_id, date, value, source, txn_id, entered_at
     FROM price WHERE (commodity_id = ?1
         OR (currency_id = ?1
             AND commodity_id IN (SELECT id FROM commodity WHERE namespace = 'CURRENCY')))
     AND date = ?2 ORDER BY id";

pub(crate) const SELECT_BOOK_ID: &str = "SELECT book_id FROM book_meta WHERE id = 1";

// --- history (DOM-HISTORY, DOM-DATA-MODEL 2.8 and 2.9) ---

pub(crate) const INSERT_HISTORY_ENTRY: &str = "INSERT INTO history_entry
    (id, recorded_at, kind, command, origin, summary_key, summary_params, target_seq, details)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";

pub(crate) const INSERT_HISTORY_CHANGE: &str = "INSERT INTO history_change
    (entry_seq, position, entity_type, entity_id, before, after)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

pub(crate) const SELECT_HISTORY_ENTRY: &str = "SELECT seq, id, recorded_at, kind, command, origin,
    summary_key, summary_params, target_seq, details IS NOT NULL FROM history_entry WHERE seq = ?1";

pub(crate) const SELECT_HISTORY_DETAILS: &str = "SELECT details FROM history_entry WHERE seq = ?1";

pub(crate) const SELECT_HISTORY_CHANGES: &str = "SELECT entity_type, entity_id, before, after
    FROM history_change WHERE entry_seq = ?1 ORDER BY position";

pub(crate) const COUNT_HISTORY_ENTRIES: &str = "SELECT count(*) FROM history_entry";

/// The newest command that more undo entries than redo entries don't target.
pub(crate) const SELECT_UNDO_TARGET: &str = "SELECT c.seq FROM history_entry c
    WHERE c.kind = 'command'
      AND (SELECT count(*) FROM history_entry u WHERE u.target_seq = c.seq AND u.kind = 'undo')
       <= (SELECT count(*) FROM history_entry r WHERE r.target_seq = c.seq AND r.kind = 'redo')
    ORDER BY c.seq DESC LIMIT 1";

/// Among the undo entries newer than the newest command, the newest one whose target is
/// still undone and which is that target's latest undo.
pub(crate) const SELECT_REDO_TARGET: &str = "SELECT u.target_seq FROM history_entry u
    WHERE u.kind = 'undo'
      AND u.seq > coalesce((SELECT c.seq FROM history_entry c WHERE c.kind = 'command'
                            ORDER BY c.seq DESC LIMIT 1), 0)
      AND EXISTS (SELECT 1 FROM history_entry t WHERE t.seq = u.target_seq AND t.kind = 'command')
      AND u.seq = (SELECT max(x.seq) FROM history_entry x
                   WHERE x.target_seq = u.target_seq AND x.kind = 'undo')
      AND (SELECT count(*) FROM history_entry x WHERE x.target_seq = u.target_seq AND x.kind = 'undo')
        > (SELECT count(*) FROM history_entry x WHERE x.target_seq = u.target_seq AND x.kind = 'redo')
    ORDER BY u.seq DESC LIMIT 1";

// --- test helpers ---

pub(crate) const SELECT_HISTORY_ACCOUNTS_FOR_TESTS: &str = "SELECT account_id, reconciled
    FROM history_entry_account WHERE entry_seq = ?1 ORDER BY account_id";

pub(crate) const DUMP_BOOK_META: &str =
    "SELECT book_id, name, created_at, created_with FROM book_meta ORDER BY id";

/// The tables a logical dump covers, with their ordering; `book_meta` is dumped
/// separately without its file-state columns.
pub(crate) const DUMP_DATA_TABLES: &[(&str, &str)] = &[
    ("book_settings", "SELECT * FROM book_settings ORDER BY id"),
    ("commodity", "SELECT * FROM commodity ORDER BY id"),
    ("account", "SELECT * FROM account ORDER BY id"),
    ("txn", "SELECT * FROM txn ORDER BY id"),
    ("split", "SELECT * FROM split ORDER BY id"),
    ("price", "SELECT * FROM price ORDER BY id"),
    ("price_provider", "SELECT * FROM price_provider ORDER BY id"),
];

pub(crate) const DUMP_HISTORY_TABLES: &[(&str, &str)] = &[
    ("history_entry", "SELECT * FROM history_entry ORDER BY seq"),
    (
        "history_change",
        "SELECT * FROM history_change ORDER BY entry_seq, position",
    ),
];

// --- balance checkpoints and registers (DOM-DATA-MODEL 3.3) ---
// A split's place in its account is (ord_post_date, ord_entered_at, txn_id, position):
// every comparison below is on dates, timestamps and ids, never on decimals.

/// The place of the account's highest checkpoint, from the split it ends at.
pub(crate) const SELECT_TOP_CHECKPOINT_PLACE: &str = "SELECT s.ord_post_date, s.ord_entered_at,
    s.txn_id FROM account_checkpoint c JOIN split s ON s.id = c.split_id
    WHERE c.account_id = ?1 ORDER BY c.ordinal DESC LIMIT 1";

pub(crate) const COUNT_CHECKPOINTS: &str =
    "SELECT count(*) FROM account_checkpoint WHERE account_id = ?1";

pub(crate) const SELECT_CHECKPOINTS: &str = "SELECT ordinal, balance FROM account_checkpoint
    WHERE account_id = ?1 ORDER BY ordinal";

pub(crate) const INSERT_CHECKPOINT: &str = "INSERT INTO account_checkpoint
    (account_id, ordinal, txn_id, split_id, balance) VALUES (?1, ?2, ?3, ?4, ?5)";

pub(crate) const DELETE_CHECKPOINTS_AFTER: &str =
    "DELETE FROM account_checkpoint WHERE account_id = ?1 AND ordinal > ?2";

pub(crate) const SELECT_ACCOUNT_SPLITS_PAGE: &str = "SELECT txn_id, id, amount FROM split
    WHERE account_id = ?1
    ORDER BY ord_post_date, ord_entered_at, txn_id, position LIMIT ?2 OFFSET ?3";

pub(crate) const COUNT_SPLITS_BEFORE_KEY: &str = "SELECT count(*) FROM split
    WHERE account_id = ?1 AND (ord_post_date, ord_entered_at, txn_id) < (?2, ?3, ?4)";

/// The place of a stored transaction and the accounts of its splits.
pub(crate) const SELECT_TXN_PLACE: &str = "SELECT DISTINCT s.ord_post_date, s.ord_entered_at,
    s.account_id FROM split s WHERE s.txn_id = ?1";

pub(crate) const REGISTER_LEN: &str = "SELECT count(*) FROM (SELECT DISTINCT ord_post_date,
    ord_entered_at, txn_id FROM split WHERE account_id = ?1)";

pub(crate) const REGISTER_KEYS: &str = "SELECT DISTINCT ord_post_date, ord_entered_at, txn_id
    FROM split WHERE account_id = ?1
    ORDER BY ord_post_date, ord_entered_at, txn_id LIMIT ?2 OFFSET ?3";

pub(crate) const REGISTER_SPLITS_BETWEEN: &str = "SELECT txn_id, amount FROM split
    WHERE account_id = ?1
      AND (ord_post_date, ord_entered_at, txn_id) >= (?2, ?3, ?4)
      AND (ord_post_date, ord_entered_at, txn_id) <= (?5, ?6, ?7)
    ORDER BY ord_post_date, ord_entered_at, txn_id, position";

pub(crate) const COUNT_ROWS_ON_OR_BEFORE_DATE: &str = "SELECT count(*) FROM (SELECT DISTINCT
    ord_post_date, ord_entered_at, txn_id FROM split
    WHERE account_id = ?1 AND ord_post_date <= ?2)";

pub(crate) const COUNT_ROWS_BEFORE_KEY: &str = "SELECT count(*) FROM (SELECT DISTINCT
    ord_post_date, ord_entered_at, txn_id FROM split
    WHERE account_id = ?1 AND (ord_post_date, ord_entered_at, txn_id) < (?2, ?3, ?4))";

pub(crate) const SELECT_TXN_KEY_IN_ACCOUNT: &str = "SELECT ord_post_date, ord_entered_at
    FROM split WHERE account_id = ?1 AND txn_id = ?2 LIMIT 1";

// Registers of a set of accounts (FEAT-REGISTER 8): ?1 is a JSON array of account ids.

pub(crate) const SET_REGISTER_LEN: &str = "SELECT count(*) FROM (SELECT DISTINCT ord_post_date,
    ord_entered_at, txn_id FROM split WHERE account_id IN (SELECT value FROM json_each(?1)))";

pub(crate) const SET_REGISTER_KEYS: &str = "SELECT DISTINCT ord_post_date, ord_entered_at,
    txn_id FROM split WHERE account_id IN (SELECT value FROM json_each(?1))
    ORDER BY ord_post_date, ord_entered_at, txn_id LIMIT ?2 OFFSET ?3";

pub(crate) const SET_REGISTER_SPLITS_BETWEEN: &str = "SELECT txn_id, account_id, amount
    FROM split WHERE account_id IN (SELECT value FROM json_each(?1))
      AND (ord_post_date, ord_entered_at, txn_id) >= (?2, ?3, ?4)
      AND (ord_post_date, ord_entered_at, txn_id) <= (?5, ?6, ?7)
    ORDER BY ord_post_date, ord_entered_at, txn_id, position";

pub(crate) const SET_COUNT_ROWS_ON_OR_BEFORE_DATE: &str = "SELECT count(*) FROM (SELECT
    DISTINCT ord_post_date, ord_entered_at, txn_id FROM split
    WHERE account_id IN (SELECT value FROM json_each(?1)) AND ord_post_date <= ?2)";

pub(crate) const SET_COUNT_ROWS_BEFORE_KEY: &str = "SELECT count(*) FROM (SELECT DISTINCT
    ord_post_date, ord_entered_at, txn_id FROM split
    WHERE account_id IN (SELECT value FROM json_each(?1))
      AND (ord_post_date, ord_entered_at, txn_id) < (?2, ?3, ?4))";

pub(crate) const SET_SELECT_TXN_KEY: &str = "SELECT ord_post_date, ord_entered_at FROM split
    WHERE account_id IN (SELECT value FROM json_each(?1)) AND txn_id = ?2 LIMIT 1";

/// The set's rows dated within ?2 ..= ?3 (NULL for an open end), oldest first.
pub(crate) const SEARCH_KEYS: &str = "SELECT DISTINCT ord_post_date, ord_entered_at, txn_id
    FROM split WHERE account_id IN (SELECT value FROM json_each(?1))
      AND (?2 IS NULL OR ord_post_date >= ?2) AND (?3 IS NULL OR ord_post_date <= ?3)
    ORDER BY ord_post_date, ord_entered_at, txn_id";

pub(crate) const SEARCH_COUNT_BEFORE_DATE: &str = "SELECT count(*) FROM (SELECT DISTINCT
    ord_post_date, ord_entered_at, txn_id FROM split
    WHERE account_id IN (SELECT value FROM json_each(?1)) AND ord_post_date < ?2)";

/// Every split of the transactions in the JSON array ?1, with what filters match and
/// the scales to read the amounts with.
pub(crate) const SEARCH_SPLITS: &str = "SELECT s.txn_id, s.account_id, s.amount, s.value,
    s.void_amount, s.void_value, s.memo, s.reconcile_state, s.reconciled_on, t.number,
    t.description, t.void_reason IS NOT NULL, ac.scale, tc.scale, t.notes
    FROM split s JOIN txn t ON t.id = s.txn_id
    JOIN account a ON a.id = s.account_id JOIN commodity ac ON ac.id = a.commodity_id
    JOIN commodity tc ON tc.id = t.currency_id
    WHERE s.txn_id IN (SELECT value FROM json_each(?1))
    ORDER BY s.txn_id, s.position";

/// The key of the row at position ?2 of the set's register.
pub(crate) const SET_REGISTER_KEY_AT: &str = "SELECT DISTINCT ord_post_date, ord_entered_at,
    txn_id FROM split WHERE account_id IN (SELECT value FROM json_each(?1))
    ORDER BY ord_post_date, ord_entered_at, txn_id LIMIT 1 OFFSET ?2";

pub(crate) const STATE_AMOUNTS: &str = "SELECT amount, reconcile_state FROM split
    WHERE account_id = ?1 AND reconcile_state <> 'not_reconciled' AND void_amount IS NULL";

/// The account's open splits for reconciling (FEAT-RECONCILE 4.4): not reconciled, not
/// voided, in register order.
pub(crate) const RECONCILE_ROWS: &str = "SELECT txn_id, ord_post_date, amount, reconcile_state
    FROM split WHERE account_id = ?1 AND reconcile_state <> 'reconciled' AND void_amount IS NULL
    ORDER BY ord_post_date, ord_entered_at, txn_id, position";

pub(crate) const SET_HAS_ROWS_AFTER: &str = "SELECT EXISTS (SELECT 1 FROM split
    WHERE account_id IN (SELECT value FROM json_each(?1)) AND ord_post_date > ?2)";

pub(crate) const SET_HAS_NUMBERS: &str = "SELECT EXISTS (SELECT 1 FROM split s
    JOIN txn t ON t.id = s.txn_id
    WHERE s.account_id IN (SELECT value FROM json_each(?1))
      AND t.number IS NOT NULL AND t.number <> '')";

// --- QuickFill (FEAT-REGISTER 6) ---

/// One row per distinct description: uses and the canonical key of the latest use.
pub(crate) const DESCRIPTION_STATS: &str = "SELECT t.description, COUNT(*),
    MAX(t.post_date || ' ' || t.entered_at || ' ' || t.id)
    FROM txn t WHERE t.void_reason IS NULL AND t.description <> ''
    GROUP BY t.description";

/// The distinct descriptions of non-voided transactions with a split in account ?1.
pub(crate) const DESCRIPTIONS_IN_ACCOUNT: &str = "SELECT DISTINCT t.description
    FROM split s JOIN txn t ON t.id = s.txn_id
    WHERE s.account_id = ?1 AND t.void_reason IS NULL AND t.description <> ''";

/// The latest non-voided transaction with description ?1.
pub(crate) const LATEST_WITH_DESCRIPTION: &str = "SELECT t.id FROM txn t
    WHERE t.description = ?1 AND t.void_reason IS NULL
    ORDER BY t.post_date DESC, t.entered_at DESC, t.id DESC LIMIT 1";

/// The latest non-voided transaction with description ?1 and a split in account ?2.
pub(crate) const LATEST_WITH_DESCRIPTION_IN: &str = "SELECT t.id FROM split s
    JOIN txn t ON t.id = s.txn_id
    WHERE s.account_id = ?2 AND t.description = ?1 AND t.void_reason IS NULL
    ORDER BY s.ord_post_date DESC, s.ord_entered_at DESC, s.txn_id DESC LIMIT 1";

pub(crate) const SELECT_ACCOUNT_SCALES: &str = "SELECT a.id, c.scale
    FROM account a JOIN commodity c ON c.id = a.commodity_id ORDER BY a.id";

// --- integrity check (DOM-BOOK rule 20, DOM-DATA-MODEL 3.4) ---

pub(crate) const SELECT_TXN_IDS: &str = "SELECT id FROM txn ORDER BY id";

pub(crate) const REPAIR_ORDERING_COPIES: &str = "UPDATE split SET
    ord_post_date = (SELECT t.post_date FROM txn t WHERE t.id = split.txn_id),
    ord_entered_at = (SELECT t.entered_at FROM txn t WHERE t.id = split.txn_id)
    WHERE EXISTS (SELECT 1 FROM txn t WHERE t.id = split.txn_id
                  AND (t.post_date <> split.ord_post_date OR t.entered_at <> split.ord_entered_at))";

pub(crate) const SELECT_CHECKPOINT_ROWS: &str = "SELECT ordinal, txn_id, split_id, balance
    FROM account_checkpoint WHERE account_id = ?1 ORDER BY ordinal";

/// A page of the history, newest first; every filter is optional (NULL means "any").
/// One account an entry touched (FEAT-HISTORY 8).
pub(crate) const INSERT_HISTORY_ACCOUNT: &str =
    "INSERT INTO history_entry_account (entry_seq, account_id, reconciled) VALUES (?1, ?2, ?3)";

/// The row columns of an entry (as in `SELECT_HISTORY_ROWS`), for the entry `e`.
macro_rules! history_row_columns {
    () => {
        "e.seq, e.id, e.recorded_at, e.kind, e.command, e.origin, e.summary_key,
    e.summary_params, e.target_seq,
    (SELECT count(*) FROM history_change c WHERE c.entry_seq = e.seq),
    e.kind = 'command'
      AND (SELECT count(*) FROM history_entry u WHERE u.target_seq = e.seq AND u.kind = 'undo')
        > (SELECT count(*) FROM history_entry r WHERE r.target_seq = e.seq AND r.kind = 'redo'),
    e.details IS NOT NULL"
    };
}

/// The filters of the book-wide history (FEAT-HISTORY 3.2 and 6), shared by the page and
/// the newer count. Parameters: ?2 from, ?3 to, ?4 origin, ?5 command, ?6 whether the
/// Type filter is set, ?7–?9 its entity types, ?10 whether it includes audit entries,
/// ?11 account, ?12 reconciled-since.
macro_rules! history_filters {
    () => {
        "
      AND (?2 IS NULL OR e.recorded_at >= ?2)
      AND (?3 IS NULL OR e.recorded_at < ?3)
      AND (?4 IS NULL OR e.origin = ?4)
      AND (?5 IS NULL OR e.command = ?5)
      AND (?6 IS NULL
           OR EXISTS (SELECT 1 FROM history_change c
                      WHERE c.entry_seq = e.seq AND c.entity_type IN (?7, ?8, ?9))
           OR (?10 = 1 AND e.kind = 'audit'))
      AND (?11 IS NULL
           OR EXISTS (SELECT 1 FROM history_entry_account a
                      WHERE a.account_id = ?11 AND a.entry_seq = e.seq
                        AND (?12 IS NULL OR (a.reconciled = 1 AND a.entry_seq > ?12))))"
    };
}

/// A page of the book-wide history, newest first, with each entry's number of changes
/// and whether it is undone (more undo than redo entries target a command entry).
pub(crate) const SELECT_HISTORY_ROWS: &str = concat!(
    "SELECT ",
    history_row_columns!(),
    " FROM history_entry e
    WHERE (?1 IS NULL OR e.seq < ?1)",
    history_filters!(),
    "
    ORDER BY e.seq DESC LIMIT ?13"
);

/// The number of entries newer than ?1 that match the filters.
pub(crate) const COUNT_HISTORY_NEWER: &str = concat!(
    "SELECT count(*) FROM history_entry e WHERE e.seq > ?1",
    history_filters!()
);

/// One entry as a row.
pub(crate) const SELECT_HISTORY_ROW: &str = concat!(
    "SELECT ",
    history_row_columns!(),
    " FROM history_entry e WHERE e.seq = ?1"
);

/// The entries that touched one entity, newest first, older than ?3 (FEAT-HISTORY 5.2).
pub(crate) const SELECT_HISTORY_FOR_ENTITY_PAGE: &str = concat!(
    "SELECT ",
    history_row_columns!(),
    " FROM history_entry e
    WHERE e.seq IN (SELECT c.entry_seq FROM history_change c
                    WHERE c.entity_type = ?1 AND c.entity_id = ?2)
      AND (?3 IS NULL OR e.seq < ?3)
    ORDER BY e.seq DESC LIMIT ?4"
);

/// The changes of one entity within one entry, in recorded order.
pub(crate) const SELECT_HISTORY_CHANGES_OF_ENTITY: &str = "SELECT entity_type, entity_id, before,
    after FROM history_change WHERE entry_seq = ?1 AND entity_type = ?2 AND entity_id = ?3
    ORDER BY position";

/// A page of one entry's changes, in recorded order (FEAT-HISTORY 4.4).
pub(crate) const SELECT_HISTORY_CHANGES_PAGE: &str = "SELECT entity_type, entity_id, before, after
    FROM history_change WHERE entry_seq = ?1 ORDER BY position LIMIT ?2 OFFSET ?3";

/// The number of changes of one entry.
pub(crate) const COUNT_HISTORY_CHANGES: &str =
    "SELECT count(*) FROM history_change WHERE entry_seq = ?1";

/// One entry's changes by entity type: added (no before), changed, removed (no after).
pub(crate) const SELECT_HISTORY_CHANGE_COUNTS: &str = "SELECT entity_type,
    count(*) FILTER (WHERE before IS NULL),
    count(*) FILTER (WHERE before IS NOT NULL AND after IS NOT NULL),
    count(*) FILTER (WHERE after IS NULL)
    FROM history_change WHERE entry_seq = ?1 GROUP BY entity_type ORDER BY entity_type";

/// Whether one entry changed one entity.
pub(crate) const SELECT_HISTORY_ENTRY_TOUCHES: &str = "SELECT EXISTS (SELECT 1 FROM history_change
    WHERE entry_seq = ?1 AND entity_type = ?2 AND entity_id = ?3)";

/// Removes a prefix of the history: every entry up to the newest one recorded before ?1,
/// but never entry ?2 or later. By `seq`, not by time: after the clock went backwards an
/// entry recorded "earlier" may come later, and removing it alone would leave the history
/// with holes (DOM-HISTORY-AC12).
pub(crate) const DELETE_HISTORY_BEFORE: &str = "DELETE FROM history_entry
    WHERE seq < ?2
      AND seq <= coalesce((SELECT max(seq) FROM history_entry WHERE recorded_at < ?1), 0)";

/// The number of entries `DELETE_HISTORY_BEFORE` would remove with cutoff ?1.
pub(crate) const COUNT_HISTORY_BEFORE: &str = "SELECT count(*) FROM history_entry
    WHERE seq <= coalesce((SELECT max(seq) FROM history_entry WHERE recorded_at < ?1), 0)";

pub(crate) const SELECT_LOWEST_SEQ: &str = "SELECT coalesce(min(seq), 0) FROM history_entry";

pub(crate) const SET_HISTORY_FLOOR: &str =
    "UPDATE book_meta SET history_floor_seq = ?1 WHERE id = 1";

/// The highest checkpoint with the place of the split it ends at.
pub(crate) const SELECT_TOP_CHECKPOINT_WITH_PLACE: &str = "SELECT c.ordinal, c.balance,
    s.ord_post_date, s.ord_entered_at, s.txn_id, s.position
    FROM account_checkpoint c JOIN split s ON s.id = c.split_id
    WHERE c.account_id = ?1 ORDER BY c.ordinal DESC LIMIT 1";

/// The highest checkpoint ending at a split dated on or before ?2.
pub(crate) const SELECT_CHECKPOINT_ON_OR_BEFORE_DATE: &str = "SELECT c.ordinal, c.balance,
    s.ord_post_date, s.ord_entered_at, s.txn_id, s.position
    FROM account_checkpoint c JOIN split s ON s.id = c.split_id
    WHERE c.account_id = ?1 AND s.ord_post_date <= ?2 ORDER BY c.ordinal DESC LIMIT 1";

/// The highest checkpoint ending at a split placed before the transaction place ?2–?4.
pub(crate) const SELECT_CHECKPOINT_BEFORE_KEY: &str = "SELECT c.ordinal, c.balance,
    s.ord_post_date, s.ord_entered_at, s.txn_id, s.position
    FROM account_checkpoint c JOIN split s ON s.id = c.split_id
    WHERE c.account_id = ?1 AND (s.ord_post_date, s.ord_entered_at, s.txn_id) < (?2, ?3, ?4)
    ORDER BY c.ordinal DESC LIMIT 1";

/// Up to ?6 splits placed after the split place ?2–?5, in order.
pub(crate) const SELECT_SPLITS_AFTER_PLACE: &str = "SELECT txn_id, id, amount, ord_post_date,
    ord_entered_at FROM split
    WHERE account_id = ?1 AND (ord_post_date, ord_entered_at, txn_id, position) > (?2, ?3, ?4, ?5)
    ORDER BY ord_post_date, ord_entered_at, txn_id, position LIMIT ?6";

/// Up to ?2 splits of the account from the start, in order.
pub(crate) const SELECT_SPLITS_FROM_START: &str = "SELECT txn_id, id, amount, ord_post_date,
    ord_entered_at FROM split WHERE account_id = ?1
    ORDER BY ord_post_date, ord_entered_at, txn_id, position LIMIT ?2";

/// How many splits (at most ?6) lie after the split place ?2–?5.
pub(crate) const COUNT_SPLITS_AFTER_PLACE: &str = "SELECT count(*) FROM (SELECT 1 FROM split
    WHERE account_id = ?1 AND (ord_post_date, ord_entered_at, txn_id, position) > (?2, ?3, ?4, ?5)
    LIMIT ?6)";

/// How many splits (at most ?2) the account has.
pub(crate) const COUNT_SPLITS_LIMITED: &str =
    "SELECT count(*) FROM (SELECT 1 FROM split WHERE account_id = ?1 LIMIT ?2)";

/// The amounts after the split place ?2–?5 dated on or before ?6 (summed in Rust).
pub(crate) const AMOUNTS_AFTER_PLACE_ON_OR_BEFORE_DATE: &str = "SELECT amount FROM split
    WHERE account_id = ?1 AND (ord_post_date, ord_entered_at, txn_id, position) > (?2, ?3, ?4, ?5)
      AND ord_post_date <= ?6";

pub(crate) const AMOUNTS_ON_OR_BEFORE_DATE: &str =
    "SELECT amount FROM split WHERE account_id = ?1 AND ord_post_date <= ?2";

/// The amounts after the split place ?2–?5 and before the transaction place ?6–?8.
pub(crate) const AMOUNTS_AFTER_PLACE_BEFORE_KEY: &str = "SELECT amount FROM split
    WHERE account_id = ?1 AND (ord_post_date, ord_entered_at, txn_id, position) > (?2, ?3, ?4, ?5)
      AND (ord_post_date, ord_entered_at, txn_id) < (?6, ?7, ?8)";

pub(crate) const AMOUNTS_BEFORE_KEY: &str = "SELECT amount FROM split
    WHERE account_id = ?1 AND (ord_post_date, ord_entered_at, txn_id) < (?2, ?3, ?4)";

// Rewriting a book file (FEAT-BOOK-ENCRYPTION 7).
pub(crate) const REWRITE_EXPORT: &str = "SELECT sqlcipher_export('rewrite')";
pub(crate) const REWRITE_MARK_CLEAN: &str =
    "UPDATE rewrite.book_meta SET clean_close = 1 WHERE id = 1";
pub(crate) const LIST_TABLES: &str = "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name";

/// Counts the rows of `table`, a name read from `sqlite_master`.
pub(crate) fn count_rows(table: &str) -> String {
    format!("SELECT count(*) FROM \"{}\"", table.replace('"', "\"\""))
}

// --- statement matching ---

/// One account's splits in a date range, with their transactions' fields.
pub(crate) const MATCH_SPLITS: &str = "SELECT s.id, s.txn_id, t.post_date, t.entered_at, s.amount,
    c.scale, t.description, t.number, s.bank_ref, t.void_reason IS NOT NULL,
    s.reconcile_state = 'reconciled'
    FROM split s JOIN txn t ON t.id = s.txn_id
    JOIN account a ON a.id = s.account_id JOIN commodity c ON c.id = a.commodity_id
    WHERE s.account_id = ?1 AND s.ord_post_date >= ?2 AND s.ord_post_date <= ?3
    ORDER BY s.ord_post_date, s.ord_entered_at, s.txn_id, s.position";

/// The bank references among a JSON array of candidates that an account's splits carry.
pub(crate) const BANK_REFS_IN: &str = "SELECT DISTINCT bank_ref FROM split
    WHERE account_id = ?1 AND bank_ref IN (SELECT value FROM json_each(?2))";

// The text index (DOM-DATA-MODEL 3 rule 5). Bound parameters only.

pub(crate) const SELECT_TXN_TEXT: &str = "SELECT description, number, notes FROM txn WHERE id = ?1";

pub(crate) const SELECT_MEMOS_OF_TXN: &str = "SELECT memo FROM split WHERE txn_id = ?1";

pub(crate) const INSERT_TEXT_WORD: &str = "INSERT OR IGNORE INTO text_word (word) VALUES (?1)";

pub(crate) const SELECT_TEXT_WORD_ID: &str = "SELECT id FROM text_word WHERE word = ?1";

pub(crate) const INSERT_TEXT_TRIGRAM: &str =
    "INSERT OR IGNORE INTO text_trigram (trigram, word_id) VALUES (?1, ?2)";

pub(crate) const INSERT_TEXT_POSTING: &str =
    "INSERT OR IGNORE INTO text_posting (word_id, txn_id) VALUES (?1, ?2)";

pub(crate) const SELECT_POSTED_WORD_IDS: &str =
    "SELECT word_id FROM text_posting WHERE txn_id = ?1";

pub(crate) const DELETE_TEXT_POSTINGS_OF_TXN: &str = "DELETE FROM text_posting WHERE txn_id = ?1";

pub(crate) const DELETE_TEXT_WORD_IF_UNUSED: &str = "DELETE FROM text_word WHERE id = ?1
    AND NOT EXISTS (SELECT 1 FROM text_posting WHERE word_id = ?1)";

pub(crate) const SELECT_ALL_TXN_IDS: &str = "SELECT id FROM txn";

pub(crate) const SELECT_STORED_TEXT_WORDS: &str = "SELECT word FROM text_word";

pub(crate) const SELECT_STORED_TEXT_POSTINGS: &str = "SELECT w.word, p.txn_id
    FROM text_posting p JOIN text_word w ON w.id = p.word_id";

pub(crate) const SELECT_STORED_TEXT_TRIGRAMS: &str = "SELECT t.trigram, w.word
    FROM text_trigram t JOIN text_word w ON w.id = t.word_id";

pub(crate) const DELETE_ALL_TEXT_POSTINGS: &str = "DELETE FROM text_posting";

pub(crate) const DELETE_ALL_TEXT_TRIGRAMS: &str = "DELETE FROM text_trigram";

pub(crate) const DELETE_ALL_TEXT_WORDS: &str = "DELETE FROM text_word";

pub(crate) const SELECT_TEXT_WORDS_OF_TXN: &str = "SELECT w.word
    FROM text_posting p JOIN text_word w ON w.id = p.word_id
    WHERE p.txn_id = ?1 ORDER BY w.word";

pub(crate) const SELECT_TEXT_VOCABULARY: &str = "SELECT word FROM text_word ORDER BY word";

// --- Reads of the text index and the search scan (FEAT-SEARCH 8.3, FEAT-IMPORT-RULES 6.2) ---
// Only `instr` and bound parameters: no pattern matching on user text.

/// Transactions posting a word that contains ?2 and has all of the ?3 distinct trigrams
/// in the JSON array ?1.
pub(crate) const TEXT_PART_CANDIDATES: &str = "SELECT DISTINCT p.txn_id FROM text_posting p
    JOIN text_word w ON w.id = p.word_id
    WHERE instr(w.word, ?2) > 0 AND w.id IN (SELECT word_id FROM text_trigram
      WHERE trigram IN (SELECT value FROM json_each(?1))
      GROUP BY word_id HAVING count(*) = ?3)";

/// The same for a part shorter than a trigram: every word of the vocabulary.
pub(crate) const TEXT_SHORT_PART_CANDIDATES: &str = "SELECT DISTINCT p.txn_id FROM text_posting p
    JOIN text_word w ON w.id = p.word_id WHERE instr(w.word, ?1) > 0";

pub(crate) const TEXT_WORDS_BY_LENGTH: &str =
    "SELECT word FROM text_word WHERE length(word) BETWEEN ?1 AND ?2 ORDER BY word";

pub(crate) const TEXT_TXNS_WITH_WORDS: &str = "SELECT DISTINCT p.txn_id FROM text_posting p
    JOIN text_word w ON w.id = p.word_id
    WHERE w.word IN (SELECT value FROM json_each(?1))";

pub(crate) const TEXT_TRIGRAM_COUNT: &str = "SELECT count(*) FROM text_trigram WHERE trigram = ?1";

pub(crate) const TEXT_TXNS_WITH_TRIGRAMS: &str = "SELECT DISTINCT p.txn_id FROM text_posting p
    WHERE p.word_id IN (SELECT word_id FROM text_trigram
      WHERE trigram IN (SELECT value FROM json_each(?1)))";

/// The transactions in the JSON array ?1, in canonical order.
pub(crate) const PAST_TXNS: &str = "SELECT id, post_date, entered_at, description, notes,
    void_reason IS NOT NULL FROM txn WHERE id IN (SELECT value FROM json_each(?1))
    ORDER BY post_date, entered_at, id";

pub(crate) const PAST_TXN_ACCOUNTS: &str = "SELECT txn_id, account_id FROM split
    WHERE txn_id IN (SELECT value FROM json_each(?1)) ORDER BY txn_id, position";

/// The splits of the transactions of a scan, in canonical order then split position. ?1 and
/// ?2 are the period ends, ?3 a JSON array of accounts and ?4 one of transaction ids
/// (each NULL for no restriction).
pub(crate) const SCAN_SPLITS: &str = "SELECT t.id, t.post_date, t.entered_at, t.currency_id,
    t.description, t.number, t.notes, t.void_reason IS NOT NULL, s.account_id, s.amount,
    s.value, s.void_amount, s.void_value, s.memo, s.reconcile_state, s.reconciled_on,
    ac.scale, tc.scale
    FROM txn t JOIN split s ON s.txn_id = t.id
    JOIN account a ON a.id = s.account_id JOIN commodity ac ON ac.id = a.commodity_id
    JOIN commodity tc ON tc.id = t.currency_id
    WHERE (?1 IS NULL OR t.post_date >= ?1) AND (?2 IS NULL OR t.post_date <= ?2)
      AND (?3 IS NULL OR EXISTS (SELECT 1 FROM split x WHERE x.txn_id = t.id
        AND x.account_id IN (SELECT value FROM json_each(?3))))
      AND (?4 IS NULL OR t.id IN (SELECT value FROM json_each(?4)))
    ORDER BY t.post_date, t.entered_at, t.id, s.position";

// --- reports (FEAT-REPORTS-BASIC, decision 8): decimals are summed in Rust, not here ---

pub(crate) const REPORT_FLOWS: &str = "SELECT s.account_id, t.post_date, t.currency_id,
        s.amount, s.value, ac.scale, tc.scale
    FROM split s
    JOIN txn t ON t.id = s.txn_id
    JOIN account a ON a.id = s.account_id
    JOIN commodity ac ON ac.id = a.commodity_id
    JOIN commodity tc ON tc.id = t.currency_id
    WHERE a.class IN ('income', 'expense') AND t.void_reason IS NULL
        AND t.post_date BETWEEN ?1 AND ?2
    ORDER BY t.post_date, s.account_id, t.currency_id";

pub(crate) const REPORT_OLDEST_POST_DATE: &str = "SELECT MIN(post_date) FROM txn";

pub(crate) const REPORT_TXN_COUNT: &str =
    "SELECT COUNT(*) FROM txn WHERE (?1 IS NULL OR post_date >= ?1) AND post_date <= ?2";

pub(crate) const SELECT_RECENT_TXN_IDS: &str =
    "SELECT id FROM txn ORDER BY entered_at DESC, id DESC LIMIT ?1";
