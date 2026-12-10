# M8 GnuCash import: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A GnuCash user imports a GnuCash book (XML, compressed or not, or SQLite) into a new ocash book, on desktop and in web mode. Every adjustment is reported, every blocking problem is listed, and every account balance is proved against the file before the book is kept.

**Architecture:**
- **New crate `ocash-import-gnucash`.** It reads both formats into one raw model, `GncBook`, which keeps amounts as rationals. One mapping module then turns a `GncBook` into a `CheckOutcome`. Because both formats go through the same mapping, they give identical results (AC2).
- **`ocash-app` owns the importer-neutral parts** in a new module `import/`: the import model (`ImportedBook`, `ImportReport`, `Problem`), the port `ForeignBookReader`, the `ImportSources` registry, `ImportJob` (progress and cancel) and `Library::import_book`. `Library::import_book` writes, verifies and publishes the book.
- **`ocash-storage-sqlite`** gets `BookFiles::create_imported`. It extends the existing atomic `create_book_with`: temp file, then `before_publish`, then rename. It adds a bulk write, an `Audit` entry with a `details` document, and a verification callback that runs before the rename.
- **Transports.** Import operations are `lifecycle` scope (ADR 0003, `docs/architecture.md`), because each transport keeps the import sources in its own state: per window on desktop, per pending import session in web mode. The web upload is one raw streamed route, `POST /api/v1/upload` (§11.4).
- **UI.** A new feature folder `ui/src/features/import-gnucash/`. It reuses the setup flow's `StepBook` and `StepProtection`.

**Tech Stack:** Rust (existing workspace), Vue 3 + TS. **New dependencies:**
- `quick-xml`: a streaming pull parser. It never expands DTDs or fetches anything, so §11.3 holds by construction.
- `flate2` with the `rust_backend` (miniz_oxide): gzip.

Both are MIT/Apache-2.0, small, and not significant in the ADR 0009 sense. They are justified in the commit description and admitted by `cargo deny`. `rusqlite` (workspace) reads GnuCash SQLite files.

**Spec:** `specs/features/FEAT-IMPORT-GNUCASH.md` (accepted), all sections, AC1–AC31. Read it together with:
- DOM-MONEY rules 1, 2 and 7, and its resolved question on scales;
- DOM-ACCOUNT rules 1, 3, 5, 6, 10, 11 and 15;
- DOM-TRANSACTION rules 1, 2, 4, 5 and 13;
- DOM-PRICE rules 1, 2 and 4;
- DOM-HISTORY rule 13 (amended);
- DOM-DATA-MODEL 2.8 (`history_entry.details`, already in the spec);
- DOM-BOOK rules 9 and 10;
- FEAT-BOOK-CREATE 2 and 4.4;
- FEAT-BOOK-ENCRYPTION 3;
- FEAT-HISTORY (the entry view);
- NFR-SECURITY 9.1 and 10;
- NFR-PERFORMANCE 2.2 and 4.1;
- UX-APP-SHELL 1.2.

The spec's amendments to the glossary and to DOM-DATA-MODEL are already applied.

## Prerequisites (state on 2026-12-09)

| Prerequisite | State |
|---|---|
| Every `depends_on` spec is built | Yes. FEAT-BOOK-CREATE, FEAT-BOOK-ENCRYPTION and FEAT-UNLOCK are `implemented`. FEAT-HISTORY was built in M7c (the index still says `accepted`). DOM-HISTORY, DOM-BOOK and DOM-DATA-MODEL are in code. |
| Atomic book creation (temp file, then rename) | Exists: `ocash-storage-sqlite/src/book.rs` `create_book_with(.., before_publish)`. |
| `Audit` entries, `Origin::Import(String)`, `PriceSource::Import`, `VoidRecord` | Exist. |
| **ADR for the new crate's dependency row and the upload route** | **Missing.** `docs/architecture.md` says changing the dependency table requires an ADR, and spec §11.4 asks for one if a boundary changes. Task 1 drafts ADR 0012. **A human must accept it before Task 9.** Tasks 2–8 touch only the new crate, `ocash-app` and storage, and can go ahead while it's in review. |
| **GnuCash 3.x and 5.x with Python bindings** for the fixtures (§14.2) | **Not available.** GnuCash isn't installed, and Docker Desktop isn't integrated into this WSL distro. Task 15 needs one of: Docker Desktop's WSL integration turned on, or `podman`. Tasks 2–14 use a Rust test builder instead. The real files then confirm AC2 and AC4 in Task 15. |

## Global Constraints

- Limits: file **512 MiB**, decompressed **2 GiB** (constants `MAX_FILE_BYTES`, `MAX_DECOMPRESSED_BYTES`). Text limits: account name 200, code 32, description 500; transaction number 32, description 500; split memo 500, action 32; security namespace and symbol 32, name 200.
- Scale search for securities: up to **18**. Amounts: at most **28** significant digits. Prices: `HalfEven` to **16** significant digits. Post dates: **1900-01-01..=9999-12-31**.
- Post date = UTC calendar date of (GnuCash timestamp + 12 h). Never the machine's time zone.
- New ids are UUIDv7 from the injected `IdSource`. GnuCash GUIDs are never stored.
- History: command `import_gnucash`, origin `Origin::Import("gnucash")`, summary "Imported from GnuCash: {accounts} accounts, {transactions} transactions, {prices} prices". Not undoable.
- No file content in logs (names, descriptions, amounts). Logs carry counts, phases and error codes only.
- The GnuCash file is opened read-only. SQLite: `file:<path>?mode=ro&immutable=1`, with no key pragma.
- Copy: the exact English strings of the spec's UX notes and behaviour sections, in the i18n catalogs (`en` source plus the other catalogs the i18n check requires).
- Money is `Decimal` in Rust and a string in JSON and TS. Never a JS `number`.

## Decisions this plan makes (raise any you disagree with at review)

1. **Sorting.** All problem and adjustment lists sort by kind (in enum declaration order), then post date or full name, then the GnuCash GUID as a hidden tie-break. Both readers yield splits in file order. For SQLite that means `ORDER BY rowid`, which is GnuCash's write order. Task 15 confirms this against real files.
2. **Problems and adjustments are paged** from the transport's `ImportSources` entry, so a 100,000-row list never travels in one response. `import_check` returns the summary and the counts per kind. `import_items` returns pages.
3. **Recovering from a crash** (§12.1, AC22). The temp file is `.ocash-import-<uuid>.tmp` in the target folder, and `PendingImports` keeps a journal of temp paths. Desktop keeps it in the app data dir. The server keeps it as `<books folder>/.ocash-pending-imports`. An entry is added before the temp file is created and removed after the rename or the cleanup. At startup, each transport calls `PendingImports::clean_up()`.
4. **The import session in web mode** (§11.5, AC28). An upload with no session creates a *pending import session*, modelled on the existing pending migration session. It sits behind the session cookie and accepts only the import operations, `lock` and `session_status`. It expires with the idle timeout, and expiry deletes its uploads. `import_gnucash` turns it into a normal session on the new book.
   - At most **one** upload per session and **two** pending uploads server-wide. More is refused with `import.busy`.
   - The upload passes the same gate as `create_book`: CSRF, the remote-over-HTTP refusal, and the rate limiter.
5. **Counting "Not imported"** (§10):
   - Business records count `GncCustomer`, `GncVendor`, `GncEmployee`, `GncJob`, `GncInvoice`, `GncBillTerm` and `GncTaxTable` objects.
   - Linked documents count transactions and accounts with an `assoc_uri` slot.
   - Online banking data counts objects with an `online_id` slot, plus accounts with `import-map*` slots.
   - Account options count accounts with any of the slots `color`, `tax-related`, `tax-US`, `reconcile-info`, `last-num`, `sort-order` and `sort-reversed`.
   - Quote settings count securities with `get_quotes`, `quote_source` or `quote_tz` set.
   - Book options count 1 if the book has an `options` slot frame. Saved report settings count 1 if it has a `saved-reports` frame.
6. **Transaction prices** are derived in `ocash-app`, with `ocash_domain::price::transaction_prices` per transaction, before the write (§6.9). They aren't counted as imported prices.

## Questions for the human (not blocking Tasks 1–8)

- **Q1: Fixture size.** _Settled: no real-GnuCash fixtures are committed (see Task 15)._ The AC4 book (12,412 transactions) as uncompressed XML is roughly 15 MB per GnuCash version, and the three formats for two versions come to roughly 40 MB in git. Is that acceptable? The alternative is the AC4 book from 5.x only, with the feature books from both versions.
- **Q2: A price whose currency isn't a currency.** _Settled: skipped, as proposed._ The spec is silent on this. GnuCash's UI doesn't create one, but a file can contain it. The proposal is to skip it like the other skipped prices of §7.3. That's a spec edit, so it goes into the spec's Open questions in Task 7.

## Review Focus

1. **The check must accept only what the domain accepts.** If `check` says Ready and a domain validator then refuses, the import fails at write time (§12.2). Task 8 adds a property test: for any generated `GncBook` that `check` maps to Ready, every commodity, account, transaction and price passes domain validation.
2. **Rationals that are exact but not powers of ten**, like `85/20` EUR = 4.25. Also numerators near `i64::MAX`, and denominators of 0 or below. These must convert exactly with no panic: i128 arithmetic, and a denominator ≤ 0 is `MissingReference` (damaged). Tested in Task 6.
3. **Currencies in the old namespace.** GnuCash 2.x and some converted books use `ISO4217` instead of `CURRENCY`. Both must map to currencies. Tested in Task 5.
4. **XML text with entities, character references and non-ASCII names** (`Caf&#233;`, `R&amp;D`), and empty elements (`<trn:description/>`). These must decode exactly. Tested in Task 3.
5. **A web upload interrupted mid-stream, or a desktop file deleted between check and import.** The upload must leave no temp file and give `import.unreadable`. The import must return "couldn't be read" and create nothing. Tested in Tasks 11 and 9.

### Acceptance criteria per task

| Task | Criteria (core / transport / UI part) |
|---|---|
| 2 | AC3 core, AC23 core (no sidecar files, unchanged bytes), AC27 (DTD, size limits) |
| 3–4 | AC2 core (builder parity), AC20 counts, AC23 lock flag |
| 5 | AC5, AC6, AC7, AC8, AC9, AC17, AC18 (accounts and currencies), AC10 (account text) |
| 6 | AC10, AC11, AC12, AC13 (entered_at), AC14, AC15 (mapping), AC19 |
| 7 | AC16, AC18 (prices), AC20 (skipped), AC24 (defaults) |
| 8 | AC13 (ids), AC15 (unvoid), AC21 core, AC22 cancel, AC26 core |
| 9 | AC29, API for all |
| 10 | AC22 kill and restart (desktop), AC23 desktop, AC25 desktop |
| 11 | AC25 web, AC27 logs, AC28 |
| 12 | AC1 |
| 13 | AC3 UI, AC18 and AC19 copy, AC23 warning, AC30 |
| 14 | AC21 UI, AC24 UI, AC25 UI, AC26 UI, AC29 UI, AC31 |
| 15 | AC2 and AC4 on real GnuCash files |
| 16 | journeys, status |

---

### Task 1: ADR 0012, roadmap row and crate skeleton

**Files:**
- Create: `docs/adr/0012-import-sources-and-upload.md` (status `proposed`)
- Modify: `docs/superpowers/plans/2026-12-05-roadmap.md` (add the M8 row)
- Create: `crates/ocash-import-gnucash/{Cargo.toml,src/lib.rs}`, and a workspace member entry in `Cargo.toml`

- [ ] **Step 1: Write the ADR.** Context: spec §11.4 and the dependency table. Decision:
  - A new row: `ocash-import-gnucash` may depend on `ocash-app` (ports and the import model), `ocash-domain`, `rusqlite` (read-only use), `quick-xml` and `flate2`. It must not depend on Tauri, axum, `ocash-storage-sqlite` or `ocash-api`.
  - `apps/desktop` and `apps/server` may depend on `ocash-import-*`.
  - Import sources are opaque tokens held by the transport.
  - `POST /api/v1/upload` is the one HTTP-only route the spec requires. It is raw streamed bytes, not JSON, with a header `X-Ocash-File-Name` that is percent-encoded and never logged.
  - Desktop gets tokens from `import_source_from_path`.
  - The pending import session is decision 4.

  Alternatives: multipart upload through JSON (no: size), and importer code inside `ocash-app` (no: `rusqlite` and XML I/O in the app layer). Consequences: FEAT-IMPORT-BANK reuses the same mechanism.
- [ ] **Step 2: Add the crate skeleton.** `ocash-import-gnucash` depends on `ocash-app`, `ocash-domain`, `rusqlite.workspace`, `quick-xml`, `flate2` (`default-features = false, features = ["rust_backend"]`), `jiff`, `rust_decimal`, `thiserror` and `uuid`. Add `quick-xml` and `flate2` to `[workspace.dependencies]`.
- [ ] **Step 3: Run the checks.** Run `cargo deny check` and `just check`. Expected: both pass.
- [ ] **Step 4: Commit.** Message: `FEAT-IMPORT-GNUCASH: ADR 0012 (proposed), M8 roadmap row and importer crate skeleton`. **Ask the human to review ADR 0012.** After acceptance, a separate commit updates `docs/architecture.md` (repository layout, dependency table, and a "GnuCash import" paragraph under Book lifecycle) and AGENTS.md §0/§7 only if the human wants it listed.

### Task 2: Recognise and open the file safely

**Files:**
- Create: `crates/ocash-import-gnucash/src/source.rs`
- Test: `crates/ocash-import-gnucash/tests/source.rs`

**Interfaces:**
- Produces:
  - `pub enum Detected { Xml(Box<dyn BufRead + Send>), Sqlite(PathBuf), }`;
  - `pub fn detect(path: &Path, limits: Limits) -> Result<(Detected, ForeignFormat), ImportError>`;
  - `pub struct Limits { pub file: u64, pub decompressed: u64 }` with `Limits::DEFAULT` = `{ MAX_FILE_BYTES, MAX_DECOMPRESSED_BYTES }`;
  - `pub fn open_gnucash_sqlite(path: &Path) -> Result<rusqlite::Connection, ImportError>`;
  - `pub fn lock_file_exists(path: &Path) -> bool` (`<file>.LCK` next to the file).
- Also produces, in `ocash-app` (create `crates/ocash-app/src/import/{mod.rs,job.rs}` now; Task 5 adds the rest of the model):
  - `ForeignFormat { GnucashXml { compressed: bool }, GnucashSqlite }`;
  - `ImportError { NotAGnucashBook, Unreadable, TooLarge, Cancelled }`;
  - `ImportJob` and `ImportPhase`, with the interface listed in Task 8. Tasks 3 and 4 use them for progress and cancel. Unit tests go in `job.rs`.

Detection rules (§3.1):
- read 16 bytes;
- `1f 8b` means gzip: wrap it in a counting `GzDecoder` that fails with `TooLarge` past `limits.decompressed`, and detect again on the decompressed stream (one level only);
- `SQLite format 3\0` means SQLite: open it read-only and immutable, and require the tables `versions` and `gnclock`;
- otherwise sniff XML: skip the BOM, whitespace, the `<?xml?>` declaration and comments, and accept the first element only if it is `gnc-v2`;
- a `<!DOCTYPE` anywhere means `Unreadable`;
- a file larger than `limits.file` means `TooLarge`;
- anything else means `NotAGnucashBook`.

Mapping the ocash format: an `.ocash` file is plain SQLite without those tables, or SQLCipher bytes that fail the header check. Either way it is `NotAGnucashBook`.

- [ ] **Step 1: Write the failing tests:**
  - `feat_import_gnucash_ac3_not_a_gnucash_book`: a v1 `.ocash` fixture (`tests/fixtures/books/v1.ocash`), a plain SQLite database with one table, and a text file named `x.gnucash` all give `NotAGnucashBook`.
  - `feat_import_gnucash_ac3_truncated_xml_is_unreadable`: the first 300 bytes of a builder XML file. Detection succeeds, then the reader of Task 3 returns `Unreadable`. Put this test in Task 3's file if the reader doesn't exist yet.
  - `feat_import_gnucash_ac27_doctype_refused`: `<!DOCTYPE gnc-v2 [<!ENTITY x SYSTEM "http://127.0.0.1:9/x">]><gnc-v2/>` gives `Unreadable`. The test runs a `TcpListener` on an ephemeral port in place of `:9` and asserts it never gets a connection.
  - `feat_import_gnucash_ac27_decompression_limit`: a gzip stream of 1 MiB of zeros, read with `Limits { file: u64::MAX, decompressed: 64 * 1024 }`, gives `TooLarge`, and the counting reader reports at most `64 KiB + 8 KiB` read (one buffer).
  - `feat_import_gnucash_ac27_limits_are_the_spec_values`: `MAX_FILE_BYTES == 512 << 20`, `MAX_DECOMPRESSED_BYTES == 2 << 30`.
  - `feat_import_gnucash_ac23_sqlite_opened_without_sidecars`: copy a builder SQLite book to a temp dir and record its bytes and mtime. Run `detect` and `open_gnucash_sqlite`, then run a query. The bytes and mtime are unchanged, and the folder holds exactly one file.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-import-gnucash --test source`. Expected: FAIL (unresolved items).
- [ ] **Step 3: Implement `source.rs`** by the rules above.
- [ ] **Step 4: Run them again.** Same command. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: recognise GnuCash files safely (AC3, AC23, AC27 core)`.

### Task 3: Raw model and XML reader

**Files:**
- Create: `crates/ocash-import-gnucash/src/raw.rs`, `src/xml.rs`
- Create: `crates/ocash-import-gnucash/tests/support/mod.rs` (the `GncFixture` builder)
- Test: `crates/ocash-import-gnucash/tests/xml.rs`

**Interfaces:**
- Produces `raw.rs`:
  ```rust
  pub struct Rational { pub num: i64, pub denom: i64 }   // as stored; not reduced
  pub struct GncCommodity { pub namespace: String, pub mnemonic: String, pub fullname: String, pub fraction: i64, pub quote_settings: bool }
  pub struct GncAccount { pub guid: String, pub name: String, pub kind: String /* GnuCash type */, pub commodity: Option<(String, String)>, pub parent: Option<String>, pub code: String, pub description: String, pub slots: GncAccountSlots }
  pub struct GncAccountSlots { pub notes: Option<String>, pub hidden: bool, pub placeholder: bool, pub opening_balance: bool, pub has_options: bool, pub has_link: bool, pub has_online: bool }
  pub struct GncSplit { pub guid: String, pub account: String, pub value: Rational, pub quantity: Rational, pub memo: String, pub action: String, pub reconcile: char, pub reconcile_date: Option<Timestamp>, pub void_former_value: Option<Rational>, pub void_former_amount: Option<Rational>, pub has_online: bool }
  pub struct GncTransaction { pub guid: String, pub currency: (String, String), pub num: String, pub post_date: Option<Timestamp>, pub entered: Option<Timestamp>, pub description: String, pub notes: Option<String>, pub void_reason: Option<String>, pub has_link: bool, pub splits: Vec<GncSplit> }
  pub struct GncPrice { pub commodity: (String, String), pub currency: (String, String), pub time: Timestamp, pub value: Rational }
  pub struct GncBook { pub commodities: Vec<GncCommodity>, pub root: Option<String>, pub template_root: Option<String>, pub accounts: Vec<GncAccount>, pub transactions: Vec<GncTransaction>, pub prices: Vec<GncPrice>, pub not_imported: NotImportedCounts, pub split_action_as_number: bool, pub locked: bool }
  pub struct NotImportedCounts { pub scheduled: u64, pub budgets: u64, pub business: u64, pub lots: u64, pub links: u64, pub online: u64, pub account_options: u64, pub quote_settings: u64, pub book_options: u64, pub report_settings: u64 }
  ```
  Template transactions are left out of `transactions`. Template accounts stay in `accounts`, so the mapper can drop the subtree under `template_root`.
- Produces `pub fn read_xml(r: impl BufRead, job: &ImportJob) -> Result<GncBook, ImportError>`. Progress is `job.advance(bytes)`, and cancellation goes through `job.cancel_flag()`.
- Produces `tests/support/mod.rs`, a builder for one logical book:
  - `GncFixture::new()`, with `.currency("EUR")`, `.security(ns, sym, name, fraction)`, `.account(path: &str, gnc_type: &str, commodity: &str) -> AccountRef`, `.txn(post: &str, desc: &str, currency: &str, splits: &[(AccountRef, &str /*value "num/denom"*/, &str /*qty*/)]) -> TxnRef`, `.price(...)`, `.slot(...)`, `.scheduled(n)`, `.budget(n)`, `.customer(n)`, `.invoice(n)`, `.lot(n)`;
  - `.write_xml(path, compressed: bool)` and `.write_sqlite(path)` (Task 4), with `.lock(true)` and `.gnclock_row(true)`.
  - Its XML uses GnuCash 5's element names (`gnc:book`, `gnc:commodity`, `gnc:account`, `gnc:transaction`, `gnc:pricedb`, `gnc:schedxaction`, `gnc:budget`, `gnc:GncCustomer`, `gnc:GncInvoice`, `act:lots`, `gnc:template-transactions`).

- [ ] **Step 1: Write the failing tests:**
  - `xml_reads_commodities_accounts_transactions_prices`: a builder book with 2 currencies, 1 security, 4 accounts, 2 transactions and 1 price gives the exact `GncBook` values.
  - `xml_decodes_entities_and_empty_elements`: an account named `Caf&#233; R&amp;D`, and a transaction with `<trn:description/>`, read as `"Café R&D"` and `""`.
  - `xml_more_than_one_book_is_unreadable` (§3.3).
  - `feat_import_gnucash_ac20_not_imported_counts`: 2 scheduled transactions, 1 budget, 1 customer, 3 invoices and 4 lots give `scheduled 2, budgets 1, business 4, lots 4`. The template transactions of the scheduled ones aren't in `transactions`.
  - `xml_split_action_option_is_read`: the book slot `options/Accounts/Use Split Action Field for Number = t` gives `true`.
  - `xml_cancel_returns_cancelled`: a cancelled `ImportJob` gives `ImportError::Cancelled`.
  - The truncated case from Task 2.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-import-gnucash --test xml`. Expected: FAIL.
- [ ] **Step 3: Implement `read_xml`** with `quick_xml::Reader` (trim off, `check_end_names` on). Nesting deeper than **64** means `Unreadable`.
- [ ] **Step 4: Run them again.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: GnuCash XML reader (AC20 counts)`.

### Task 4: SQLite reader and format parity

**Files:**
- Create: `crates/ocash-import-gnucash/src/sqlite.rs`
- Modify: `tests/support/mod.rs` (`write_sqlite`, which creates GnuCash 5's tables `versions, gnclock, books, commodities, accounts, transactions, splits, prices, slots, schedxactions, budgets, customers, vendors, employees, jobs, invoices, billterms, taxtables, lots, recurrences`, with GnuCash's column names)
- Test: `crates/ocash-import-gnucash/tests/parity.rs`

**Interfaces:**
- Produces `pub fn read_sqlite(conn: &rusqlite::Connection, job: &ImportJob) -> Result<GncBook, ImportError>`. Splits come `ORDER BY rowid`. `locked` = `SELECT count(*) FROM gnclock > 0`. Template transactions are the ones whose splits are all in the subtree of `books.root_template_guid`.
- Produces `pub fn read_book(path: &Path, limits: Limits, job: &ImportJob) -> Result<(GncBook, ForeignFormat), ImportError>`, which dispatches on `detect`. For XML, `locked = lock_file_exists(path)`.

- [ ] **Step 1: Write the failing tests:**
  - `feat_import_gnucash_ac2_formats_read_identically`: one builder book with every field of Task 3, written as `.xml.gz`, `.xml` and `.sqlite`, gives three equal `GncBook` values from `read_book`.
  - `feat_import_gnucash_ac23_lock_flags`: `.LCK` next to the XML gives `locked`, and a `gnclock` row gives `locked`.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-import-gnucash --test parity`. Expected: FAIL.
- [ ] **Step 3: Implement `read_sqlite` and `read_book`.**
- [ ] **Step 4: Run them again.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: GnuCash SQLite reader, identical to XML (AC2 core, AC23)`.

### Task 5: Import model, commodities and accounts

**Files:**
- Create: `crates/ocash-app/src/import/mod.rs` (the model), `crates/ocash-import-gnucash/src/map/{mod.rs,commodity.rs,account.rs,text.rs}`
- Test: `crates/ocash-import-gnucash/tests/map_accounts.rs`

**Interfaces:**
- Produces in `ocash_app::import`:
  ```rust
  pub struct ImportedBook { pub commodities: Vec<Commodity>, pub accounts: Vec<Account> /* parents first */, pub transactions: Vec<Transaction>, pub prices: Vec<Price>, pub expected: ExpectedTotals, pub report: ImportReport }
  pub struct ExpectedTotals { pub balances: Vec<(AccountId, Decimal)>, pub transactions: u64 }
  pub struct ImportReport { pub file_name: String, pub format: ForeignFormat, pub imported_at: Option<Timestamp>, pub counts: ImportCounts, pub suggested_name: String, pub suggested_currency: String, pub adjustments: Vec<Adjustment>, pub not_imported: Vec<(NotImportedKind, u64)>, pub split_action_as_number: bool, pub may_be_open: bool, pub balances_checked: Option<u64> }
  pub struct ImportCounts { pub accounts: u64, pub categories: u64, pub transactions: u64, pub prices: u64, pub securities: u64, pub first_date: Option<Date>, pub last_date: Option<Date> }
  pub struct Adjustment { pub kind: AdjustmentKind, pub item: ItemRef, pub from: Option<String>, pub to: Option<String> }
  pub enum AdjustmentKind { NamespaceChanged, SymbolChanged, SymbolDeduplicated, SecurityNameMissing, SecurityNameShortened, ScaleChanged, KindToOther, SecondOpeningBalance, TradingAccount, MovedToTop, NameCleaned, NameEmpty, NameDeduplicated, PlaceholderWithSplits, TextShortened(TextField), EnteredAtMissing, ReconcileDateMissing, VoidReasonEmpty, VoidOriginalsMissing, EmptyTransactionSkipped, PricesMerged, PriceRounded, PriceSkipped }
  pub enum TextField { AccountName, AccountCode, AccountDescription, TransactionNumber, TransactionDescription, SplitMemo, SplitAction }
  pub enum ItemRef { Account { path: Vec<String> }, Transaction { date: Date, description: String }, Security { namespace: String, symbol: String }, Price { commodity: String, currency: String, date: Date }, Commodity { code: String }, Book }
  pub struct Problem { pub kind: ProblemKind, pub item: ItemRef, pub account: Option<Vec<String>>, pub amount: Option<(Decimal, String)> }
  pub enum ProblemKind { UnsupportedCurrencies { codes: Vec<String> }, Unbalanced { off: Decimal, currency: String }, Inexact, TooManyDigits, OppositeSigns, AmountDiffersFromValue, PostDateOutOfRange, CurrencyNotACurrency, IncomeExpenseInSecurity, MissingReference }
  pub enum NotImportedKind { Scheduled, Budgets, Business, Lots, Links, Online, AccountOptions, QuoteSettings, BookOptions, ReportSettings }
  pub enum CheckOutcome { Ready(Box<ImportedBook>), Blocked { problems: Vec<Problem>, report: ImportReport } }
  pub struct ImportEnv<'a> { pub clock: &'a dyn Clock, pub ids: &'a dyn IdSource, pub ui_texts: ImportTexts }
  pub struct ImportTexts { pub unnamed_account: String, pub voided_in_gnucash: String, pub in_gnucash: fn(TextField) -> String }   // catalog texts from the transport, in the UI language
  pub trait ForeignBookReader: Send + Sync { fn identify(&self, path: &Path) -> Result<Option<ForeignFormat>, ImportError>; fn check(&self, path: &Path, file_name: &str, env: &ImportEnv, job: &ImportJob) -> Result<CheckOutcome, ImportError>; }
  ```
  `Debug` redacts text and amounts, as `Transaction` does.
- `ImportTexts` exists because §5.6, §5.7 and §6.7 write catalog text into the book. The transport passes the strings for the request's locale. The API's `ImportGnucashRequest.texts` (Task 9) carries them from the UI's catalog.
- Produces in the importer: `pub struct GnucashReader; impl ForeignBookReader for GnucashReader`. `check` = `read_book` + `map::map(book, file_name, format, env, job)`.
- Produces `map::accounts(&GncBook, &CommodityMap, &mut Report) -> AccountMap` (guid → `AccountId`, plus the ordered `Vec<Account>`). Tree order is depth first, with siblings sorted by name (NFC, case-insensitive, then raw).

- [ ] **Step 1: Write the failing tests.** Each builds a `GncFixture`, calls `GnucashReader.check` on its XML, and asserts on `Ready`:
  - `feat_import_gnucash_ac5_types_map_to_class_and_kind`: one account per type of the §5.2 table, `EQUITY` both with and without `equity-type = opening-balance`, and `TRADING` reported as `TradingAccount`. The root isn't imported, its children are top level, and nothing from the template root exists.
  - `feat_import_gnucash_ac6_one_opening_balance_per_currency`: EUR "Opening Balances" and "Starting Balances", and USD "Opening Balances". The kinds are `opening_balance`, `other` (`SecondOpeningBalance` naming `["Equity", "Starting Balances"]` or the actual path), and `opening_balance`.
  - `feat_import_gnucash_ac7_class_mismatch_moves_subtree`: the Liability "Car loan" with child "Interest" under the Asset "Car" becomes a top-level Liability subtree, with `MovedToTop` and path `["Car", "Car loan"]`.
  - `feat_import_gnucash_ac8_names`: "Groceries" and "groceries " become "Groceries" and "groceries (2)" (`NameCleaned` plus `NameDeduplicated`). An empty name becomes `env.ui_texts.unnamed_account` (`NameEmpty`).
  - `feat_import_gnucash_ac9_placeholder_with_splits`: a placeholder with 2 splits becomes non-placeholder (`PlaceholderWithSplits`). A placeholder without splits stays a placeholder.
  - `feat_import_gnucash_ac10_account_text_limits`: a 210-character name, 40-character code and 600-character description are cut to 200, 32 and 500, with notes lines "{label} in GnuCash: {full}".
  - `feat_import_gnucash_ac17_security_namespace_and_symbol`: `Fonds` gives `FONDS`, `NYSE Arca` gives `NYSE_ARCA`, and `FUND:abc` and `FUND:ABC` give `abc` and `ABC_2`. Three adjustments.
  - `feat_import_gnucash_ac18_unsupported_currency_blocks_only_when_used`: a DEM account and transaction plus an unused FRF give `Blocked` with exactly one `UnsupportedCurrencies { codes: ["DEM"] }`. Without the DEM account, the result is Ready and FRF appears nowhere in the report.
  - `iso4217_namespace_is_a_currency` (Review Focus 3).
  - `security_account_kind_needing_currency_becomes_other` (§5.3), and `income_account_in_security_blocks`.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-import-gnucash --test map_accounts`. Expected: FAIL.
- [ ] **Step 3: Implement the model, `map/commodity.rs`, `map/account.rs` and `map/text.rs`.** `text.rs` holds `clean_name(&str) -> (String, bool)` and `shorten(&str, max: usize) -> Option<(String, String)>`. Every built `Account` and `Commodity` goes through its domain constructor.
- [ ] **Step 4: Run them again.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: map commodities and accounts (AC5–AC10, AC17, AC18)`.

### Task 6: Transactions, splits and problems

**Files:**
- Create: `crates/ocash-import-gnucash/src/map/{amount.rs,transaction.rs,problems.rs}`
- Test: `crates/ocash-import-gnucash/tests/map_transactions.rs`, and unit tests in `amount.rs`

**Interfaces:**
- Produces `amount::to_decimal(r: Rational, scale: u32) -> Result<Decimal, AmountIssue>`, with `enum AmountIssue { Inexact, TooManyDigits, BadDenominator }`. Uses i128 arithmetic. A denominator ≤ 0 is `BadDenominator`, which maps to `MissingReference`.
- Produces `amount::smallest_scale(rs: impl Iterator<Item = Rational>, from: u32) -> Option<u32>` (search up to 18).
- Produces `post_date(ts: Timestamp) -> Date`, the UTC date of `ts + 12h`.
- Produces `map::transactions(..)`, which fills `ImportedBook.transactions`, `expected` and the problems. `expected.balances` is the sum per account of the GnuCash *quantities* as reduced i128 rationals, keyed by the mapped `AccountId`, then converted with `to_decimal` at the account commodity's scale. It's computed from `GncBook` directly, never from the mapped splits (§12.3).
- `check` returns all problems sorted by decision 1.

- [ ] **Step 1: Write the failing tests:**
  - Unit `amount_exact_and_inexact`: `4250/100`@2 gives `42.50`, `85/20`@2 gives `4.25`, `12345/1000`@2 gives `Inexact`, `i64::MAX/1`@0 is exact, `1/0` gives `BadDenominator`, and 29 significant digits give `TooManyDigits`.
  - `feat_import_gnucash_ac11_amounts_and_scales`: `±4250/100` EUR gives ±42.50. A security with fraction 100 holding `125/1000` gets scale 3 and amount 0.125, with `ScaleChanged` reported. A security with fraction 1000 whose amounts are all whole thousandths gets scale 3 with no adjustment.
  - `feat_import_gnucash_ac12_post_date_is_zone_independent`: the three timestamps of AC12 all give 2010-03-01. The test also runs itself as a child process three times (`std::env::current_exe()`, `--exact` with the inner test's name, env `TZ` = `UTC`, `Europe/Berlin`, `America/New_York`). Each child asserts the same.
  - `feat_import_gnucash_ac13_entered_at`: `2015-06-02T08:14:31Z` is kept exactly. A missing date gives the import's clock time and `EnteredAtMissing`.
  - `feat_import_gnucash_ac14_reconcile_states`: `n c y(2020-04-30) f v` give `NotReconciled`, `Cleared`, `Reconciled{2020-04-30}`, `Reconciled{post}` and `NotReconciled`. A `y` without a date gives the post date and `ReconcileDateMissing`.
  - `feat_import_gnucash_ac15_void_mapping`: 42.50 EUR voided with "Duplicate" becomes `void.reason == "Duplicate"`, with split values 0 and originals −42.50 / +42.50. An empty reason gives `ui_texts.voided_in_gnucash` (`VoidReasonEmpty`). Missing former values give zero originals (`VoidOriginalsMissing`).
  - `feat_import_gnucash_ac10_transaction_text_limits`: a 40-character number and a 600-character memo are cut to 32 and 500. The transaction notes hold "Number in GnuCash: …" and "Memo (Checking) in GnuCash: …" (the exact label format comes from `ImportTexts.in_gnucash`). Two adjustments.
  - `feat_import_gnucash_ac19_all_problems_listed`: the six cases of AC19 in one book give `Blocked` with six problems, in the order `Unbalanced` (with `off == 0.50`, `"EUR"`, date 2004-05-12, description "Rent", account Checking), `Unbalanced` (single split), `Inexact`, `OppositeSigns`, `PostDateOutOfRange`, `IncomeExpenseInSecurity`. The order follows the `ProblemKind` declaration.
  - `amount_differs_from_value_in_currency_account_blocks`, `transaction_currency_not_a_currency_blocks`, `missing_account_reference_blocks`.
  - `feat_import_gnucash_ac20_zero_single_split_skipped`: gives `EmptyTransactionSkipped`, and `expected.transactions` excludes it.
  - Void originals that are themselves inexact give `Inexact` (§6.7, last sentence).
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-import-gnucash`. Expected: the new tests FAIL.
- [ ] **Step 3: Implement `amount.rs`, `transaction.rs` and `problems.rs`.** Problem checks mirror `ocash_domain::transaction::validate`: run the domain validator on each mapped transaction and turn every `TransactionError` into a `ProblemKind`. Problems the domain can't see (inexact rationals, unsupported currencies) are checked before the mapping.
- [ ] **Step 4: Run them again.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: map transactions and collect problems (AC10–AC15, AC19)`.

### Task 7: Prices, not-imported list and step 3 defaults

**Files:**
- Create: `crates/ocash-import-gnucash/src/map/{price.rs,defaults.rs}`
- Modify: `specs/features/FEAT-IMPORT-GNUCASH.md` (Open questions: Q2)
- Test: `crates/ocash-import-gnucash/tests/map_prices.rs`

**Interfaces:**
- Produces `map::prices(..)` → `Vec<Price>` with `source: PriceSource::Import`, `transaction: None`, and `entered_at` = the GnuCash price time.
- Produces `defaults::suggested_name(file_name: &str) -> String` (strip every extension among `.gnucash .xml .gz .sqlite .sqlite3`, repeatedly). Produces `defaults::suggested_currency(..) -> String` (§2.4; the fallback is `ocash_app` FEAT-BOOK-CREATE's default; reuse the existing function that `create_defaults` uses).

- [ ] **Step 1: Write the failing tests:**
  - `feat_import_gnucash_ac16_prices`: ACME→EUR on 2024-01-05 at 200 (09:00) and 201 (17:00), a `1/3` price and a 0 price. One ACME price remains, with value 201 and source `Import`. `1/3` gives `0.3333333333333333`. The 0 price is skipped. The report has `PricesMerged`, `PriceRounded` and `PriceSkipped`, one each.
  - `price_of_commodity_equal_to_currency_skipped`. `template_price_skipped_silently`. `unsupported_currency_price_blocks`.
  - `feat_import_gnucash_ac20_not_imported_list`: gives exactly `[(Scheduled,2),(Budgets,1),(Business,4),(Lots,4)]`, zero kinds absent, and the 3 invoice posting transactions in `transactions`.
  - `feat_import_gnucash_ac24_defaults`: `Household.xml.gz` with 9,000 EUR and 400 USD transactions gives `"Household"` and `"EUR"`. A tie goes to the alphabetically first code. A book with no transactions takes the currency of the most accounts.
  - `feat_import_gnucash_ac4_counts_and_dates_builder`: counts and first and last dates for a small builder book. The full AC4 numbers come in Task 15.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement `price.rs` and `defaults.rs`.** Fill `ImportReport.counts`, `not_imported`, `split_action_as_number` and `may_be_open`.
- [ ] **Step 4: Run them again.** Expected: PASS. Add Q2 to the spec's Open questions.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: prices, not-imported list and defaults (AC16, AC20, AC24 core)`.

### Task 8: Writing, proving and recording the book

**Files:**
- Create: `crates/ocash-app/src/import/{write.rs,pending.rs}` (`job.rs` exists since Task 2)
- Modify:
  - `crates/ocash-app/src/ports.rs` (`BookFiles::create_imported`, `StoreRead::entry_details`);
  - `crates/ocash-app/src/history.rs` (`NewEntry.details`, `HistoryEntry.has_details`, `EntryDetails`);
  - `crates/ocash-app/src/summary.rs` (`IMPORT_GNUCASH`);
  - `crates/ocash-app/src/library.rs` (`import_book`);
  - `crates/ocash-storage-sqlite/src/{book.rs,history.rs,history_json.rs,files.rs}`;
  - `crates/ocash-storage-sqlite/src/sql/schema_v1.sql` (`details TEXT` on `history_entry`, edited in place: pre-MVP);
  - `crates/ocash-devtools` (the v1 fixture builder, if it asserts the schema).
- Test: `crates/ocash-app/tests/import_book.rs` (against real SQLite), and `crates/ocash-import-gnucash/tests/property.rs`

**Interfaces:**
- Already in `job.rs` (Task 2), listed here for reference:
  - `pub enum ImportPhase { Reading, Checking, Writing, CheckingBalances, Done }`;
  - `pub struct ImportJob`: `new() -> Arc<ImportJob>`, `phase()`, `set_phase(ImportPhase) -> Result<(), AppError>` (fails with `AppError::Cancelled` if cancelled), `advance(n: u64)`, `set_total(n: u64)`, `progress() -> (ImportPhase, u64, u64)`, `cancel()`, `cancel_flag() -> &CancelFlag`. Reuses `rewrite::CancelFlag`.
- Produces `pending.rs`:
  - `pub struct PendingImports`: `new(journal: PathBuf)`, `begin(temp: &Path) -> io::Result<()>`, `end(temp: &Path) -> io::Result<()>`, `clean_up() -> io::Result<u32>` (deletes each listed file that still exists, then empties the journal).
  - It uses an atomic journal rewrite (write a temp file, then rename).
- Produces the port:
  ```rust
  fn create_imported(&self, path: &Path, name: BookName, settings_currency: CommodityId, encryption: NewEncryption, origin: Origin,
                     book: &ImportWrite<'_>, job: &ImportJob, pending: &PendingImports,
                     verify: &dyn Fn(&dyn StoreRead) -> Result<(), AppError>) -> Result<Self::Store, AppError>;
  pub struct ImportWrite<'a> { pub commodities: &'a [Commodity], pub accounts: &'a [Account], pub transactions: &'a [Transaction], pub prices: &'a [Price] /* imported + derived */, pub audit: NewEntry }
  ```
  - Storage runs `create_book_with` with the temp prefix `.ocash-import-`.
  - Inside the one SQL transaction, it inserts in this order: commodities, settings, accounts, transactions, prices. It calls `job.advance` every 1,000 rows and checks the cancel flag.
  - The `create_book` audit entry comes first, then the import entry.
  - It reopens the temp file as a store (same key), calls `verify`, and renames only on `Ok`.
  - `pending.begin` comes before the temp file is created, and `pending.end` after the rename or the drop.
- Produces `Library::import_book(&self, folder: &Path, name: BookName, default_currency: &str, encryption: NewEncryption, origin: Origin, book: ImportedBook, job: &ImportJob, pending: &PendingImports) -> Result<ImportDone, AppError>`.
  - `pub struct ImportDone { pub created: CreatedBook, pub report: ImportReport }` (with `imported_at` and `balances_checked` set).
  - Errors: the new `AppError::ImportMismatch { accounts: Vec<Vec<String>>, transactions: (u64, u64) }` (wire code `import.mismatch`), and `AppError::Cancelled`.
  - It derives transaction prices (decision 6), and runs the verification of §12.3: `own_balances_as_of(LAST_POST_DATE)` against `expected.balances`, and the count against `expected.transactions`.
  - The audit summary params are `accounts`, `transactions` and `prices`, and `details: Some(EntryDetails::ImportReport(report))`.
- Produces `StoreRead::entry_details(seq: Seq) -> Result<Option<EntryDetails>, AppError>`. JSON is encoded in `history_json.rs`, with a stable field naming of snake_case and a `"v": 1` tag.

- [ ] **Step 1: Write the failing tests** (all in `import_book.rs`, using `GnucashReader` from a dev-dependency on `ocash-import-gnucash`, the builder, and `SqliteBookFiles`):
  - `feat_import_gnucash_ac21_balances_match`: every imported account's own balance equals `expected`, the result reports `balances_checked == accounts`, and the folder holds exactly `Household.ocash`.
  - `feat_import_gnucash_ac21_forced_mismatch_keeps_nothing`: tamper one `expected.balances` entry (the test hook is the public `ImportedBook` itself). The result is `ImportMismatch` naming that account's path, and the folder is empty: no `.ocash`, no `.tmp`, an empty journal.
  - `feat_import_gnucash_ac22_cancel_while_writing`: a job cancelled from inside `job.advance` once phase is `Writing` (a test hook via a wrapping `ImportJob` callback) gives `Cancelled`, and the folder is empty.
  - `feat_import_gnucash_ac22_cleanup_after_crash`: write a journal entry and a stray `.ocash-import-x.tmp`. `PendingImports::clean_up()` returns 1, and the folder is empty.
  - `feat_import_gnucash_ac13_ids_are_new_uuid_v7`: every transaction and split id has version 7 and none equals a builder GUID.
  - `feat_import_gnucash_ac15_unvoid_restores`: after the import, `unvoid` (the existing command) gives Checking −42.50 and Groceries +42.50.
  - `feat_import_gnucash_ac26_history`: the history has exactly `create_book` and an `Audit` entry with `import_gnucash`, origin `import:gnucash`, summary params `{accounts, transactions, prices}`, and `entry_details` equal to the returned report. `peek_undo()` is `None`.
  - `feat_import_gnucash_ac25_encryption`: `NewEncryption::Passphrase` gives an encrypted file that opens only with the key, and `None` gives a plain file.
  - `feat_import_gnucash_ac24_existing_file_gets_number`: an existing `Household.ocash` gives `Household (2).ocash` (reuses `free_book_path`).
  - Property test `ready_books_pass_domain_validation` (Review Focus 1), in `property.rs`. It generates random `GncFixture`s (random account types, commodities, fractions, rationals, splits). Whenever `check` is `Ready`, every entity validates with the domain validators, and `import_book` succeeds.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-app --test import_book` and `cargo test -p ocash-import-gnucash --test property`. Expected: FAIL.
- [ ] **Step 3: Implement** `pending.rs`, the schema column, history `details`, `create_imported` and `import_book`.
- [ ] **Step 4: Run them again.** Then run `just check`. Expected: PASS. The existing storage fixture tests still pass with the edited schema; per the "pre-MVP schema changes" rule, no migration is needed.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: write, prove and record the imported book (AC13, AC15, AC21, AC22, AC25, AC26 core)`.

### Task 9: Import sources and the API contract (needs ADR 0012 accepted)

**Files:**
- Create: `crates/ocash-app/src/import/sources.rs`, `crates/ocash-api/src/dto/import.rs`
- Modify:
  - `crates/ocash-api/src/operations.rs`;
  - `crates/ocash-api/src/message_keys.rs` (`import.not_a_gnucash_book`, `import.unreadable`, `import.too_large`, `import.mismatch`, `import.busy`, `import.source_gone`);
  - `crates/ocash-api/src/dto/history.rs` (`EntryHeaderDto.has_details`);
  - `ui/src/api/generated/*` (`just gen`).
- Test: `crates/ocash-app/tests/import_sources.rs`, `crates/ocash-api/tests/import_ops.rs`

**Interfaces:**
- Produces `ImportSources`:
  - `new(reader: Arc<dyn ForeignBookReader>)`;
  - `add(&self, owner: &str, path: PathBuf, file_name: String, owned: bool) -> Result<(ImportSourceId, Option<ForeignFormat>), AppError>`;
  - `check(&self, owner, id, env) -> Result<CheckSummary, AppError>` (stores the outcome);
  - `items(&self, owner, id, list: ItemList, offset: u64, limit: u32) -> Result<ItemPage, AppError>`;
  - `job(&self, owner, id) -> Result<Arc<ImportJob>, AppError>`;
  - `ready_for_import(&self, owner, id, env) -> Result<Result<ImportedBook, CheckSummary>, AppError>` (§2.6: it re-reads and re-checks the file; `Err(summary)` means blocked now);
  - `discard(&self, owner, id)` deletes the file when `owned`, and `discard_owner(&self, owner)` does so for all of an owner's sources;
  - `ItemList { Problems, Adjustments }`;
  - `CheckSummary { outcome: Ready|Blocked, report: ImportReport, counts_by_kind: Vec<(String, u64)> }`.
- Produces the operations (ADR 0003 table):
  ```
  lifecycle {
      import_check: ImportSourceRequest => ImportCheckDto;
      import_items [list]: ImportItemsRequest => ImportItemsDto;
      import_progress: ImportSourceRequest => ImportProgressDto;
      cancel_import: ImportSourceRequest => EmptyResponse;
      discard_import_source: ImportSourceRequest => EmptyResponse;
      import_gnucash [secret]: ImportGnucashRequest => ImportGnucashDto;   // {source, name, default_currency, folder?, passphrase?, remember?, texts}
  }
  book    { history_entry_details: HistoryEntryRequest => Option<ImportReportDto>; }
  desktop { import_source_from_path: PathRequest => ImportSourceDto; choose_import_file: EmptyRequest => ChosenPathDto; open_import_window: OpenImportWindowRequest => EmptyResponse; }
  ```
  - `ImportGnucashDto` is a tagged union: `done { book: BookInfoDto, report: ImportReportDto }`, `blocked { check: ImportCheckDto }` (AC29), or `mismatch { accounts: Vec<String>, expected_transactions, imported_transactions }`.
  - `ImportSourceDto { source, file_name, format: Option<String> }`.
  - The DTOs mirror the Task 5 model one-to-one, with decimals as strings.
- Produces the dispatch helpers in `ocash-api`: `pub fn import_lifecycle_call(sources: &ImportSources, library: &Library<F>, pending: &PendingImports, owner: &str, name: &str, req: Value, folder: impl FnOnce(..)) -> Result<Value, ApiError>`. Both transports call it, so they hold no logic. `import_gnucash` returns the `CreatedBook` to the transport, which registers the handle exactly as `create_book` does.

- [ ] **Step 1: Write the failing tests:**
  - `feat_import_gnucash_ac29_file_changed_before_import`: check (Ready), rewrite the builder file with an unbalanced transaction, then `import_gnucash`. The result is `blocked` with the new problem, and nothing is created.
  - `import_source_deleted_before_import_is_unreadable` (Review Focus 5).
  - `import_items_pages_in_sort_order`: 5,000 unbalanced transactions give `counts_by_kind == [("unbalanced", 5000)]`, and pages of 500 concatenate to the sorted list.
  - `owned_source_file_removed_on_discard`.
  - `crates/ocash-api/tests/import_ops.rs`: round-trips every operation through `import_lifecycle_call`. Each DTO serialises decimals as strings.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement** `sources.rs`, the DTOs, the operations and the helpers. Run `just gen`.
- [ ] **Step 4: Run them again.** Run the tests, then `just check`. Expected: PASS, and the generated types are committed.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: import sources and operations in ocash-api (AC29)`.

### Task 10: Desktop transport

**Files:**
- Modify: `apps/desktop/src/{ipc.rs,windows.rs,dialogs.rs,os_open.rs,lib.rs}` and `apps/desktop/Cargo.toml` (`ocash-import-gnucash`)
- Test: `apps/desktop/tests/import.rs`

**Interfaces:**
- `Desktop` gets these fields: `imports: ImportSources` (owner = window label) and `pending: PendingImports` (journal in the app data dir).
- `window_closed` calls `imports.discard_owner(label)`. Startup calls `pending.clean_up()`.
- `choose_import_file` uses the dialog filters `*.gnucash *.xml *.gz *.sqlite *.sqlite3` plus "All files".
- `open_import_window { path: Option<String> }` opens a new window. `WindowStartDto` gets `import_path: Option<String>`, which the UI reads to route to `/start/import` (step 2 when the path is set).
- `import_gnucash` registers the window handle and does the keychain remember exactly like `create_book`.

- [ ] **Step 1: Write the failing tests:**
  - `feat_import_gnucash_ac23_source_unchanged_desktop`: builder XML and SQLite files are checked and imported through `Desktop::lifecycle`. Their bytes and mtimes are unchanged, and no new file appears in their folder.
  - `feat_import_gnucash_ac22_restart_cleans_temp`: run the import in a child process (`current_exe` with an inner test that blocks in `Writing` through a test-only env hook `OCASH_TEST_PAUSE_IMPORT`) and kill it. A new `Desktop` startup leaves no `.tmp` and no `.ocash`.
  - `feat_import_gnucash_ac25_desktop_unprotected_and_protected`.
  - `import_window_carries_path`.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-desktop --test import` (use the actual package name). Expected: FAIL.
- [ ] **Step 3: Implement** the desktop wiring.
- [ ] **Step 4: Run them again.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: desktop transport (AC22, AC23, AC25)`.

### Task 11: Web transport and upload

**Files:**
- Create: `apps/server/src/upload.rs`
- Modify: `apps/server/src/{lib.rs,sessions.rs,lifecycle.rs,api.rs,gate.rs,main.rs}` and `apps/server/Cargo.toml`
- Test: `apps/server/tests/import.rs`

**Interfaces:**
- `POST /api/v1/upload`: a raw body with its own `DefaultBodyLimit::max(MAX_FILE_BYTES)`, mounted outside the 1 MiB layer.
  - It streams to `tempfile::NamedTempFile` (mode 0600) in the server temp dir, never in the books folder.
  - It returns `ImportSourceDto` JSON and sets or extends the pending import session (decision 4).
  - The file name comes from `X-Ocash-File-Name` (percent-decoded; only the final path component is kept).
- `Sessions`: a new pending kind `Import { sources: Vec<ImportSourceId> }`. Expiry and `lock` call `imports.discard_owner(session_id)`.
- `import_gnucash` in web mode refuses a request without a passphrase with `book.protection_required` (the existing create_book rule). On success it converts the pending session to a book session.
- Startup calls `PendingImports::clean_up()` for `<books>/.ocash-pending-imports`.

- [ ] **Step 1: Write the failing tests:**
  - `feat_import_gnucash_ac28_upload_removed_on_cancel_and_expiry`: an upload followed by `discard_import_source` removes the temp file. A second upload followed by session expiry (the injected clock advances past the idle timeout, plus a sweep) removes the file too.
  - `feat_import_gnucash_ac25_web_requires_protection`: no passphrase gives an error. With a passphrase, the result is an encrypted book and an open session.
  - `feat_import_gnucash_ac27_logs_hold_no_content`: run a full upload, check and import with a builder book whose names are unique markers. The captured logs contain none of the account names, descriptions or amounts (reuse the NFR-SECURITY AC18 log scan helper).
  - `upload_too_large_refused`: a body larger than the limit, with a test limit through a `ServerConfig` override, gives 413 / `import.too_large` and leaves no temp file.
  - `upload_interrupted_leaves_nothing` (Review Focus 5).
  - `upload_needs_csrf_and_respects_remote_http_refusal`. `third_pending_upload_is_busy`.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-server --test import`. Expected: FAIL.
- [ ] **Step 3: Implement** `upload.rs`, the session kind and the wiring.
- [ ] **Step 4: Run them again.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: upload and web transport (AC25, AC27, AC28)`.

### Task 12: UI entry points, client and platform

**Files:**
- Modify:
  - `ui/src/api/{client.ts,tauri.ts,http.ts,mock.ts}`: `createImportSource(input: { path: string } | { file: File }): Promise<ImportSourceDto>`; HTTP uses `fetch` with a streamed body to `/api/v1/upload` and the CSRF header; Tauri calls `import_source_from_path`;
  - `ui/src/platform/{platform.ts,desktop.ts,web.ts,fake.ts}`: `chooseImportFile(): Promise<string | null>`, `openImportWindow(path: string | null): void`;
  - `ui/src/shell/router.ts`: `/start/import`;
  - `ui/src/commands/global.ts`: `book.importGnucash`, available on the start screen and always on desktop; from an open book it calls `openImportWindow(null)`;
  - `ui/src/features/book/StartScreen.vue`: the entry and the drop handling;
  - the shell drop handler for open windows;
  - the i18n catalogs.
- Create: `ui/src/features/import-gnucash/commands.ts`
- Test: `ui/src/features/book/StartScreen.test.ts`, `ui/src/features/import-gnucash/commands.test.ts`

Drop handling: an `.ocash` file opens as before. Any other file goes through `createImportSource({ path })`:
- if the format is set: on the start screen, go to `/start/import?source=<id>` at step 2; in an open window, call `openImportWindow(path)` and discard the source here;
- if the format is null: `discard_import_source`, and the FEAT-BOOK-CREATE 4.4 message.

- [ ] **Step 1: Write the failing tests:**
  - `FEAT-IMPORT-GNUCASH-AC1: start screen opens step 1`, for both the desktop and web fakes (Choose file… vs the upload field).
  - `AC1: dropped GnuCash file opens step 2`. `AC1: dropped PDF shows the 4.4 message`.
  - `book.importGnucash from an open book opens a new window`.
- [ ] **Step 2: Run them.** Run `pnpm -C ui vitest run src/features/book src/features/import-gnucash`. Expected: FAIL.
- [ ] **Step 3: Implement** the entry points, client and platform additions.
- [ ] **Step 4: Run them again.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: entry points, drop handling and import sources in the UI (AC1)`.

### Task 13: Flow steps 1 and 2 (choose and check)

**Files:**
- Create in `ui/src/features/import-gnucash/`:
  - `ImportFlow.vue`, which holds the state and the step indicator, reusing the setup flow's indicator;
  - `flow.ts`, a pure state machine: `choose → checking → check(ready|blocked) → book → protection → importing → result | failure`;
  - `StepChooseFile.vue`, `StepCheck.vue`;
  - `ImportItemsList.vue`: grouped by kind with counts visible, and virtualised with TanStack Virtual over `import_items` pages;
  - `present.ts`: the adjustment, problem and not-imported texts, plain and expert, from the catalog;
  - `report.ts`: `renderProblemList(pages, t, formatters) -> string` and `renderReport(report, t, formatters) -> string`;
  - `queries.ts`.
- Test: `flow.test.ts`, `present.test.ts`, `report.test.ts`, `StepCheck.test.ts`

Behaviour:
- Choosing a file calls `createImportSource`, then `import_check`. `import_progress` is polled at 250 ms while the check runs, following the rewrite progress pattern of FEAT-BOOK-ENCRYPTION. **Cancel** calls `cancel_import`.
- Format null gives "This isn't a GnuCash book. Choose a file saved by GnuCash."
- `import.unreadable` gives "This GnuCash file couldn't be read. It may be damaged." and `import.too_large` gives "This file is too large to import."
- `Esc` and **Cancel** call `discard_import_source` and leave the flow.
- **Save list…** fetches all pages, then `platform.saveTextFile(<name>-problems.txt, …)`, after the plaintext notice (§13.3).

- [ ] **Step 1: Write the failing tests:**
  - `AC3: not a GnuCash book and unreadable messages` (mock client errors).
  - `AC4: ready shows file name, date range and counts` (mock DTO with the AC4 numbers; formatted with the locale).
  - `AC18: unsupported currencies message`. `AC19: blocked lists six problems grouped by kind, first "off by 0.50 EUR"; Save list contains all six`.
  - `AC23: may-be-open warning allows Continue`.
  - `AC30: 5,000 problems render counts per kind without scrolling and a virtualised list (≤ 100 rows in the DOM); Save list contains 5,000 lines`.
  - `present: plain mode uses accounts/categories and no forbidden term; expert adds GnuCash type and class` (AC31 copy part).
  - `flow.ts` transitions, including `Esc` discarding the source.
- [ ] **Step 2: Run them.** Run `pnpm -C ui vitest run src/features/import-gnucash`. Expected: FAIL.
- [ ] **Step 3: Implement** steps 1 and 2.
- [ ] **Step 4: Run them again.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: choose and check steps (AC3, AC4, AC18, AC19, AC23, AC30 UI)`.

### Task 14: Steps 3 and 4, import, result, failure and the history report

**Files:**
- Modify:
  - `ui/src/features/book/create/StepBook.vue`: props `defaultName`, `defaultCurrency`;
  - `ui/src/features/book/create/StepProtection.vue`: prop `primaryLabel`;
  - `ui/src/features/history/EntryView.vue`: an **Import report** button when `has_details`, which calls `history_entry_details`, then `renderReport`, then `saveTextFile`.
- Create in `ui/src/features/import-gnucash/`: `ImportProgressView.vue` (phase in an `aria-live="polite"` region, a progress bar, Cancel), `ImportResult.vue`, `ImportFailure.vue` (the mismatch message plus **Save details…**: counts and account names only).
- Test: `ImportFlow.test.ts` (with `mountShell` and the mock client), `EntryView.test.ts` (extended)

Behaviour:
- **Import** sends `import_gnucash` with the `texts` from the catalog in the UI language. The progress view polls `import_progress`.
- A `blocked` result returns to step 2 with the new problems (AC29).
- `done` shows the result. **Open book** goes to Overview through the same path `create_book` uses.

- [ ] **Step 1: Write the failing tests:**
  - `AC24: step 3 defaults to "Household" and EUR from the check`.
  - `AC25: web has no "Don't protect"; desktop with protection shows the recovery-key step before import runs; desktop "Don't protect" sends no passphrase`.
  - `AC21: result reads "Import finished: 12,412 transactions added. All 87 account balances match GnuCash."`, and `0 transactions` for an empty book. `AC21: mismatch shows the message and Save details… without amounts`.
  - `AC29: blocked import result returns to step 2 with the new problem`.
  - `AC26: entry view offers the import report with the same text as the result screen`.
  - `AC31: every step, the blocked list and the result complete with the keyboard only; the progress phase is in a live region`.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement** steps 3 and 4, the progress, result and failure views, and the history report button.
- [ ] **Step 4: Run them again.** Then run `just check`. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: book, protection, import, result and report (AC21, AC24–AC26, AC29, AC31 UI)`.

### Task 15: Fixtures from real GnuCash (needs Docker or podman)

> **Skipped (decided by the human on 2026-12-10):** no files saved by real GnuCash are committed; real GnuCash books are tested by hand. Spec 14.2 is amended. AC2 and AC4 are covered with the test builder instead (`parity.rs`, `map_prices.rs`).

**Files:**
- Create:
  - `tests/fixtures/gnucash/build.py`: one scripted description in Python with the `gnucash` bindings, seeded `random`, producing the AC4 book and a small "features" book that holds every case of AC5–AC17 and AC20;
  - `tests/fixtures/gnucash/Containerfile.v3` (Ubuntu 20.04, `gnucash python3-gnucash`, GnuCash 3.8) and `Containerfile.v5` (Ubuntu 24.04, GnuCash 5.5);
  - `tests/fixtures/gnucash/README.md`: how to rebuild, and which files are hand-edited;
  - `tests/fixtures/gnucash/{v3,v5}/{household,features}.{gnucash,xml,sqlite}`. `.gnucash` is compressed XML;
  - `tests/fixtures/gnucash/blocked/*.xml` (hand-edited for AC18 and AC19) and `damaged/truncated.gnucash`.
- Modify: `justfile` (`gnucash-fixtures`: build both images and run the script; not part of `just check`)
- Test: `crates/ocash-import-gnucash/tests/real_files.rs`

AC4 numbers: 87 accounts in total (accounts plus categories), 12,412 transactions from 1998-03-01 to 2026-11-30, 3,210 prices, 4 securities. The script asserts them before saving.

- [ ] **Step 1: Write the failing tests:**
  - `feat_import_gnucash_ac2_real_files_identical`: for each version, the three formats give equal check results, reports, and imported books compared by content with ids aside (a helper that maps ids to stable keys).
  - `feat_import_gnucash_ac4_counts_and_dates` on `v5/household.*` and `v3/household.*`.
  - `feat_import_gnucash_ac26_summary_counts` (87, 12,412, 3,210).
  - `features_book_matches_builder_expectations`: rerun the key assertions of Tasks 5–7 on the real features book.
- [ ] **Step 2: Run them.** Run `just gnucash-fixtures`, then `cargo test -p ocash-import-gnucash --test real_files`. Expected: FAIL at first, through mismatches between the builder and real GnuCash. Fix the readers, never the fixtures.
- [ ] **Step 3: Make them pass.** Fix the readers and mapping where real files differ from the builder (split order, slot paths, template handling). Correct the builder so it matches.
- [ ] **Step 4: Run them again.** Expected: PASS. Then run `just check`.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: fixtures from GnuCash 3.8 and 5.5 (AC2, AC4)`.

### Task 16: End-to-end journey, performance check and status

**Files:**
- Create: `e2e/tests/import-gnucash.spec.ts`
- Modify:
  - `e2e/helpers/views.ts`: add the import steps to `tour`, for axe, focus and zoom;
  - `crates/ocash-devtools` (`just perf`): checking and importing the NFR-PERFORMANCE reference book exported as GnuCash XML by the builder, logged, with no asserted timing (NFR-PERFORMANCE 4.1);
  - `specs/features/FEAT-IMPORT-GNUCASH.md` (`status: implemented`, only if Q2 is settled), `specs/index.md`, and the roadmap.

- [ ] **Step 1: Write the journey.** Web mode: upload `v5/household.gnucash`, check, set name and passphrase, import, see the result, open the book, then verify the Overview and the history entry. Keyboard only. Then the blocked journey with `blocked/ac19.xml`.
- [ ] **Step 2: Run the affected e2e specs once.** Run `just e2e tests/import-gnucash.spec.ts`, and the tour spec once. Expected: PASS.
- [ ] **Step 3: Run the performance check.** Run `just perf`. Note the check and import times in the commit description. The guide is under a minute to check and a few minutes to import.
- [ ] **Step 4: Update statuses.** Move the spec to `implemented` if every criterion has a passing test and the open questions are settled. Otherwise leave it `accepted` and list what's left.
- [ ] **Step 5: Run the full checks.** Run `just check`, then the full `just e2e` (before merging the feature branch). Commit with the message `FEAT-IMPORT-GNUCASH: journey, performance check and status`.
