# Architecture overview

This document summarises how ocash is put together. The reasoning behind it lives in the
ADRs in [`adr/`](adr/); if this document and an accepted ADR disagree, the ADR wins and
this document needs fixing.

## Delivery modes

```
          Desktop (Tauri)                         Web mode (self-hosted)
┌────────────────────────────────┐      ┌──────────────┐      ┌──────────────────────┐
│ Vue UI  ──OcashClient(Tauri)──┐│      │ Browser:     │ HTTP │ ocash-server (axum)  │
│                               ▼│      │ Vue UI ──────┼─────►│  /api/v1/<command>   │
│        Tauri commands          │      │ OcashClient  │      │  serves UI assets    │
│              │                 │      │   (HTTP)     │      │         │            │
│      ocash-app + domain        │      └──────────────┘      │  ocash-app + domain  │
│      ocash-storage-sqlite      │                            │  ocash-storage-sqlite│
│              │                 │                            │         │            │
│        book.ocash (SQLite)     │                            │  book.ocash (SQLite) │
└────────────────────────────────┘                            └──────────────────────┘
```

Both modes run the **same UI** and the **same Rust crates**. Only the thin transport
adapter differs.

## Repository layout

```
.
├── crates/                    # Rust libraries (Cargo workspace members)
│   ├── ocash-domain/          # pure domain model and invariants. No I/O.
│   ├── ocash-app/             # commands, queries, ports (traits), undo/audit
│   ├── ocash-storage-sqlite/  # SQLite implementation of the ports, migrations
│   ├── ocash-api/             # API contract: DTOs, errors, TS type export
│   ├── ocash-import-*/        # importers (gnucash, csv, ofx, camt), added per spec
│   └── ocash-devtools/        # not shipped: v1 fixture builder, reference-book generator, hot-path tests
├── apps/
│   ├── desktop/               # Tauri 2 shell: wires Tauri commands to ocash-api
│   └── server/                # axum binary `ocash-server`: HTTP, auth, static UI
├── ui/                        # Vue 3 + TS app, shared by desktop and web
│   └── src/
│       ├── api/               # OcashClient interface, Tauri and HTTP impls, generated types
│       ├── platform/          # Platform interface (file dialogs, ...), desktop and web impls
│       ├── design-system/     # tokens and O* base components, gallery
│       ├── shell/             # app shell: states, routes, layout, sidebar, sessions
│       ├── commands/          # command registry, keyboard model, palette, undo/redo
│       ├── stores/            # Pinia stores: shell, preferences, drafts, connection
│       ├── features/          # one folder per feature spec area (register, reconcile, ...)
│       ├── lib/               # small framework-free helpers (debounce)
│       └── i18n/
├── e2e/                       # Playwright end-to-end tests (run against the web build)
├── tests/fixtures/            # shared synthetic sample books and import files
├── specs/                     # source of truth for behaviour
└── docs/                      # architecture, ADRs
```

## Dependency rules

| Crate / package        | May depend on                                                                                                                                            | Must not depend on                                                                                                             |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `ocash-domain`         | std, `rust_decimal`, small pure crates                                                                                                                   | I/O, clock, SQL, serde-for-transport, Tauri, axum                                                                              |
| `ocash-app`            | `ocash-domain`                                                                                                                                           | concrete storage, Tauri, axum                                                                                                  |
| `ocash-storage-sqlite` | `ocash-app` (ports), `ocash-domain`, rusqlite                                                                                                            | Tauri, axum                                                                                                                    |
| `ocash-api`            | `ocash-app`, `ocash-domain`, serde, ts-rs                                                                                                                | Tauri, axum, rusqlite                                                                                                          |
| `ocash-import-*`       | `ocash-app` (ports and the import model), `ocash-domain`, parsing crates (`quick-xml`, `flate2`), `rusqlite` (read-only use of foreign files) (ADR 0012) | Tauri, axum, `ocash-storage-sqlite`, `ocash-api`                                                                               |
| `ocash-devtools`       | `ocash-app`, `ocash-storage-sqlite`, `ocash-domain` (nothing depends on it)                                                                              | Tauri, axum                                                                                                                    |
| `apps/desktop`         | `ocash-api`, `ocash-storage-sqlite`, `ocash-import-*`, Tauri                                                                                             | axum                                                                                                                           |
| `apps/server`          | `ocash-api`, `ocash-storage-sqlite`, `ocash-import-*`, axum                                                                                              | Tauri                                                                                                                          |
| `ui`                   | generated API types, Vue ecosystem                                                                                                                       | Tauri APIs outside `api/` and `platform/` (ESLint `no-restricted-imports`); floats for amounts (ESLint `no-restricted-syntax`) |

Changing these rules requires an ADR.

## UI structure

The UI has one entry point for every action: the **command registry** (`commands/`).
Global and view commands are registered there with their label key, shortcut and
availability; the palette, menus, the shortcut help and the keyboard handler all read it, so
a command shows the same label and shortcut everywhere (UX-APP-SHELL 5). The **shell**
(`shell/`) owns the shell state (start, unlock, migration, open, fatal) in the `shell` store
and moves the router to match; session errors from any query or mutation return it to
Unlock or Start. **Stores** (`stores/`) hold only state several components share:
preferences (on this device), drafts (in memory only, never stored), the connection state,
and per-book device state such as tree expansion and recent palette entries. Server data
lives in TanStack Query, never in a store.

## Book lifecycle

`ocash-app` owns the books open in a process. Its `BookFiles` port opens, probes and
closes book files; `ocash-storage-sqlite` implements it as `SqliteBookFiles`. On top of
it, `Library` keeps one `BookSession` per open book, keyed by canonical path, and hands out
`BookHandle`s: every desktop window, browser tab and web session on a book holds a handle
to the same session, so they share one history (DOM-HISTORY rule 12). An open encrypted
book is handed out only with its key. The last handle released, or `close_all` (Lock
everywhere, desktop Lock book), closes the book cleanly, which drops its key.

### Statement import

Bank statements (FEAT-IMPORT-BANK) are read by `ocash-import-bank`, a pure parser crate
behind the `BankStatementReader` port: OFX 1.x and 2.x, QFX and CAMT.053 versions 02 to 13
become raw statements, and `ocash-app::statement` turns those into candidates, matches them
against the target account's splits and keeps the **review state** (categories, match
choices, skips) per window (desktop) or session (web). The review state lives in the core,
not in the UI: the UI asks for pages of lines and sends decisions. A file is held by a
`StatementSources` registry (at most two per owner) until it is imported or discarded; on the
web, `POST /api/v1/upload` with `X-Ocash-Upload-Kind: statement` stores it in the upload
folder and the temp file goes with the source. `import_bank_file` writes all ready lines in
one transaction and one history entry, so Undo takes the whole import back. Both transports
expose the same `statement_*` operations through `ocash_api::statement::statement_call`.

CSV (FEAT-IMPORT-CSV) is a fourth statement format behind the same port. `ocash-import-bank`
decodes, splits (RFC 4180) and guesses (`src/csv/`); the layout half, which turns a table and
a `CsvLayout` into raw lines, derives `csv:` references and runs the Columns step's preview,
lives in `ocash-app/src/statement/csv/`. The layout is saved on the account in the same
change as the import, so Undo restores the earlier one.

### Reports

The four basic reports (FEAT-REPORTS-BASIC) are read-only queries in
`ocash-app/src/queries/report/`: one module per report plus a shared `mod.rs` that resolves the
period, finds out whether the book or the period is empty and values amounts with the price
policy. Calculation, ranking, shares and rounding live in `ocash-domain/src/report/`; the UI
only formats and draws. `ui/src/features/reports/` holds the Reports view (tabs, period
control, Chart / Table toggle), one body component per report (`REPORT_BODIES`), the shared
state wrapper `ReportState.vue` (empty book, empty period, loading, error), and the chart
components, which are plain SVG with no charting dependency.

### Overview

The Overview (FEAT-OVERVIEW) is three read-only queries in `ocash-app/src/queries/overview.rs`:
the key figures (net worth, income and spending, top spending, for the month or the year, one request each so a slow one doesn't
hold back the others), what needs attention, and the recent transactions, which reuse Search's
result rows. Valuation, ranking and rounding stay in the core. `ui/src/features/overview/`
holds the view, the figure tiles built on `FigureTile.vue`, `NeedsAttention.vue`,
`RecentlyAdded.vue` (sharing Search's result cells) and `add-transaction.ts`, which picks the
account `N` opens while no register has been shown.

### Operation scopes

Each operation in `ocash-api` has a scope that says who runs it:

- **Book**: commands and queries on one open book. Both transports pass them to
  `call_book` with the caller's `BookHandle`.
- **Library**: operations on an open book that need the `Library`, such as rewrites
  (`protect_book`, `change_passphrase`, `remove_protection`), `verify_key`,
  `show_recovery_key`, `rewrite_progress` and `cancel_rewrite`. Both transports route them
  to `call_library`.
- **Lifecycle**: operations that both transports implement themselves, because each needs
  its own state: windows on desktop, sessions and cookies in web mode. Examples are
  `create_book`, `migrate_book` and `cancel_migration`. The contract only lists them.

### Rewriting a book file

Protect, change passphrase and remove protection (FEAT-BOOK-ENCRYPTION 7) all run
`Library::rewrite`, synchronously in the calling request:

1. The book's `BookSession` turns read-only. Commands fail with `app.book_busy`, and
   reads go on.
2. The phases are `checking_space → writing → verifying → replacing → done`. The storage
   exports a new file with the target encryption and verifies it. `rewrite_progress` and
   `cancel_rewrite` run beside the request. Cancel stops the export through an SQLite
   progress handler, and it is refused once `replacing` has started.
3. In `replacing`, `Library` waits for calls in flight, closes the store, renames the
   files, reopens the book and puts a new `BookSession` under the same generation, so every
   handle on the book stays valid.
4. Web mode then ends every _other_ session on the book after a passphrase change
   (FEAT-BOOK-ENCRYPTION 5.4). Desktop replaces the keychain entry if the book is
   remembered.

### Pending migrations

When unlocking or opening returns `NeedsMigration` (DOM-BOOK rule 17), the key stays in
the transport, never in the UI. Desktop keeps a `PendingMigration` per window. The server
keeps a _pending_ session behind the session cookie, which only `migrate_book`,
`cancel_migration` and `lock` accept, and which expires with the idle timeout. The backup
name shown on the migration screen is computed from the same timestamp the migration's
backup uses.

### Foreign book import

Importing a GnuCash book (FEAT-IMPORT-GNUCASH, ADR 0012) never sends file content
through the contract. Each transport keeps an `ImportSources` registry of opaque
_import source_ tokens: per window on desktop, per session in web mode. Desktop turns a
chosen path into a token with `import_source_from_path`; the file is only read. Web mode
has one route outside the JSON pattern, `POST /api/v1/upload`: the raw body is streamed
to a temporary file (mode 0600) in the system's temporary folder, at most 512 MiB, behind
the same CSRF, plain-HTTP and rate-limit gate as `create_book`. An upload without a
session starts a _pending import session_, which accepts only the import operations,
`lock` and `session_status`; a session that ends deletes its uploads, and a successful
import turns the session into one on the new book. The import operations are
`lifecycle` scope; both transports call the shared helper `ocash_api::import`.
`Library::import_book` writes the new book to a temporary file listed in the
`PendingImports` journal, verifies it and renames it into place; the journal is cleaned
up at start-up, so a crash leaves nothing behind.

## Request flow (example: create a transaction)

1. The UI calls `client.call('create_transaction', dto)` on its `OcashClient`, inside a
   `useOcashMutation` (which refuses while the web server is unreachable).
2. The transport receives the call: the Tauri command `api` (desktop) or
   `POST /api/v1/create_transaction` (web). The web server first checks CSRF, then
   resolves the session cookie to the session's `BookHandle`, applying the idle and
   maximum-age limits; the desktop shell looks up the window's `BookHandle`. Both then
   call `ocash_api::call_book` on that book's session, which deserialises the DTO and
   calls `ocash-app`.
3. `ocash-app` maps the DTO to domain types. The domain validates its invariants
   (balanced splits, valid commodities and scales).
4. The repository persists the change in one SQL transaction and records an undo/audit
   entry.
5. The result (or a typed, user-presentable error) is returned. TanStack Query
   invalidates the affected queries in the UI.
