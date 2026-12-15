# ADR 0004: Storage: one SQLite file per book

- **Status:** accepted (amended by ADR 0010: SQLCipher replaces plain bundled SQLite)
- **Date:** 2026-12-05

## Context

Books can hold hundreds of thousands of transactions over decades. Data must survive
crashes, be open and inspectable, and never be held hostage.

## Decision

- A **book is one SQLite database file** with the extension `.kuducash`.
- Access via **rusqlite** with SQLite **bundled** (same version on every platform).
- **WAL mode**, foreign keys on, every command executed in one SQL transaction.
- The **schema is documented** in `specs/domain/` (data model spec) and versioned with
  `PRAGMA user_version`. Migrations are embedded, forward-only, and each one ships with
  a test that migrates a fixture book from the previous version.
- **Single writer:** a book is opened by one KuduCash process at a time, enforced by a
  lock. A second process (e.g. desktop and server on the same file) gets a clear,
  human-readable error.
- Decimal amounts are stored as canonical decimal **TEXT** (ADR 0005); dates as ISO-8601
  `YYYY-MM-DD` text; timestamps as UTC ISO-8601 text.
- IDs are UUIDv7 (time-ordered), stored as TEXT.

## Alternatives considered

- _Plain-text journal (ledger/beancount style):_ diffable, but slow at scale and hard to
  keep crash-safe with an interactive editor. A text **export** may be specified later.
- _sqlx:_ async and compile-time-checked queries, but the async runtime adds complexity
  that a single-user embedded database doesn't need.

## Consequences

- Backup is "copy the file" (when closed) or SQLite's online backup API (when open).
- The data model spec is the contract for the schema; schema changes need a spec change.
