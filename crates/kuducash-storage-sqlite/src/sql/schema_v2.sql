-- KuduCash book format version 2 (DOM-DATA-MODEL §2 and §3).
-- Decimal columns are canonical TEXT; SQL never compares or computes with them (§1.3).

CREATE TABLE book_meta (
    id INTEGER NOT NULL PRIMARY KEY CHECK (id = 1),
    book_id TEXT NOT NULL,
    name TEXT NOT NULL,
    created_at TEXT NOT NULL,
    created_with TEXT NOT NULL,
    clean_close INTEGER NOT NULL CHECK (clean_close IN (0, 1)),
    history_floor_seq INTEGER NOT NULL
) STRICT;

CREATE TABLE commodity (
    id TEXT NOT NULL PRIMARY KEY,
    namespace TEXT NOT NULL,
    symbol TEXT NOT NULL,
    symbol_key TEXT NOT NULL,
    name TEXT NOT NULL,
    scale INTEGER NOT NULL CHECK (scale BETWEEN 0 AND 18),
    -- Online price lookup (DOM-PRICE-PROVIDER 2). No foreign key to price_provider: a
    -- dangling provider id is allowed and shown as "provider missing".
    isin TEXT,
    price_provider_id TEXT,
    -- A JSON array of [key, value] pairs, in the order the user gave them.
    provider_params TEXT NOT NULL DEFAULT '[]',
    UNIQUE (namespace, symbol_key)
) STRICT;

-- Price providers (DOM-PRICE-PROVIDER 1). They write no history entries.
CREATE TABLE price_provider (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    name_key TEXT NOT NULL UNIQUE,
    source TEXT NOT NULL,
    -- A JSON array of ASCII host names.
    allowed_hosts TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

CREATE TABLE book_settings (
    id INTEGER NOT NULL PRIMARY KEY CHECK (id = 1),
    default_currency_id TEXT NOT NULL REFERENCES commodity (id),
    fiscal_year_start TEXT NOT NULL
        CHECK (fiscal_year_start GLOB '[01][0-9]-[0-3][0-9]' AND fiscal_year_start <> '02-29'),
    price_policy TEXT NOT NULL CHECK (price_policy IN ('nearest_in_time', 'latest_on_or_before')),
    stale_threshold_securities_days INTEGER NOT NULL
        CHECK (stale_threshold_securities_days BETWEEN 0 AND 3650),
    stale_threshold_currencies_days INTEGER NOT NULL
        CHECK (stale_threshold_currencies_days BETWEEN 0 AND 3650)
) STRICT;

CREATE TABLE account (
    id TEXT NOT NULL PRIMARY KEY,
    parent_id TEXT REFERENCES account (id),
    name TEXT NOT NULL,
    name_key TEXT NOT NULL,
    class TEXT NOT NULL CHECK (class IN ('asset', 'liability', 'equity', 'income', 'expense')),
    kind TEXT NOT NULL CHECK (kind IN ('bank', 'cash', 'investment', 'receivable', 'credit_card',
                                       'loan', 'payable', 'opening_balance', 'category', 'other')),
    commodity_id TEXT NOT NULL REFERENCES commodity (id),
    placeholder INTEGER NOT NULL CHECK (placeholder IN (0, 1)),
    hidden INTEGER NOT NULL CHECK (hidden IN (0, 1)),
    code TEXT,
    description TEXT,
    notes TEXT,
    last_statement_date TEXT,
    last_statement_balance TEXT,
    pending_statement_date TEXT,
    pending_statement_balance TEXT,
    statement_ref TEXT,
    csv_layout TEXT,
    UNIQUE (parent_id, name_key),
    CHECK ((last_statement_date IS NULL) = (last_statement_balance IS NULL)),
    CHECK ((pending_statement_date IS NULL) = (pending_statement_balance IS NULL))
) STRICT;

-- NULLs don't collide in UNIQUE constraints, so top-level names need their own index.
CREATE UNIQUE INDEX account_top_level_name ON account (name_key) WHERE parent_id IS NULL;
CREATE UNIQUE INDEX account_one_opening_balance ON account (commodity_id)
    WHERE kind = 'opening_balance';

CREATE TABLE txn (
    id TEXT NOT NULL PRIMARY KEY,
    currency_id TEXT NOT NULL REFERENCES commodity (id),
    post_date TEXT NOT NULL CHECK (post_date BETWEEN '1900-01-01' AND '9999-12-31'),
    entered_at TEXT NOT NULL,
    number TEXT,
    description TEXT NOT NULL,
    notes TEXT,
    void_reason TEXT,
    voided_at TEXT,
    CHECK ((void_reason IS NULL) = (voided_at IS NULL))
) STRICT;

CREATE INDEX txn_canonical_order ON txn (post_date, entered_at, id);
CREATE INDEX txn_entered_order ON txn (entered_at, id);

CREATE TABLE split (
    id TEXT NOT NULL PRIMARY KEY,
    txn_id TEXT NOT NULL REFERENCES txn (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    account_id TEXT NOT NULL REFERENCES account (id),
    value TEXT NOT NULL,
    amount TEXT NOT NULL,
    memo TEXT NOT NULL,
    action TEXT,
    reconcile_state TEXT NOT NULL
        CHECK (reconcile_state IN ('not_reconciled', 'cleared', 'reconciled')),
    reconciled_on TEXT,
    void_value TEXT,
    void_amount TEXT,
    ord_post_date TEXT NOT NULL,
    ord_entered_at TEXT NOT NULL,
    bank_ref TEXT,
    UNIQUE (txn_id, position),
    CHECK ((reconcile_state = 'reconciled') = (reconciled_on IS NOT NULL)),
    CHECK ((void_value IS NULL) = (void_amount IS NULL))
) STRICT;

CREATE INDEX split_register_order ON split (account_id, ord_post_date, ord_entered_at, txn_id);
CREATE INDEX split_bank_ref_idx ON split (account_id, bank_ref) WHERE bank_ref IS NOT NULL;

CREATE TABLE price (
    id TEXT NOT NULL PRIMARY KEY,
    commodity_id TEXT NOT NULL REFERENCES commodity (id),
    currency_id TEXT NOT NULL REFERENCES commodity (id),
    date TEXT NOT NULL,
    value TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('user', 'transaction', 'import', 'online')),
    -- No cascade: a transaction's derived prices are removed explicitly (and recorded).
    txn_id TEXT REFERENCES txn (id),
    entered_at TEXT NOT NULL,
    CHECK (commodity_id <> currency_id),
    CHECK ((source = 'transaction') = (txn_id IS NOT NULL))
) STRICT;

CREATE UNIQUE INDEX price_one_per_source ON price (commodity_id, currency_id, date, source)
    WHERE source IN ('user', 'import', 'online');
CREATE INDEX price_pair_date ON price (commodity_id, currency_id, date);
CREATE INDEX price_txn ON price (txn_id);

CREATE TABLE history_entry (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    recorded_at TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('command', 'undo', 'redo', 'audit')),
    command TEXT NOT NULL,
    origin TEXT NOT NULL
        CHECK (origin IN ('desktop', 'web', 'system') OR origin GLOB 'import:?*'),
    summary_key TEXT NOT NULL,
    summary_params TEXT NOT NULL,
    target_seq INTEGER,
    -- What the entry keeps beyond its summary, as versioned JSON: an import's report
    -- (FEAT-IMPORT-GNUCASH 12.4).
    details TEXT
) STRICT;

CREATE INDEX history_entry_recorded_at ON history_entry (recorded_at);
CREATE INDEX history_entry_target ON history_entry (target_seq);

CREATE TABLE history_change (
    entry_seq INTEGER NOT NULL REFERENCES history_entry (seq) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    entity_type TEXT NOT NULL CHECK (entity_type IN ('account', 'commodity', 'transaction',
                                                     'price', 'book_settings', 'book_meta')),
    entity_id TEXT NOT NULL,
    before TEXT,
    after TEXT,
    PRIMARY KEY (entry_seq, position)
) STRICT;

CREATE INDEX history_change_entity ON history_change (entity_type, entity_id, entry_seq);

-- The accounts each entry touched (FEAT-HISTORY 8): the account itself, or a split of a
-- transaction before or after the change. `reconciled` is 1 when such a split was
-- Reconciled. No foreign key to account: deleted accounts keep their history.
CREATE TABLE history_entry_account (
    entry_seq INTEGER NOT NULL REFERENCES history_entry (seq) ON DELETE CASCADE,
    account_id TEXT NOT NULL,
    reconciled INTEGER NOT NULL CHECK (reconciled IN (0, 1)),
    PRIMARY KEY (account_id, entry_seq)
) STRICT, WITHOUT ROWID;

CREATE INDEX history_entry_account_entry ON history_entry_account (entry_seq);
CREATE INDEX history_entry_account_reconciled ON history_entry_account (account_id, entry_seq)
    WHERE reconciled = 1;

-- Derived data (§3): rebuilt on demand, never part of the history.
CREATE TABLE account_checkpoint (
    account_id TEXT NOT NULL REFERENCES account (id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    txn_id TEXT NOT NULL,
    split_id TEXT NOT NULL,
    balance TEXT NOT NULL,
    PRIMARY KEY (account_id, ordinal)
) STRICT;

-- Derived data (DOM-DATA-MODEL 3 rule 5): the text index of FEAT-SEARCH 8.3 and
-- FEAT-IMPORT-RULES 6.2. Words are folded and split at non-alphanumeric chars.
CREATE TABLE text_word (
    id INTEGER PRIMARY KEY,
    word TEXT NOT NULL UNIQUE
) STRICT;

CREATE INDEX text_word_length ON text_word (length(word));

-- The padded trigrams (FEAT-IMPORT-RULES 2.3) of each word and of each letter run in it.
CREATE TABLE text_trigram (
    trigram TEXT NOT NULL,
    word_id INTEGER NOT NULL REFERENCES text_word (id) ON DELETE CASCADE,
    PRIMARY KEY (trigram, word_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE text_posting (
    word_id INTEGER NOT NULL REFERENCES text_word (id),
    txn_id TEXT NOT NULL REFERENCES txn (id) ON DELETE CASCADE,
    PRIMARY KEY (word_id, txn_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX text_posting_txn ON text_posting (txn_id);
