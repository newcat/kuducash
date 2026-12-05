# M3 Application Layer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build `ocash-app`: commands and queries over ports, with change history, undo/redo, audit entries, compaction, register pages backed by balance checkpoints, and sidebar balances. Add the v1 fixture, the reference-book generator and hot-path tests P1–P4.

**Architecture:**
- **Ports.** `ocash-app` defines the ports: `Clock`, `IdSource`, `BookStore`, `StoreRead` and `StoreWrite`. `ocash-storage-sqlite` now depends on `ocash-app` and implements them (`docs/architecture.md` allows this dependency).
- **Every command does the same steps:**
  1. Load the context through `StoreRead`.
  2. Validate with `ocash-domain`.
  3. Build an ordered list of `Change`s (entity, before, after).
  4. Call `StoreWrite::record`. It applies the changes and appends one history entry, in the same SQL transaction.
- **Undo and redo reuse the change lists.** Undo applies the inverse list: reversed, with before and after swapped. Redo applies the list again.
- **The derived data stays in storage:** ordering copies, balance checkpoints and the canonical JSON of history states.

**Tech Stack:**
- Rust 1.100.1, edition 2024.
- Existing workspace crates.
- New in the storage crate: `serde` 1 (derive) and `serde_json` 1, for the canonical JSON states of DOM-DATA-MODEL §4. `serde_json::to_string` on structs writes fields in declaration order with no whitespace, which is canonical by construction.
- New crate `ocash-devtools` (`publish = false`) for the fixture builder, the reference-book generator and the hot-path tests.

**Spec:**
- Main specs:
  - `specs/domain/DOM-HISTORY.md`
  - `specs/nfr/NFR-PERFORMANCE.md`
  - `specs/domain/DOM-DATA-MODEL.md` (§3, §4, AC7–AC11, AC14)
- Remaining criteria from M1 and M2:
  - DOM-TRANSACTION AC5, AC6, AC14, AC15
  - DOM-ACCOUNT AC8
  - DOM-MONEY AC8
  - DOM-PRICE AC1, AC4, AC15
  - DOM-BOOK AC9 and the AC10 remainder
- Feature sections used by queries: `specs/features/FEAT-REGISTER.md` §2.1 and §11.1, and `specs/features/FEAT-ACCOUNTS.md` §3.3–3.6.
- `docs/adr/0003-architecture-and-api.md`
- `docs/architecture.md`

### Acceptance criteria in M3

| Spec | Done in M3 | Partly (finished later) |
|------|-----------|--------------------------|
| DOM-HISTORY | AC1–AC6, AC8–AC14 | AC7: undo skips an `Audit` entry, shown with `check_book`. The passphrase change is M6. AC15: two handles on one session. Over HTTP it's M4. |
| DOM-DATA-MODEL | AC7 (with commands), AC8, AC9, AC10, AC11, AC14 | — (AC16 is M6) |
| DOM-TRANSACTION | AC5, AC6, AC14, AC15 | — |
| DOM-ACCOUNT / DOM-MONEY | AC8 / AC8 | — |
| DOM-PRICE | AC1, AC4, AC15 | — |
| DOM-BOOK | AC9, AC10 (domain invariants) | — (AC16 is M4) |
| NFR-PERFORMANCE | AC1, AC4 | AC2: P1–P4 here, P5 in M5. AC3 is M4. |
| FEAT-ACCOUNTS | AC8, AC9, AC10 (values only) | The UI side is M6. |

At the end, DOM-PRICE, DOM-TRANSACTION, DOM-MONEY and DOM-ACCOUNT should have every criterion covered by tests (Task 15).

### Decisions this plan makes (raise any you disagree with at review)

1. **"Go to date" position** (FEAT-REGISTER doesn't define it). The landing row is the last transaction in canonical order with `post_date ≤ date`. Its running balance is the balance as of that date. If there is none, the row is the oldest transaction. Task 7 also adds this as an Open question in FEAT-REGISTER, with this as the proposal.
2. **Price replacement** (DOM-PRICE rule 2) updates the existing row in place. It keeps the id, takes the new value, and sets `entered_at` to now. The history shows one change with before and after.
3. **Transaction prices on an edit** are matched by (commodity, currency):
   - same pair: updated in place;
   - new pair: created;
   - pair gone: deleted.
   Voiding deletes them. Unvoiding creates them again with new ids and the same values.
4. **Summary amount** of a transaction: the sum of its positive split values, in the transaction currency, as canonical text.
5. **Origins of file-level entries:**
   - `create_book` takes the origin of the caller (`NewBook.origin`); `migrate_book` takes an `origin` parameter.
   - The automatic check after an unclean open isn't recorded, because `open_book` has no clock. The `check_book` command is recorded.
6. **`book_meta` state in the history:** `id`, `book_id`, `name`, `created_at`, `created_with`. `clean_close` and `history_floor_seq` describe the file, not book data, so they're left out.
7. **Compaction with a date after today** is rejected (`app.compaction_in_future`), because it would also remove the compaction's own `Audit` entry.

## Global Constraints

- **Layers** (`docs/architecture.md`):
  - `ocash-domain` gets no new dependencies.
  - `ocash-app` depends only on `ocash-domain`, `jiff` (workspace, alloc-only), `uuid`, `rust_decimal`, `thiserror` and `getrandom`. It never depends on rusqlite, serde, Tauri or axum.
  - `ocash-storage-sqlite` may add `ocash-app`, `serde` and `serde_json`.
- **Lint header:** `ocash-app/src/lib.rs` copies the storage crate's lint header: `forbid(unsafe_code)`, `deny(float_arithmetic, float_cmp)` and `warn(must_use_candidate, return_self_not_must_use)`.
- **SQL:**
  - All SQL stays in `crates/ocash-storage-sqlite/src/sql/queries.rs` and `schema_v1.sql`.
  - The DOM-DATA-MODEL-AC6 static check must keep passing: no SQL arithmetic, aggregation, `CAST` or comparison on decimal columns. `count(*)` and comparisons on date, timestamp and id columns are fine.
- **Schema:** stays at format version 1 (`VMAX = 1`). M3 adds no columns.
- **Constants:**

  | Name | Value | Source |
  |------|-------|--------|
  | `BULK_UNDO_THRESHOLD` | 1000 | DOM-HISTORY rule 10 |
  | `CHECKPOINT_INTERVAL` | 1024 | DOM-DATA-MODEL §3.3 |
  | `MAX_PAGE` | 500 | NFR-PERFORMANCE §3.1 |

- **Error codes:** errors carry stable codes (`app.*`) and never user data (NFR-SECURITY 9).
- **Redacted `Debug`:** drafts, `Summary`, `Change` and `EntityState` get a `Debug` that redacts descriptions, names, memos and amounts, as the domain types do.
- **Tests:**
  - Names that verify a criterion carry its id in snake case (`fn dom_history_ac4_…`).
  - App tests live in `crates/ocash-app/tests/` and use a real temporary book. `ocash-storage-sqlite` is a dev-dependency of `ocash-app`. Cargo allows this cycle for integration tests. If it is refused, move those test files to `crates/ocash-storage-sqlite/tests/` and record a ruling.
- **Gate:** `just check` passes at the end of every task.
- **Commits:**
  - Messages start with the spec id and the criteria covered.
  - They end with:
    ```
    Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
    Claude-Session: https://claude.ai/code/session_01856puMxTaghaXa53jXeXXe
    ```

## Review Focus

1. **An edit that moves a split to another account, then its undo.** The checkpoints of both the old and the new account must be invalidated, and both registers must stay correct. Test in Task 7.
2. **Undo of `create_account` that also created a currency.** The Undo entry deletes the commodity. Its encoded `before` states still need that commodity's scale, and the entry must decode again. Test in Task 6.
3. **The bulk-undo backup fails** (unwritable folder). The undo must not run, and nothing may change. Test in Task 5.
4. **Transactions with the same `post_date` and `entered_at`.** The register order and the running balances must follow the transaction id. Test in Task 7.
5. **Compaction that removes every entry but its own `Audit` entry.** Undo then reports nothing to undo, and `history_floor_seq` is that entry's `seq`. Test in Task 9.

---

### Task 1: `ocash-app` crate with the environment ports

**Files:**
- Create: `crates/ocash-app/Cargo.toml`, `crates/ocash-app/src/lib.rs`, `crates/ocash-app/src/env.rs`, `crates/ocash-app/src/error.rs`
- Modify: `crates/ocash-storage-sqlite/Cargo.toml`, `src/lib.rs`, `src/clock.rs` (delete it and re-export), `src/book.rs` (`new_uuid_v7` → `IdSource`), `src/backup.rs` (`BackupReason` moves to the app)
- Test: `crates/ocash-app/tests/env.rs`, `crates/ocash-storage-sqlite/tests/book_open.rs` (one new test)

**Interfaces:**
- Produces, in `ocash_app`:
  - The clock:
    - `pub trait Clock: Send + Sync { fn now(&self) -> Timestamp; }`
    - `pub struct SystemClock`, moved unchanged from storage.
  - Ids:
    - `pub trait IdSource: Send + Sync { fn new_uuid(&self, now: Timestamp) -> Result<Uuid, AppError>; }`
    - `pub struct RandomIds`: UUIDv7 from `now`'s milliseconds plus 10 bytes from `getrandom::fill`. This is the body of storage's `new_uuid_v7`. A getrandom failure gives `AppError::RandomSource`.
  - Origins:
    - `pub enum Origin { Desktop, Web, Import(String), System }`
    - `fn as_text(&self) -> String`, giving `desktop`, `web`, `import:<name>` or `system`.
    - `fn parse(text: &str) -> Option<Origin>`. The importer name may not be empty.
  - Backup reasons:
    - `pub enum BackupReason { Migration, BulkUndo, Compaction }`
    - `fn as_text(self) -> &'static str`, giving `migration`, `bulk-undo` or `compaction`.
    - `fn from_text(&str) -> Option<BackupReason>`.
  - Errors:
    - `pub enum AppError { Store { code: &'static str }, RandomSource }`, using `thiserror`.
    - `fn code(&self) -> &'static str`. `Store` returns its code; `RandomSource` returns `app.random_source`.
    - Later tasks add variants.
- Produces, in storage:
  - `pub use ocash_app::{BackupReason, Clock, SystemClock};`
  - `impl From<StorageError> for AppError`, mapping to `AppError::Store { code: e.code() }`.
  - `pub fn create_book_with_ids(new: NewBook<'_>, clock: &dyn Clock, ids: &dyn IdSource) -> Result<Book, StorageError>`. Every UUID made while creating comes from `ids`. `create_book` calls it with `RandomIds`.

- [ ] **Step 1: Write the failing tests**

```rust
// crates/ocash-app/tests/env.rs
#[test]
fn random_ids_are_v7_and_carry_the_clock_millisecond() {
    let now = jiff::Timestamp::from_millisecond(1_764_000_000_123).unwrap();
    let a = RandomIds.new_uuid(now).unwrap();
    let b = RandomIds.new_uuid(now).unwrap();
    assert_eq!(a.get_version_num(), 7);
    assert_ne!(a, b);
    let (secs, nanos) = a.get_timestamp().unwrap().to_unix();
    assert_eq!(secs * 1000 + u64::from(nanos / 1_000_000), 1_764_000_000_123);
}

#[test]
fn origins_round_trip_as_text() {
    for (o, t) in [(Origin::Desktop, "desktop"), (Origin::Web, "web"), (Origin::System, "system"),
                   (Origin::Import("csv".into()), "import:csv")] {
        assert_eq!(o.as_text(), t);
        assert_eq!(Origin::parse(t), Some(o));
    }
    assert_eq!(Origin::parse("import:"), None);
}

#[test]
fn backup_reasons_use_the_spec_names() {
    assert_eq!(BackupReason::BulkUndo.as_text(), "bulk-undo");
    assert_eq!(BackupReason::from_text("compaction"), Some(BackupReason::Compaction));
}
```

```rust
// crates/ocash-storage-sqlite/tests/book_open.rs
#[test]
fn create_book_with_ids_takes_every_id_from_the_source() {
    // CountingIds hands out Uuid::from_u128(1), (2), …
    let book = create_book_with_ids(new_book_args(...), &clock(), &CountingIds::default()).unwrap();
    let meta = book.read(|r| r.meta()).unwrap();
    let eur = book.read(|r| r.commodities()).unwrap().remove(0);
    let ids: HashSet<Uuid> = [meta.book_id.as_uuid(), eur.id().as_uuid()].into();
    assert!(ids.iter().all(|u| u.as_u128() <= 3));
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-app --test env; cargo test -p ocash-storage-sqlite --test book_open create_book_with_ids`
Expected: compile errors: the crate and the function don't exist yet.

- [ ] **Step 3: Implement**
  - Create the crate with the workspace fields.
  - Move `Clock`, `SystemClock` and `BackupReason` from storage into the app crate.
  - Re-export them from storage, so existing storage tests compile unchanged.
  - Thread `&dyn IdSource` through `create_book_with`.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: all tests pass, including every M2 storage test.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "ADR 0003: ocash-app crate with clock, id and origin ports" -m "Co-Authored-By: …" -m "Claude-Session: …"
```

---

### Task 2: History model and canonical JSON states

**Files:**
- Create: `crates/ocash-app/src/history.rs`, `crates/ocash-storage-sqlite/src/history_json.rs`
- Modify: workspace `Cargo.toml` (`serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`), storage `Cargo.toml`, `crates/ocash-storage-sqlite/src/lib.rs`
- Test: unit tests in `history_json.rs`; `crates/ocash-app/tests/history_model.rs`

**Interfaces:**
- Produces, in `ocash_app::history`:
  - `pub type Seq = i64;`
  - Entity references:
    - `pub enum EntityType { Account, Commodity, Transaction, Price, BookSettings, BookMeta }`
    - `fn as_text(self) -> &'static str`, giving `account`, …, `book_meta`.
    - `pub enum EntityRef { Account(AccountId), Commodity(CommodityId), Transaction(TransactionId), Price(PriceId), BookSettings, BookMeta }`
    - `fn entity_type(&self) -> EntityType`
    - `fn id_text(&self) -> String`: the UUID, or `"1"` for the two single-row entities.
  - States:
    - `pub struct BookMetaState { pub book_id: BookId, pub name: BookName, pub created_at: Timestamp, pub created_with: String }`
    - `pub enum EntityState { Account(Account), Commodity(Commodity), Transaction(Transaction), Price(Price), BookSettings(BookSettings), BookMeta(BookMetaState) }`
    - `fn entity_ref(&self) -> EntityRef`
  - Changes:
    - `pub struct Change { pub entity: EntityRef, pub before: Option<EntityState>, pub after: Option<EntityState> }`
    - Constructors `Change::create(EntityState)`, `Change::update(before, after)` and `Change::delete(EntityState)`.
    - `fn inverse(&self) -> Change`, which swaps before and after.
    - `pub fn inverse_all(changes: &[Change]) -> Vec<Change>`: reversed order, each one inverted.
  - Entries:
    - `pub enum HistoryKind { Command, Undo, Redo, Audit }`, with `as_text` giving `command`, `undo`, `redo` or `audit`.
    - `pub struct Summary { pub key: String, pub params: BTreeMap<String, String> }`
    - `pub struct NewEntry { pub id: Uuid, pub recorded_at: Timestamp, pub kind: HistoryKind, pub command: String, pub origin: Origin, pub summary: Summary, pub target: Option<Seq> }`
    - `pub struct HistoryEntry { pub seq: Seq, pub id: Uuid, pub recorded_at: Timestamp, pub kind: HistoryKind, pub command: String, pub origin: Origin, pub summary: Summary, pub target: Option<Seq>, pub changes: Vec<Change> }`
- Produces, in storage (`pub(crate)`):
  - `history_json::encode(state: &EntityState, scale_of: &dyn Fn(CommodityId) -> Option<Scale>) -> Result<String, StorageError>`
  - `history_json::decode(entity: EntityType, text: &str) -> Result<EntityState, StorageError>`
  - `summary_params_json(&BTreeMap<String,String>) -> String` and its parser.
- Field order, which is the schema order (DOM-DATA-MODEL §2, §4):
  - account: `id, parent_id, name, name_key, class, kind, commodity_id, placeholder, hidden, code, description, notes, last_statement_date, last_statement_balance, pending_statement_date, pending_statement_balance`
  - commodity: `id, namespace, symbol, symbol_key, name, scale` (`scale` is a JSON number)
  - transaction: `id, currency_id, post_date, entered_at, number, description, notes, void_reason, voided_at, splits`
    - each split: `id, txn_id, position, account_id, value, amount, memo, action, reconcile_state, reconciled_on, void_value, void_amount`
  - price: `id, commodity_id, currency_id, date, value, source, txn_id, entered_at`
  - book_settings: `id, default_currency_id, fiscal_year_start, price_policy, stale_threshold_securities_days, stale_threshold_currencies_days` (`id` is 1)
  - book_meta: `id, book_id, name, created_at, created_with` (`id` is 1)
- Encoding rules:
  - Absent optional values are `null`. Booleans are JSON booleans.
  - Decimals and dates use the storage codecs.
  - A split's `value` and `void_value` use the scale of the transaction currency. Its `amount` and `void_amount` use the scale of the account's commodity, looked up through `scale_of`. Statement balances use the scale of the account's commodity. A missing scale gives `StorageError::InvalidInput`.

- [ ] **Step 1: Write the failing tests** (unit tests in `history_json.rs`)

```rust
#[test]
fn transaction_state_is_canonical_json() {
    let t = /* id from_u128(7), EUR, 2026-03-01, entered 2026-03-01T08:00:00.000Z, description "REWE",
               splits pos 0 Checking +42.5 (value and amount), pos 1 Groceries −42.5, not reconciled */;
    let json = encode(&EntityState::Transaction(t), &|_| Some(Scale::new(2).unwrap())).unwrap();
    assert_eq!(json, concat!(
        r#"{"id":"00000000-0000-0000-0000-000000000007","currency_id":"…","post_date":"2026-03-01","#,
        r#""entered_at":"2026-03-01T08:00:00.000Z","number":null,"description":"REWE","notes":null,"#,
        r#""void_reason":null,"voided_at":null,"splits":[{"id":"…","txn_id":"…07","position":0,"#,
        r#""account_id":"…","value":"42.50","amount":"42.50","memo":"","action":null,"#,
        r#""reconcile_state":"not_reconciled","reconciled_on":null,"void_value":null,"void_amount":null},"#,
        /* split 1 */ r#"]}"#));
}

#[test]
fn every_entity_type_round_trips() { /* encode then decode equals the input, one case per variant,
                                        including a voided transaction and a reconciled split */ }

#[test]
fn missing_scale_is_refused() { /* scale_of returns None → InvalidInput */ }
```

```rust
// crates/ocash-app/tests/history_model.rs
#[test]
fn inverse_all_reverses_and_swaps() {
    let changes = vec![Change::create(acct_state(1)), Change::delete(acct_state(2))];
    let inv = inverse_all(&changes);
    assert_eq!(inv[0].before, Some(acct_state(2)));
    assert_eq!(inv[0].after, None);
    assert_eq!(inv[1].before, Some(acct_state(1)));
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-storage-sqlite history_json; cargo test -p ocash-app --test history_model`
Expected: compile errors.

- [ ] **Step 3: Implement**
  - One private `#[derive(Serialize, Deserialize)]` struct per state, with the fields in the order above and all values as `String`, `Option<String>`, `bool` or integers.
  - Convert between those structs and the domain types with the existing codecs.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "DOM-DATA-MODEL: history model and canonical JSON states (§4)" …
```

---

### Task 3: Store ports, `record`, history reads and the creation entry

**Files:**
- Create: `crates/ocash-app/src/ports.rs`, `crates/ocash-storage-sqlite/src/store.rs` (trait impls), `crates/ocash-storage-sqlite/src/history.rs` (append, read, undo and redo targets)
- Modify:
  - `book.rs`:
    - `read_with` and `write_with`, generic over `E: From<StorageError>`;
    - `NewBook.origin: Origin`;
    - the creation `Audit` entry;
    - the test helpers.
  - `migrate.rs`: `origin` parameter and the `migrate_book` audit entry.
  - `sql/queries.rs`
  - storage `tests/common/mod.rs` and every `NewBook {…}` and `migrate_book(…)` call site.
- Test: `crates/ocash-storage-sqlite/tests/history.rs`; extend `migrate.rs` unit tests

**Interfaces:**
- Produces, in `ocash_app::ports`. Later tasks add methods; each task's Interfaces block lists them.

```rust
pub trait StoreRead {
    fn settings(&self) -> Result<BookSettings, AppError>;
    fn book_meta(&self) -> Result<BookMetaState, AppError>;
    fn commodities(&self) -> Result<Vec<Commodity>, AppError>;
    fn accounts(&self) -> Result<Vec<Account>, AppError>;
    fn accounts_by_id(&self, ids: &[AccountId]) -> Result<Vec<Account>, AppError>;
    fn accounts_with_splits(&self) -> Result<Vec<AccountId>, AppError>;
    fn transaction(&self, id: TransactionId) -> Result<Option<Transaction>, AppError>;
    fn price(&self, id: PriceId) -> Result<Option<Price>, AppError>;
    fn prices(&self) -> Result<Vec<Price>, AppError>;
    fn prices_for_transaction(&self, id: TransactionId) -> Result<Vec<Price>, AppError>;
    fn price_by_key(&self, commodity: CommodityId, currency: CommodityId, date: Date,
                    source: PriceSource) -> Result<Option<Price>, AppError>;
    fn entity_state(&self, entity: &EntityRef) -> Result<Option<EntityState>, AppError>;
    fn history_entry(&self, seq: Seq) -> Result<Option<HistoryEntry>, AppError>; // with changes
    fn undo_target(&self) -> Result<Option<Seq>, AppError>;
    fn redo_target(&self) -> Result<Option<Seq>, AppError>;
}
pub trait StoreWrite: StoreRead {
    /// Applies `changes` in order, then appends one entry holding them; returns its seq.
    fn record(&self, entry: &NewEntry, changes: &[Change]) -> Result<Seq, AppError>;
}
pub trait BookStore: Send + Sync {
    fn read<T>(&self, f: impl FnOnce(&dyn StoreRead) -> Result<T, AppError>) -> Result<T, AppError>;
    /// One SQL transaction: committed when `f` returns Ok, rolled back on Err.
    fn write<T>(&self, f: impl FnOnce(&dyn StoreWrite) -> Result<T, AppError>) -> Result<T, AppError>;
    fn backup(&self, reason: BackupReason, clock: &dyn Clock) -> Result<PathBuf, AppError>;
}
impl<B: BookStore> BookStore for Arc<B> { /* delegates */ }
```

- `record` in storage:
  1. Applies each change through the repo methods:
     - `None → Some`: insert.
     - `Some → Some`: update. A transaction update is `replace_transaction`; book settings is `update_settings`; book meta updates `name`.
     - `Some → None`: delete.
  2. Encodes every state, with `scale_of` reading the book's commodities after the changes are applied, plus every commodity state that appears in `changes`.
  3. Inserts the `history_entry` row and one `history_change` row per change (`position` = index).
- **Undo and redo targets** (DOM-HISTORY rule 6), over the entries still present. Commands before the floor are gone, so the floor applies by itself.
  - A command entry *c* is **undone** when the count of `undo` entries targeting it is greater than the count of `redo` entries targeting it.
  - `undo_target`: the highest-`seq` `command` entry that isn't undone.
  - `redo_target`: among undone commands whose latest `undo` entry has a higher `seq` than the latest `command` entry, the one whose latest `undo` entry is newest.
  - Look up `redo_target` from the `undo` entries newer than the latest command (`history_entry_target` index), not by scanning every command.
- **File-level entries:**
  - `create_book` writes one `Audit` entry: command `create_book`, origin `new.origin`, summary key `history.create_book` with `{name}`, no changes.
  - `migrate_book(path, key, clock, origin)` writes an `Audit` entry in the migration transaction: command `migrate_book`, key `history.migrate_book`, params `{from, to}`.
- **Test helpers on `Book`** (`#[doc(hidden)] pub`, used by later tasks):
  - `history_count_for_tests() -> Result<i64, StorageError>`
  - `history_change_json_for_tests(seq) -> Result<Vec<(Option<String>, Option<String>)>, StorageError>`
  - `execute_for_tests(sql: &str) -> Result<usize, StorageError>`
  - `logical_dump_for_tests(scope: DumpScope) -> Result<String, StorageError>`, with `pub enum DumpScope { Data, All }`:
    - Both scopes print every row of every included table in primary-key order, one line per row.
    - `Data` includes `book_meta` (`book_id`, `name`, `created_at`, `created_with`), `book_settings`, `commodity`, `account`, `txn`, `split` and `price`.
    - `All` adds `history_entry` and `history_change`.
    - Neither includes `account_checkpoint` or `book_meta.clean_close`.

- [ ] **Step 1: Write the failing tests** (`tests/history.rs`; helper `entry(kind, target)` builds a `NewEntry` with a fixed clock and `RandomIds`)

```rust
#[test]
fn record_applies_the_changes_and_appends_one_entry() {
    let book = new_book(dir.path(), "B");
    let seq = book.write_with(|w| w.record(&entry(HistoryKind::Command, None), &[Change::create(checking_state())])).unwrap();
    assert!(book.read(|r| r.accounts()).unwrap().iter().any(|a| a.name.as_str() == "Checking"));
    let e = book.read_with(|r| StoreRead::history_entry(r, seq)).unwrap().unwrap();
    assert_eq!(e.changes, vec![Change::create(checking_state())]);
}

#[test]
fn a_failed_write_keeps_neither_the_change_nor_the_entry() {
    let before = book.history_count_for_tests().unwrap();
    let r: Result<(), AppError> = book.write_with(|w| { w.record(&entry(..), &[Change::create(checking_state())])?; Err(AppError::RandomSource) });
    assert!(r.is_err());
    assert_eq!(book.history_count_for_tests().unwrap(), before);
    assert!(book.read(|r| r.accounts()).unwrap().is_empty());
}

#[test]
fn undo_and_redo_targets_follow_dom_history_rule_6() {
    // A, B, C commands; undo C; undo B → undo_target A, redo_target B
    // then redo B → undo_target B, redo_target C
    // then command D → undo_target D, redo_target None   (AC4)
    // audit entries anywhere change nothing
    // A; undo A; redo A; undo A → redo_target A
}

#[test]
fn a_new_book_has_one_audit_entry_for_its_creation() {
    // origin Desktop → kind Audit, command "create_book", key "history.create_book",
    // params {"name": "B"}, no changes, undo_target None
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-storage-sqlite --test history`
Expected: compile errors.

- [ ] **Step 3: Implement**
  - The traits in the app.
  - The impls in `store.rs`: `StoreRead for BookReader<'_>`, `StoreWrite for BookWriter<'_>`, `BookStore for Book`. Where inherent methods have the same name, the impls call them with fully qualified syntax.
  - The history SQL in `queries.rs`.
  - Update the call sites for `NewBook.origin` and the `migrate_book` origin. Add an assertion for the migration entry to an existing `migrate.rs` unit test.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS, and the `sql_check` test still passes.

- [ ] **Step 5: Commit**

```bash
git commit -am "DOM-HISTORY: store ports, history entries, undo and redo targets (rules 1, 2, 6, 13)" …
```

---

### Task 4: `BookSession` and transaction commands

**Files:**
- Create: `crates/ocash-app/src/session.rs`, `src/context.rs`, `src/summary.rs`, `src/commands/mod.rs`, `src/commands/transaction.rs`
- Modify: `src/error.rs`, `src/lib.rs`, `crates/ocash-app/Cargo.toml` (dev-dependencies: `ocash-storage-sqlite`, `tempfile`, `rust_decimal_macros`, `proptest`)
- Test: `crates/ocash-app/tests/common/mod.rs`, `crates/ocash-app/tests/transactions.rs`

**Interfaces:**
- Consumes: Task 3's ports. `transaction::{validate, check_edit, void, unvoid}`, `price::{transaction_prices, Price::from_transaction}` and `money::format_amount` from the domain.
- Produces:
  - The session:

    ```rust
    pub struct BookSession<S: BookStore> { /* store, clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>, serial: Mutex<()> */ }
    impl<S: BookStore> BookSession<S> {
        pub fn new(store: S, clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>) -> Self;
        pub fn store(&self) -> &S;
        pub fn into_store(self) -> S;
    }
    pub struct Committed<T> { pub value: T, pub seq: Seq }
    pub struct TransactionDraft { pub currency: CommodityId, pub post_date: Date, pub number: Option<String>,
        pub description: String, pub notes: Option<String>, pub splits: Vec<SplitDraft> }
    pub struct SplitDraft { pub id: Option<SplitId>, pub account: AccountId, pub value: Decimal, pub amount: Decimal,
        pub memo: String, pub action: Option<String>, pub reconcile: ReconcileState }
    pub struct TransactionEdit { pub transaction: Transaction, pub reconciled_split_changed: bool }
    ```

  - The commands. Each one takes the `serial` lock and runs in one `store.write`.

    ```rust
    pub fn create_transaction(&self, origin: Origin, draft: TransactionDraft) -> Result<Committed<Transaction>, AppError>;
    pub fn create_transactions(&self, origin: Origin, drafts: Vec<TransactionDraft>) -> Result<Committed<Vec<Transaction>>, AppError>;
    pub fn update_transaction(&self, origin: Origin, id: TransactionId, draft: TransactionDraft) -> Result<Committed<TransactionEdit>, AppError>;
    pub fn void_transaction(&self, origin: Origin, id: TransactionId, reason: &str) -> Result<Committed<Transaction>, AppError>;
    pub fn unvoid_transaction(&self, origin: Origin, id: TransactionId) -> Result<Committed<Transaction>, AppError>;
    pub fn delete_transaction(&self, origin: Origin, id: TransactionId) -> Result<Committed<()>, AppError>;
    ```

  - New `AppError` variants:

    | Variant | Code |
    |---------|------|
    | `Transaction(Vec<TransactionError>)` | `transaction.invalid` |
    | `Price(Vec<PriceError>)` | `price.invalid` |
    | `NotFound { entity: EntityType }` | `app.not_found` |
    | `UnknownSplit` | `app.unknown_split` |
    | `Batch { index: usize, error: Box<AppError> }` | `app.batch` |

  - `context::StoreContext`: implements `TransactionContext`. It holds all commodities plus only the accounts the splits reference (`accounts_by_id`), so saving stays fast in big books.
  - `summary` constants: `history.create_transaction`, `history.create_transactions`, `history.update_transaction`, `history.void_transaction`, `history.unvoid_transaction`, `history.delete_transaction`. Later tasks add the rest.
- Rules:
  - **Ids and times:**
    - New transaction and split ids come from `ids.new_uuid(clock.now())`.
    - `entered_at = clock.now()` on create. An update keeps the stored `entered_at`.
    - A `SplitDraft.id` that isn't a split of the old transaction gives `UnknownSplit`.
  - **Validation:**
    - `validate` errors give `AppError::Transaction`.
    - An update also runs `check_edit(old, new)`.
    - A missing id gives `NotFound { entity: Transaction }`.
  - **Change order:** price deletes, then the transaction change, then price updates and creates (decision 3). For a void, the transaction's state after is the voided transaction and all its prices are deleted.
  - **Command names and summaries:**
    - The `command` is the method name. `create_transactions` records one entry with key `history.create_transactions` and params `{count}`.
    - Summary params for the single-transaction commands: `description`, `amount` (decision 4, `format_amount` at the currency's scale), `commodity` (currency id) and `date`. These are the post-change values, or the deleted values for a delete.

- [ ] **Step 1: Write the failing tests**
  - `tests/common/mod.rs`:
    - `TestClock`: `set(Timestamp)`. `now()` returns the current time and then advances 1 ms.
    - `Fixture::new()`:
      - creates a temporary book with `create_book` (EUR, origin `Desktop`);
      - inserts USD, the ACME security (scale 4) and these accounts through the storage repo methods, which record no history: Checking (EUR bank), Groceries (EUR expense), Savings US (USD bank), ACME shares (investment, ACME), Salary (EUR income), Food (EUR expense, placeholder);
      - wraps the book in a `BookSession` with the test clock and `RandomIds`.
    - Helpers `draft(currency, date, desc, &[(account, value, amount)])` and `history_count()`.

```rust
#[test]
fn dom_transaction_ac5_currency_transfer_records_a_transaction_price() {
    let f = Fixture::new();
    let t = f.session.create_transaction(Origin::Desktop, draft(f.eur, d(2026,3,1), "Transfer",
        &[(f.checking, dec!(-920.00), dec!(-920.00)), (f.savings_us, dec!(920.00), dec!(1000.00))])).unwrap().value;
    assert_eq!(f.own_balance(f.savings_us), dec!(1000.00));
    let prices = f.prices_for(t.id);
    assert_eq!((prices[0].commodity, prices[0].currency, prices[0].value), (f.usd, f.eur, dec!(0.92)));
    assert_eq!(prices[0].source, PriceSource::Transaction);
}
#[test] fn dom_transaction_ac6_share_purchase_records_a_price_of_200() { /* 5.0000 ACME for 1000.00 EUR → balance 5.0000, price 200 */ }
#[test] fn dom_price_ac1_deleting_the_transaction_removes_its_price() { /* undo part: Task 5 */ }
#[test] fn dom_price_ac15_void_removes_the_price_and_unvoid_restores_it() { /* value 0.92 again */ }
#[test] fn editing_the_transfer_updates_its_price_in_place() { /* 920 → 930: same price id, value 0.93 */ }
#[test]
fn dom_history_ac5_a_failed_command_records_nothing() {
    let n = f.history_count();
    let err = f.session.create_transaction(Origin::Desktop, unbalanced_draft()).unwrap_err();
    assert_eq!(err.code(), "transaction.invalid");
    assert_eq!(f.history_count(), n);
}
#[test]
fn dom_data_model_ac10_edit_before_equals_creation_after() {
    let c = f.session.create_transaction(..).unwrap();
    let e = f.session.update_transaction(Origin::Desktop, c.value.id, edited_draft).unwrap();
    let created_after = f.change_json(c.seq)[0].1.clone().unwrap();
    let edit_before = f.change_json(e.seq).into_iter().find(|(b, _)| b.as_deref().is_some_and(|b| b.contains("\"splits\""))).unwrap().0.unwrap();
    assert_eq!(edit_before, created_after);
    assert!(created_after.contains(r#""value":"-42.50""#));
    // the split with "position":0 appears before "position":1
}
#[test] fn each_command_records_one_entry_with_its_name_and_origin() { /* create, update, void, unvoid, delete; Import("csv") → "import:csv" */ }
#[test] fn updating_a_reconciled_split_is_flagged() { /* DOM-TRANSACTION rule 17 */ }
#[test] fn create_transactions_records_one_entry_for_all() { /* 3 drafts → 1 entry, 3 transactions; a bad 2nd draft → Batch { index: 1 } and nothing stored */ }
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-app --test transactions`
Expected: compile errors.

- [ ] **Step 3: Implement** the session, the context, the summaries and the commands.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "DOM-TRANSACTION: transaction commands with derived prices and history (AC5, AC6); DOM-PRICE (AC1 partly, AC15); DOM-HISTORY (AC5); DOM-DATA-MODEL (AC10)" …
```

---

### Task 5: Undo, redo and preview

**Files:**
- Create: `crates/ocash-app/src/commands/undo.rs`, `src/check.rs` (post-apply invariant check)
- Modify: `src/error.rs`, `src/summary.rs`
- Test: `crates/ocash-app/tests/undo.rs`

**Interfaces:**
- Consumes: `undo_target`, `redo_target`, `history_entry`, `entity_state`, `record`, `backup`, `inverse_all`.
- Produces:

```rust
pub const BULK_UNDO_THRESHOLD: usize = 1000;
pub struct Preview { pub seq: Seq, pub command: String, pub summary: Summary }
pub fn undo(&self, origin: Origin) -> Result<Committed<Summary>, AppError>;
pub fn redo(&self, origin: Origin) -> Result<Committed<Summary>, AppError>;
pub fn peek_undo(&self) -> Result<Option<Preview>, AppError>;
pub fn peek_redo(&self) -> Result<Option<Preview>, AppError>;
```

- New `AppError` variants:

  | Variant | Code |
  |---------|------|
  | `NothingToUndo` | `app.nothing_to_undo` |
  | `NothingToRedo` | `app.nothing_to_redo` |
  | `HistoryMismatch` | `app.history_mismatch` |
  | `Account(AccountError)` | `AccountError::code` |
  | `Book(BookError)` | `BookError::code` |

- **Undo**, while holding `serial`:
  1. Read `undo_target`. If there is none: `NothingToUndo`.
  2. Load the target entry.
  3. If it has more than `BULK_UNDO_THRESHOLD` changes, call `store.backup(BulkUndo)` first. If the backup fails, return its error and change nothing.
  4. In one write:
     - For every change, `entity_state(change.entity)` must equal `change.after`. Otherwise: `HistoryMismatch`.
     - `record` the entry with kind `Undo`, command `undo`, `target = Some(seq)`, and changes `inverse_all(target.changes)`.
     - Run `check::touched(w, &changes)`.
  5. The summary has key `history.undo`. Its params are the target's params plus `target_key`.
- **Redo** is the mirror: the precondition is `current == before`, the changes are the target's changes as they are, the kind is `Redo` and the key is `history.redo`.
- **`check::touched(w, changes)`:** for each change that has an `after` state, re-check that entity against the stored data and map the errors to `AppError`:
  - Transaction: `validate`.
  - Account: `validate_fields` against its commodity, and its parent has the same class.
  - Price: `validate_price`.
  - BookSettings: `validate`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn dom_history_ac1_undo_removes_and_redo_restores_with_the_same_ids() {
    // create; undo → transaction(id) is None; redo → equal to the created transaction
    // (same id, split ids and entered_at)
}
#[test] fn dom_history_ac2_undoing_an_edit_restores_the_transaction_and_its_price() {
    // transfer 920 → 930, undo → splits ±920.00 and price value 0.92 (same price id)
}
#[test] fn dom_history_ac3_undo_works_after_reopening() {
    // delete; close; open_book; new session; undo → restored
}
#[test]
fn dom_history_ac4_a_new_command_clears_redo() {
    let (a, b, c) = (create("A"), create("B"), create("C"));
    assert_eq!(undo().params["description"], "C");
    assert_eq!(undo().params["description"], "B");
    let d = create("D");
    assert_eq!(f.session.redo(Origin::Desktop).unwrap_err().code(), "app.nothing_to_redo");
    assert_eq!(undo().params["description"], "D");
    assert_eq!(undo().params["description"], "A");
}
#[test] fn dom_history_ac6_the_undo_entry_targets_the_command() {
    // the Undo entry's target == the create's seq; there are 2 entries after the creation audit
}
#[test] fn dom_history_ac8_peek_undo_shows_the_summary_and_changes_nothing() {
    // delete "REWE" 42.50 EUR on 2026-03-01; peek → key history.delete_transaction,
    // params description=REWE amount=42.50 commodity=<eur id> date=2026-03-01;
    // history count unchanged
}
#[test] fn dom_history_ac9_bulk_undo_writes_a_backup_first() {
    // create_transactions(Import("csv"), 2000 drafts); undo →
    // a file ending "-bulk-undo.ocash" exists; none of the 2000 transactions exist
}
#[cfg(unix)] #[test] fn a_failed_bulk_undo_backup_leaves_everything_unchanged() {
    // folder mode 0o500 → undo errs; the transactions still exist; history count unchanged
}
#[test] fn dom_history_ac12_seq_order_survives_a_clock_going_backwards() {
    // clock 2026-03-01T10:00, create A; clock 09:00, create B; undo undoes B
}
#[test] fn dom_history_ac15_two_handles_share_one_history() {
    // Arc<BookSession>; tab1 creates; tab2 undoes → gone
}
#[test] fn dom_transaction_ac14_undoing_a_delete_restores_ids_and_entered_at() {}
#[test] fn dom_price_ac1_undoing_a_delete_restores_the_price() {}
#[test] fn undo_is_refused_when_the_book_differs_from_the_history() {
    // create; execute_for_tests("UPDATE txn SET description = 'x'"); undo → app.history_mismatch;
    // the transaction keeps 'x'; history count unchanged
}
#[test] fn a_new_book_has_nothing_to_undo() {}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-app --test undo`
Expected: compile errors.

- [ ] **Step 3: Implement** `undo.rs` and `check.rs`.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "DOM-HISTORY: undo, redo and preview (AC1-AC4, AC6, AC8, AC9, AC12, AC15 partly); DOM-TRANSACTION (AC14); DOM-PRICE (AC1)" …
```

---

### Task 6: Account, commodity, price, settings and book-name commands

**Files:**
- Create: `crates/ocash-app/src/commands/{account,commodity,price,book}.rs`
- Modify: `ports.rs`, storage `store.rs` and `queries.rs`, `summary.rs`, `error.rs`
- Test: `crates/ocash-app/tests/{accounts,commodities,prices,book_settings}.rs`

**Interfaces:**
- New `StoreRead` methods:
  - `fn commodity_in_use(&self, id: CommodityId) -> Result<bool, AppError>`: true when an account, a transaction currency, a price (either side) or the book's default currency refers to it.
  - `fn commodity_amounts(&self, id: CommodityId) -> Result<Vec<(TransactionId, Decimal)>, AppError>`: split amounts in accounts of this commodity, plus split values of transactions in this currency.
- Drafts:

```rust
pub enum CommodityChoice { Currency(String), Existing(CommodityId) }
pub struct AccountDraft { pub name: AccountName, pub class: AccountClass, pub kind: Option<AccountKind>,
    pub commodity: CommodityChoice, pub parent: Option<AccountId>, pub placeholder: bool, pub hidden: bool,
    pub code: Option<String>, pub description: Option<String>, pub notes: Option<String> }
pub struct SecurityDraft { pub namespace: String, pub symbol: String, pub name: String, pub scale: u8 }
pub struct PriceDraft { pub commodity: CommodityId, pub currency: CommodityId, pub date: Date,
    pub value: Decimal, pub source: PriceSource }
```

- Commands, all returning `Result<Committed<_>, AppError>`:

  | Command | Returns | Rules |
  |---------|---------|-------|
  | `create_account(origin, AccountDraft)` | `Account` | `Currency(iso)` reuses the book's currency row, or creates `Commodity::currency(new id, iso)` as an earlier change in the same entry. Validated with `AccountTree::validate_create`. |
  | `update_account(origin, Account)` | `Account` | `validate_update`, with a tree built from `accounts()` and `accounts_with_splits()`. |
  | `delete_account(origin, AccountId)` | `()` | `validate_delete`. |
  | `create_security(origin, SecurityDraft)` | `Commodity` | `Commodity::security` and `check_unique`. |
  | `set_commodity_scale(origin, CommodityId, u8)` | `Commodity` | `with_scale(scale, commodity_amounts(id))`. |
  | `delete_commodity(origin, CommodityId)` | `()` | Fails with `CommodityInUse` when in use. |
  | `set_price(origin, PriceDraft)` | `Price` | Source `Transaction` → `DerivedPrice`. If a price with the same key exists, update it in place: same id, new value, `entered_at = now` (decision 2). Otherwise create it. Validated with `validate_price`. |
  | `delete_price(origin, PriceId)` | `()` | Source `Transaction` → `DerivedPrice`. |
  | `update_settings(origin, BookSettings)` | `BookSettings` | `validate`. |
  | `rename_book(origin, BookName)` | `()` | Updates the `BookMeta` state. |

- New `AppError` variants:

  | Variant | Code |
  |---------|------|
  | `Money(MoneyError)` | `MoneyError::code` |
  | `CommodityInUse` | `app.commodity_in_use` |
  | `DerivedPrice` | `app.derived_price` |

- Summary keys are `history.<command>`, with params:
  - accounts: `{name}`
  - commodities: `{symbol}`, plus `{scale}` for a scale change
  - prices: `{commodity, currency, date, value}`
  - settings: `{}`
  - rename: `{name}`

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn dom_account_ac8_a_deleted_account_is_restored_by_undo_with_all_attributes() {
    // an account with code "1200", a description, notes and hidden=true; delete; undo →
    // accounts() contains an account equal to the original (same id)
}
#[test] fn an_account_with_splits_cannot_be_deleted() { /* code "account.delete_with_splits" (the AccountError code) */ }
#[test] fn creating_an_account_in_a_new_currency_adds_the_currency_in_the_same_entry() {
    // CHF account → one entry with 2 changes (commodity, then account);
    // undo → neither exists; history_entry(undo seq) decodes (Review Focus 2)
}
#[test] fn dom_money_ac8_a_currency_in_use_cannot_change_scale_or_be_deleted() {
    // set_commodity_scale(eur, 3) → MoneyError::CurrencyScaleFixed's code; delete_commodity(eur) → app.commodity_in_use
}
#[test] fn an_unused_security_can_be_deleted_and_restored() {}
#[test] fn dom_price_ac4_a_user_price_replacement_is_undoable() {
    // User ACME→EUR 2026-03-01 at 100, then 105 → one User price, value 105, same id; undo → value 100
}
#[test] fn a_transaction_price_cannot_be_set_or_deleted_directly() {}
#[test] fn settings_and_book_name_changes_are_recorded_and_undoable() {}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-app --test accounts --test commodities --test prices --test book_settings`
Expected: compile errors.

- [ ] **Step 3: Implement** the commands and the two new port methods.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "DOM-ACCOUNT, DOM-MONEY, DOM-PRICE: account, commodity, price and settings commands (DOM-ACCOUNT AC8, DOM-MONEY AC8, DOM-PRICE AC4)" …
```

---

### Task 7: Balance checkpoints and register pages

**Files:**
- Create: `crates/ocash-storage-sqlite/src/checkpoint.rs`, `crates/ocash-app/src/queries/{mod,register}.rs`
- Modify: `repo/transaction.rs` (invalidation on insert, replace and delete), `store.rs`, `queries.rs`, `ports.rs`, `specs/features/FEAT-REGISTER.md` (Open question for decision 1)
- Test: `crates/ocash-storage-sqlite/tests/checkpoint.rs`, `crates/ocash-app/tests/register.rs`

**Interfaces:**
- New in `ports`:

```rust
pub struct RegisterRow { pub transaction: TransactionId, pub amount: Decimal, pub balance: Decimal }
// StoreRead, positions counted oldest-first from 0:
fn register_len(&self, account: AccountId) -> Result<u64, AppError>;
fn register_rows(&self, account: AccountId, offset: u64, limit: u32) -> Result<Vec<RegisterRow>, AppError>;
fn register_position_of_date(&self, account: AccountId, date: Date) -> Result<Option<u64>, AppError>;
fn register_position_of_txn(&self, account: AccountId, txn: TransactionId) -> Result<Option<u64>, AppError>;
fn own_balances_as_of(&self, date: Date) -> Result<HashMap<AccountId, Decimal>, AppError>;
fn transactions(&self, ids: &[TransactionId]) -> Result<Vec<Transaction>, AppError>;
```

- New in `ocash_app::queries::register`:

```rust
pub const MAX_PAGE: u32 = 500;
pub enum RegisterOrder { NewestFirst, OldestFirst }
pub struct RegisterEntry { pub transaction: Transaction, pub amount: Decimal, pub balance: Decimal }
pub struct RegisterPage { pub total: u64, pub offset: u64, pub rows: Vec<RegisterEntry> }
pub fn register_page(&self, account: AccountId, order: RegisterOrder, offset: u64, limit: u32) -> Result<RegisterPage, AppError>;
pub fn register_go_to_date(&self, account: AccountId, order: RegisterOrder, date: Date) -> Result<u64, AppError>;
pub fn register_position_of(&self, account: AccountId, order: RegisterOrder, txn: TransactionId) -> Result<Option<u64>, AppError>;
```

  New `AppError::PageSize` (`app.page_size`): `limit` is 0 or greater than 500.
- **Rows** (FEAT-REGISTER 2.1):
  - One row per transaction that has a split in the account. The `amount` is the sum of that account's split amounts.
  - The `balance` is the running balance after the row, in canonical order.
  - A voided transaction is a row with amount 0.
- **Split order inside an account:** (`ord_post_date`, `ord_entered_at`, `txn_id`, `position`).
- **Display order:** `NewestFirst` with display offset *o* and limit *l* reads the oldest-first range [`total − o − l`, `total − o`), clipped at 0, and reverses it.
- **`register_go_to_date`:** the display position of `register_position_of_date`. If no row is on or before the date, the oldest row is used (decision 1).
- **Checkpoints** (DOM-DATA-MODEL §3.3):
  - A checkpoint with `ordinal` *k* holds the sum of the account's first *k* split amounts, for *k* = 1024, 2048, …
  - **Invalidation.** Every insert, replace or delete of a transaction runs, for each account of its old and new splits: delete that account's checkpoints with `ordinal > p`. *p* is the number of the account's splits whose key is lower than the lower of the transaction's old and new keys (post date, entered at, id).
  - **Rebuild.** `checkpoint::ensure(conn, account)` runs before every read that uses them. It continues from the highest stored checkpoint and fills in the missing ones, inside `SAVEPOINT checkpoints` … `RELEASE`, which works inside and outside a write.
  - **Reading a balance.** A balance at a split position is the nearest checkpoint at or below it, plus at most 1,023 amounts added in Rust.

- [ ] **Step 1: Write the failing tests**

```rust
// storage tests/checkpoint.rs — transactions inserted through the repo in one write
#[test] fn checkpoints_are_written_every_1024_splits() {
    // 2,500 two-split transactions Checking/Groceries at 1.00 → after a register read,
    // Checking has checkpoints (1024, "1024.00") and (2048, "2048.00")
}
#[test] fn dom_data_model_ac8_emptied_checkpoints_give_the_same_results_and_are_rebuilt() {
    // read every row and own_balances_as_of; DELETE FROM account_checkpoint; read again → equal;
    // checkpoints exist again
}
#[test] fn register_matches_a_naive_computation_across_checkpoints() {
    // 3,000 transactions: dates from a 200-day range, 10% with two splits in Checking, some voided;
    // then 5 rounds of seeded random backdated inserts, edits that move a split to Savings,
    // and deletes. After each round, every row and balance equals a naive cumulative sum in
    // canonical order, and own_balances_as_of(d) equals ocash_domain::account::own_balance for 3 dates
}
#[test] fn equal_dates_and_entry_times_are_ordered_by_transaction_id() { /* Review Focus 4 */ }
```

```rust
// app tests/register.rs
#[test] fn a_transaction_with_two_splits_in_the_account_is_one_row_with_the_sum() { /* +10.00 and +5.00 → amount 15.00 */ }
#[test] fn newest_first_pages_and_go_to_date() {
    // 30 daily transactions of 1.00; page(NewestFirst, 0, 10) → newest first, balances 30.00 … 21.00;
    // go_to_date(day 5) → display position 25 (NewestFirst), 4 (OldestFirst);
    // before the first day → the oldest row
}
#[test] fn moving_a_split_to_another_account_and_undoing_keeps_both_registers_right() { /* Review Focus 1 */ }
#[test] fn a_page_size_over_500_is_rejected() { /* 501 → app.page_size; 0 → app.page_size */ }
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-storage-sqlite --test checkpoint; cargo test -p ocash-app --test register`
Expected: compile errors.

- [ ] **Step 3: Implement**
  - The checkpoints and the register queries in storage, and the app query.
  - Add the FEAT-REGISTER Open question: "Where does 'Go to date…' land? (Proposal: the last transaction on or before the date in canonical order, whose running balance is the balance as of that date; the oldest transaction if none.)"

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "DOM-DATA-MODEL: balance checkpoints and register pages (AC8); FEAT-REGISTER 2.1, 11.1 (core)" …
```

---

### Task 8: Full integrity check and `check_book`

**Files:**
- Create: `crates/ocash-app/src/integrity.rs`, `crates/ocash-app/src/commands/check.rs`
- Modify: storage `integrity.rs` (`IntegrityProblem` moves to the app and is re-exported), `book.rs` (`finish_open`), `store.rs`, `queries.rs`, `ports.rs`
- Test: `crates/ocash-app/tests/integrity.rs`, `crates/ocash-storage-sqlite/tests/book_open.rs` (one test)

**Interfaces:**
- New in `ocash_app::integrity`:

```rust
pub enum IntegrityProblem { Sqlite(String), ForeignKey { table: String, rowid: i64 }, MissingBookMeta,
    Invariant { entity: EntityType, id: String, code: &'static str } }
pub enum Repair { OrderingCopies { splits: u64 }, Checkpoints { account: AccountId } }
pub struct IntegrityReport { pub problems: Vec<IntegrityProblem>, pub repairs: Vec<Repair> }
// StoreWrite:
fn check_integrity(&self) -> Result<IntegrityReport, AppError>;
// BookSession:
pub fn check_book(&self, origin: Origin) -> Result<Committed<IntegrityReport>, AppError>;
```

- **Storage check** (DOM-BOOK rule 20, DOM-DATA-MODEL §3.4):
  1. The existing SQLite and foreign-key checks.
  2. Domain invariants. Each one that fails gives one `Invariant` per error code, with the entity id:
     - every transaction: `validate`, against all accounts and commodities;
     - every account: `validate_fields`, plus the parent has the same class;
     - every price: `validate_price`.
  3. Derived data, repaired and reported:
     - Ordering copies that differ from their transaction are rewritten (`Repair::OrderingCopies`).
     - Each account's checkpoints are recomputed from scratch and compared with the stored ones. If they differ, they are replaced (`Repair::Checkpoints`).
- **On open** (`finish_open`, when `clean_close = 0`):
  - Problems give `Damaged`, as before.
  - Repairs are applied only when there are no problems.
  - No history entry is written (decision 5).
- **`check_book`:** one write that runs `check_integrity` and then records an `Audit` entry: command `check_book`, key `history.check_book`, params `{problems, repairs}` (counts), no changes.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn dom_data_model_ac9_a_wrong_checkpoint_is_repaired_and_reported() {
    // 1,100 transactions; read balances; UPDATE account_checkpoint SET balance = '0.00';
    // check_book → problems empty, repairs == [Checkpoints { account: checking }];
    // balances correct afterwards
}
#[test] fn an_ordering_copy_mismatch_is_repaired() {}
#[test] fn check_book_records_an_audit_entry_that_undo_skips() {
    // kind Audit, no changes; undo_target is the same as before the check
}
```

```rust
// storage tests/book_open.rs
#[test] fn dom_book_ac10_an_unbalanced_transaction_makes_the_book_damaged() {
    // through raw SQL: set one split value so the transaction no longer balances, clean_close = 0;
    // open → Damaged with Invariant { entity: Transaction, id: <txn id>, code: <the TransactionError imbalance code> }
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-app --test integrity; cargo test -p ocash-storage-sqlite --test book_open dom_book_ac10`
Expected: FAIL.

- [ ] **Step 3: Implement** the check, the repairs and the command.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "DOM-BOOK: integrity check with domain invariants and derived-data repair (AC10); DOM-DATA-MODEL (AC9)" …
```

---

### Task 9: History queries and compaction

**Files:**
- Create: `crates/ocash-app/src/queries/history.rs`, `crates/ocash-app/src/commands/compaction.rs`
- Modify: `ports.rs`, storage `store.rs`, `history.rs`, `queries.rs`, `book.rs` (`vacuum`)
- Test: `crates/ocash-app/tests/history.rs`

**Interfaces:**

```rust
pub struct HistoryQuery { pub before_seq: Option<Seq>, pub limit: u32, pub from: Option<Timestamp>,
    pub to: Option<Timestamp>, pub origin: Option<Origin>, pub command: Option<String> }
// StoreRead:
fn history_page(&self, query: &HistoryQuery) -> Result<Vec<HistoryEntry>, AppError>; // newest first, changes empty
fn history_for(&self, entity: &EntityRef) -> Result<Vec<HistoryEntry>, AppError>;  // oldest first, with changes
// StoreWrite:
fn compact_before(&self, cutoff: Timestamp) -> Result<Seq, AppError>; // returns the new history_floor_seq
// BookStore:
fn vacuum(&self) -> Result<(), AppError>; // VACUUM, then PRAGMA wal_checkpoint(TRUNCATE)
// BookSession:
pub fn history(&self, query: &HistoryQuery) -> Result<Vec<HistoryEntry>, AppError>; // limit 1..=500 else PageSize
pub fn history_for(&self, entity: &EntityRef) -> Result<Vec<HistoryEntry>, AppError>;
pub struct Compaction { pub backup: PathBuf, pub removed: u64 }
pub fn compact_history(&self, origin: Origin, before: Date) -> Result<Committed<Compaction>, AppError>;
```

- **`compact_history`** (DOM-HISTORY rule 15), while holding `serial`:
  1. If `before` is after today (UTC date of `clock.now()`), return `AppError::CompactionInFuture` (`app.compaction_in_future`, decision 7).
  2. Write the backup with reason `Compaction`.
  3. In one write:
     - record the `Audit` entry: command `compact_history`, key `history.compact_history`, params `{before}`;
     - call `compact_before(before at 00:00:00.000Z)`. It deletes entries with an earlier `recorded_at` (their changes go by cascade) and sets `history_floor_seq` to the lowest remaining `seq`.
  4. Call `vacuum`.
- **Filters:** `from` is inclusive, `to` is exclusive, on `recorded_at`. `origin` matches exactly; `command` matches exactly.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn dom_history_ac10_history_for_lists_create_two_edits_and_the_void() {
    // 4 entries in seq order; [0].before None; [3].after is voided; each [i+1].before == [i].after
}
#[test] fn dom_history_ac7_undo_skips_audit_entries() {
    // data change, then check_book (the passphrase change comes in M6); undo → the data change
    // is undone; history_page shows the Audit entry
}
#[test] fn history_pages_and_filters() {
    // 7 commands, 2 with origin Import("csv"): limit 3 → newest 3; before_seq pages on;
    // origin filter → 2; command filter; from/to range
}
#[test] fn dom_history_ac11_and_dom_data_model_ac14_compaction_removes_old_history_for_good() {
    // clock 2025-06-01: create "Zq7-unique-2025-description", delete it; clock 2026-02-01: create "Kept";
    // dump(Data) before == after compact_history(before 2026-01-01);
    // a "-compaction.ocash" backup exists;
    // undo → undoes "Kept"; the next undo → app.nothing_to_undo;
    // after into_store().close(), neither the book file nor its -wal (if present) contains the
    // description's bytes; the history has an Audit compact_history entry
}
#[test] fn compacting_everything_leaves_only_the_audit_entry() { /* Review Focus 5: floor == audit seq */ }
#[test] fn compaction_in_the_future_is_rejected() {}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-app --test history`
Expected: compile errors.

- [ ] **Step 3: Implement** the history queries and compaction.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "DOM-HISTORY: history queries, audit skipping and compaction (AC7 partly, AC10, AC11); DOM-DATA-MODEL (AC14)" …
```

---

### Task 10: Sidebar balances

**Files:**
- Create: `crates/ocash-app/src/queries/sidebar.rs`
- Test: `crates/ocash-app/tests/sidebar.rs`

**Interfaces:**
- Consumes: `own_balances_as_of`, `accounts`, `commodities`, `prices`, `settings`; domain `PriceTable::{value_of, value_total}`, `total_balance` and `plain_display`.
- Produces:

```rust
pub enum CategoryPeriod { ThisMonth, ThisYear, None }
pub enum SignMode { Plain, Expert }
pub enum SidebarValue { Balance(Money), Valued(Valuation), Aggregate(AggregateValuation), NotShown }
pub struct SidebarRow { pub account: AccountId, pub value: SidebarValue }
pub struct SidebarBalances { pub rows: Vec<SidebarRow>, pub net_worth: AggregateValuation }
pub fn sidebar_balances(&self, today: Date, period: CategoryPeriod, signs: SignMode) -> Result<SidebarBalances, AppError>;
```

- Rules (FEAT-ACCOUNTS §3.3–3.6). Everything is computed in one `store.read`.
  - **Amount per account:**
    - Income and Expense accounts:
      - `ThisMonth`: own balance as of `today`, minus own balance as of the last day of the previous month.
      - `ThisYear`: own balance as of `today`, minus own balance as of 31 December of the previous year.
      - `None`: `NotShown`.
    - All other accounts: own balance as of `today`.
  - **Leaf account in a currency:** `Balance` in its commodity.
  - **Leaf account holding a non-currency commodity:** `Valued(value_of(..))`, in the parent's commodity if the parent is a currency, otherwise in the default currency. It uses `today` and the book's price policy.
  - **Account with children:** `Aggregate(value_total(..))` over `total_balance`, built from the period amounts above. The target is its own commodity if that is a currency, otherwise the default currency.
  - **Signs:** with `SignMode::Plain`, every amount (balance, valuation amount, aggregate `known` and `unconverted`) goes through `plain_display(class, ·)`. `Expert` keeps the raw signs.
  - **Net worth:** `value_total` of the own balances of every Asset and Liability account, in the default currency, with raw signs.
  - **Rows:** one per account, in account-id order.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn feat_accounts_ac8_a_balance_leaves_out_upcoming_transactions() {
    // Checking at 3,180.25 today plus a −950.00 dated tomorrow → Balance(3180.25 EUR)
}
#[test] fn feat_accounts_ac9_a_category_shows_this_month() {
    // Groceries: 400.00 last month and 412.80 this month → Balance(412.80); with None → NotShown
}
#[test] fn feat_accounts_ac10_a_holding_is_valued_with_its_price() {
    // 5.0000 ACME, price 200 EUR today → Valued, 1000.00 EUR, Exact;
    // price 30 days old → Stale; no price → Missing
}
#[test] fn a_parent_total_converts_its_children_and_shows_what_is_missing() {}
#[test] fn net_worth_adds_assets_and_liabilities() {}
#[test] fn income_is_positive_in_plain_mode_and_negative_in_expert_mode() {}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-app --test sidebar`
Expected: compile errors.

- [ ] **Step 3: Implement** `sidebar_balances`.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "FEAT-ACCOUNTS: sidebar balances in one query (AC8, AC9, AC10 values)" …
```

---

### Task 11: Property tests over commands

**Files:**
- Test: `crates/ocash-app/tests/properties.rs`

**Interfaces:**
- Consumes: the commands from Tasks 4–6, `undo`, `redo`, `logical_dump_for_tests` and storage's `count_ordering_mismatches_for_tests`.
- Op strategy over the Task 4 fixture accounts:
  - `Create`: 2–4 splits, balanced, EUR or USD across currencies.
  - `Edit(i, scale factor)`
  - `Void(i)`, `Unvoid(i)`, `Delete(i)`, where *i* picks among the existing transactions.
  - `SetPrice`
  - Ops that the domain rejects are allowed, and are counted as not committed.
- `ProptestConfig { cases: 24, .. }`, with at most 12 ops per case.

- [ ] **Step 1: Write the tests**

```rust
proptest! {
    #[test]
    fn dom_transaction_ac15_and_dom_data_model_ac7_invariants_hold_after_every_command(ops in ops()) {
        // after each op: every stored transaction passes validate (so it balances per currency);
        // own_balances_as_of(9999-12-31) per account equals the sum of its split amounts;
        // count_ordering_mismatches_for_tests() == 0
    }
    #[test]
    fn dom_history_ac13_undoing_everything_returns_to_the_start_and_redo_returns_to_the_end(ops in ops()) {
        // s0 = dump(Data); run ops (count n committed); sn = dump(Data);
        // undo n times → dump(Data) == s0; redo n times → dump(Data) == sn
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p ocash-app --test properties`
Expected: PASS. The code exists already, so these check it. If a case fails, debug it with superpowers:systematic-debugging and fix the code, not the property.

- [ ] **Step 3: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git commit -am "DOM-HISTORY, DOM-TRANSACTION, DOM-DATA-MODEL: property tests over commands (DOM-HISTORY AC13, DOM-TRANSACTION AC15, DOM-DATA-MODEL AC7)" …
```

---

### Task 12: Crash consistency

**Files:**
- Test: `crates/ocash-app/tests/crash.rs`, using the same self-exec pattern as `crates/ocash-storage-sqlite/tests/lock.rs`

**Interfaces:**
- **Helper test `crash_helper`.** It does nothing unless `OCASH_CRASH_MODE` is set. It opens the book at `OCASH_CRASH_BOOK`.
  - Mode `once`: runs one `create_transaction`, prints `OCASH_CRASH_COMMITTED <txn id>`, then sleeps.
  - Mode `loop`: prints `OCASH_CRASH_READY`, then creates transactions without stopping.
- The parent kills the child with `Child::kill`.

- [ ] **Step 1: Write the tests**

```rust
#[test] fn dom_book_ac9_a_committed_transaction_survives_a_kill() {
    // spawn "once"; read the id from the marker; kill; open_book → Opened; transaction(id) is Some
}
#[test] fn dom_history_ac14_a_kill_mid_command_keeps_changes_and_entries_together() {
    // 5 rounds: spawn "loop"; wait for READY; sleep 20–120 ms (seeded); kill; reopen → Opened;
    // the number of txn rows == the number of create_transaction entries, and history_for
    // each stored transaction returns exactly one entry
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p ocash-app --test crash`
Expected: PASS.

- [ ] **Step 3: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git commit -am "DOM-BOOK, DOM-HISTORY: crash consistency (DOM-BOOK AC9, DOM-HISTORY AC14)" …
```

---

### Task 13: `ocash-devtools` and the v1 fixture

**Files:**
- Create:
  - `crates/ocash-devtools/Cargo.toml` (`publish = false`; depends on `ocash-app`, `ocash-storage-sqlite`, `ocash-domain`, `jiff`, `uuid`, `rust_decimal`, `tempfile`)
  - `src/lib.rs`, `src/seeded.rs`, `src/fixture.rs`, `src/bin/make-fixture-v1.rs`
  - `tests/fixtures/books/v1.ocash` (generated, committed)
  - `.gitattributes` (`*.ocash binary`)
- Test: `crates/ocash-app/tests/fixture.rs`

**Interfaces:**
- `seeded::SeededIds::new(seed: u64)`: an `IdSource` that makes UUIDv7s from `now` and SplitMix64 random bits, with a `Mutex<u64>` state.
- `seeded::StepClock`: `new(start: Timestamp)`, `set(Timestamp)`. `now()` returns the current time and then advances 1 s.
- `fixture::build_v1(path: &Path) -> Result<(), AppError>`. It refuses to overwrite an existing file, and the bin refuses too. It uses `SeededIds::new(1)` and a `StepClock` starting at `2026-01-01T09:00:00Z`. It builds, through commands only (after `create_book`):
  1. The book "Fixture v1": EUR default, unencrypted, origin `Desktop`.
  2. Accounts:
     - Assets (Asset, placeholder);
     - Checking (bank, EUR, child of Assets, code "1000", description, notes);
     - Savings US (bank, USD);
     - Brokerage ACME (investment, ACME, created after the security);
     - Opening Balances (equity, `opening_balance`, EUR);
     - Groceries (expense);
     - Salary (income);
     - "Old category", created and then deleted.
  3. The ACME security (NASDAQ, scale 4).
  4. Transactions:
     - opening balance 1000.00;
     - salary 2500.00;
     - REWE 42.50, with its Checking split `Reconciled` on 2026-01-31;
     - transfer 920.00 EUR ↔ 1000.00 USD;
     - 5.0000 ACME for 1000.00 EUR;
     - "Duplicate" 10.00, voided with reason "Entered twice";
     - "Mistake" 5.00, deleted;
     - "Bakery" 3.20, edited to 3.40.
  5. Prices: User ACME→EUR 205 (2026-02-01), Import USD→EUR 0.93 (2026-02-01), Online ACME→EUR 210 (2026-02-02).
  6. Settings: fiscal year start `04-01`.
  7. History extras: one undo and one redo of the "Bakery" edit, then `check_book`.
  8. **Last:** `set_price` User ACME→EUR 215 on 2026-02-03.
  9. Close.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn dom_data_model_ac11_the_v1_fixture_opens_migrates_and_undoes() {
    // copy tests/fixtures/books/v1.ocash into a temp dir; migrate_book(.., Origin::System) → Opened;
    // check_book → no problems;
    // 7 accounts, 7 transactions (one voided), prices from all four sources,
    // history kinds include command, undo, redo and audit;
    // undo → the 2026-02-03 User price is gone, and the 205 price is still there
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p ocash-app --test fixture`
Expected: FAIL (the fixture file is missing).

- [ ] **Step 3: Implement the crate, then generate the fixture once**

Run: `cargo run -p ocash-devtools --bin make-fixture-v1 -- tests/fixtures/books/v1.ocash`
Expected: the file exists, and no `-wal` file is left next to it.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add .gitattributes crates/ocash-devtools tests/fixtures/books/v1.ocash crates/ocash-app/tests/fixture.rs Cargo.toml Cargo.lock
git commit -m "DOM-DATA-MODEL: v1 fixture and its migration test (AC11)" …
```

---

### Task 14: Reference-book generator

**Files:**
- Create: `crates/ocash-devtools/src/refbook.rs`, `src/bin/gen-reference-book.rs`, `crates/ocash-devtools/tests/refbook.rs`
- Modify: storage `book.rs` (`#[doc(hidden)] pub fn relax_durability_for_generation(&self) -> Result<(), StorageError>`, which sets `PRAGMA synchronous = OFF`), `justfile`

**Interfaces:**

```rust
pub struct Profile { pub years: u16, pub transactions: u32, pub accounts: u16, pub largest_account: u32,
    pub currencies: u8, pub securities: u8, pub prices: u32, pub history_entries: u32 }
impl Profile { pub fn reference() -> Profile; pub fn small() -> Profile; }
pub fn generate(path: &Path, profile: &Profile, seed: u64, encryption: Encryption) -> Result<(), AppError>;
pub fn cached_reference_book(seed: u64) -> PathBuf; // target/reference-book/reference-seed-<seed>.ocash, generated once
pub const DEFAULT_SEED: u64 = 20_261_205;
```

- **Profiles:**
  - `reference()` follows NFR-PERFORMANCE §1.1: 20 years (2006-01-01 to 2025-12-31), 100,000 transactions, about 230,000 splits (about 10 % of transactions have 3–6 splits), 300 accounts, a largest account of 40,000 transactions, 4 currencies (EUR, USD, GBP, CHF), 15 securities, 10,000 prices, 150,000 history entries.
  - `small()` divides every count by 100, except currencies and securities.
- **Generation:**
  - Everything goes through `BookSession` commands, with `SeededIds::new(seed)` and a `StepClock` that is set to each transaction's post date at 08:00Z before the command. That makes it deterministic.
  - Durability is relaxed during generation, and the book is closed at the end.
  - The history count is reached with `update_transaction`, `void_transaction`, `delete_transaction` plus replacement creates, `undo` and `redo`, and `set_price`.
- **The bin:** `gen-reference-book [--seed N] [--encrypted PASSPHRASE] <path>`.
- **justfile:**

  ```
  gen-reference-book *ARGS:
      cargo run --release -p ocash-devtools --bin gen-reference-book -- {{ARGS}}
  ```

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn the_small_profile_is_deterministic() {
    // generate twice with seed 7 → logical_dump_for_tests(DumpScope::All) equal
}
#[test] fn the_small_profile_matches_its_counts() { /* each count within ±1 % */ }
#[test] #[ignore = "run by just perf"]
fn nfr_performance_ac1_the_reference_book_is_deterministic_and_matches_the_profile() {
    // two fresh generations with DEFAULT_SEED → dumps equal; the counts match reference() within ±1 %
    // (splits against 230,000; largest account against 40,000)
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ocash-devtools --test refbook`
Expected: compile errors.

- [ ] **Step 3: Implement** the generator and the bin.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS. The ignored test doesn't run (NFR-PERFORMANCE-AC4).

- [ ] **Step 5: Commit**

```bash
git commit -am "NFR-PERFORMANCE: deterministic reference-book generator (AC1)" …
```

---

### Task 15: Hot-path tests P1–P4, `just perf`, spec statuses

**Files:**
- Create: `crates/ocash-devtools/tests/hot_paths.rs`
- Modify:
  - `justfile`
  - `specs/index.md`, plus the front matter of each spec whose criteria are all covered
  - `docs/superpowers/plans/2026-12-05-roadmap.md` (M3 row → this plan)
  - `docs/architecture.md` (add `ocash-devtools` to the layout and the dependency table: it may depend on `ocash-app`, `ocash-storage-sqlite` and `ocash-domain`, and nothing depends on it)

**Interfaces:**
- **Common setup.** Each test copies `cached_reference_book(DEFAULT_SEED)` into a temp dir. Timings come from `std::time::Instant` and are printed as `P<n>: <ms> ms (budget <b> ms)`. A test fails above twice its budget.
- **`today`** is 2025-12-31, the last day of the generated span.
- **Largest account:** the account with the highest `register_len`, found before timing starts.
- `just perf`:

  ```
  perf:
      cargo test --release -p ocash-devtools --test hot_paths --test refbook -- --ignored --nocapture --test-threads=1
  ```

- [ ] **Step 1: Write the tests** (all `#[ignore = "run by just perf"]`)

```rust
#[test] fn p1_largest_register_opens_and_jumps_15_years_back() {
    // time register_page(largest, NewestFirst, 0, 100) ≤ 2 × 1000 ms;
    // time register_go_to_date(.., today − 15 years) plus register_page at that position ≤ 2 × 1000 ms;
    // outside the timing: in both pages each balance minus its amount equals the next row's
    // balance, and the top balance equals the naive sum of account_split_amounts
}
#[test] fn p2_saving_a_two_split_transaction_in_the_largest_account() { /* ≤ 2 × 300 ms */ }
#[test] fn p3_all_sidebar_balances() { /* sidebar_balances(today, ThisMonth, Plain) ≤ 2 × 1000 ms */ }
#[test] fn p4_opening_the_reference_book() {
    // open_book plus BookSession::new plus the first query (accounts()) ≤ 2 × 2000 ms
}
```

- [ ] **Step 2: Run them**

Run: `just perf`
Expected: P1–P4 and AC1 pass and print their timings. If a budget is missed, measure first (NFR-PERFORMANCE §3.6): find the slow step, fix that step, never weaken correctness. Record the timings in the ledger.

- [ ] **Step 3: Update the spec statuses**
  - For DOM-PRICE, DOM-TRANSACTION, DOM-MONEY and DOM-ACCOUNT, list every `AC<n>` and grep the tests for `<spec>_ac<n>_`.
  - Where every criterion has a test, set `status: implemented` in the front matter and in `specs/index.md`. Keep `accepted` for the rest and say why in the commit message.
  - DOM-HISTORY, DOM-BOOK, DOM-DATA-MODEL and NFR-PERFORMANCE stay `accepted`, because of the partial criteria listed at the top of this plan.

- [ ] **Step 4: Run the gate**

Run: `just check`
Expected: PASS, and no hot-path test runs.

- [ ] **Step 5: Commit**

```bash
git commit -am "NFR-PERFORMANCE: hot-path tests P1-P4 and just perf (AC2 partly, AC4); spec statuses after M3" …
```
