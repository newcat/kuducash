# Architecture overview

This document summarises how KuduCash is put together. The reasoning behind it lives in the
ADRs in [`adr/`](adr/); if this document and an accepted ADR disagree, the ADR wins and
this document needs fixing.

## Delivery modes

```
          Desktop (Tauri)                         Web mode (self-hosted)
┌────────────────────────────────┐      ┌──────────────┐      ┌──────────────────────┐
│ Vue UI  ──KuduCashClient(Tauri)──┐│      │ Browser:     │ HTTP │ kuducash-server (axum)  │
│                               ▼│      │ Vue UI ──────┼─────►│  /api/v1/<command>   │
│        Tauri commands          │      │ KuduCashClient  │      │  serves UI assets    │
│              │                 │      │   (HTTP)     │      │         │            │
│      kuducash-app + domain        │      └──────────────┘      │  kuducash-app + domain  │
│      kuducash-storage-sqlite      │                            │  kuducash-storage-sqlite│
│              │                 │                            │         │            │
│        book.kuducash (SQLite)     │                            │  book.kuducash (SQLite) │
└────────────────────────────────┘                            └──────────────────────┘
```

Both modes run the **same UI** and the **same Rust crates**. Only the thin transport
adapter differs.

## Repository layout

```
.
├── crates/                    # Rust libraries (Cargo workspace members)
│   ├── kuducash-domain/          # pure domain model and invariants. No I/O.
│   ├── kuducash-app/             # commands, queries, ports (traits), undo/audit
│   ├── kuducash-storage-sqlite/  # SQLite implementation of the ports, migrations
│   ├── kuducash-api/             # API contract: DTOs, errors, TS type export
│   ├── kuducash-import-*/        # importers (gnucash, csv, ofx, camt), added per spec
│   ├── kuducash-price-script/    # price provider scripts: Luau sandbox, host API (ADR 0013)
│   ├── kuducash-net/             # outbound HTTPS for price providers, address guard (ADR 0013)
│   └── kuducash-devtools/        # not shipped: v1 fixture builder, reference-book generator, hot-path tests
├── apps/
│   ├── desktop/               # Tauri 2 shell: wires Tauri commands to kuducash-api
│   └── server/                # axum binary `kuducash-server`: HTTP, auth, static UI
├── ui/                        # Vue 3 + TS app, shared by desktop and web
│   └── src/
│       ├── api/               # KuduCashClient interface, Tauri and HTTP impls, generated types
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

| Crate / package           | May depend on                                                                                                                                                  | Must not depend on                                                                                                             |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `kuducash-domain`         | std, `rust_decimal`, small pure crates                                                                                                                         | I/O, clock, SQL, serde-for-transport, Tauri, axum                                                                              |
| `kuducash-app`            | `kuducash-domain`                                                                                                                                              | concrete storage, Tauri, axum                                                                                                  |
| `kuducash-storage-sqlite` | `kuducash-app` (ports), `kuducash-domain`, rusqlite                                                                                                            | Tauri, axum                                                                                                                    |
| `kuducash-api`            | `kuducash-app`, `kuducash-domain`, serde, ts-rs                                                                                                                | Tauri, axum, rusqlite                                                                                                          |
| `kuducash-import-*`       | `kuducash-app` (ports and the import model), `kuducash-domain`, parsing crates (`quick-xml`, `flate2`), `rusqlite` (read-only use of foreign files) (ADR 0012) | Tauri, axum, `kuducash-storage-sqlite`, `kuducash-api`                                                                         |
| `kuducash-price-script`   | `kuducash-app` (ports), `kuducash-domain`, `mlua` with vendored Luau (ADR 0013)                                                                                | Tauri, axum, `kuducash-storage-sqlite`, `kuducash-api`, `kuducash-net`                                                         |
| `kuducash-net`            | `kuducash-app` (ports), `kuducash-domain`, `reqwest` with `rustls` (ADR 0013)                                                                                  | Tauri, axum, `kuducash-storage-sqlite`, `kuducash-api`                                                                         |
| `kuducash-devtools`       | `kuducash-app`, `kuducash-storage-sqlite`, `kuducash-domain` (nothing depends on it)                                                                           | Tauri, axum                                                                                                                    |
| `apps/desktop`            | `kuducash-api`, `kuducash-storage-sqlite`, `kuducash-import-*`, `kuducash-price-script`, `kuducash-net`, Tauri                                                 | axum                                                                                                                           |
| `apps/server`             | `kuducash-api`, `kuducash-storage-sqlite`, `kuducash-import-*`, `kuducash-price-script`, `kuducash-net`, axum                                                  | Tauri                                                                                                                          |
| `ui`                      | generated API types, Vue ecosystem                                                                                                                             | Tauri APIs outside `api/` and `platform/` (ESLint `no-restricted-imports`); floats for amounts (ESLint `no-restricted-syntax`) |

Changing these rules requires an ADR.

## Rust integration tests

Each crate keeps its integration tests in one test binary, `tests/it/main.rs`, with one
module per file (`tests/it/account.rs`) and shared helpers in `tests/it/common/` (or
`support/`). Every test binary links all of the crate's dependencies (SQLCipher, OpenSSL,
Tauri), so one binary per file multiplied link time and disk use. Add a new test file as a
module in `main.rs`, not as `tests/<name>.rs`. Run one file with
`cargo test -p <crate> --test it <module>::`. The hot-path tests of `kuducash-devtools`
stay separate binaries because `just perf` runs them by name.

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

`kuducash-app` owns the books open in a process. Its `BookFiles` port opens, probes and
closes book files; `kuducash-storage-sqlite` implements it as `SqliteBookFiles`. On top of
it, `Library` keeps one `BookSession` per open book, keyed by canonical path, and hands out
`BookHandle`s: every desktop window, browser tab and web session on a book holds a handle
to the same session, so they share one history (DOM-HISTORY rule 12). An open encrypted
book is handed out only with its key. The last handle released, or `close_all` (Lock
everywhere, desktop Lock book), closes the book cleanly, which drops its key.

### Statement import

Bank statements (FEAT-IMPORT-BANK) are read by `kuducash-import-bank`, a pure parser crate
behind the `BankStatementReader` port: OFX 1.x and 2.x, QFX and CAMT.053 versions 02 to 13
become raw statements, and `kuducash-app::statement` turns those into candidates, matches them
against the target account's splits and keeps the **review state** (categories, match
choices, skips) per window (desktop) or session (web). The review state lives in the core,
not in the UI: the UI asks for pages of lines and sends decisions. A file is held by a
`StatementSources` registry (at most two per owner) until it is imported or discarded; on the
web, `POST /api/v1/upload` with `X-KuduCash-Upload-Kind: statement` stores it in the upload
folder and the temp file goes with the source. `import_bank_file` writes all ready lines in
one transaction and one history entry, so Undo takes the whole import back. Both transports
expose the same `statement_*` operations through `kuducash_api::statement::statement_call`.

CSV (FEAT-IMPORT-CSV) is a fourth statement format behind the same port. `kuducash-import-bank`
decodes, splits (RFC 4180) and guesses (`src/csv/`); the layout half, which turns a table and
a `CsvLayout` into raw lines, derives `csv:` references and runs the Columns step's preview,
lives in `kuducash-app/src/statement/csv/`. The layout is saved on the account in the same
change as the import, so Undo restores the earlier one.

### Reports

The four basic reports (FEAT-REPORTS-BASIC) are read-only queries in
`kuducash-app/src/queries/report/`: one module per report plus a shared `mod.rs` that resolves the
period, finds out whether the book or the period is empty and values amounts with the price
policy. Calculation, ranking, shares and rounding live in `kuducash-domain/src/report/`; the UI
only formats and draws. `ui/src/features/reports/` holds the Reports view (tabs, period
control, Chart / Table toggle), one body component per report (`REPORT_BODIES`), the shared
state wrapper `ReportState.vue` (empty book, empty period, loading, error), and the chart
components, which are plain SVG with no charting dependency.

### Overview

The Overview (FEAT-OVERVIEW) is three read-only queries in `kuducash-app/src/queries/overview.rs`:
the key figures (net worth, income and spending, top spending, for the month or the year, one request each so a slow one doesn't
hold back the others), what needs attention, and the recent transactions, which reuse Search's
result rows. Valuation, ranking and rounding stay in the core. `ui/src/features/overview/`
holds the view, the figure tiles built on `FigureTile.vue`, `NeedsAttention.vue`,
`RecentlyAdded.vue` (sharing Search's result cells) and `add-transaction.ts`, which picks the
account `N` opens while no register has been shown.

### Operation scopes

Each operation in `kuducash-api` has a scope that says who runs it:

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
`lifecycle` scope; both transports call the shared helper `kuducash_api::import`.
`Library::import_book` writes the new book to a temporary file listed in the
`PendingImports` journal, verifies it and renames it into place; the journal is cleaned
up at start-up, so a crash leaves nothing behind.

## Price providers

Price providers (DOM-PRICE-PROVIDER, FEAT-PRICE-PROVIDERS, ADR 0013) fetch prices with
scripts the user writes. The pieces:

- **Ports and orchestration** live in `kuducash-app/src/price_run/`, so the core owns the
  rules and the two outer crates only implement ports:
  - `ports.rs`: `PriceScripts` (runs a script), `PriceHttp` (one outbound request),
    `Monotonic` (the injectable clock for limits) and `RunCancel`.
  - `approvals.rs`: `Approvals`, with `FileApprovals` and `MemoryApprovals`.
  - `runs.rs`: `PriceRuns`, the limiter. It lets **4 runs go at a time** per web session
    or per open desktop book. Further runs wait in first-in, first-out order. It also
    remembers a cancel that arrives before its run starts, so a run cancelled while it
    waits never takes a slot and never runs the script.
  - `run.rs` runs one provider for one commodity (checks, script, validation of the
    result). `save.rs` writes the fetched prices (`save_fetched_prices`) as one history
    entry.
- **`kuducash-price-script`** runs the script: `mlua` 0.12 with vendored Luau, the host
  API (`fetch`, `json`, `decimal`, `log`, …) and the execution limits.
- **`kuducash-net`** sends the requests: `reqwest` 0.13 with `rustls` (aws-lc-rs). It checks
  the address a host name resolves to (the DNS guard), follows no redirects itself
  (the host API follows up to 5, checking every hop against the allowed hosts), and caps
  a response body at 1 MiB.
- **API scope `PriceRun`:** `fetch_price`, `test_price_provider` and `cancel_price_run`
  are neither book nor library operations. Both transports route them to the same
  function (`kuducash-api/src/price_run.rs`), which takes the run limiter and the
  approvals from the transport. The server gives these operations a 45 s request
  timeout (NFR-SECURITY 5.9).
- **Approvals** record, per book and provider, the version (a hash of its script, hosts
  and parameters) this device approved. They are not part of the book, so a copied book
  starts unapproved. The server keeps it at `<books_folder>/.price-provider-approvals.json`, the
  desktop app at `<app_data_dir>/price-provider-approvals.json`. A missing or corrupt
  file reads as "nothing approved", and an approval rewrites the file atomically.

## Request flow (example: create a transaction)

1. The UI calls `client.call('create_transaction', dto)` on its `KuduCashClient`, inside a
   `useKuduCashMutation` (which refuses while the web server is unreachable).
2. The transport receives the call: the Tauri command `api` (desktop) or
   `POST /api/v1/create_transaction` (web). The web server first checks CSRF, then
   resolves the session cookie to the session's `BookHandle`, applying the idle and
   maximum-age limits; the desktop shell looks up the window's `BookHandle`. Both then
   call `kuducash_api::call_book` on that book's session, which deserialises the DTO and
   calls `kuducash-app`.
3. `kuducash-app` maps the DTO to domain types. The domain validates its invariants
   (balanced splits, valid commodities and scales).
4. The repository persists the change in one SQL transaction and records an undo/audit
   entry.
5. The result (or a typed, user-presentable error) is returned. TanStack Query
   invalidates the affected queries in the UI.
