# M6a Books, Unlock and Protection Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Users can create a book (setup flow with protection, accounts with starting balances and starter categories), open books on desktop (dialog, recent list, file association, drag and drop), unlock and lock them on both platforms, upgrade old books on the migration screen, and manage protection (protect, change passphrase, show recovery key, remove protection, remember on this device).

**Architecture:**
- **Core first.** File naming, book creation, starter templates and the two set-up commands live in `ocash-app`. The safe rewrite (export, verify, replace) lives in `ocash-storage-sqlite` behind new `BookFiles` methods. `Library` orchestrates it: read-only state, progress, cancel, reopen, audit entries.
- **Two new operation scopes** in `ocash-api`:
  - `Library`: operations on an open book that need the `Library`, such as rewrites and key checks. `call_library` runs them, and both transports route them to it.
  - `Lifecycle`: operations that both transports implement themselves, such as `create_book`, `migrate_book` and `cancel_migration`. Each transport needs its own state for them: windows on desktop, sessions and cookies in web mode.
- **Transports stay thin.**
  - The server adds web book creation, pending migrations in its session table, rate limits for operations that carry a secret, and ends other sessions after a passphrase change.
  - The desktop adds windows per book, native dialogs, the clipboard, saving and printing the recovery key, the file association and the keychain follow-ups.
- **The UI** replaces the M5 placeholders: the setup flow, the unlock screen, the migration screen, the start screen with recent books, and Settings → Book → Protection. It goes through `OcashClient` and `Platform` only.

**Tech Stack:**
- Rust: the existing crates. New dependencies, each justified in the change description (CLAUDE.md §5.3):
  - `fs4` for the free disk space, FEAT-BOOK-ENCRYPTION 7.1.1. It's MIT/Apache, small, and depends on `rustix` (already in the tree).
  - Desktop only, all official Tauri 2 plugins, used from Rust only and given no webview permission:
    - `tauri-plugin-dialog` (folder, open and save dialogs);
    - `tauri-plugin-clipboard-manager` (copy, then clear after 60 s);
    - `tauri-plugin-single-instance` (opening a file from the OS reaches the running app);
    - `tauri-plugin-opener` ("Show in folder").
- UI: no new dependency.

**Spec:**
- Main specs:
  - `specs/features/FEAT-BOOK-CREATE.md`
  - `specs/features/FEAT-UNLOCK.md`
  - `specs/features/FEAT-BOOK-ENCRYPTION.md`
- Read together with:
  - `specs/domain/DOM-BOOK.md` (rules 8–11, 13, 17–19, 21, 22);
  - `specs/nfr/NFR-SECURITY.md` §1, §2, §3, §4.4, §5.1, §7, §8, §10;
  - `specs/ux/UX-APP-SHELL.md` §1, §2, §4.3–4.7, §7.2, §9, §11, §12;
  - `specs/features/FEAT-ACCOUNTS.md` §1.1 and §4, for the types and starting balances that step 3 uses;
  - ADR 0007, 0010 and 0011.

### Acceptance criteria in M6a

| Spec | Done in M6a | Partly (finished later) |
|------|-------------|-------------------------|
| FEAT-BOOK-CREATE | AC1–AC20 | AC11: the Overview *content* is FEAT-OVERVIEW; the toast, route and title are here. AC13 and AC20 are tested at the unit level, with the installer config pinned. There is no desktop end-to-end harness. |
| FEAT-UNLOCK | AC1–AC19 | AC9's "key no longer in memory" is the M4 desktop test (the store is dropped). M6a adds the UI half. |
| FEAT-BOOK-ENCRYPTION | AC1–AC18 | — |
| UX-APP-SHELL | AC2, AC7 (unlock half), AC23, AC24 (idle message) | — |
| NFR-SECURITY | AC2, AC3, AC4 and AC5 (UI halves), AC6, AC20, AC21 (removal on passphrase change), AC22 for files from a rewrite | AC18: the end-to-end log scan covers book creation, accounts, starting balances, unlock and errors; transactions join in M7. |

At the end (Task 17), these specs move to `implemented` if every criterion has a passing test:
- FEAT-BOOK-CREATE;
- FEAT-UNLOCK;
- FEAT-BOOK-ENCRYPTION;
- UX-APP-SHELL. Its last open criteria, AC2, AC7, AC23 and AC24, are finished here.

The change description says which specs moved.

### Decisions this plan makes (raise any you disagree with at review)

1. **File names are computed in the core.** Neither step 1's preview nor creation duplicates the rules in TypeScript.
   - `ocash_app::files::book_file_stem(name) -> String` sanitises. `free_book_path(folder, stem) -> PathBuf` adds " (2)", " (3)", ….
   - The desktop preview is an operation, `preview_book_file`, called with a 150 ms debounce.
   - Web mode shows no preview (the spec has no location field there). The created file name comes back in the response.
2. **Starter templates are Rust modules** (`crates/ocash-app/src/templates/everyday.rs`, `minimal.rs`). This is "one file per template" without a parser.
   - Nodes have stable slugs, for example `rent_mortgage`. Their names are catalog keys `template.category.<slug>`.
   - `just gen` exports the keys under a new `"templates"` section of `message-keys.json`. The i18n check then fails if en or de lacks one.
   - The UI sends the resolved names with `set_up_categories`. The core takes the structure only from its own template and refuses unknown slugs (`setup.unknown_category`) and children without their parent (`setup.parent_missing`).
3. **Localised names the core must store come with the request.**
   - These are "Starting balances" (the opening-balance account), "Starting balance" (the transaction description) and the template categories.
   - The core doesn't know the UI language (NFR-I18N 7). It appends ` (<ISO code>)` to the opening-balance account name for currencies other than the book's default (FEAT-ACCOUNTS 4.2).
4. **`starting_balance` is the account's balance in plain sign, which equals the raw split amount** for Asset and Liability accounts (DOM-ACCOUNT rule 17). For example, a Credit card with a 312.40 Charge is sent as `-312.40`. The UI's direction labels produce the sign. The core writes the amount on the account and its negation on the opening-balance account. Zero or empty means no transaction.
5. **The core's rewrite procedure** is `Library::rewrite(handle, target, origin, RewriteKind) -> Result<RewriteDone, AppError>`. It runs synchronously in the calling request.
   - Two cheap operations run beside it, `rewrite_progress` and `cancel_rewrite`. Both transports already run requests concurrently: axum, and the async Tauri `api` command.
   - Phases: `checking_space → writing → verifying → replacing → done`.
   - Cancel sets a `CancelFlag`. The storage export polls it through an SQLite progress handler and aborts. Cancel is refused once `replacing` has started (FEAT-BOOK-ENCRYPTION 7.2).
6. **Read-only during a rewrite.**
   - `BookSession` gains `set_read_only(bool)`. While it's set, every command fails with `app.book_busy`, and reads go on.
   - In the replace step, `Library` holds the book's entry, waits for in-flight calls to finish, closes the store, renames, reopens, and puts a **new `BookSession` under the same generation**. Desktop windows and web sessions on the book keep working: their handles stay valid.
   - Web mode then ends every *other* session after a passphrase change (5.4).
7. **The recovery key is returned in exactly four responses:** `create_book`, `protect_book`, `change_passphrase` and `show_recovery_key`. ADR 0010 allows "the one-time recovery key display", and ADR 0011 allows showing it again on request.
   - The wire type `RecoveryKeyText` is serialize-only, zeroized on drop, and has a redacted `Debug`.
   - The UI keeps it in the recovery-key step's local `ref` and nowhere else. NFR-SECURITY 7.2 and AC20 tests cover this.
8. **The printout is a print-only block inside the recovery-key step**, not a separate print route.
   - A route would have to hand the key over through shared state, which NFR-SECURITY 7.2 forbids.
   - `@media print` hides everything else. `platform.print()` calls `window.print()` on the web and the `print_window` operation on desktop (Tauri `Webview::print`).
   - Cost if wrong: FEAT-BOOK-ENCRYPTION 4.2's "dedicated print route" wording needs a one-line spec edit. Task 17 proposes it as an open question.
9. **Pending migrations keep the key in the transport**, never in the UI.
   - When unlocking or opening returns `NeedsMigration`:
     - Desktop keeps `PendingMigration { path, key, planned_at }` per window.
     - The server keeps it in a *pending* session, which sets the session cookie. Only `migrate_book` and `cancel_migration` (and `lock`) accept that session. It expires with the idle timeout.
   - `migrate_book` uses the kept key. `cancel_migration` drops it.
   - The backup name shown on the screen is computed from `planned_at`, and the migration's backup uses the same timestamp, so the name shown is the name written.
10. **Migration can't be reached end to end yet.** `VMAX` is 1, so no real book needs migration.
    - The storage migration is tested with test schemas (M2).
    - `Library::migrate` is tested with a fake `BookFiles`.
    - The transports test their pending-state rules and that `migrate_book` on a current book opens it.
    - The screen is tested with the mock client.
    - The first real v2 migration adds an end-to-end test.
11. **Web book creation is open to anyone who can reach the start screen**, like unlocking. That is the ADR 0007 model: whoever reaches the server may unlock or create. It goes through the same guards as `unlock`:
    - the plain-HTTP refusal;
    - the derivation gate;
    - the per-address limiter. Every creation counts as an attempt, so at most 5 books per address in 15 minutes before delays start.
    - Protection is mandatory: `book.protection_required`.
    - On success it creates a session, so creating is logging in.
12. **The recovery-key step after creation comes before step 3,** as in the spec. In the setup flow, steps already committed can't be repeated:
    - Step 3 and later show no **Back** to steps 1–2.
    - Step 4 shows no Back to step 3 once step 3's command succeeded.
    - So Continue can never create the same accounts twice. The spec lists Back and Continue for the flow and doesn't address going back across a creation.
13. **Shell state for unlock and migration** names the book:
    - `BookTarget = { mode: 'desktop'; path; name | null } | { mode: 'web'; file }`.
    - The web tab keeps the last unlocked file name in `sessionStorage['ocash.web.book.v1']` (a file name, not a secret). After a server restart, `session.unknown` then leads to "Unlock <file>" with status message 4 instead of Start. Without a stored file name it still leads to Start.
14. **Command ids:** M5's `book.close` (Mod+W) becomes `window.close`, labelled "Close window" (UX-APP-SHELL 7.2). `book.close` now means FEAT-BOOK-CREATE's "Close book", with no shortcut, desktop only, which shows the start screen in the same window.
15. **Not in M6a** (no criterion depends on them):
    - the macOS menu bar (UX-APP-SHELL 8.1);
    - "Lock when the computer sleeps", and with it status message 3;
    - the "wasn't closed properly, no problems found" banner (needs a flag in `BookInfoDto`);
    - the Add/Edit account dialog and the rest of FEAT-ACCOUNTS (M6b).
16. **The keychain after a passphrase change:** with "Remember on this device" on, the entry is *replaced* by the new key (FEAT-BOOK-ENCRYPTION 5.4, AC9). NFR-SECURITY-AC21's "that entry is gone" is read as "the old key is gone". The test asserts that the entry holds the new key and not the old one. Task 17 raises the wording as an open question on NFR-SECURITY.

## Global Constraints

- **Layers:** `ocash-api` never depends on storage, axum or Tauri. Transports contain no logic beyond routing, sessions, windows and OS integration (CLAUDE.md §5.2).
- **Secrets:**
  - Passphrases and recovery keys arrive as `SecretText` and become `Passphrase`/`RawKey` at once.
  - They are never cloned into `String`, never `Debug`/`Display`, never logged, and never placed in URLs, Pinia, the query cache, `localStorage`, `sessionStorage` or IndexedDB.
  - Inputs are cleared right after sending (NFR-SECURITY 7.2).
- **Copy:** every user-visible string is a catalog key in `en.json` and `de.json`, with a translator note for placeholders. The English source texts are those quoted in the specs, verbatim, including:
  - "My finances", "Saved as {file}", "Used for totals and reports. You can add accounts in other currencies any time.";
  - "ocash can't save in this folder. Choose another one.", "Step {n} of 4: {step}";
  - "Which accounts do you have?", "Add the accounts you want to track, with what's in them today. You can add more later.";
  - "Start with some categories?", "I'll create my own.", "Your book is ready.";
  - "Upgrade this book", "This book was made with an older version of ocash. To open it, ocash needs to upgrade it.", "After upgrading, older versions of ocash can't open this book.", "The upgrade didn't work. Your book wasn't changed, and the backup is at {path}.";
  - "That's not an ocash book. To bring in data from GnuCash or your bank, use Import.";
  - the FEAT-UNLOCK §2.3 status messages, "Caps Lock is on", "That passphrase doesn't unlock this book.", "That recovery key doesn't unlock this book.", "Too many attempts. Try again in {time}.", "There were {count} failed unlock attempts since you last unlocked. The latest was {time} from {address}.", "You unlocked with your recovery key. If you've forgotten your passphrase, set a new one now.";
  - every string in FEAT-BOOK-ENCRYPTION's UX notes and §§3–9.
- **Plain mode:** no forbidden term in any new key (UX-PRINCIPLES-AC5; the lint already runs). "Encrypted" appears only in explanatory text.
- **Irreversible confirmations** use `OConfirmDialog` with Cancel focused. `check-confirm-usage.mjs`'s `ALLOWED_CONFIRM_USERS` gains exactly `src/features/protection/ChangePassphraseDialog.vue` and `src/features/protection/RemoveProtectionDialog.vue`.
- **Errors** are shown inline with a next step and never as raw codes (UX-APP-SHELL 1.1, P8). Every new error code gets en/de messages (the catalog check enforces it through `message-keys.json`).
- **Tests:**
  - Test-first at the unit, component or integration layer (AGENTS.md §4.2), never end to end.
  - End-to-end tests are added only in Task 16 and run only there and in the final review.
  - `just check` runs once per task, before committing.
- **Commits:** spec ID first, ending with the session's attribution lines.

## Review Focus

1. **Calls during the replace step.**
   - The risk: another window or web session runs a command or query exactly while the rewrite closes and reopens the book.
   - Expected: the call either finishes before the swap or runs on the new store. It is never lost, and it never gets `app.book_closed` or `session.locked`.
   - Task 4 pins it with `rewrite_keeps_other_handles_working_across_the_swap`.
2. **A crash, or a failure after the temporary file was written.**
   - Expected: the original opens unchanged, and no temporary file is left after a *failed* rewrite.
   - Task 3 pins it with `failed_verify_leaves_original_and_no_temp` (FEAT-BOOK-ENCRYPTION-AC3), plus `rename_failure_keeps_original_open`.
3. **Double submits.**
   - The cases: Enter pressed twice on Unlock, Create book, Continue in step 3, or Change passphrase.
   - Expected: one derivation and one command; the button is pending and the field read-only.
   - Tasks 11, 12 and 13 each pin it with an "…AC6/AC18: a second Enter while pending sends nothing" style test.
4. **Recovery-key input edge cases.**
   - The cases: a paste with surrounding whitespace or a newline, Crockford substitutions, and typing or deleting in the middle of the key.
   - Expected: the key is grouped correctly, and the cursor stays after the character just typed.
   - Task 10 pins it with `formatRecoveryKeyInput` table tests.
5. **Unauthenticated web creation used to fill the disk.**
   - Expected: the sixth creation from one address within 15 minutes gets 429, like unlock.
   - Task 6 pins it with `create_book_counts_as_an_unlock_attempt`.

---

## File structure

Rust (new or changed):

| File | Responsibility |
|------|----------------|
| `crates/ocash-app/src/files.rs` (new) | `book_file_stem`, `free_book_path` |
| `crates/ocash-app/src/templates/{mod,everyday,minimal}.rs` (new) | Starter templates as data |
| `crates/ocash-app/src/commands/setup.rs` (new) | `set_up_accounts`, `set_up_categories`, opening-balance account |
| `crates/ocash-app/src/rewrite.rs` (new) | `RewriteKind`, `RewritePhase`, `RewriteJob`, `CancelFlag`, `RewriteDone` |
| `crates/ocash-app/src/library.rs` | `create`, `rewrite`, `rewrite_progress`, `cancel_rewrite`, `verify_key`, `migrate`, `unprotected_backups` |
| `crates/ocash-app/src/ports.rs` | `BookFiles::{create, export_to, replace, free_space, file_size, own_backups, delete_files, migrate}` |
| `crates/ocash-app/src/session.rs` | `set_read_only`, `record_audit` |
| `crates/ocash-app/src/summary.rs` | New history keys |
| `crates/ocash-storage-sqlite/src/rewrite.rs` (new) | SQLCipher export to a temp file, verify, replace |
| `crates/ocash-storage-sqlite/src/files.rs` | The new `BookFiles` methods |
| `crates/ocash-api/src/operations.rs`, `dispatch.rs`, `dto/{setup,protection,lifecycle}.rs`, `wire.rs` | New scopes, operations, DTOs, `RecoveryKeyText` |
| `crates/ocash-api/src/bin/gen-ts.rs` (or the existing gen entry), `typescript.rs` | `currencies.json`, the `templates` keys |
| `apps/server/src/{api,web_ops,sessions,lifecycle}.rs` | Web creation, pending migrations, library routing, limits |
| `apps/desktop/src/{windows,ipc,lib,dialogs,clipboard,os_open}.rs`, `tauri.conf.json`, `capabilities/default.json` | Desktop lifecycle and OS integration |

UI (new unless marked):

| File | Responsibility |
|------|----------------|
| `ui/src/platform/{platform,desktop,web,fake}.ts` (changed) | New `Platform` methods |
| `ui/src/stores/shell.ts` (changed) | `BookTarget`, unlock and migration states |
| `ui/src/stores/recent.ts` | Recent books (desktop) |
| `ui/src/stores/book-storage.ts` (changed) | `lastRoute` |
| `ui/src/shell/tabs.ts` | `BroadcastChannel` tab sync |
| `ui/src/features/book/open.ts` | The open flow from a path or file |
| `ui/src/features/book/StartScreen.vue` (moved from `shell/`) | Recent books, actions, drop |
| `ui/src/features/book/MigrationScreen.vue` | The migration screen |
| `ui/src/features/book/create/{SetupFlow,StepBook,StepProtection,StepAccounts,StepCategories}.vue`, `setup.ts`, `currencies.ts` | The setup flow |
| `ui/src/features/unlock/{UnlockScreen.vue,status.ts,countdown.ts}` | The unlock screen |
| `ui/src/features/protection/{OPassphraseFields,RecoveryKeyStep,RecoveryKeyPrintout,RecoveryKeyField,ProtectionSection,ProtectDialog,ChangePassphraseDialog,ShowRecoveryKeyDialog,RemoveProtectionDialog,RewritePending}.vue`, `recovery-key.ts`, `rewrite.ts`, `commands.ts` | Protection |
| `ui/src/i18n/region-currency.ts` | Region → currency (CLDR) |
| `e2e/tests/{book-create,unlock,protection,log-scan}.spec.ts` | Journeys (Task 16) |

`ui/src/shell/UnlockPlaceholder.vue` and `MigrationPlaceholder.vue` are deleted.

---

### Task 1: Book file names and creating books in the core

**Files:**
- Create: `crates/ocash-app/src/files.rs`
- Modify: `crates/ocash-app/src/{lib.rs,ports.rs,library.rs,secret.rs}`, `crates/ocash-storage-sqlite/src/files.rs`
- Test: `crates/ocash-app/src/files.rs` (unit), `crates/ocash-app/tests/library_create.rs`, `crates/ocash-storage-sqlite/tests/files_create.rs`

**Interfaces:**
- Produces:
  - `pub fn book_file_stem(name: &str) -> String`:
    - replaces `<>:"/\|?*` and control characters with `-`;
    - trims leading and trailing dots and spaces;
    - truncates to 100 chars (code points);
    - an empty result becomes `"book"`.
  - `pub fn free_book_path(folder: &Path, stem: &str) -> PathBuf`: `<stem>.ocash`, else `<stem> (2).ocash`, `(3)`, ….
  - `pub enum NewEncryption { None, Passphrase(Passphrase) }` in `ocash_app::secret`.
  - `BookFiles::create(&self, path: &Path, name: BookName, default_currency: &str, encryption: NewEncryption, origin: Origin) -> Result<Self::Store, AppError>`
  - `Library::create(&self, folder: &Path, name: BookName, default_currency: &str, encryption: NewEncryption, origin: Origin) -> Result<CreatedBook, AppError>`, where `pub struct CreatedBook { pub handle: BookHandle, pub file_name: String }`.
    - The book is registered as open, like `open`.
    - The folder missing or not writable → `AppError::Store { code: "storage.folder_not_writable" }`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn feat_book_create_ac2_file_name_from_book_name() {
    assert_eq!(book_file_stem("Haus: 2026/27?"), "Haus- 2026-27-");
    assert_eq!(book_file_stem("  .My finances. "), "My finances");
    assert_eq!(book_file_stem(&"a".repeat(150)).chars().count(), 100);
    assert_eq!(book_file_stem("\u{7}tab"), "-tab");
}

#[test]
fn feat_book_create_ac2_existing_file_gets_a_number_and_stays_untouched() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Haus- 2026-27-.ocash"), b"keep").unwrap();
    assert_eq!(free_book_path(dir.path(), "Haus- 2026-27-"),
               dir.path().join("Haus- 2026-27- (2).ocash"));
    assert_eq!(std::fs::read(dir.path().join("Haus- 2026-27-.ocash")).unwrap(), b"keep");
}
```

`crates/ocash-app/tests/library_create.rs` (with `SqliteBookFiles` as a dev-dependency, as the existing library tests do):
- `feat_book_create_ac4_protected_book_needs_key_after_close`: create with a passphrase, release the handle, `open(path, None)` gives `NeedsKey`.
- `feat_book_create_ac4_unprotected_book_opens_without_key`.
- `library_create_registers_the_book_as_open`: `is_open(path)` is true and `with_session` works.
- `library_create_in_missing_folder_is_folder_not_writable`.

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-app files:: --lib && cargo test -p ocash-app --test library_create`
Expected: compile errors, because `book_file_stem`, `free_book_path` and `Library::create` aren't defined.

- [ ] **Step 3: Implement**
  - `SqliteBookFiles::create` calls the existing `create_book` (`NewBook`). It maps `NewEncryption` to `Encryption`, and `StorageError::Io` on the folder to `storage.folder_not_writable`.
  - `Library::create` computes the path with `free_book_path(folder, &book_file_stem(name))` and calls `files.create`. Creation never overwrites (DOM-BOOK rule 9), so on a lost race with another creator (`storage.exists`) it retries the next number once, then fails.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-CREATE: book file names and Library::create (AC2, AC4 core)`

---

### Task 2: Starter templates and the set-up commands

**Files:**
- Create: `crates/ocash-app/src/templates/{mod.rs,everyday.rs,minimal.rs}`, `crates/ocash-app/src/commands/setup.rs`
- Modify: `crates/ocash-app/src/{commands/mod.rs,summary.rs,error.rs}`
- Test: `crates/ocash-app/tests/setup.rs`, `crates/ocash-app/src/templates/mod.rs` (unit)

**Interfaces:**
- Produces:
  - `pub enum TemplateKey { Everyday, Minimal }`
  - `pub struct TemplateNode { pub slug: &'static str, pub parent: Option<&'static str>, pub class: AccountClass }`, where class is `Income` or `Expense`.
  - `pub fn template(key: TemplateKey) -> &'static [TemplateNode]`, in the spec's order; parents come before children.
  - `pub fn all_category_slugs() -> BTreeSet<&'static str>`, used by the key export.
  - `pub struct SetUpAccountRow { pub name: AccountName, pub class: AccountClass, pub kind: AccountKind, pub currency: String, pub starting_balance: Option<Decimal> }`
  - `pub struct StartingBalanceLabels { pub account_name: String, pub description: String }`
  - `BookSession::set_up_accounts(&self, origin, rows: Vec<SetUpAccountRow>, as_of: Date, labels: StartingBalanceLabels) -> Result<Committed<Vec<Account>>, AppError>`
    - This is one command, `set_up_accounts`, with summary key `history.set_up_accounts` and param `count`.
    - Rows are created in order. A failing row aborts all of them, with `AppError::SetUpRow { index: usize, source: Box<AppError> }`. Its API code is the source's code, with param `row`.
    - The opening-balance account for a currency is found (Equity, kind `opening_balance`, that commodity) or created. Its name is `labels.account_name`, plus ` (<code>)` when the currency isn't the book's default.
  - `BookSession::set_up_categories(&self, origin, template: TemplateKey, categories: Vec<(String, AccountName)>) -> Result<Committed<Vec<Account>>, AppError>`
    - This is one command, `set_up_categories`, with summary key `history.set_up_categories`.
    - Categories are not placeholders, use the book's default currency, and get kind `category`.
    - Errors: `setup.unknown_category`, `setup.parent_missing`.
  - Template slugs: Everyday is exactly FEAT-BOOK-CREATE §3.3 and Minimal is §3.4. The slugs are:
    - income: `salary, interest_dividends, gifts_received, refunds, other_income`;
    - spending: `housing, rent_mortgage, utilities, household_supplies, food, groceries, eating_out, transport, public_transport, car_fuel, health, insurance, phone_internet, shopping, clothing, electronics, leisure, hobbies, holidays, subscriptions, gifts_donations, education, fees_charges, taxes, other_spending`.
    - Minimal uses `salary, other_income, housing, groceries, transport, other_spending`, all top level.

- [ ] **Step 1: Write the failing tests** (`tests/setup.rs`, on a real SQLite book as the other command tests do):

```rust
#[test]
fn feat_book_create_ac6_accounts_with_and_without_starting_balance_in_one_entry() {
    // rows: Checking (Asset/bank, EUR, Some(1250.00)), Cash (Asset/cash, EUR, None)
    // assert: both accounts exist; one transaction dated as_of with splits
    //   Checking +1250.00 and "Starting balances" -1250.00 (Equity/opening_balance, EUR);
    //   Cash has no splits; history grew by exactly 1 entry; one undo removes all of it.
}

#[test]
fn feat_book_create_ac7_credit_card_charge_is_negative_balance() {
    // row: Visa (Liability/credit_card, EUR, Some(-312.40)) → account balance -312.40
}

#[test]
fn feat_accounts_ac3_other_currency_gets_its_own_starting_balances_account() {
    // EUR book, row "Savings US" (USD, 500.00) → account "Starting balances (USD)" in USD
}

#[test]
fn set_up_accounts_duplicate_name_names_the_row() {
    // rows "Cash", "Cash" → Err(SetUpRow { index: 1, .. }) with code account.duplicate_name; nothing created
}

#[test]
fn set_up_accounts_zero_balance_creates_no_transaction() {}

#[test]
fn feat_book_create_ac8_everyday_without_education_and_leisure() {
    // all Everyday slugs but education, leisure, hobbies, holidays, subscriptions, names "N:<slug>"
    // → exactly those accounts, parents per §3.3, none placeholder, one history entry
}

#[test]
fn feat_book_create_ac9_names_are_stored_as_given() {
    // names in German ("Lebensmittel"…) are stored verbatim; a later query returns them unchanged
}

#[test]
fn set_up_categories_refuses_unknown_slug_and_orphans() {}
```

Also unit tests in `templates/mod.rs`:
- `everyday_matches_spec_section_3_3`, which lists the full tree;
- `minimal_matches_spec_section_3_4`;
- `parents_precede_children_and_slugs_are_unique`.

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-app --test setup && cargo test -p ocash-app templates`
Expected: compile errors.

- [ ] **Step 3: Implement** in `commands/setup.rs`. Use the existing `choose_commodity`, `AccountTree::validate_create` (fed the growing tree per row) and the transaction constructor that `create_transaction` uses, all inside one `self.command(origin, "set_up_accounts", …)`.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-CREATE, FEAT-ACCOUNTS: starter templates and set-up commands (AC6-AC9; FEAT-ACCOUNTS AC3 core)`

---

### Task 3: Safe rewrite in storage

**Files:**
- Create: `crates/ocash-storage-sqlite/src/rewrite.rs`
- Modify: `crates/ocash-storage-sqlite/src/{lib.rs,files.rs,backup.rs,book.rs}`, `crates/ocash-app/src/{ports.rs,rewrite.rs}`, `Cargo.toml` (workspace `fs4`)
- Test: `crates/ocash-storage-sqlite/tests/rewrite.rs`

**Interfaces:**
- Produces, in `ocash_app::rewrite`:
  - `#[derive(Clone, Default)] pub struct CancelFlag(Arc<AtomicBool>)`, with `cancel()` and `is_cancelled()`.
- Produces, the new `BookFiles` methods:
  - `fn export_to(&self, store: &Self::Store, temp: &Path, target: &NewEncryption, cancel: &CancelFlag) -> Result<(), AppError>`:
    - writes with `sqlcipher_export`, with file mode `0600`;
    - then verifies by opening `temp` with the target key, running `integrity_check`, and comparing the row count of every table with the original;
    - fails with `storage.rewrite_cancelled` or `storage.rewrite_verify_failed`;
    - on any error it removes `temp`.
  - `fn replace(&self, store: Self::Store, temp: &Path, key: Option<BookKey>) -> Result<Self::Store, (Option<Self::Store>, AppError)>`:
    - closes the store, renames `temp` over the original, and reopens with `key`;
    - if the rename fails, it reopens the original and returns it inside the error.
  - `fn free_space(&self, folder: &Path) -> Result<u64, AppError>`, via `fs4::available_space`.
  - `fn file_size(&self, store: &Self::Store) -> Result<u64, AppError>`.
  - `fn own_backups(&self, store: &Self::Store) -> Result<Vec<PathBuf>, AppError>`: the ocash-made backups of this book (the existing `ocash_backups`, every reason).
  - `fn delete_files(&self, paths: &[PathBuf]) -> Result<(), AppError>`.
- Temporary file name: `<stem>.rewrite-<8 random hex>.tmp`, in the book's folder.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn feat_book_encryption_ac1_protect_encrypts_with_identical_rows() {
    // plain book with accounts + a transaction; export_to(temp, Passphrase("glacier tulip")), replace
    // → probe/open without key = NeedsKey; open with passphrase: logical_dump_for_tests equal to before
}

#[test]
fn feat_book_encryption_ac12_remove_protection_gives_plain_book_with_identical_rows() {}

#[test]
fn feat_book_encryption_ac7_change_passphrase_old_key_and_old_raw_key_fail() {
    // after replace with new passphrase: old passphrase → WrongKey, old raw key → WrongKey,
    // new passphrase and new raw key → Opened
}

#[test]
fn feat_book_encryption_ac3_failed_verify_leaves_original_and_no_temp() {
    // hook: a test-only fault (`fail_verify_for_tests`) → Err(storage.rewrite_verify_failed),
    // temp gone, original bytes equal to before, store still usable
}

#[test]
fn rename_failure_keeps_original_open() {
    // temp path removed before replace → Err((Some(store), _)); store still reads
}

#[test]
fn cancel_during_export_removes_temp() {}

#[test]
fn nfr_security_ac22_rewrite_temp_and_result_are_0600() {} // #[cfg(unix)]

#[test]
fn feat_book_encryption_ac2_own_backups_lists_only_ocash_backups() {
    // two migration backups via Book::backup + one look-alike file → exactly the two
}
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-storage-sqlite --test rewrite`
Expected: compile errors.

- [ ] **Step 3: Implement** `rewrite.rs`.
  - The export runs on the book's own connection:
    - `ATTACH DATABASE ? AS rewrite KEY …` (an empty key for plain);
    - `SELECT sqlcipher_export('rewrite')`, under `progress_handler(1000, || cancel.is_cancelled())`;
    - `DETACH`.
  - Passphrase targets use a fresh salt and the same derivation as `create_book` (`derive_raw_key`). The new raw key is the new recovery key.
  - `fail_verify_for_tests` is a `#[doc(hidden)]` setter on `SqliteBookFiles`, compiled only under `cfg(any(test, feature = "test-hooks"))`, and off by default.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-ENCRYPTION, NFR-SECURITY: safe rewrite in storage (AC1, AC3, AC7, AC12 storage; AC2 listing; SEC AC22)`

---

### Task 4: Library rewrite, key checks, audit and migration

**Files:**
- Modify: `crates/ocash-app/src/{library.rs,rewrite.rs,session.rs,summary.rs,error.rs}`
- Test: `crates/ocash-app/tests/library_rewrite.rs` (real storage), `crates/ocash-app/src/library.rs` (unit tests with a fake `BookFiles` for migration and the swap)

**Interfaces:**
- Consumes: Task 3's `BookFiles` methods; Task 1's `NewEncryption`.
- Produces:
  - `pub enum RewriteKind { Protect { passphrase: Passphrase, delete_backups: bool }, ChangePassphrase { current: BookKey, passphrase: Passphrase }, RemoveProtection { current: BookKey } }`
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum RewritePhase { CheckingSpace, Writing, Verifying, Replacing, Done }`
  - `pub struct RewriteDone { pub recovery_key: Option<RawKey> }`: `Some` after Protect and ChangePassphrase.
  - `Library::rewrite(&self, h: &BookHandle, kind: RewriteKind, origin: Origin) -> Result<RewriteDone, AppError>`
  - `Library::rewrite_progress(&self, h: &BookHandle) -> Result<Option<RewritePhase>, AppError>`
  - `Library::cancel_rewrite(&self, h: &BookHandle) -> Result<(), AppError>`:
    - `app.rewrite_not_cancellable` once `Replacing` has started;
    - `Ok` when no rewrite is running.
  - `Library::verify_key(&self, h: &BookHandle, key: BookKey) -> Result<(), AppError>`: `app.wrong_key` when the key doesn't match.
  - `Library::recovery_key(&self, h: &BookHandle, passphrase: Passphrase, origin: Origin) -> Result<RawKey, AppError>`:
    - checks the passphrase only. `BookKey::Passphrase` comes from the caller, so a recovery key typed into that field fails as a wrong key (AC11);
    - records an audit entry.
  - `Library::unprotected_backups(&self, h) -> Result<u32, AppError>`: 0 for a protected book.
  - `Library::migrate(&self, path: &Path, key: Option<BookKey>, origin: Origin, planned_at: Timestamp) -> Result<MigrateOutcome, AppError>`, with `pub enum MigrateOutcome { Opened(BookHandle), Failed { backup: PathBuf } }`.
  - `BookFiles::migrate(&self, path, key, origin, planned_at) -> Result<OpenOutcome<Self::Store>, AppError>`: storage's `migrate_book` with a fixed clock at `planned_at`. `StorageError::MigrationFailed` becomes `Failed`.
  - `pub fn backup_file_name(path: &Path, at: Timestamp) -> String` (in `ocash_app::files`): the DOM-BOOK rule 18 name for reason `migration`. Storage's backup writer uses the same function.
  - `BookSession::set_read_only(&self, on: bool)`. While it's on, `command`/`audit` return `AppError::BookBusy` (code `app.book_busy`).
  - `BookSession::record_audit(&self, origin, command: &str, summary: Summary) -> Result<(), AppError>`
  - New summary keys:
    - `history.protect_book` ("Book protected");
    - `history.change_passphrase` ("Passphrase changed");
    - `history.show_recovery_key` ("Recovery key shown");
    - `history.remove_protection` ("Protection removed");
    - `history.set_up_accounts` and `history.set_up_categories` (Task 2).
  - Errors:
    - `app.not_enough_space`, with param `size`: the missing amount as a byte count. The UI formats it.
    - `app.wrong_key`, `app.book_busy`, `app.rewrite_not_cancellable`.
    - `app.already_protected` / `app.not_protected`, for Protect on an encrypted book or Change/Remove on a plain one.
- The procedure (FEAT-BOOK-ENCRYPTION 7.1), in order:
  1. Check the key.
  2. Mark the job and set read-only.
  3. Check space: `free_space(folder) >= size + size/10`, else `app.not_enough_space`.
  4. `export_to`.
  5. Enter the replace step: take the entry under the `open` map lock, wait (no lock held, poll every 5 ms) until the session's `Arc` strong count is 1, then `replace` and insert a new `BookSession` with the same generation.
  6. Record the audit entry on the new session.
  7. Delete the selected backups (Protect).
  8. Clear read-only and the job.

  On any error: clear read-only and the job, and keep the original session.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn feat_book_encryption_ac1_protect_records_audit_and_returns_recovery_key() {}
#[test]
fn feat_book_encryption_ac2_protect_deletes_selected_backups_only_when_asked() {}
#[test]
fn feat_book_encryption_ac4_not_enough_space_stops_before_writing() {
    // fake free_space = size + size/10 - 1 → Err(app.not_enough_space), no temp file, no audit
}
#[test]
fn feat_book_encryption_ac7_wrong_current_passphrase_changes_nothing() {}
#[test]
fn feat_book_encryption_ac7_change_records_audit_and_new_keys_work() {}
#[test]
fn feat_book_encryption_ac8_recovery_key_counts_as_current_passphrase() {}
#[test]
fn feat_book_encryption_ac11_show_recovery_key_matches_last_change_and_audits() {}
#[test]
fn feat_book_encryption_ac11_recovery_key_as_passphrase_is_refused() {}
#[test]
fn feat_book_encryption_ac12_remove_records_audit() {}
#[test]
fn feat_book_encryption_ac14_book_is_read_only_while_rewriting_and_cancel_leaves_nothing() {
    // fake export blocks on a channel; meanwhile: a command → app.book_busy, a query works,
    // rewrite_progress = Some(Writing); cancel → rewrite returns storage.rewrite_cancelled,
    // no temp, file bytes unchanged, commands work again
}
#[test]
fn rewrite_keeps_other_handles_working_across_the_swap() {
    // two handles; thread A loops queries on handle 2 during the rewrite on handle 1;
    // no call fails; afterwards handle 2 sees the audit entry
}
#[test]
fn cancel_after_replacing_started_is_refused() {}
#[test]
fn migrate_opens_and_failed_migration_reports_backup() {} // fake BookFiles
#[test]
fn backup_file_name_matches_dom_book_rule_18() {
    // "My finances.ocash" at 2026-12-05T14:30:00Z → "My finances.backup-20261205-143000-migration.ocash"
}
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-app --test library_rewrite && cargo test -p ocash-app library::`
Expected: compile errors.

- [ ] **Step 3: Implement** in `library.rs` and `rewrite.rs`, as the interfaces say.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-ENCRYPTION, FEAT-BOOK-CREATE: library rewrite, key checks, audit entries and migration (AC1, AC2, AC4, AC7, AC8, AC11, AC12, AC14)`

---

### Task 5: API contract for M6a

**Files:**
- Create: `crates/ocash-api/src/dto/{setup.rs,protection.rs}`
- Modify: `crates/ocash-api/src/{operations.rs,dispatch.rs,wire.rs,dto/lifecycle.rs,dto/mod.rs,message_keys.rs,typescript.rs}`, the gen binary, `justfile` (`gen`/`gen-check` cover the new files), `ui/src/api/generated/*` (regenerated)
- Test: `crates/ocash-api/tests/{setup_ops.rs,library_ops.rs,contract.rs}`

**Interfaces:**
- Consumes: Tasks 1–4.
- Produces:
  - `Scope::Library`, with `pub fn call_library<F: BookFiles>(library: &Library<F>, h: &BookHandle, origin: Origin, name: &str, request: Value) -> Result<Value, ApiError>`.
  - `Scope::Lifecycle`: listed only. Each transport implements these operations.
  - `Operation` gains:
    - `secret: bool`: the request carries a passphrase or key, so the server applies the plain-HTTP refusal, the limiter and the gate;
    - `web: bool`: offered in web mode. It is false for `protect_book` and `remove_protection`.
  - `wire::RecoveryKeyText`: `Serialize` + `TS` (`string`), built only by `RecoveryKeyText::from_raw(&RawKey)` via `recovery_key::encode`. Its `Zeroizing<String>` is wiped on drop, and its `Debug` prints `[redacted]`.
  - The operations to add to the table:

    ```text
    book {
        set_up_accounts: SetUpAccountsRequest => CommittedDto<Vec<AccountDto>>;
        set_up_categories: SetUpCategoriesRequest => CommittedDto<Vec<AccountDto>>;
    }
    any {
        starter_template: StarterTemplateRequest => StarterTemplateDto;
    }
    library {
        protect_book [secret, desktop-only]: ProtectBookRequest => RewriteDoneDto;
        change_passphrase [secret]: ChangePassphraseRequest => RewriteDoneDto;
        remove_protection [secret, desktop-only]: RemoveProtectionRequest => RewriteDoneDto;
        verify_key [secret]: VerifyKeyRequest => EmptyResponse;
        show_recovery_key [secret]: ShowRecoveryKeyRequest => RecoveryKeyDto;
        rewrite_progress: EmptyRequest => RewriteProgressDto;
        cancel_rewrite: EmptyRequest => EmptyResponse;
        unprotected_backups: EmptyRequest => BackupCountDto;
    }
    lifecycle {
        create_book [secret]: CreateBookRequest => CreateBookDto;
        migrate_book: EmptyRequest => MigrateResultDto;
        cancel_migration: EmptyRequest => EmptyResponse;
    }
    desktop {
        // added by Tasks 7 and 8; their DTOs live in dto/lifecycle.rs and dto/protection.rs
        preview_book_file, request_open, window_start, create_defaults, choose_folder,
        choose_book_file, book_files_exist, remember_device, device_status, copy_secret,
        save_recovery_key, print_window, show_in_folder
    }
    ```
  - DTOs (requests use `deny_unknown_fields`; enums are tagged `kind`):
    - `SetUpAccountsRequest { rows: Vec<SetUpAccountRowDto { name, class: AccountClassDto, kind: AccountKindDto, currency: String, starting_balance: Option<DecimalText> }>, as_of: DateText, labels: StartingBalanceLabelsDto { account_name, description } }`
    - `SetUpCategoriesRequest { template: TemplateKeyDto, categories: Vec<TemplateCategoryDto { slug, name }> }`; `TemplateKeyDto = everyday | minimal` (snake_case)
    - `StarterTemplateRequest { template }` → `StarterTemplateDto { nodes: Vec<TemplateNodeDto { slug, parent: Option<String>, class: AccountClassDto }> }`
    - `ProtectBookRequest { passphrase: SecretText, delete_backups: bool }`, `ChangePassphraseRequest { current: KeyInput, passphrase: SecretText }`, `RemoveProtectionRequest { current: KeyInput }`, `VerifyKeyRequest { current: KeyInput }`, `ShowRecoveryKeyRequest { passphrase: SecretText }`
    - `RewriteDoneDto { recovery_key: Option<RecoveryKeyText> }`, `RecoveryKeyDto { recovery_key: RecoveryKeyText }`, `RewriteProgressDto { phase: Option<RewritePhaseDto> }`, `BackupCountDto { count: u32 }`
    - `CreateBookRequest { folder: Option<String>, name: String, default_currency: String, protection: ProtectionDto, remember: bool }`, with `ProtectionDto = none | passphrase { passphrase: SecretText }`
    - `CreateBookDto { book: BookInfoDto, file_name: String, recovery_key: Option<RecoveryKeyText> }`
    - `MigrateResultDto = opened { book: BookInfoDto } | failed { backup: String }`
    - `OpenResultDto::NeedsMigration` and `UnlockResultDto::NeedsMigration` gain `backup_file_name: String`.
  - `just gen`:
    - also writes `ui/src/api/generated/currencies.json`: `[{ "code": "AED", "minor_unit": 2 }, …]` from `ISO_CURRENCIES`;
    - adds `"templates": ["template.category.<slug>", …]` to `message-keys.json`;
    - adds the new `history.*` and error codes, so the scan finds them.

- [ ] **Step 1: Write the failing tests**
  - `setup_ops.rs`:
    - `feat_book_create_ac6_set_up_accounts_over_the_contract`: JSON in, 2 accounts and a balance of `"1250.00"` out.
    - `set_up_accounts_row_error_has_row_param`: a duplicate gives `code = account.duplicate_name`, `params.row = "1"`.
  - `library_ops.rs`:
    - `change_passphrase_response_carries_a_56_char_grouped_key`: matches `^([0-9A-HJKMNP-TV-Z]{4}-){13}[0-9A-HJKMNP-TV-Z]{4}$`.
    - `recovery_key_text_debug_is_redacted`.
    - `rewrite_progress_is_null_when_idle`.
  - `contract.rs`:
    - `secret_flags`: exactly `create_book, protect_book, change_passphrase, remove_protection, verify_key, show_recovery_key, estimate_passphrase, unlock, open_book` are `secret`.
    - `web_flags`: `protect_book` and `remove_protection` are not `web`.
    - `currencies_json_lists_every_iso_currency`.
    - `templates_keys_cover_every_slug`.
    - The existing gen-check test stays green after `just gen`.

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-api`
Expected: compile errors.

- [ ] **Step 3: Implement**
  - Extend the `operations!` macro with `library { … }` and `lifecycle { … }` blocks and the per-operation flags.
  - Put the handlers in `dispatch.rs`.
  - Run `just gen` and commit the generated files.

- [ ] **Step 4: Run them, expecting a pass**

Run: `cargo test -p ocash-api && just gen-check`
Expected: PASS.

- [ ] **Step 5: Commit**: `ADR 0003, FEAT-BOOK-CREATE, FEAT-BOOK-ENCRYPTION: M6a operations, recovery-key wire type, currencies and template keys`

---

### Task 6: Server: web creation, library operations, pending migrations

**Files:**
- Create: `apps/server/src/lifecycle.rs`
- Modify: `apps/server/src/{api.rs,web_ops.rs,sessions.rs}`
- Test: `apps/server/tests/{create_book.rs,protection.rs,migration.rs}`

**Interfaces:**
- Consumes: `call_library`, `Operation::{secret, web}`, `Library::{create, migrate}`.
- Produces:
  - Every `secret` operation goes through the plain-HTTP refusal, the derivation gate (503 when full) and the limiter (429 with `Retry-After`), in the same order as `unlock`.
    - A failure counts when the result is `app.wrong_key`, or `wrong_key` for unlock. A `create_book` always counts as an attempt.
  - Operations that aren't `web` give 404 `api.unknown_operation`.
  - `create_book`:
    - `folder` must be `None`, else `api.bad_request`;
    - `protection: none` gives 422 `book.protection_required`;
    - creates in `books_folder`, then creates a session with the `Set-Cookie` of `unlock`, then returns `CreateBookDto`.
  - `Sessions::create_pending(path: PathBuf, key: BookKey, planned_at: Timestamp, now) -> SessionId`. A pending session resolves only for `migrate_book`, `cancel_migration` and `lock`. Every other operation gets 401 `session.migration_pending`.
  - `unlock` returning `NeedsMigration` creates a pending session, sets the cookie, and returns the outcome with `backup_file_name` (a file name only, so it's relative to the books folder).
  - `migrate_book`:
    - turns the pending session into a normal one on `opened`;
    - on `failed`, ends the session and returns the backup file name.
  - `change_passphrase` success calls `Sessions::end_others_for(path, keep: &SessionId, LockedElsewhere, now)`.

- [ ] **Step 1: Write the failing tests**
  - `create_book.rs`:
    - `feat_book_create_ac5_web_refuses_unprotected_and_folder`;
    - `feat_book_create_ac4_web_create_sets_session_and_returns_recovery_key`;
    - `create_book_counts_as_an_unlock_attempt`: the 6th from one address gets 429;
    - `create_book_over_plain_http_from_remote_is_refused`.
  - `protection.rs`:
    - `feat_book_encryption_ac10_change_ends_other_sessions_and_keeps_current`: session B's next call gets 401 `session.locked_elsewhere`, and A's `book_overview` gets 200;
    - `feat_book_encryption_ac13_protect_and_remove_are_404_in_web_mode`;
    - `verify_key_wrong_counts_toward_rate_limit`.
  - `migration.rs`:
    - `pending_session_only_allows_migrate_cancel_lock`;
    - `migrate_book_without_pending_session_is_session_missing`;
    - `cancel_migration_ends_pending_session`.

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-server --test create_book --test protection --test migration`
Expected: compile errors or 404s.

- [ ] **Step 3: Implement** in `lifecycle.rs` and the routing in `api.rs`.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-CREATE, FEAT-BOOK-ENCRYPTION, NFR-SECURITY: web book creation, library operations, pending migrations and session ends (AC4, AC5, AC10, AC13 server)`

---

### Task 7: Desktop: book lifecycle and windows

**Files:**
- Create: `apps/desktop/src/{dialogs.rs,os_open.rs}`
- Modify: `apps/desktop/src/{windows.rs,ipc.rs,lib.rs}`, `apps/desktop/Cargo.toml`, `apps/desktop/tauri.conf.json`, `apps/desktop/capabilities/default.json`
- Test: `apps/desktop/tests/{lifecycle.rs,os_open.rs,config.rs}`

**Interfaces:**
- Consumes: `Library::{create, migrate}`, `call_library`.
- Produces, the desktop operations:
  - `create_defaults: EmptyRequest => CreateDefaultsDto { folder: String }`: Tauri `document_dir()`.
  - `preview_book_file: PreviewBookFileRequest { folder, name } => PreviewBookFileDto { file_name }`.
  - `choose_folder: ChooseFolderRequest { current: String } => ChosenPathDto { path: Option<String> }`, via `tauri-plugin-dialog`, blocking.
  - `choose_book_file: EmptyRequest => ChosenPathDto`: filter `*.ocash`, plus "All files".
  - `book_files_exist: PathsRequest { paths: Vec<String> } => ExistsDto { exists: Vec<bool> }`.
  - `request_open: PathRequest { path } => RequestOpenDto`, with `kind = here | focused | new_window`:
    - `focused`: the path is open in another window, which is focused (DOM-BOOK rule 13);
    - `new_window`: this window has a book, so a window `book-<n>` is built with `pending_path` set;
    - `here`: the UI goes on with `open_book`.
  - `window_start: EmptyRequest => WindowStartDto { pending_path: Option<String> }`: taken once per window.
  - `create_book` (Lifecycle):
    - `folder` is required;
    - stores the handle for the window;
    - `remember` stores the key in the keychain (the existing `remember`).
  - `migrate_book` / `cancel_migration`: use `PendingMigration` per window label, set when `open_book` returns `NeedsMigration` (decision 9).
  - `Scope::Library` routing in `ipc::dispatch`: the window's handle, then `call_library`.
  - `os_open::paths_from_args(args: &[String]) -> Vec<PathBuf>`: the `.ocash` paths among the arguments.
  - `os_open::open_from_os(app, path)`:
    - if a window has the path, focus it;
    - else, if a window shows the start screen (no handle), give it a pending path and emit `ocash://open-pending`;
    - else build a new window with the pending path.
  - `single-instance` forwards later launches' arguments to `open_from_os`, and `RunEvent::Opened { urls }` (macOS) does too.
  - `pub fn exit_when_last_window_closes(os: &str) -> bool`: false only for `"macos"`. On macOS, `RunEvent::ExitRequested` is prevented, and `RunEvent::Reopen` builds a start window.
  - `tauri.conf.json`: `bundle.fileAssociations: [{ "ext": ["ocash"], "name": "ocash book", "role": "Editor" }]`.
  - Capability: `"windows": ["main", "book-*"]` and no new permission. The drag-drop event is already covered by `core:event:allow-listen`. The pinned capability test is updated with this one change.

- [ ] **Step 1: Write the failing tests** (mock runtime, as the existing desktop tests do)
  - `ux_app_shell_ac23_request_open_from_open_window_makes_new_window`;
  - `ux_app_shell_ac23_request_open_of_open_book_focuses_its_window`;
  - `feat_book_create_ac13_paths_from_args_takes_ocash_files_only`;
  - `feat_book_create_ac13_os_open_of_open_book_focuses_it`;
  - `feat_book_create_ac20_last_window_close_quits_except_on_macos`;
  - `feat_book_create_ac3_preview_does_not_create_files`;
  - `create_book_registers_window_handle_and_remembers_when_asked`;
  - `window_start_returns_pending_path_once`;
  - `pending_migration_is_per_window_and_cancel_drops_it`;
  - `config_registers_ocash_file_association`;
  - `capability_windows_are_main_and_book_windows`.

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-desktop`
Expected: compile errors.

- [ ] **Step 3: Implement.**
  - Window labels are `book-<counter>`. A new window uses the same `WebviewWindowBuilder` settings as `main`, including `on_navigation`.
  - The dialog calls run in the async command's worker thread (`blocking_*` variants).

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-CREATE, UX-APP-SHELL: desktop creation, windows per book, file association and quit rules (AC3, AC13, AC20; UX-APP-SHELL AC23)`

---

### Task 8: Desktop: protection support

**Files:**
- Create: `apps/desktop/src/clipboard.rs`
- Modify: `apps/desktop/src/{windows.rs,ipc.rs,dialogs.rs,keychain.rs}`
- Test: `apps/desktop/tests/{protection.rs,clipboard.rs}`

**Interfaces:**
- Consumes: `call_library`, `Library::raw_key_of`, the existing `remember`/`forget`.
- Produces:
  - After `change_passphrase` succeeds, if the book was remembered, the keychain entry is replaced with the new raw key. After `remove_protection` succeeds, the entry is removed.
  - `remember_device: RememberDeviceRequest { on: bool } => EmptyResponse`:
    - on: `remember(handle)`;
    - off: `forget`;
    - it fails with `keychain.unavailable` when there is no keychain;
    - no history entry.
  - `device_status: EmptyRequest => DeviceStatusDto { remembered: bool, keychain_available: bool }`.
  - `copy_secret: CopySecretRequest { text: SecretText } => EmptyResponse`:
    - writes the clipboard and stores the SHA-256 of the text;
    - after 60 s, it reads the clipboard and clears it only if the hash still matches (NFR-SECURITY 2.4).
    - The 60 s and the clipboard sit behind a trait `Clipboard { read, write, clear }` with a test fake. The timer takes an injected `Sleeper`.
  - `save_recovery_key: SaveRecoveryKeyRequest { default_name: String, contents: SecretText } => SavedDto { saved: bool }`: native save dialog, then a write with `0600` on Unix.
  - `print_window: EmptyRequest => EmptyResponse`: `WebviewWindow::print()`.
  - `show_in_folder: PathRequest => EmptyResponse`: `tauri-plugin-opener`'s `reveal_item_in_dir`.

- [ ] **Step 1: Write the failing tests**
  - `feat_book_encryption_ac9_change_passphrase_replaces_keychain_key`, which also covers `nfr_security_ac21_old_key_gone_after_change` (decision 16);
  - `feat_book_encryption_ac12_remove_protection_removes_keychain_entry`;
  - `feat_book_encryption_ac15_remember_on_and_off_without_history`;
  - `nfr_security_ac6_clipboard_cleared_after_60s_if_unchanged`;
  - `nfr_security_ac6_clipboard_left_alone_if_user_copied_else`;
  - `save_recovery_key_writes_0600` (`#[cfg(unix)]`, with the dialog behind a trait whose fake returns a temp path).

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-desktop --test protection --test clipboard`
Expected: compile errors.

- [ ] **Step 3: Implement**, as the interfaces say.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-ENCRYPTION, NFR-SECURITY: desktop keychain follow-ups, remember switch, clipboard clearing, save and print (AC9, AC12, AC15; SEC AC6, AC21)`

---

### Task 9: UI: platform, shell states, open flow, recent books, tab sync

**Files:**
- Create: `ui/src/stores/recent.ts`, `ui/src/shell/tabs.ts`, `ui/src/features/book/open.ts`
- Modify:
  - `ui/src/platform/{platform,desktop,web,fake}.ts`, `ui/src/main.ts`;
  - `ui/src/stores/{shell,book-storage}.ts`;
  - `ui/src/shell/{router.ts,AppShell.vue,idle.ts}`;
  - `ui/src/commands/global.ts`;
  - the catalogs.
- Test: `ui/src/stores/recent.test.ts`, `ui/src/shell/tabs.test.ts`, `ui/src/features/book/open.test.ts`, `ui/src/stores/shell.test.ts`

**Interfaces:**
- Produces:
  - `Platform` gains:

    ```ts
    chooseFolder(current: string): Promise<string | null>
    chooseBookFile(): Promise<string | null>
    onFileDrop(handler: (paths: string[]) => void): () => void   // web: no-op
    copySecret(text: string): Promise<'clears' | 'manual'>         // desktop 'clears', web 'manual'
    saveTextFile(defaultName: string, contents: string): Promise<boolean> // web: Blob download → true
    print(): void
    showInFolder(path: string): void                               // web: no-op
    ```

    The desktop implementation calls the desktop operations through the `OcashClient`, and `createDesktopPlatform(client)` receives it.
  - `type BookTarget = { mode: 'desktop'; path: string; name: string | null } | { mode: 'web'; file: string }`
  - `ShellState` becomes:

    ```ts
    | { kind: 'start'; message?: 'not_a_book' }
    | { kind: 'unlock'; target: BookTarget | null; next: string | null; reason: string | null; remembered: boolean }
    | { kind: 'migration'; target: BookTarget; backupFileName: string }
    | { kind: 'open'; book: BookInfoDto; recoveryUnlock?: boolean; failedAttempts?: FailedAttemptsDto | null }
    | { kind: 'fatal'; error: OcashError }
    ```

  - `shell.sessionLost`:
    - with `session.unknown` and a stored web file, it gives `unlock` with `reason = 'session.unknown'`;
    - `session.missing` gives `start`;
    - other session codes keep the current target.
  - `shell.idleLocked(reason: 'idle' | 'drafts_discarded', target)` replaces M5's start-screen version.
  - `useRecentBooks()` (Pinia, `localStorage['ocash.recent.v1']`), holding `[{ path, name }]`, newest first, at most 10:
    - `touch(path, name)`;
    - `remove(path)`;
    - `nameOf(path): string | null`.
    - No key material is ever stored.
  - `openBookAt(path: string, deps)` in `features/book/open.ts`:
    1. `request_open`. If it's `focused` or `new_window`, nothing more happens here.
    2. Otherwise `open_book { path, key: null, remember: false }`:
       - `opened` → `recent.touch`, `shell.opened`, then route to `lastRoute ?? '/overview'`;
       - `needs_key` → unlock (with `remembered` when the keychain was tried, and reason `remembered_failed` when `remembered_key_failed`);
       - `needs_migration` → migration;
       - other outcomes → return an `OpenProblem` for the caller to show inline.
  - `BookDeviceState.lastRoute?: string`. It's written on every open-state navigation and read after unlock or open (UX-APP-SHELL 4.4).
  - `installTabSync(channelFactory = (n) => new BroadcastChannel(n))`, on channel `ocash.session`, with messages `{ type: 'locked', reason } | { type: 'unlocked' }`:
    - a received `locked` calls `shell.sessionLost(new OcashError(reason))`;
    - `unlocked` calls `shell.boot()`;
    - it's a no-op without `BroadcastChannel`.
  - Commands:
    - rename `book.close` (Mod+W) to `window.close`;
    - add `book.close` ("Close book", desktop, shows start in the same window), `book.open` (`Mod+O`, desktop) and `book.create`;
    - `book.lockEverywhere` (web, open book) calls `lock_everywhere`, then broadcasts `locked` with reason `session.locked_elsewhere`.
  - Desktop boot calls `window_start`. A pending path runs `openBookAt`. The desktop also listens for `ocash://open-pending` for OS opens into a start window.

- [ ] **Step 1: Write the failing tests**

```ts
test('FEAT-BOOK-CREATE-AC12: eleven books keep the ten newest, newest first; remove leaves others', ...)
test('UX-APP-SHELL-AC23: request_open new_window leaves this window on start', ...)
test('UX-APP-SHELL-AC2: in_use, wrong_key, not_found, not_an_ocash_book, too_new, damaged come back as inline problems', ...)
test('FEAT-UNLOCK-AC13: a locked broadcast moves this tab to unlock; unlocked brings it back', ...) // fake channel
test('FEAT-UNLOCK-AC14: session.unknown with a remembered web file shows unlock with the restart reason', ...)
test('UX-APP-SHELL 4.4: opening goes to the stored last route of that book', ...)
test('FEAT-UNLOCK-AC8: remembered_key_failed leads to unlock with the saved-passphrase reason', ...)
test('NFR-SECURITY-AC20: recent books store holds only paths and names', ...)
test('FEAT-BOOK-CREATE-AC20: Close book calls close_book and shows the start screen in the same window', ...)
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `pnpm -C ui exec vitest run src/stores src/shell/tabs.test.ts src/features/book/open.test.ts`
Expected: FAIL, because the modules are missing.

- [ ] **Step 3: Implement**, as the interfaces say. Update the M5 tests that used `idleLocked()` and `book.close`.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `UX-APP-SHELL, FEAT-BOOK-CREATE, FEAT-UNLOCK: platform additions, unlock and migration states, open flow, recent books and tab sync (AC2, AC23; AC12; AC8, AC13, AC14)`

---

### Task 10: UI: passphrase fields and the recovery-key components

**Files:**
- Create: `ui/src/features/protection/{OPassphraseFields.vue,RecoveryKeyStep.vue,RecoveryKeyPrintout.vue,RecoveryKeyField.vue,recovery-key.ts}`
- Test: `ui/src/features/protection/{recovery-key.test.ts,OPassphraseFields.test.ts,RecoveryKeyStep.test.ts,RecoveryKeyField.test.ts}`

**Interfaces:**
- Produces:
  - `OPassphraseFields` (`v-model:valid`, exposes `value(): string` and `clear()`). Props: `bookName: string`, `fileName: string`.
    - It calls `estimate_passphrase` debounced 150 ms.
    - The label comes from `strength.<score>` ("Too weak" … "Very strong"), with a bar that has text beside it.
    - The weak warning plus the acknowledgment checkbox appear when `weak`.
    - Errors appear on blur or submit (`showErrors()` exposed).
    - Valid means non-empty, equal, and acknowledged if weak.
    - The passphrase stays only in the inputs.
  - `formatRecoveryKeyInput(raw: string, caret: number): { text: string; caret: number }`:
    - upper-cases;
    - maps `I`/`L`→`1` and `O`→`0`;
    - drops spaces and hyphens;
    - regroups in fours with `-`;
    - maps the caret to the same logical character.
  - `checkRecoveryKey(text: string): { complete: boolean; typoGroup: number | null }`:
    - the checksum is the first 20 bits of SHA-256 over the 32-byte key, via `crypto.subtle.digest`;
    - it mirrors the core's codec, and a test pins one vector generated by the Rust codec.
  - `RecoveryKeyField`:
    - monospace, `autocomplete="off"`;
    - emits `update:valid`;
    - shows "This recovery key has a typo. Check each group." with the group when it's known.
  - `RecoveryKeyStep` (props: `recoveryKey: string`, `bookName: string`; emits `done`, `skipped`):
    - the title, text and key in two lines of 7 groups;
    - SR reading via an `aria-label` that spells each group;
    - Copy (`platform.copySecret` → toast "Copied. ocash clears the clipboard in 60 seconds." or "Remember to clear your clipboard.");
    - Print… (`platform.print()`);
    - Save as file… (`platform.saveTextFile('ocash recovery key - <book>.txt', printoutText)`);
    - the checkbox plus Continue;
    - Skip for now → the warning, then Skip anyway / Back.
  - `RecoveryKeyPrintout` is a `.print-only` block holding ocash, the book name, today's date (`ODate`), the key and three instructions. Its text is also used for the file.

- [ ] **Step 1: Write the failing tests**

```ts
test.each([
  ['7q2mk9xd', 8, '7Q2M-K9XD', 9],
  [' 7Q2M K9XD\n', 11, '7Q2M-K9XD', 9],
  ['7Q2M-K9XDO', 10, '7Q2M-K9XD-0', 11],
  ['7Q2M-9XD', 5, '7Q2M-9XD', 5],          // caret after deleting in the middle stays put
  ['7q2l', 4, '7Q21', 4],
])('formatRecoveryKeyInput %s', ...)
test('NFR-SECURITY-AC5: one changed character gives the typo message before any request', ...)
test('FEAT-UNLOCK-AC6: a recovery key with one wrong character keeps valid false', ...)
test('FEAT-BOOK-ENCRYPTION-AC17: weak passphrase keeps valid false until acknowledged', ...)
test('FEAT-BOOK-ENCRYPTION-AC17: mismatch error appears only after leaving the repeat field', ...)
test('NFR-SECURITY-AC2: Password1234! for book Haushalt shows the warning and a translated suggestion', ...) // mock estimate
test('NFR-SECURITY-AC3: a one-character passphrase is valid once acknowledged; empty is not', ...)
test('NFR-SECURITY-AC4: the strength label is text next to the bar', ...)
test('FEAT-BOOK-ENCRYPTION-AC5: Continue disabled until the checkbox; Skip shows Skip anyway and Back', ...)
test('FEAT-BOOK-ENCRYPTION-AC6: the printout holds book name, date, key and instructions only', ...)
test('NFR-SECURITY-AC20: no passphrase in pinia, query cache or storage after typing', ...)
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `pnpm -C ui exec vitest run src/features/protection`
Expected: FAIL, because the modules are missing.

- [ ] **Step 3: Implement**, as the interfaces say. Add the catalog keys (en/de, with notes).

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-ENCRYPTION, NFR-SECURITY: passphrase fields and recovery-key step, field and printout (AC5, AC6, AC17; SEC AC2-AC5 UI, AC20)`

---

### Task 11: UI: the unlock screen

**Files:**
- Create: `ui/src/features/unlock/{UnlockScreen.vue,status.ts,countdown.ts}`
- Modify: `ui/src/shell/{router.ts,Banners.vue}`; delete `ui/src/shell/UnlockPlaceholder.vue`
- Test: `ui/src/features/unlock/{status.test.ts,countdown.test.ts,UnlockScreen.test.ts}`, plus integration cases in `ui/src/shell/session.test.ts` (`mountShell`)

**Interfaces:**
- Consumes: `BookTarget`, `RecoveryKeyField`, `useRecentBooks`, `installTabSync`'s `broadcast`.
- Produces:
  - `statusMessage(reason: string | null, ctx: { idleMinutes: number; maxHours: number }): string | null`. It maps:
    - `drafts_discarded` → message 1;
    - `idle` / `session.idle` → 2;
    - `session.unknown` → 4;
    - `session.max_age` → 5;
    - `session.locked_elsewhere` → 6;
    - `remembered_failed` → 7.
    - Others give `null`. The priority order follows FEAT-UNLOCK 2.3.
  - `useCountdown(seconds: Ref<number | null>)`: a ticking string via `formatDuration`. It's enabled again at 0.
  - The screen:
    - the heading is "Unlock {book}": the desktop name from recent books, else the file name; web is always the file name;
    - the passphrase field is focused and uses `current-password`, with a show/hide toggle and the Caps Lock hint (`getModifierState('CapsLock')` on keydown/keyup);
    - Remember on this device (desktop; disabled with the NFR-SECURITY 8.3 text when `keychain_available` is false);
    - Unlock (pending; the field is read-only while pending; a second Enter sends nothing);
    - the recovery-key toggle;
    - Open another book… / Choose another book;
    - `remembered` shows a one-click Unlock (`open_book { key: null }`) plus "Use passphrase instead".
  - Outcomes:
    - success → `shell.opened` (with `recoveryUnlock`/`failedAttempts`), `broadcast({type:'unlocked'})`, `sessionStorage` web file, then route to `next ?? lastRoute ?? '/overview'`;
    - wrong key → the error is announced politely, and the field is cleared and focused;
    - 429 → `Retry-After` drives the countdown and disables Unlock;
    - `unlock_allowed === false` → the plain-HTTP explanation replaces the form;
    - `needs_migration` → the migration state;
    - other outcomes → inline (UX-APP-SHELL 1.1).
  - Banners:
    - the recovery-unlock banner (info, dismissible, action "Change passphrase…" runs `book.changePassphrase`);
    - the failed-attempts banner (warning, dismissible), with time via `formatDateTime` and the address.

- [ ] **Step 1: Write the failing tests**

```ts
test('FEAT-UNLOCK-AC1: desktop heading uses the recent-list name; Enter with the right passphrase opens the last view', ...)
test('FEAT-UNLOCK-AC2: web heading is the file name', ...)
test('FEAT-UNLOCK-AC3: wrong passphrase announces the error, empties and focuses the field, loads no book data', ...)
test('FEAT-UNLOCK-AC4: Caps Lock hint appears and disappears with getModifierState', ...)
test('FEAT-UNLOCK-AC5: pasted lower-case key without hyphens unlocks; the banner offers Change passphrase', ...)
test('FEAT-UNLOCK-AC7: remembered book after lock shows one-click Unlock', ...)
test('FEAT-UNLOCK-AC9: Mod+Shift+L with a draft and Discard shows unlock for the same book, no history call', ...)
test('FEAT-UNLOCK-AC10: idle lock with discarded draft shows message 1; without drafts "Locked after 15 minutes without activity."', ...)
test('FEAT-UNLOCK-AC11: unprotected desktop book: Lock book absent from palette and menu, Mod+Shift+L does nothing', ...)
test('FEAT-UNLOCK-AC12: deep link /accounts/<id> without session opens that register after unlock', ...)
test('FEAT-UNLOCK-AC14: server restart reason message', ...)
test('FEAT-UNLOCK-AC15: 429 with Retry-After 1 shows the countdown and disables Unlock until it ends', ...) // fake timers
test('FEAT-UNLOCK-AC16: failed attempts banner reports 3 attempts, time and 192.168.1.40; none after a clean unlock', ...)
test('FEAT-UNLOCK-AC17: session.locked_elsewhere shows "Locked on another device or tab."', ...)
test('FEAT-UNLOCK-AC18: needs_migration after unlock shows the migration screen', ...)
test('FEAT-UNLOCK-AC19: keyboard only, visible labels, no forbidden term', ...)
test('UX-APP-SHELL-AC7: locked session deep link continues to the view after unlock', ...)
test('UX-APP-SHELL-AC24: idle lock with a draft discards it and the unlock screen says so', ...)
test('NFR-SECURITY-AC20: after unlock no secret in pinia, query cache, URL or storage, field empty', ...)
test('FEAT-UNLOCK 8.3: a second Enter while pending sends one unlock', ...)
test('FEAT-UNLOCK 6.3: unlock_allowed false shows the plain-HTTP explanation instead of the form', ...)
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `pnpm -C ui exec vitest run src/features/unlock src/shell/session.test.ts`
Expected: FAIL.

- [ ] **Step 3: Implement**, as the interfaces say. The router's `/unlock` points at `UnlockScreen`.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-UNLOCK, UX-APP-SHELL, NFR-SECURITY: unlock screen, status messages, rate-limit countdown and unlock banners (AC1-AC5, AC7, AC9-AC12, AC14-AC19; UX AC7, AC24; SEC AC20)`

---

### Task 12: UI: setup flow, steps 1 and 2

**Files:**
- Create: `ui/src/features/book/create/{SetupFlow.vue,StepBook.vue,StepProtection.vue,setup.ts,currencies.ts}`, `ui/src/i18n/region-currency.ts`
- Modify: `ui/src/shell/router.ts` (`/start/create`, start state)
- Test: `ui/src/features/book/create/{setup.test.ts,SetupFlow.test.ts}`, `ui/src/i18n/region-currency.test.ts`

**Interfaces:**
- Consumes: `OPassphraseFields`, `RecoveryKeyStep`, `create_book`, `preview_book_file`, `create_defaults`, `Platform.chooseFolder`.
- Produces:
  - `setup.ts` holds the pure step machine: `type Step = 'book' | 'protection' | 'recovery' | 'accounts' | 'categories'`, with `next(step, ctx)`, `canGoBack(step, ctx)` (decision 12) and `stepNumber(step)` (recovery has no number; it shows "Step 2 of 4").
  - `defaultCurrency(formatsLocale: string): string`: the region via `new Intl.Locale(l).maximize().region`, then `REGION_CURRENCY`, falling back to `'EUR'`.
  - `REGION_CURRENCY: Readonly<Record<string, string>>`: CLDR's current tender per region. The test checks every value against `generated/currencies.json`.
  - `currencyOptions(language)`: the codes from `currencies.json` with `Intl.DisplayNames(language, { type: 'currency' })`, sorted by name with `Intl.Collator`.
  - The flow is a full-window view at `/start/create` (start state), in a centred `--o-measure` column.
    - The step indicator is "Step {n} of 4: {step}" plus a thin progress bar.
    - Enter continues. Esc and Cancel leave without creating while on steps 1–2.
  - Step 1:
    - Name: default "My finances" from the catalog, 1–200 chars.
    - Main currency: an `OCombobox` with a hint.
    - Desktop only: Location with Change…, and "Saved as {file}" from `preview_book_file`.
    - The inline folder error comes from `storage.folder_not_writable`.
  - Step 2:
    - an `ORadioGroup`, where "Don't protect" is desktop only;
    - `OPassphraseFields`;
    - Remember on this device (desktop, off);
    - Create book (pending, single submit), which calls `create_book`, then clears the fields, then `recent.touch` (desktop), `shell.opened`, and the recovery step when a key came back.

- [ ] **Step 1: Write the failing tests**

```ts
test('FEAT-BOOK-CREATE-AC1: de-DE desktop: German default name, EUR, Documents folder and file preview', ...)
test('FEAT-BOOK-CREATE-AC3: Cancel in step 2 before creating calls no create_book', ...)
test('FEAT-BOOK-CREATE-AC4: protected creation shows the recovery-key step; unprotected goes to step 3', ...)
test('FEAT-BOOK-CREATE-AC5: web: no Don\'t protect, no Remember, no Location', ...)
test('FEAT-BOOK-CREATE 2.3: folder error from create_book shows inline and stays on the step', ...)
test('FEAT-BOOK-CREATE 2.3: a second Enter on Create book sends one request', ...)
test('defaultCurrency: de-DE EUR, en-US USD, en-GB GBP, xx fallback EUR', ...)
test('REGION_CURRENCY values are all ISO currencies of the core', ...)
test('NFR-SECURITY-AC20: passphrase fields are empty after create_book', ...)
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `pnpm -C ui exec vitest run src/features/book/create src/i18n/region-currency.test.ts`
Expected: FAIL.

- [ ] **Step 3: Implement**, as the interfaces say.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-CREATE: setup flow steps 1 and 2 with recovery-key step (AC1, AC3, AC4, AC5)`

---

### Task 13: UI: setup flow, steps 3 and 4, and after setup

**Files:**
- Create: `ui/src/features/book/create/{StepAccounts.vue,StepCategories.vue,account-types.ts}`
- Modify: `ui/src/features/book/create/{SetupFlow.vue,setup.ts}`
- Test: `ui/src/features/book/create/{StepAccounts.test.ts,StepCategories.test.ts,SetupFlow.test.ts}`

**Interfaces:**
- Consumes: `set_up_accounts`, `set_up_categories`, `starter_template`, `OAmountInput` (with the direction labels already used by `OAmountInput`'s `directions` prop, FEAT-REGISTER 4.1).
- Produces:
  - `ACCOUNT_TYPES`: the nine Accounts-group types of FEAT-ACCOUNTS §1.1, in order, with `{ key, class, kind, icon, directions: 'asset' | 'debt' }`. FEAT-ACCOUNTS (M6b) reuses it.
  - `toStartingBalance(amount: string | null, direction): string | null`: Money in keeps the sign; Charge or Borrowed negates it (decision 4). It's string-only, using the decimal library.
  - Step 3:
    - starts with two rows, "Checking" (Bank account) and "Cash";
    - Add another account, and Enter in the last balance adds a row;
    - rows without a name are dropped;
    - inline duplicate-name errors come before sending, and server row errors land on their row (`params.row`);
    - Continue (single submit) sends `set_up_accounts`, with labels from the catalog and `as_of` = today in the Formats time zone;
    - Skip.
  - Step 4:
    - an `ORadioGroup` with Everyday (recommended), Minimal and None;
    - a preview tree with checkboxes (unchecking a parent unchecks its children; Space toggles, arrows move);
    - Finish sends `set_up_categories` with checked slugs and their catalog names;
    - Skip, or None, finishes without categories.
  - After setup: route `/overview`, toast "Your book is ready.", and the window title via the existing title module.

- [ ] **Step 1: Write the failing tests**

```ts
test('FEAT-BOOK-CREATE-AC6: Checking 1,250.00 Money in, Cash, unnamed row → one set_up_accounts with two rows', ...)
test('FEAT-BOOK-CREATE-AC7: Credit card 312.40 Charge is sent as -312.40', ...)
test('FEAT-BOOK-CREATE-AC8: Everyday with Education and Leisure unchecked sends every other slug, no Leisure children', ...)
test('FEAT-BOOK-CREATE-AC9: German UI sends German category names', ...)
test('FEAT-BOOK-CREATE-AC10: leaving after step 2 and reopening the book shows no setup flow', ...)
test('FEAT-BOOK-CREATE-AC11: Finish opens Overview, toasts "Your book is ready.", title "<name> — ocash"', ...)
test('FEAT-BOOK-CREATE-AC18: the whole flow completes with keyboard only; every field has a visible label', ...)
test('FEAT-BOOK-CREATE-AC19: no forbidden term in setup flow texts; "Starting balances" label used', ...)
test('decision 12: step 4 offers no Back to step 3 after accounts were created', ...)
test('FEAT-BOOK-CREATE 2.3.4: a row error from the server is shown on that row', ...)
test('FEAT-BOOK-CREATE 2.3.4: a second Enter on Continue sends one set_up_accounts', ...)
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `pnpm -C ui exec vitest run src/features/book/create`
Expected: FAIL.

- [ ] **Step 3: Implement**, as the interfaces say.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-CREATE: setup steps 3 and 4 and the finish (AC6-AC11, AC18, AC19)`

---

### Task 14: UI: migration screen and start screen

**Files:**
- Create: `ui/src/features/book/MigrationScreen.vue`
- Move and modify: `ui/src/shell/StartScreen.vue` → `ui/src/features/book/StartScreen.vue`
- Modify: `ui/src/shell/router.ts`; delete `ui/src/shell/MigrationPlaceholder.vue`
- Test: `ui/src/features/book/{MigrationScreen.test.ts,StartScreen.test.ts}`; keep the M5 start-screen tests passing in their new home

**Interfaces:**
- Consumes: `openBookAt`, `useRecentBooks`, `book_files_exist`, `migrate_book`, `cancel_migration`, `Platform.{chooseBookFile,onFileDrop,showInFolder}`.
- Produces:
  - The start screen:
    - Desktop lists recent books by name, with the folder path muted. Missing files (`book_files_exist`) show as unavailable.
    - Every entry has "Remove from list" (a context menu plus `book.recent.remove` on the focused entry).
    - Open a book… (`Mod+O`) uses `chooseBookFile`, then `openBookAt`.
    - Dropping files: a `.ocash` file runs `openBookAt` (the core decides window placement); anything else shows the inline "not an ocash book" message.
    - Open problems show as an inline `OInlineMessage` with a next step.
    - Web is as M5, plus the `book_list_hidden` path, which is unchanged.
  - The migration screen:
    - the title, the three texts, and the backup name in bold;
    - Upgrade and open (danger) and Cancel (initial focus), with `role="alertdialog"` semantics and `aria-describedby`;
    - pending uses `OPending`;
    - `opened` → open state;
    - `failed` → the failure text with the backup path, Show in folder (desktop only), and Copy details (`navigator.clipboard.writeText`). The details are the error code, the format versions, the ocash version and the platform, and no book data;
    - Cancel → `cancel_migration`, then start.

- [ ] **Step 1: Write the failing tests**

```ts
test('FEAT-BOOK-CREATE-AC14: dropping a .ocash file opens it; a .csv shows the Import message', ...)
test('FEAT-BOOK-CREATE-AC12: Remove from list removes the entry and calls no file operation', ...)
test('UX-APP-SHELL-AC1: recent books listed by name with folder path; missing file shown unavailable', ...)
test('UX-APP-SHELL-AC2: open problems appear inline on the start screen, no dialog', ...)
test('FEAT-BOOK-CREATE-AC15: migration screen shows the backup name and the older-versions warning; Cancel focused; Cancel returns to start', ...)
test('FEAT-BOOK-CREATE-AC16: success opens the book; failure shows backup path; Copy details has no book data', ...)
test('FEAT-BOOK-CREATE-AC17: needs_key then needs_migration shows unlock first, migration after', ...)
test('FEAT-BOOK-CREATE 5.5: web migration hides Show in folder', ...)
test('FEAT-BOOK-CREATE-AC19: migration screen has no forbidden term', ...)
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `pnpm -C ui exec vitest run src/features/book`
Expected: FAIL.

- [ ] **Step 3: Implement**, as the interfaces say.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-CREATE, UX-APP-SHELL: start screen with recent books, open and drop, and the migration screen (AC12, AC14-AC17; UX AC1, AC2)`

---

### Task 15: UI: Settings → Book → Protection

**Files:**
- Create: `ui/src/features/protection/{ProtectionSection.vue,ProtectDialog.vue,ChangePassphraseDialog.vue,ShowRecoveryKeyDialog.vue,RemoveProtectionDialog.vue,RewritePending.vue,rewrite.ts,commands.ts}`
- Modify: `ui/src/features/settings/SettingsView.vue` (adds the Book section; Protection is its only subsection in M6a), `ui/scripts/check-confirm-usage.mjs`
- Test: `ui/src/features/protection/{ProtectionSection.test.ts,dialogs.test.ts,rewrite.test.ts,commands.test.ts}`

**Interfaces:**
- Consumes:
  - `OPassphraseFields`, `RecoveryKeyStep`;
  - the library operations;
  - `device_status`, `remember_device`;
  - `useConnectionStore` (its read-only flag).
- Produces:
  - `runRewrite<T>(start: () => Promise<T>, deps): { result: Promise<T>; phase: Ref<RewritePhaseDto | null>; cancel(): Promise<void> }`:
    - it polls `rewrite_progress` every 300 ms while `start` runs;
    - sets the connection read-only for this tab;
    - Cancel calls `cancel_rewrite`, and is disabled at `replacing`.
  - `ProtectionSection`: the state table of FEAT-BOOK-ENCRYPTION §1. The Remember switch has its description and is disabled with the 8.3 text when there's no keychain.
  - The dialogs:
    - **Protect:** fields, Remember, "Delete {n} unprotected backups made by ocash" (only when `unprotected_backups.count > 0`, checked by default), the explanation, then Protect book, then the recovery step, then the toast "Your book is now protected."
    - **Change:** current passphrase or recovery key plus `OPassphraseFields`. Continue calls `verify_key` (an inline error when wrong), then an `OConfirmDialog` ("Change passphrase?", danger "Change passphrase", Cancel focused). Confirm calls `change_passphrase`, then the recovery step, then the toast "Passphrase changed." Cancel clears every field.
    - **Show:** the current passphrase only. "This is the recovery key for your current passphrase." Then `show_recovery_key`, then the recovery step.
    - **Remove:** current passphrase or recovery key, then `verify_key`, then an `OConfirmDialog` ("Remove protection?", danger "Remove protection"). Then `remove_protection`, then the toast "Protection removed."
    - Rewrite errors are shown inline in the dialog with their message (`app.not_enough_space` formats `size`).
  - Commands (`features/protection/commands.ts`):
    - `book.protect` (desktop, unprotected);
    - `book.changePassphrase`, `book.showRecoveryKey` (protected);
    - `book.removeProtection` (desktop, protected);
    - `book.rememberOnDevice`, whose label flips between "Remember this book on this device" and "Forget this book on this device" (desktop, protected, keychain available).

- [ ] **Step 1: Write the failing tests**

```ts
test('FEAT-BOOK-ENCRYPTION-AC1: Protect runs protect_book then the recovery step then the toast', ...)
test('FEAT-BOOK-ENCRYPTION-AC2: the delete-backups checkbox appears with the count and is sent as chosen', ...)
test('FEAT-BOOK-ENCRYPTION-AC3: a verify failure shows the error inline with a next step and the dialog stays', ...)
test('FEAT-BOOK-ENCRYPTION-AC4: not enough space shows the free-space message with the size', ...)
test('FEAT-BOOK-ENCRYPTION-AC7: wrong current passphrase errors inline; right one opens the confirmation with Cancel focused', ...)
test('FEAT-BOOK-ENCRYPTION-AC8: a recovery key in the current field is sent as recovery_key', ...)
test('FEAT-BOOK-ENCRYPTION-AC11: Show recovery key asks for the passphrase and shows the returned key', ...)
test('FEAT-BOOK-ENCRYPTION-AC12: Remove protection confirms, then toasts and shows the unprotected state', ...)
test('FEAT-BOOK-ENCRYPTION-AC13: web: neither Protect nor Remove in Settings or palette', ...)
test('FEAT-BOOK-ENCRYPTION-AC14: while rewriting the phase shows, navigation works, Cancel calls cancel_rewrite and is disabled at replacing', ...)
test('FEAT-BOOK-ENCRYPTION-AC15: the Remember switch calls remember_device on and off', ...)
test('FEAT-BOOK-ENCRYPTION-AC16: a draft survives a passphrase change', ...)
test('FEAT-BOOK-ENCRYPTION-AC18: every dialog completes by keyboard; confirmations use OConfirmDialog with Cancel focused', ...)
test('NFR-SECURITY-AC20: after each dialog closes no secret remains in pinia, query cache or storage', ...)
test('UX-DESIGN-SYSTEM-AC13: only the allowed files import OConfirmDialog', ...) // existing check, list updated
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `pnpm -C ui exec vitest run src/features/protection src/features/settings`
Expected: FAIL.

- [ ] **Step 3: Implement**, as the interfaces say.

- [ ] **Step 4: Run them, expecting a pass**

Run: same as step 2, then `just check` once for Tasks 9–15 if they were done as one batch. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-BOOK-ENCRYPTION, FEAT-UNLOCK: Settings Book Protection, protection dialogs and commands (AC1-AC4, AC7, AC8, AC11-AC16, AC18; UNLOCK AC11)`

---

### Task 16: End-to-end journeys and the log scan

**Files:**
- Create: `e2e/tests/{book-create.spec.ts,unlock.spec.ts,protection.spec.ts,log-scan.spec.ts}`
- Modify:
  - `e2e/global-setup.ts`: empties the e2e books folder of everything but the generated book before the server starts;
  - `e2e/helpers/views.ts`: adds the unlock screen and the setup steps to the `tour` views;
  - `e2e/tests/a11y.spec.ts`: the tours pick them up.

Each new end-to-end test needs a reason a lower layer can't give (AGENTS.md §4.2).

| Spec file | Test | Why end to end |
|-----------|------|----------------|
| `book-create.spec.ts` | "FEAT-BOOK-CREATE-AC4 / AC6 / AC8 / AC11: create a protected book in web mode, save the key, add accounts and categories, land on Overview" | Critical journey: real cookie session from creation, real derivation, real SQLite |
| `unlock.spec.ts` | "FEAT-UNLOCK-AC3 / AC5: wrong passphrase, then recovery key unlock, banner" | Real unlock endpoint and session |
| `unlock.spec.ts` | "FEAT-UNLOCK-AC13 / AC17: two tabs follow a lock and an unlock within 1 second; Lock everywhere" | Needs real `BroadcastChannel` across pages and real cookies |
| `protection.spec.ts` | "FEAT-BOOK-ENCRYPTION-AC7 / AC10: change passphrase ends the other context's session; the new passphrase unlocks after lock" | Two real sessions on the server |
| `log-scan.spec.ts` | "NFR-SECURITY-AC18: server log holds none of the passphrase, recovery key, session ids, account names, amounts or book name" | Reads the real server log in `e2e/.logs/` after the journeys (`test.describe.configure({ mode: 'serial' })`, runs last by file name order: `zz-` prefix if needed) |

Not end to end, and why:
- AC15 (rate limit): it would block every later test from 127.0.0.1. It is covered by the server test plus the component test.
- AC14 (server restart): global setup owns the server. It is covered by the server test plus the shell test.
- Migration (decision 10) can't be reached end to end yet.

- [ ] **Step 1: Write the specs.** The journeys use the real UI, never API shortcuts, except where the helper `unlock()` (M5) sets up a second context.
- [ ] **Step 2: Run only the new spec files once:** `just e2e tests/book-create.spec.ts tests/unlock.spec.ts tests/protection.spec.ts tests/log-scan.spec.ts tests/a11y.spec.ts`. Expected: all pass.
- [ ] **Step 3: Run the full `just e2e` once** (the branch is about to be merged). Expected: all pass.
- [ ] **Step 4: Commit**: `FEAT-BOOK-CREATE, FEAT-UNLOCK, FEAT-BOOK-ENCRYPTION, NFR-SECURITY: end-to-end journeys and log scan (SEC AC18 part)`

---

### Task 17: Documentation, spec statuses and roadmap

**Files:**
- Modify:
  - `docs/architecture.md`: the `Library` and `Lifecycle` scopes, the rewrite procedure and pending migrations;
  - `apps/server/README.md`: web creation and its limits;
  - `ui/README.md`: the new feature folders;
  - `docs/superpowers/plans/2026-12-05-roadmap.md`: split M6 into M6a (this plan's link) and M6b;
  - `specs/index.md` and the specs' front matter: statuses per the table at the top, only where every criterion has a passing test;
  - Open questions added per CLAUDE.md §6:
    - `specs/features/FEAT-BOOK-ENCRYPTION.md`: decision 8, the print route;
    - `specs/nfr/NFR-SECURITY.md`: decision 16, the AC21 wording.
- [ ] **Step 1:** Write the docs. Run a criteria coverage check: for each spec moving to `implemented`, `grep -rn "<SPEC>-AC<n>"` over the tests finds every criterion.
- [ ] **Step 2:** `just check`. Expected: PASS.
- [ ] **Step 3: Commit**: `FEAT-BOOK-CREATE, FEAT-UNLOCK, FEAT-BOOK-ENCRYPTION, UX-APP-SHELL: docs, spec statuses and roadmap for M6a`
