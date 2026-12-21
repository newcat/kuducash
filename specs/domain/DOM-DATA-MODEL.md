---
id: DOM-DATA-MODEL
title: Persisted data model, connection settings and schema versioning
status: implemented
depends_on:
  [
    DOM-MONEY,
    DOM-BOOK,
    DOM-ACCOUNT,
    DOM-TRANSACTION,
    DOM-PRICE,
    DOM-HISTORY,
    NFR-SECURITY,
  ]
---

## Summary

The contract for what a `.kuducash` file contains. It defines:

- the tables, columns and constraints that store the domain model,
- the connection settings every open book uses,
- how amounts, dates and ids are stored,
- which data is derived (a cache that can be rebuilt),
- how history states are serialised,
- how the schema evolves through forward-only migrations.

ADR 0004 requires the schema to be documented in `specs/domain/`. This is that
document. Every schema change starts as a change to this spec.

## Context & motivation

GnuCash's SQL backend stores amounts as numerator/denominator integer pairs, and its
schema has grown by accretion. KuduCash keeps the file **open and inspectable**: any SQLite
or SQLCipher tool can read it, column values are human-readable, and the schema is
documented here. The domain layer is the source of truth for every rule. The database
adds cheap structural safety nets (types, foreign keys, enumerations, uniqueness) so
that a bug can't silently corrupt a book.

## User stories

- As a user, I want my book to stay readable by standard tools, so that my data is never
  locked in.
- As a user upgrading KuduCash, I want my book to be upgraded safely and completely,
  including its undo history.
- As a developer, I want one documented schema and clear rules for changing it.

## Behaviour

### 1. Storage conventions

1. **Tables are `STRICT`** (SQLite ≥ 3.37, guaranteed by the bundled SQLCipher, ADR 0004),
   so SQLite rejects values of the wrong type.
2. **Ids:** UUIDv7 as lowercase hyphenated `TEXT` (36 characters).
3. **Decimals** (amounts, values, prices, balances) are `TEXT` in the canonical form of
   DOM-MONEY rule 11.
   - Amounts and values have exactly their commodity's scale. Prices have no fixed scale.
   - **SQL never does arithmetic or aggregation on decimal columns.** No `SUM`, `+`,
     `CAST` or numeric comparison: SQLite would convert to binary floating point. All
     money arithmetic happens in Rust with `rust_decimal`. A test enforces this rule
     (AC6).
4. **Calendar dates** are `TEXT` `YYYY-MM-DD`. **Timestamps** are `TEXT` in UTC, ISO 8601
   with milliseconds and `Z` (`2026-11-28T13:05:00.000Z`), so they sort as text.
5. **Booleans** are `INTEGER` `0`/`1` with a `CHECK`.
6. **Enumerations** are `TEXT` in `snake_case` with a `CHECK (… IN (…))` listing every
   allowed value (e.g. `'not_reconciled'`, `'cleared'`, `'reconciled'`).
7. **Normalised keys** for case-insensitive uniqueness (`name_key`, `symbol_key`) are
   computed by the core: Unicode NFC, then full case folding. They are stored next to the
   display value. SQLite's `NOCASE` is ASCII-only and isn't used.
8. **Foreign keys** are declared and enforced (`PRAGMA foreign_keys = ON`).

### 2. Tables

Columns are `NOT NULL` unless marked _null_.

#### 2.1 `book_meta` (exactly one row)

| Column              | Type    | Notes                                                                                          |
| ------------------- | ------- | ---------------------------------------------------------------------------------------------- |
| `id`                | INTEGER | `CHECK (id = 1)`                                                                               |
| `book_id`           | TEXT    | DOM-BOOK rule 1                                                                                |
| `name`              | TEXT    |                                                                                                |
| `created_at`        | TEXT    | Timestamp                                                                                      |
| `created_with`      | TEXT    | KuduCash version                                                                               |
| `clean_close`       | INTEGER | Boolean. Set to 1 on clean close, set to 0 right after opening (DOM-BOOK rule 20)              |
| `history_floor_seq` | INTEGER | Lowest `seq` still in the history after compaction; 0 if never compacted (DOM-HISTORY rule 15) |

The format version is not a column. It is `PRAGMA user_version` (section 5).

#### 2.2 `book_settings` (exactly one row)

| Column                            | Type    | Notes                                      |
| --------------------------------- | ------- | ------------------------------------------ |
| `id`                              | INTEGER | `CHECK (id = 1)`                           |
| `default_currency_id`             | TEXT    | FK `commodity(id)`                         |
| `fiscal_year_start`               | TEXT    | `MM-DD`, not `02-29`                       |
| `price_policy`                    | TEXT    | `nearest_in_time` \| `latest_on_or_before` |
| `stale_threshold_securities_days` | INTEGER | 0–3650                                     |
| `stale_threshold_currencies_days` | INTEGER | 0–3650                                     |

#### 2.3 `commodity`

| Column              | Type    | Notes                                                                                                                              |
| ------------------- | ------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `id`                | TEXT    | Primary key                                                                                                                        |
| `namespace`         | TEXT    | `CURRENCY` or a user namespace (DOM-MONEY rule 1)                                                                                  |
| `symbol`            | TEXT    |                                                                                                                                    |
| `symbol_key`        | TEXT    | Normalised key (1.7)                                                                                                               |
| `name`              | TEXT    |                                                                                                                                    |
| `scale`             | INTEGER | `CHECK (scale BETWEEN 0 AND 18)`                                                                                                   |
| `isin`              | TEXT    | Nullable (DOM-PRICE-PROVIDER 2.1)                                                                                                  |
| `price_provider_id` | TEXT    | Nullable, **no** foreign key: a deleted provider leaves a dangling id that fetching reports as an outcome (DOM-PRICE-PROVIDER 2.3) |
| `provider_params`   | TEXT    | NOT NULL, default `'[]'`: a JSON array of `[key, value]` pairs in order; no params is `[]`                                         |

Unique: (`namespace`, `symbol_key`). Currencies get a row when first used (DOM-MONEY
rule 2).

#### 2.3a `price_provider`

| Column          | Type | Notes                        |
| --------------- | ---- | ---------------------------- |
| `id`            | TEXT | Primary key                  |
| `name`          | TEXT |                              |
| `name_key`      | TEXT | Unique; normalised key (1.7) |
| `source`        | TEXT | The Luau script              |
| `allowed_hosts` | TEXT | A JSON array of host names   |
| `created_at`    | TEXT | UTC timestamp                |
| `updated_at`    | TEXT | UTC timestamp                |

Price providers write no history entries (DOM-PRICE-PROVIDER 1.2).

#### 2.4 `account`

| Column                      | Type        | Notes                                                                                                                                  |
| --------------------------- | ----------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| `id`                        | TEXT        | Primary key                                                                                                                            |
| `parent_id`                 | TEXT _null_ | FK `account(id)`; null = top level                                                                                                     |
| `name`                      | TEXT        |                                                                                                                                        |
| `name_key`                  | TEXT        | Normalised key (1.7)                                                                                                                   |
| `class`                     | TEXT        | `asset` \| `liability` \| `equity` \| `income` \| `expense`                                                                            |
| `kind`                      | TEXT        | `bank` \| `cash` \| `investment` \| `receivable` \| `credit_card` \| `loan` \| `payable` \| `opening_balance` \| `category` \| `other` |
| `commodity_id`              | TEXT        | FK `commodity(id)`                                                                                                                     |
| `placeholder`               | INTEGER     | Boolean                                                                                                                                |
| `hidden`                    | INTEGER     | Boolean                                                                                                                                |
| `code`                      | TEXT _null_ |                                                                                                                                        |
| `description`               | TEXT _null_ |                                                                                                                                        |
| `notes`                     | TEXT _null_ |                                                                                                                                        |
| `last_statement_date`       | TEXT _null_ | FEAT-RECONCILE                                                                                                                         |
| `last_statement_balance`    | TEXT _null_ | Decimal; present exactly when the date is present                                                                                      |
| `pending_statement_date`    | TEXT _null_ |                                                                                                                                        |
| `pending_statement_balance` | TEXT _null_ | Decimal; present exactly when the date is present                                                                                      |
| `statement_ref`             | TEXT _null_ | FEAT-IMPORT-BANK 1.5 (added with its acceptance)                                                                                       |
| `csv_layout`                | TEXT _null_ | JSON document with a `version` field, FEAT-IMPORT-CSV 5.3 (added with its acceptance)                                                  |

- Unique: (`parent_id`, `name_key`) for children, plus a partial unique index on
  `name_key WHERE parent_id IS NULL` for top-level accounts, because `NULL`s don't
  collide in SQLite unique constraints.
- Partial unique index on `commodity_id WHERE kind = 'opening_balance'` (DOM-ACCOUNT
  rule 10).
- Rules that span rows (class matches parent, no cycles, kinds per class, commodity rules)
  are enforced by the domain only.

#### 2.5 `txn` (transactions; `transaction` is an SQL keyword)

| Column        | Type        | Notes                                                 |
| ------------- | ----------- | ----------------------------------------------------- |
| `id`          | TEXT        | Primary key                                           |
| `currency_id` | TEXT        | FK `commodity(id)`                                    |
| `post_date`   | TEXT        | Date, 1900-01-01 to 9999-12-31                        |
| `entered_at`  | TEXT        | Timestamp                                             |
| `number`      | TEXT _null_ |                                                       |
| `description` | TEXT        | May be empty                                          |
| `notes`       | TEXT _null_ |                                                       |
| `void_reason` | TEXT _null_ | Present exactly when voided (DOM-TRANSACTION rule 13) |
| `voided_at`   | TEXT _null_ | Timestamp; present exactly when voided                |

Indexes: (`post_date`, `entered_at`, `id`) for the canonical order, and (`entered_at`,
`id`) for the transactions entered last (FEAT-OVERVIEW).

#### 2.6 `split`

| Column            | Type        | Notes                                            |
| ----------------- | ----------- | ------------------------------------------------ |
| `id`              | TEXT        | Primary key                                      |
| `txn_id`          | TEXT        | FK `txn(id)` `ON DELETE CASCADE`                 |
| `position`        | INTEGER     | Order within the transaction, from 0             |
| `account_id`      | TEXT        | FK `account(id)`                                 |
| `value`           | TEXT        | Decimal, transaction currency                    |
| `amount`          | TEXT        | Decimal, account commodity                       |
| `memo`            | TEXT        | May be empty                                     |
| `action`          | TEXT _null_ |                                                  |
| `reconcile_state` | TEXT        | `not_reconciled` \| `cleared` \| `reconciled`    |
| `reconciled_on`   | TEXT _null_ | Date; present exactly when `reconciled`          |
| `bank_ref`        | TEXT _null_ | FEAT-IMPORT-BANK 6.1 (added with its acceptance) |
| `void_value`      | TEXT _null_ | Original value while voided                      |
| `void_amount`     | TEXT _null_ | Original amount while voided                     |
| `ord_post_date`   | TEXT        | **Derived:** copy of `txn.post_date` (section 3) |
| `ord_entered_at`  | TEXT        | **Derived:** copy of `txn.entered_at`            |

- Unique: (`txn_id`, `position`).
- Index: (`account_id`, `bank_ref`) `WHERE bank_ref IS NOT NULL`, not unique
  (FEAT-IMPORT-BANK 10.2).
- Index: (`account_id`, `ord_post_date`, `ord_entered_at`, `txn_id`). This lets a register
  page in canonical order read one index range without a sort.

#### 2.7 `price`

| Column         | Type        | Notes                                                          |
| -------------- | ----------- | -------------------------------------------------------------- |
| `id`           | TEXT        | Primary key                                                    |
| `commodity_id` | TEXT        | FK `commodity(id)`                                             |
| `currency_id`  | TEXT        | FK `commodity(id)`                                             |
| `date`         | TEXT        | Date                                                           |
| `value`        | TEXT        | Decimal > 0, no fixed scale                                    |
| `source`       | TEXT        | `user` \| `transaction` \| `import` \| `online`                |
| `txn_id`       | TEXT _null_ | FK `txn(id)`; present exactly when the source is `transaction` |
| `entered_at`   | TEXT        | Timestamp                                                      |

- Partial unique index: (`commodity_id`, `currency_id`, `date`, `source`) `WHERE source IN
('user', 'import', 'online')` (DOM-PRICE rule 2).
- Indexes: (`commodity_id`, `currency_id`, `date`) and (`txn_id`).
- `CHECK (commodity_id <> currency_id)`.

#### 2.8 `history_entry`

| Column           | Type           | Notes                                                                                                                             |
| ---------------- | -------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `seq`            | INTEGER        | `PRIMARY KEY AUTOINCREMENT`: strictly increasing and never reused (DOM-HISTORY rule 2)                                            |
| `id`             | TEXT           | UUIDv7, unique                                                                                                                    |
| `recorded_at`    | TEXT           | Timestamp                                                                                                                         |
| `kind`           | TEXT           | `command` \| `undo` \| `redo` \| `audit`                                                                                          |
| `command`        | TEXT           | Command name                                                                                                                      |
| `origin`         | TEXT           | `desktop` \| `web` \| `import:<importer>` \| `system` (`CHECK` on the prefix)                                                     |
| `summary_key`    | TEXT           | Message key (NFR-I18N 7)                                                                                                          |
| `summary_params` | TEXT           | JSON object                                                                                                                       |
| `target_seq`     | INTEGER _null_ | For `undo` and `redo`                                                                                                             |
| `details`        | TEXT _null_    | JSON document of an `audit` entry, e.g. the import report (DOM-HISTORY rule 13; added with the acceptance of FEAT-IMPORT-GNUCASH) |

Indexes: (`recorded_at`), (`target_seq`).

#### 2.9 `history_change`

| Column        | Type        | Notes                                                                                  |
| ------------- | ----------- | -------------------------------------------------------------------------------------- |
| `entry_seq`   | INTEGER     | FK `history_entry(seq)` `ON DELETE CASCADE`                                            |
| `position`    | INTEGER     | Order within the entry                                                                 |
| `entity_type` | TEXT        | `account` \| `commodity` \| `transaction` \| `price` \| `book_settings` \| `book_meta` |
| `entity_id`   | TEXT        |                                                                                        |
| `before`      | TEXT _null_ | JSON state (section 4); null for a creation                                            |
| `after`       | TEXT _null_ | JSON state; null for a deletion                                                        |

Primary key: (`entry_seq`, `position`). Index: (`entity_type`, `entity_id`,
`entry_seq`) for `history_for` (DOM-HISTORY rule 14).

#### 2.10 `history_entry_account`

The accounts each history entry touched, for the Account and reconciled-since filters of
the book-wide history (FEAT-HISTORY 3.2, 6 and 8). It is written in the same SQL
transaction as its entry, from that entry's changes, and never changed afterwards.

| Column       | Type    | Notes                                                                                             |
| ------------ | ------- | ------------------------------------------------------------------------------------------------- |
| `entry_seq`  | INTEGER | FK `history_entry(seq)` `ON DELETE CASCADE`                                                       |
| `account_id` | TEXT    | No FK: a deleted account keeps its history                                                        |
| `reconciled` | INTEGER | 1 when a split of this account was `Reconciled` before or after a transaction change of the entry |

An entry touches an account when it changed the account itself, or a transaction with a
split in the account before or after the change. Primary key: (`account_id`,
`entry_seq`), without rowid. Indexes: (`entry_seq`), and (`account_id`, `entry_seq`)
where `reconciled = 1`.

### 3. Derived data

1. **Derived data is a cache.** It can be dropped and rebuilt from the tables above at any
   time, it is never written to the history, and it never decides a domain outcome.
2. **Ordering copies:** `split.ord_post_date` and `split.ord_entered_at` are maintained by
   the storage layer in the same SQL transaction as every change to a transaction.
3. **Balance checkpoints** (`account_checkpoint`): for each account, the cumulative
   balance after every 1,024th split in canonical order (`account_id`, `ordinal`,
   `txn_id`, `split_id`, `balance` as decimal TEXT). Primary key (`account_id`, `ordinal`);
   `account_id` is a foreign key to `account(id)` with cascade.
   - A running balance at any position is the nearest checkpoint plus at most 1,023 split
     amounts, added in Rust. This keeps register paging, "Go to date" and balances fast
     (NFR-PERFORMANCE) without SQL arithmetic.
   - A change at some position invalidates that account's checkpoints from there on, and
     they're recomputed lazily before the next read that needs them.
4. **Integrity of derived data:** the full integrity check (DOM-BOOK rule 20) rebuilds all
   derived data and compares it with what was stored. A mismatch is repaired and reported
   in the result, not treated as `Damaged`.
5. **Text index:** a trigram index over each transaction's description, number, notes and
   memos, used by FEAT-SEARCH and FEAT-IMPORT-RULES. It is maintained by the storage layer
   in the same SQL transaction as every change to a transaction. Words are folded and
   split at characters that aren't letters or digits. It has three tables:

   | Table          | Columns                                                         | Keys and indexes                                                                          |
   | -------------- | --------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
   | `text_word`    | `id` INTEGER, `word` TEXT                                       | Primary key `id`; `word` unique; index on `length(word)`                                  |
   | `text_trigram` | `trigram` TEXT, `word_id` INTEGER (FK `text_word(id)`, cascade) | Primary key (`trigram`, `word_id`), without rowid                                         |
   | `text_posting` | `word_id` INTEGER (FK `text_word(id)`), `txn_id` TEXT           | Primary key (`word_id`, `txn_id`), without rowid; index on `txn_id`; FK `txn(id)` cascade |

   `text_trigram` holds the padded trigrams (FEAT-IMPORT-RULES 2.3) of each word and of
   each run of letters in it; `text_posting` says which transactions contain each word.

### 4. Serialised states in the history

1. `history_change.before`/`after` hold **JSON objects** describing one entity in the
   current schema. Field names are the column names of section 2 (without the derived
   columns), decimals and dates use the same string forms, and booleans are JSON
   booleans.
2. A **transaction** state contains its `txn` fields plus `"splits"`: an array of split
   objects in `position` order. Transaction prices aren't part of the transaction state.
   They appear as separate `price` changes in the same entry (DOM-HISTORY rule 3).
3. The JSON is **canonical**: keys in schema order, no insignificant whitespace. This makes
   equal states equal as text, which DOM-HISTORY rule 8 relies on to compare the current
   state with the recorded "after" state.
4. A **commodity** state also contains `isin`, `price_provider_id` and `provider_params`
   (section 2.3).
5. `summary_params` holds only what the summary message needs (names, formatted amounts as
   decimal strings with their commodity id, dates). These are user data, so they are
   never logged (NFR-SECURITY 9).

### 5. Format version and migrations

1. `PRAGMA user_version` holds the **format version**, which starts at **1**. Version **2** adds the price-lookup columns of `commodity` and the table `price_provider`. Unencrypted
   books also carry `PRAGMA application_id = 0x4B554455` (DOM-BOOK rule 6).
2. Each KuduCash release knows the highest format version it supports, _Vmax_. A book with
   `user_version` > _Vmax_ is `TooNew`, and one with a lower version is `NeedsMigration`
   (DOM-BOOK rule 11).
3. **Migrations** are numbered steps _N → N+1_, written in Rust, and embedded in the
   binary. Each step:
   - changes the schema and transforms existing data;
   - **transforms stored history states** (section 4) to the new shape, or declares that
     they're unaffected;
   - drops derived data that the change affects (it's rebuilt later).
4. All pending steps run in **one SQL transaction**, after the backup (DOM-BOOK rule 17).
   Afterwards, `user_version` is set to the new version and the integrity check runs.
5. Migrations are **forward only**. There are no downgrades.
6. **Fixtures:** for every format version _N_, `tests/fixtures/books/v<N>.kuducash` (synthetic
   data covering every table, including voids, prices of every source, undo/redo and audit
   entries) is committed when _N_ is introduced and never changed afterwards. Tests
   migrate each fixture to _Vmax_ and verify data, history states and undo (ADR 0004).
7. **Migration v1 → v2** adds the three `commodity` columns and the table `price_provider`.
   It transforms stored commodity states by adding `isin` and `price_provider` as absent
   and `provider_params` as empty. The fixture `tests/fixtures/books/v2.kuducash` holds
   providers, commodities with each lookup field, a dangling `price_provider_id` and
   `Online` prices. _Vmax_ is 2.
8. Changing the schema requires, in the same change: an edit to this spec, a migration, a
   new fixture, and an increment of _Vmax_.

### 6. Connection settings

Every open book uses **one connection** owned by the core. Queries and commands on a book
are serialised through it. Right after opening, the connection is configured in this
order:

1. `PRAGMA key` (encrypted books only, ADR 0010), followed by a read of `user_version` to
   detect `WrongKey`.
2. `PRAGMA foreign_keys = ON`
3. `PRAGMA journal_mode = WAL`
4. `PRAGMA synchronous = FULL` (DOM-BOOK rule 16)
5. `PRAGMA locking_mode = EXCLUSIVE`. This holds the single-writer lock for as long as the
   connection is open, and the operating system releases it when the process ends
   (DOM-BOOK rules 14 and 15). In exclusive mode, WAL needs no `-shm` file.
6. `PRAGMA temp_store = MEMORY` (ADR 0010)
7. `PRAGMA secure_delete = ON`, so deleted data (deleted transactions, compacted history)
   is overwritten in the file instead of left in free pages (DOM-HISTORY rule 15).

The core may register custom SQLite functions, such as an ICU collation for sorting names
(NFR-I18N 8.2). They may never be required to _read_ the data: the file stays readable by
plain SQLite or SQLCipher tools.

### 7. What the file never contains

App preferences (DOM-BOOK rule 4), passphrases, keys, recovery keys, session data
(NFR-SECURITY), drafts (UX-APP-SHELL 4.6), and locale settings (NFR-I18N 1.6).

## Acceptance criteria

- **DOM-DATA-MODEL-AC1**: Given a newly created unencrypted book, then `user_version` is 1,
  `application_id` is `0x4B554455`, every table in section 2 exists as `STRICT` with the
  listed columns, and `book_meta` and `book_settings` have exactly one row.
- **DOM-DATA-MODEL-AC2**: Given an open book, then `foreign_keys`, `journal_mode`,
  `synchronous`, `locking_mode`, `temp_store` and `secure_delete` report the values of
  section 6.
- **DOM-DATA-MODEL-AC3**: Given a direct SQL insert of a split whose `account_id` doesn't
  exist, or a `reconcile_state` of `'done'`, then SQLite rejects it. Given a direct SQL
  insert of an `INTEGER` into `split.value`, then it is stored as TEXT, never as INTEGER or
  REAL.
- **DOM-DATA-MODEL-AC4**: Given two top-level accounts named "Cash" and "cash", when the
  second is inserted directly via SQL with the core-computed `name_key`, then the partial
  unique index rejects it. Given two `opening_balance` accounts for EUR, then the second is
  rejected.
- **DOM-DATA-MODEL-AC5**: Given a stored transaction of 0.10 EUR repeated 10 times in one
  account, then the balance computed by the core is exactly `1.00`, and the stored values
  are the strings `"0.10"`.
- **DOM-DATA-MODEL-AC6**: Given the storage crate's SQL statements, when the static check
  runs, then no statement applies `SUM`, `TOTAL`, `AVG`, arithmetic operators, `CAST` or
  numeric comparison to the columns `value`, `amount`, `void_value`, `void_amount`,
  `balance`, `last_statement_balance` or `pending_statement_balance`, or to
  `price.value`.
- **DOM-DATA-MODEL-AC7** (property): For any sequence of valid commands, `split.ord_post_date`
  and `split.ord_entered_at` always equal their transaction's `post_date` and
  `entered_at`.
- **DOM-DATA-MODEL-AC8**: Given a book whose `account_checkpoint` table has been emptied
  directly via SQL, when registers and balances are read, then the results are identical
  to before, and the checkpoints are rebuilt.
- **DOM-DATA-MODEL-AC9**: Given a checkpoint with a wrong balance (corrupted via SQL), when
  the full integrity check runs, then it is repaired, the result reports the repair, and
  the book isn't reported as `Damaged`.
- **DOM-DATA-MODEL-AC10**: Given a transaction created and then edited, then its
  `history_change` rows hold canonical JSON states: the edit's `before` equals the
  creation's `after` byte for byte, decimals are strings, and the splits are in
  position order.
- **DOM-DATA-MODEL-AC11**: Given each committed fixture `v<N>.kuducash`, when it is opened by the
  current build, then it migrates to _Vmax_, the integrity check passes, all domain data is
  preserved, and undoing the fixture's most recent command works.
- **DOM-DATA-MODEL-AC12**: Given a book with `user_version` = _Vmax_ + 1, when opened, then
  the result is `TooNew`, and the file is unchanged.
- **DOM-DATA-MODEL-AC13**: Given an unencrypted book, when it is opened with the plain
  `sqlite3` command-line tool, then every table and column can be read, with all decimals
  and dates human-readable. Given an encrypted book, then the same holds in `sqlcipher`
  after `PRAGMA key` with the passphrase.
- **DOM-DATA-MODEL-AC14**: Given a deleted transaction with a known unique description,
  after the history is compacted past its deletion, then a byte scan of the unencrypted
  book file and its WAL doesn't find the description (`secure_delete`, DOM-HISTORY-AC11).
- **DOM-DATA-MODEL-AC15**: Given a book that is open, when a second process tries to open it,
  then it fails with `InUse` (exclusive locking), and after the first process is killed,
  the second succeeds.
- ~~**DOM-DATA-MODEL-AC16**: a byte scan finds none of section 7's data in a book file~~
  (retired: section 7 still holds, but needs no test of its own)

## UX notes

n/a (domain spec).

## Out of scope

- The API contract and DTOs (`kuducash-api`, ADR 0003). They may mirror these shapes, but
  are defined by code generation, not here.
- Attachments, scheduled transactions, budgets and other future data. Each future spec
  that needs storage extends this spec with a migration.
- The open full-book export format (FEAT-EXPORT).

## Open questions

None.

## Resolved questions

1. **Denormalised ordering columns and balance checkpoints** (sections 2.6 and 3)? They
   duplicate data, but make register pages and running balances fast at 100,000+ splits
   without SQL arithmetic on decimals. (Proposal: yes, as derived data that can always be
   rebuilt.)
   _Proposal accepted_
2. **One connection with `locking_mode = EXCLUSIVE`** (section 6)? It gives the
   single-writer lock with no sidecar files and no stale locks, but serialises all queries
   and commands of a book. For a single user that's acceptable, and NFR-PERFORMANCE checks
   it. (Proposal: yes.)
   _Proposal accepted_
3. **`secure_delete` always on?** It slightly slows writes. (Proposal: yes. Deleted data
   should actually be gone, not only after compaction.)
   _Proposal accepted_
4. **JSON for history states?** It's readable with standard tools and SQLite's JSON
   functions, but larger than a binary format. (Proposal: yes. History size is small
   compared with the budgets in NFR-PERFORMANCE.)
   _Proposal accepted_
5. **Checkpoint interval of 1,024 splits?** (Proposal: yes, as a constant that can be tuned
   without a format change, since checkpoints are derived data.)
   _Proposal accepted_
6. **AC3 and integers in decimal columns.** SQLite `STRICT` tables convert an `INTEGER` or
   `REAL` bound to a `TEXT` column into text when the conversion is lossless (verified with
   SQLite 3.45 and the bundled SQLCipher). `CHECK` constraints and triggers only see the
   converted value, so the first clause of AC3 ("an `INTEGER` into `split.value` is
   rejected") can't be met. What does hold is that a decimal column never stores a number
   (`typeof` is always `text`), and the core rejects non-canonical text when reading it
   (`CorruptRow`). (Proposal: change that clause to "is stored as TEXT, never as INTEGER or
   REAL".)
   _Proposal accepted_
