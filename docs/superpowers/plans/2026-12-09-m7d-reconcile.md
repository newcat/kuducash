# M7d Reconcile Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** You can check an account against a bank or card statement. This covers:
- the statement dialog, with the changed-starting-point warning and **Show changes**;
- the reconcile view: summary bar, list, ticks, Tick all and Untick all, the later-rows toggle and the text filter;
- adding and editing transactions while reconciling, and **Add an adjustment…**;
- Finish, Finish later and Stop reconciling;
- the entry points and the register's "Reconciliation in progress" badge.

This milestone also closes FEAT-HISTORY AC13: **Show changes** in the statement dialog opens M7c's reconciled-since filter.

**Architecture:**
- **Domain and storage need no schema change.** `Account.last_statement` and `pending_statement` (`Statement { date, ending_balance }`) already exist in `ocash-domain`, the `account` table, the history JSON and `AccountDto`. `StoreRead::state_balances(account).reconciled` is already the reconciled balance (§2.3).
- **Core** (`ocash-app`): a new module `queries/reconcile.rs` with the dialog's query, the list page and the summary. A new module `commands/reconcile.rs` with start, stop, adjust and finish. Two existing commands change: `set_cleared` skips Reconciled splits, and `save_entry` can tick a new transaction. All amounts, sums, the difference and the sign conversion of the ending balance come from the core.
- **Storage** gets one read method, `reconcile_rows`, which returns the account's not-yet-reconciled splits per transaction. It doesn't sum anything in SQL (DOM-DATA-MODEL-AC6).
- **API:** new `book`-scope operations (ADR 0003), exposed by both transports through the existing dispatch. `just gen` regenerates the types.
- **UI:** a new feature folder `ui/src/features/reconcile/`, with the statement dialog, the reconcile view, the adjustment and stop dialogs, the commands, and a pure `present.ts`. The view reuses the register's `EntryRow` for adding and editing, and the register's column and sign helpers.

**Tech Stack:** the existing crates and UI. **No new dependency.**

**Spec:**
- Main spec: `specs/features/FEAT-RECONCILE.md`, all sections, AC1–AC16.
- Read together with:
  - `specs/features/FEAT-HISTORY.md` §6 and AC13. The core and view parts are built (M7c). This plan adds the step from the dialog;
  - `specs/domain/DOM-ACCOUNT.md` rules 1 and 17, and `specs/domain/DOM-TRANSACTION.md` rules 9 and 17;
  - `specs/domain/DOM-HISTORY.md` rules 2 and 3 (commands and summaries);
  - `specs/features/FEAT-REGISTER.md` §1.2, §1.3, §3.2, §4, §5, §9, §10.2 and §10.9;
  - `specs/features/FEAT-ACCOUNTS.md`, UX notes (the tree context menu);
  - `specs/ux/UX-APP-SHELL.md` §3.7 (no stacked dialogs), §4 (Back), §7.4 (`Mod+Enter`);
  - `specs/ux/UX-PRINCIPLES.md` P6 (100 ms feedback);
  - `specs/nfr/NFR-I18N.md` §3.2 (the ISO-code marker);
  - `specs/nfr/NFR-PERFORMANCE.md` §3.1 and §4.
- The M7a and M7b plans for `SignMode`, `OTable` paging, the register's commands and `EntryRow`. The M7c plan for `last_reconciliation` and the `/history` URL filter.

### Acceptance criteria in M7d

| Spec | Criteria |
|------|----------|
| FEAT-RECONCILE | AC1–AC16 |
| FEAT-HISTORY | AC13: the step from the statement dialog. With it, every FEAT-HISTORY criterion is covered. |

### Decisions this plan makes (raise any you disagree with at review)

1. **Who can reconcile** (§1.1). `ocash_app::reconcile::reconcilable(account: &Account, commodity: &Commodity) -> bool` is true for non-placeholder Asset and Liability accounts whose commodity is a currency. Every reconcile command and query checks it, and refuses with the new `AppError::NotReconcilable` (wire code `reconcile.not_available`). The UI gets the same answer from `AccountDto` and the commodity list through `canReconcile(account, commodity)` in `present.ts`. That's a class check, not accounting.
2. **The ending balance comes in as the user typed it** (§3.1, §7.1, AC2). The request carries `StatementInput { date: Date, balance: Decimal, sign: SignMode }`. The core stores `-balance` for a Liability in `Plain`, and `balance` otherwise. The dialog's query returns the pending balance converted back the same way (`field_balance`), so the UI never flips a sign.
   - The expert hint (§7.1) reads "Amount owed: {amount}" or "Balance: {amount}". It's a live preview while typing, so it negates the typed text with `decimal.js`, as AGENTS.md §5.4 allows for previews. The value the core stores is authoritative.
   - Copy for the hint isn't in the spec. It's open question 2.
3. **The dialog's query** (§3.1, §3.2, AC1, AC10):
   ```rust
   pub struct ReconcileStart {
       pub default_date: Date,              // pending date; else the last day of the previous month of `today` if after the last statement date; else `today`
       pub field_balance: Option<Decimal>,  // the pending balance in the field's terms (decision 2); None without a pending statement
       pub reconciled_balance: Decimal,     // stored sign (DOM-ACCOUNT rule 17)
       pub last: Option<Statement>,         // stored sign
       pub changed: Option<ChangedStart>,   // last.ending_balance != reconciled_balance
       pub since: Option<Seq>,              // last_reconciliation(account)?.since, for Show changes
   }
   pub struct ChangedStart { pub was: Decimal, pub now: Decimal }
   ```
   `BookSession::reconcile_start(account, sign, today) -> Result<ReconcileStart, AppError>`. `today` is the device's local date, as in `register_summary`.
4. **Statement commands** (§2.2, §3.3, §6.3). Each records one history entry with an `Account` update change:
   - `start_reconciliation(origin, account, StatementInput) -> Committed<Account>` sets `pending_statement`. Continue and Edit statement… both use it. Summary `history.start_reconciliation` `{name, date}`.
   - `stop_reconciliation(origin, account) -> Committed<Account>` clears it. Without a pending statement it's `AppError::NoPendingStatement` (code `reconcile.no_pending`). Summary `history.stop_reconciliation` `{name}`.
5. **Which rows count** (§4.3, §4.4).
   - A **row** is a transaction that isn't voided and has at least one split in this account that isn't `Reconciled`.
   - Its **amount** is the sum of those splits' amounts, in stored sign. Asset and Liability registers show the stored sign (FEAT-REGISTER 4.2), so no conversion is needed.
   - It's **ticked** when all those splits are `Cleared`.
   - It's **later** when its post date is after the statement date.
   - **Ticked** in the summary covers the ticked rows that are shown: those on or before the statement date, plus the later ones while **Show transactions after the statement date** is on. The text filter never changes the sums (§4.4). Finish reconciles exactly the rows the summary counted. So the summary query and the finish command both take `include_later: bool`.
   - That `include_later` changes the sums isn't stated in the spec. It's open question 1.
   - `ticked_in` is the sum of the positive ticked amounts, and `ticked_out` the sum of the negative ones. `difference = ending − (starting + ticked_in + ticked_out)`.
6. **The list and the summary** (§4.3, §4.4):
   ```rust
   pub struct ReconcileQuery { pub account: AccountId, pub sign: SignMode, pub include_later: bool, pub text: Option<String> }
   pub struct ReconcileRow { pub entry: RegisterEntry, pub ticked: bool, pub later: bool }   // entry.balance is None
   pub struct ReconcilePage { pub total: u64, pub matched: u64, pub offset: u64, pub rows: Vec<ReconcileRow> }
   pub struct ReconcileSummary {
       pub statement: Statement, pub commodity: CommodityId,
       pub starting: Decimal, pub ticked_in: Decimal, pub ticked_out: Decimal,
       pub ending: Decimal, pub difference: Decimal, pub balanced: bool,
   }
   ```
   - `reconcile_page(&ReconcileQuery, offset, limit ≤ 500)`, oldest first (post date, then the register's canonical order). Later rows come after all others.
   - `text` uses the register filter's text and amount matching. Make `Matcher` in `queries/register.rs` `pub(crate)` and reuse it. Don't copy it.
   - `reconcile_summary(account, include_later)`. Both refuse without a pending statement with `reconcile.no_pending`.
   - Storage: `StoreRead::reconcile_rows(account) -> Vec<ReconcileSplitRow { transaction, post_date, position, amount: Decimal, cleared: bool }>`. It returns one row per non-reconciled split of a non-voided transaction, ordered like `register_rows`. The core groups by transaction and sums. 5,000 rows of this size fit easily (AC15).
7. **Ticks** (§4.5, §4.6). These use the existing `set_cleared`, one command per tick, per Tick all and per Untick all.
   - It changes in one way: Reconciled splits of the account are **skipped**. It refuses with `ReconciledNotToggled` only when every split of the account in a transaction is Reconciled.
   - That fixes a row with one reconciled and one open split in the same account, which the register already shows as not reconciled (its status is the lowest state).
8. **Ticked on save** (§5.1, AC9). `save_entry(origin, form, cleared: bool)` sets the register account's new splits to `Cleared` when `cleared` is true, in the same command, so one Undo removes the transaction. For an edit, `cleared` is ignored: an edit keeps each split's state, as it already does. `SaveEntryRequest` gets `cleared: bool`, and every existing caller sends `false`.
9. **The adjustment** (§5.3, AC6). `add_reconcile_adjustment(origin, account, category, description, include_later) -> Committed<Transaction>`:
   - The core computes the difference. It creates a transaction on the statement date with two splits: this account for `difference` (Cleared), and the category for `-difference`, in the account's currency. Summary `history.create_transaction`.
   - A zero difference is refused with `reconcile.balanced`. A category that isn't Income or Expense, is a placeholder, or has another commodity is refused with `account.invalid_target` (the existing code for a wrong target).
   - The UI's category picker offers only valid categories. They come from `account_targets` with a new `TargetPurpose::ReconcileAdjustment`.
10. **Finish** (§6.1, AC5). `finish_reconciliation(origin, account, include_later) -> Committed<Account>`:
    - The core recomputes the summary. If it isn't balanced, it refuses with `reconcile.not_balanced` and changes nothing. That covers a tick made in another tab meanwhile.
    - Otherwise, one command sets every counted Cleared split to `Reconciled { on: statement.date }`, sets `last_statement` to the pending statement, and clears `pending_statement`.
    - Summary `history.finish_reconciliation` `{name, date}`. Undo restores everything through the ordinary inverse changes.
11. **Routes and resuming** (§4.1, §6.2, AC7).
    - `/accounts/:accountId/reconcile` renders `ReconcileView` through `AccountView`, with view `reconcile` and `titleKey` `reconcile.title`.
    - If the account has no pending statement, the view opens the statement dialog. Cancel there goes back to the register. An account that can't be reconciled redirects to its register (`router.replace`).
    - `account.reconcile` always opens the statement dialog, pre-filled from `reconcile_start` (AC7). Its label is "Continue reconciling" while a statement is pending, otherwise "Reconcile…".
    - The register badge's **Continue** opens the reconcile view directly, because the statement is known.
    - If another tab or device finishes or stops the reconciliation, the next query or command returns `reconcile.no_pending`. The view then goes back to the register with the toast of that error. It doesn't show an error page.
12. **Show changes** (§3.2, FEAT-HISTORY 6.1, AC10, FEAT-HISTORY AC13). The warning shows when `changed` is `Some`. **Show changes** closes the dialog, then pushes `/history?account=<id>&reconciled_since=<since>`. If `since` is `None`, the button isn't shown. That can't happen while `last` exists, because `last_reconciliation` falls back to the lowest remaining entry.
13. **Entry points** (§1.2).
    - The register's overflow menu lists `account.reconcile` first, as FEAT-REGISTER 1.2 orders it.
    - The tree context menu lists it after Show history. FEAT-ACCOUNTS' order doesn't include it yet: Task 8 amends that line, and lists it in the change description.
    - The palette offers it while the current account is reconcilable.
14. **Feedback** (§4.5, AC15, P6). The tick box flips at once, through an optimistic override map like the register's `ops.status`. The summary refetches when the command resolves. After a command, the view invalidates only the reconcile keys and the register keys of this account, not every query, so a 5,000-row list doesn't reload all its pages. Load pages of 500 on demand, as the register does.

## Global Constraints

- **Layers:** the UI does no accounting. The default date, the converted ending balance, the reconciled balance, the row amounts, ticked state, sums, difference and "balanced" all come from the core. The one exception is the expert hint's live preview (decision 2).
- **Money:** decimals are `DecimalText` strings in the UI, never `number` (ESLint enforces it). Amounts use `OAmount` in the account's commodity, which gives the ISO-code marker of NFR-I18N 3.2 for a currency other than the book's (AC14).
- **Rounding:** none. Every sum is exact in the account's commodity, and `checked_add` overflow is the existing `TransactionError::Overflow`.
- **Commands:** every data change is one command with one history entry, so Undo is uniform (AGENTS.md §5.2). `Mod+Z` uses the global undo, not a reconcile-specific one.
- **Dialogs:** `ODialog`, never stacked (UX-APP-SHELL 3.7). Stop reconciling uses an `ODialog`, not an `OConfirmDialog` (§6.3). The `check-confirm-usage` script stays unchanged.
- **Copy:** every user-visible string is a catalog key in `en.json` and `de.json`, with a translator note per placeholder. The English source texts are FEAT-RECONCILE's, verbatim:
  - the UX notes' copy list, and the empty-list text;
  - §3.1 "Starting from €0.00, not reconciled before";
  - §3.2's warning sentence and "Show changes";
  - §5.3 "Book the difference of {amount} as a transaction?";
  - §6.1 "The difference must be zero to finish." and "Reconciled {account} to {date}.";
  - §6.3's explanation;
  - §4.3 "+{in} in · −{out} out";
  - §7.1 "Ending balance (debit positive)";
  - the command labels of §8.

  The history summaries `history.start_reconciliation`, `history.stop_reconciliation` and `history.finish_reconciliation` are new copy. Task 4 adds them, and Task 8 lists them in open question 3.
- **Plain mode** (AC16): no forbidden term. "Reconcile" and "Reconciled" are already the register's plain terms (FEAT-REGISTER 2.6). Expert-only strings live under `expert.reconcile.`.
- **Keyboard** (AC16):
  - arrow keys move between rows, `Space` ticks the focused row (not inside a text field), `Enter` edits, and `N` adds;
  - `Mod+Enter` finishes when balanced;
  - every toolbar button is reachable with Tab.
- **Routes** hold only the account id (AGENTS.md §5.3: no amounts in URLs).
- **Tests:**
  - Test-first at the unit, component or integration layer (AGENTS.md §4.2).
  - End-to-end tests only in Task 8, and only the affected spec files.
  - Run targeted tests while working, and `just check` once per task, before committing.
- **Commits:** start with `FEAT-RECONCILE:` and end with the session's attribution lines.

## Review Focus

1. **A ticked transaction dated after the statement date** (cleared online for next month's statement).
   - Expected: it doesn't count, and Finish leaves it Cleared, while the toggle is off. With the toggle on, it's listed below the divider and counts (decision 5).
   - Task 2 pins it with `ticked_after_statement_date_counts_only_when_shown`. Task 3 pins Finish with `finish_without_later_leaves_later_ticks_cleared`.
2. **The reconciliation is finished in tab A while tab B shows the reconcile view.**
   - Expected: B's next tick or refetch returns `reconcile.no_pending`, and B goes back to the register with one toast. It doesn't loop on errors, and Finish in B can't reconcile twice.
   - Task 3 pins the core with `finish_twice_is_refused`. Task 6 pins the view with "FEAT-RECONCILE: a reconciliation finished elsewhere returns to the register".
3. **A transaction with two splits in this account, one already Reconciled.**
   - Expected: it's listed with only the open split's amount, a tick changes only that split, and Finish reconciles it.
   - Task 3 pins it with `set_cleared_skips_reconciled_splits_of_a_mixed_row`. Task 2 pins it with `mixed_row_counts_only_its_open_split`.
4. **The ending balance's sign for every class and mode.**
   - Expected:
     - a credit card in plain mode: "312.40" is stored as −312.40, and "-20.00" (a credit) as 20.00;
     - in expert mode: "-312.40" is stored as −312.40;
     - a checking account with an overdraft: "-50.00" is stored as −50.00 in both modes.
   - The dialog shows each pending value again exactly as it was typed.
   - Task 1 pins it with `statement_input_signs_round_trip`, a proptest over class × mode × amount: `field_balance` after `start_reconciliation` equals the typed amount.
5. **Edit statement to an earlier date.**
   - Expected: rows after the new date become "later". Their ticks stay Cleared, but leave the sum unless the toggle is on. The difference updates.
   - Task 2 pins it with `earlier_statement_date_moves_rows_to_later`.

---

## File structure

**Core**
- Create: `crates/ocash-app/src/reconcile.rs` (`reconcilable`, `StatementInput`, the stored/field sign conversion), `src/queries/reconcile.rs`, `src/commands/reconcile.rs`.
- Modify:
  - `crates/ocash-app/src/commands/transaction.rs` (`set_cleared`);
  - `src/commands/entry.rs` (`save_entry`'s `cleared`);
  - `src/queries/register.rs` (`Matcher` becomes `pub(crate)`);
  - `src/queries/accounts.rs` (`TargetPurpose::ReconcileAdjustment`);
  - `src/ports.rs` (`reconcile_rows`), `src/error.rs`, `src/summary.rs`, `src/lib.rs`.
- Modify: `crates/ocash-storage-sqlite/src/sql/queries.rs` and `src/store.rs` (`reconcile_rows`).
- Test: `crates/ocash-app/tests/reconcile.rs` (new). Adjust `tests/register.rs`, `tests/entry.rs` and the `save_entry` callers. `tests/common/mod.rs`: `record_statement` stays for the M7c tests.

**API**
- Create: `crates/ocash-api/src/dto/reconcile.rs`.
- Modify: `src/dto/requests.rs` (`SaveEntryRequest.cleared`), `src/operations.rs`, `src/message_keys.rs`. `just gen` updates `ui/src/api/generated`.

**UI**, in `ui/src/features/reconcile/`:
- `present.ts`: `canReconcile`, the field label, the ticked text, the difference tone.
- `queries.ts`: query keys, `useReconcileStart`, `useReconcilePages`, `useReconcileSummary`, and the mutations with targeted invalidation.
- `StatementDialog.vue`, `ReconcileView.vue`, `ReconcileSummaryBar.vue`, `AdjustmentDialog.vue`, `StopDialog.vue`.
- `commands.ts`, and a `testing.ts` with mock handlers.
- Modify:
  - `ui/src/shell/router.ts`, `features/accounts/AccountView.vue`;
  - `features/accounts/commands.ts` (the tree context menu);
  - `features/register/RegisterView.vue` (the overflow menu) and `RegisterSummary.vue` (the badge);
  - `features/register/use-entry.ts` and `EntryRow.vue` (the `cleared` prop);
  - `ui/src/api/mock.ts`, `ui/src/i18n/locales/{en,de}.json`, `i18n/notes.json`.

**E2E and perf**
- `e2e/tests/reconcile.spec.ts`, `e2e/helpers/views.ts` (tour).
- `ui/src/features/reconcile/ReconcileView.perf.ts`, and a `#[ignore]` check in `crates/ocash-devtools/tests/refbook.rs`.

---

### Task 1: Who can reconcile, the statement commands, and the dialog's query

**Files:**
- Create: `crates/ocash-app/src/reconcile.rs`, `src/commands/reconcile.rs`, `src/queries/reconcile.rs`
- Modify: `src/error.rs`, `src/summary.rs`, `src/lib.rs`, `src/commands/mod.rs`, `src/queries/mod.rs`
- Test: `crates/ocash-app/tests/reconcile.rs` (new)

**Interfaces:**
- Consumes: `BookSession::last_reconciliation` (M7c), `StoreRead::state_balances`.
- Produces:
  - `pub fn reconcilable(account: &Account, commodity: &Commodity) -> bool`;
  - `pub struct StatementInput { pub date: Date, pub balance: Decimal, pub sign: SignMode }`;
  - `ReconcileStart` and `ChangedStart` (decision 3);
  - `BookSession::reconcile_start(account: AccountId, sign: SignMode, today: Date) -> Result<ReconcileStart, AppError>`;
  - `BookSession::start_reconciliation(origin: Origin, account: AccountId, input: StatementInput) -> Result<Committed<Account>, AppError>`;
  - `BookSession::stop_reconciliation(origin: Origin, account: AccountId) -> Result<Committed<Account>, AppError>`;
  - `AppError::NotReconcilable` (`reconcile.not_available`) and `AppError::NoPendingStatement` (`reconcile.no_pending`);
  - the summary keys `START_RECONCILIATION`, `STOP_RECONCILIATION` and `FINISH_RECONCILIATION`.
  - `pub(crate) fn pending(r: &dyn StoreRead, account: AccountId) -> Result<(Account, Statement), AppError>`: loads the account, checks `reconcilable`, and returns its pending statement or `NoPendingStatement`. Tasks 2 and 3 use it.

- [ ] **Step 1: Write the failing tests** in `tests/reconcile.rs`:
  - `feat_reconcile_ac1_defaults_without_history`: Checking, `today` 2026-12-09. `default_date == 2026-11-30`, `field_balance == None`, `reconciled_balance == 0`, `last == None`, `changed == None`.
  - `default_date_is_today_when_last_month_is_already_reconciled`: `last_statement` dated 2026-11-30 (via `start` and `finish` is Task 3, so use `record_statement`). `default_date == 2026-12-09`.
  - `default_date_is_the_pending_date`.
  - `feat_reconcile_ac2_amount_owed_is_stored_negative`: a credit card, `StatementInput { 2026-11-30, 312.40, Plain }`. The stored `pending_statement.ending_balance == -312.40`, and `reconcile_start(.., Plain, ..).field_balance == Some(312.40)`.
  - `statement_input_signs_round_trip` (Review Focus 4): a proptest over class (Asset or Liability), sign mode and amount.
  - `feat_reconcile_ac8_stop_clears_pending_and_undo_restores`: start, then stop. `pending_statement == None`. After `undo`, it's the started statement again.
  - `stop_without_pending_is_refused`: `NoPendingStatement`.
  - `feat_reconcile_ac13_not_offered`: `reconcilable` is false for a category, a placeholder group, an Equity account, and a security account. `start_reconciliation` on each gives `NotReconcilable`.
  - `feat_reconcile_ac10_changed_start` (core): `record_statement` with 2,840.10, with the reconciled transactions summing to 2,840.10, then delete a reconciled 50.00. `changed == Some { was: 2840.10, now: 2790.10 }`, and `since == last_reconciliation(..).since`.
  - `start_records_one_history_entry`: the summary key is `history.start_reconciliation` with `name` and `date`.
- [ ] **Step 2: Run** `cargo test -p ocash-app --test reconcile`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** decisions 1–4.
  - The sign rule is one function, used both ways: `fn field_to_stored(class: AccountClass, sign: SignMode, v: Decimal) -> Decimal`. It negates for `Liability` with `Plain`, and is its own inverse.
  - Use `jiff`'s `first_of_month().yesterday()` for the default date.
- [ ] **Step 4: Run it again.** Expected: PASS.
- [ ] **Step 5: Run `just check`, then commit:** `FEAT-RECONCILE: statement commands and the dialog's defaults (AC1, AC2, AC8, AC10, AC13 core)`

### Task 2: The list and the summary

**Files:**
- Modify: `crates/ocash-app/src/queries/reconcile.rs`, `src/queries/register.rs` (`Matcher` and `entry` become `pub(crate)`), `src/ports.rs`, `crates/ocash-storage-sqlite/src/sql/queries.rs`, `src/store.rs`
- Test: `crates/ocash-app/tests/reconcile.rs`

**Interfaces:**
- Consumes: `pending` (Task 1), `register::entry`, `register::Matcher`, `check_limit`.
- Produces:
  - `ReconcileQuery`, `ReconcileRow`, `ReconcilePage` and `ReconcileSummary` (decision 6);
  - `BookSession::reconcile_page(q: &ReconcileQuery, offset: u64, limit: u32) -> Result<ReconcilePage, AppError>`;
  - `BookSession::reconcile_summary(account: AccountId, include_later: bool) -> Result<ReconcileSummary, AppError>`;
  - `StoreRead::reconcile_rows(account: AccountId) -> Result<Vec<ReconcileSplitRow>, AppError>`, with `pub struct ReconcileSplitRow { pub transaction: TransactionId, pub post_date: Date, pub position: u64, pub amount: Decimal, pub cleared: bool }`. Its `Debug` is redacted, like `RegisterRow`'s.
  - `pub(crate) fn counted(rows: &[ReconcileSplitRow], statement: Date, include_later: bool) -> Counted`, with `Counted { ticked: Vec<TransactionId>, ticked_in: Decimal, ticked_out: Decimal }`. Finish (Task 3) uses it, so the summary and Finish can't disagree.

- [ ] **Step 1: Write the failing tests:**
  - `feat_reconcile_ac3_rows_in_date_order_with_ticks`: Cleared +2,400.00 (2026-11-03), non-cleared −950.00 (2026-11-10), Cleared −42.50 (2026-11-05), and a pending statement of 2026-11-30. The rows come in date order (+2,400.00, −42.50, −950.00) with `ticked` true, true, false. The summary has `ticked_in == 2400.00` and `ticked_out == -42.50`.
  - `feat_reconcile_ac4_balanced_after_tick`: the same, with ending 1,407.50. `difference == -950.00`. After `set_cleared` on −950.00, `difference == 0` and `balanced`.
  - `feat_reconcile_ac11_later_rows`: a transaction dated 2026-12-02. It's absent with `include_later: false`. With `true`, it comes last with `later: true`.
  - `ticked_after_statement_date_counts_only_when_shown` (Review Focus 1).
  - `earlier_statement_date_moves_rows_to_later` (Review Focus 5).
  - `mixed_row_counts_only_its_open_split` (Review Focus 3).
  - `reconciled_and_voided_are_not_listed`.
  - `feat_reconcile_ac12_text_filter_keeps_sums`: `text: "rewe"` keeps one row, `matched == 1`, `total == 3`, and the summary is unchanged.
  - `feat_reconcile_ac14_usd_account`: a USD account. `summary.commodity` is USD, and every row amount is in USD.
  - `page_limit_501_is_refused`, and `no_pending_is_refused`.
- [ ] **Step 2: Run** `cargo test -p ocash-app --test reconcile`. Expected: FAIL.
- [ ] **Step 3: Implement** decisions 5 and 6.
  - The SQL selects `transaction_id, post_date, position, amount, reconcile_state` from the splits of `account` with `reconcile_state != 'reconciled'`, joined to non-voided transactions, in the `register_rows` order. Check that the static SQL check (`tests/sql_check.rs`) still passes.
  - Group in Rust, keyed by the transaction in order. Build `RegisterEntry` through `register::entry` with a `RegisterRow { amount, balance: 0 }`. Set `balance: None` afterwards.
- [ ] **Step 4: Run it again.** Expected: PASS.
- [ ] **Step 5: Run `just check`, then commit:** `FEAT-RECONCILE: reconcile list and summary from the core (AC3, AC4, AC11, AC12, AC14 core)`

### Task 3: Ticks, ticked entries, adjustment and Finish

**Files:**
- Modify: `crates/ocash-app/src/commands/transaction.rs`, `src/commands/entry.rs`, `src/commands/reconcile.rs`, `src/queries/accounts.rs`
- Test: `crates/ocash-app/tests/reconcile.rs`, `tests/register.rs` (the `set_cleared` tests), `tests/entry.rs` and `tests/properties.rs` (the `save_entry` callers)

**Interfaces:**
- Consumes: `pending` (Task 1), `counted` (Task 2).
- Produces:
  - `save_entry(origin: Origin, form: EntryForm, cleared: bool)`;
  - `BookSession::add_reconcile_adjustment(origin: Origin, account: AccountId, category: AccountId, description: String, include_later: bool) -> Result<Committed<Transaction>, AppError>`;
  - `BookSession::finish_reconciliation(origin: Origin, account: AccountId, include_later: bool) -> Result<Committed<Account>, AppError>`;
  - `TargetPurpose::ReconcileAdjustment`;
  - `AppError::ReconcileBalanced` (`reconcile.balanced`) and `AppError::ReconcileNotBalanced` (`reconcile.not_balanced`).

- [ ] **Step 1: Write the failing tests:**
  - `set_cleared_skips_reconciled_splits_of_a_mixed_row` (Review Focus 3). Also: a row whose splits in the account are all Reconciled is still refused.
  - `feat_reconcile_ac9_saved_entry_is_ticked`: `save_entry(.., cleared: true)` for a new −12.00. The register account's split is Cleared, and the other split is NotReconciled. One `undo` removes the transaction.
  - `cleared_is_ignored_for_an_edit`.
  - `feat_reconcile_ac6_adjustment_books_the_difference`: a difference of −4.20 and category Bank fees. The transaction is dated the statement date, Checking's split is −4.20 and Cleared, Bank fees' is 4.20, and the summary is balanced. With a zero difference: `ReconcileBalanced`. With an Income category in USD on an EUR account: `InvalidTarget`.
  - `adjustment_targets_are_same_currency_categories`: `account_targets(.., ReconcileAdjustment)`.
  - `feat_reconcile_ac5_finish_and_undo`: the AC4 book, balanced. After `finish_reconciliation`:
    - the three Checking splits are `Reconciled { on: 2026-11-30 }`;
    - `last_statement` is the statement, and `pending_statement` is `None`;
    - the history entry's summary is `history.finish_reconciliation`.

    After `undo`, the states are Cleared, Cleared and NotReconciled again, and the statements are as before.
  - `finish_unbalanced_is_refused`: `ReconcileNotBalanced`, and nothing changes.
  - `finish_twice_is_refused` (Review Focus 2): `NoPendingStatement`.
  - `finish_without_later_leaves_later_ticks_cleared` (Review Focus 1).
  - `feat_reconcile_ac10_after_finish`: finish, then delete a reconciled transaction. `reconcile_start` reports `changed`, and `history(filter{account, reconciled_since: since})` lists only the deletion. This is the FEAT-HISTORY AC13 core, now with the real finish command instead of `record_statement`.
  - `finish_then_undo_restores_every_state` in `tests/properties.rs`: a proptest over random sets of Cleared and NotReconciled splits whose ending balance is chosen to balance. After finish and undo, every split state and both statements equal the state before finish (AGENTS.md §5.1).
- [ ] **Step 2: Run** `cargo test -p ocash-app --test reconcile --test register --test entry --test properties`. Expected: FAIL.
- [ ] **Step 3: Implement** decisions 7–10.
  - Finish builds the new transactions with `reconcile = Reconciled { on }` for the counted Cleared splits of this account, through `self.replace`. Then it adds the `Account` update change, all in one `self.command(.., "finish_reconciliation", ..)`.
  - The adjustment uses `self.new_transaction` with a `TransactionDraft`, as `save_entry` does.
- [ ] **Step 4: Run it again.** Expected: PASS.
- [ ] **Step 5: Run `just check`, then commit:** `FEAT-RECONCILE: ticks, ticked entries, adjustment and finish (AC5, AC6, AC9; FEAT-HISTORY AC13 core)`

### Task 4: API operations

**Files:**
- Create: `crates/ocash-api/src/dto/reconcile.rs`
- Modify: `src/dto/requests.rs`, `src/dto/mod.rs`, `src/operations.rs`, `src/message_keys.rs`, `ui/src/i18n/locales/{en,de}.json`, `i18n/notes.json`, `ui/src/api/mock.ts`, and the UI callers of `save_entry` (`use-entry.ts`), which send `cleared: false`
- Generate: `ui/src/api/generated/*` (`just gen`)
- Test: `crates/ocash-api/tests/` (dispatch), `apps/server/tests/` (one HTTP round trip)

**Interfaces:**
- Consumes: the Task 1–3 core methods.
- Produces these operations, all `book` scope:

  | Operation | Request | Response |
  |-----------|---------|----------|
  | `reconcile_start` | `{ account, sign, today: DateText }` | `ReconcileStartDto` |
  | `start_reconciliation` | `{ account, input: StatementInputDto }` | `CommittedDto<AccountDto>` |
  | `stop_reconciliation` | `{ account }` | `CommittedDto<AccountDto>` |
  | `reconcile_page` | `{ query: ReconcileQueryDto, offset, limit }` | `ReconcilePageDto` |
  | `reconcile_summary` | `{ account, include_later }` | `ReconcileSummaryDto` |
  | `add_reconcile_adjustment` | `{ account, category, description, include_later }` | `CommittedDto<TransactionDto>` |
  | `finish_reconciliation` | `{ account, include_later }` | `CommittedDto<AccountDto>` |
  | `save_entry` (changed) | `{ form, cleared: bool }` | unchanged |

  `ReconcileRowDto` is `{ entry: RegisterEntryDto, ticked, later }`. `TargetPurposeDto` gains `"reconcile_adjustment"`.
- The new error codes get en/de messages:
  - `reconcile.not_available`: "This account can't be reconciled. Only bank, cash, card and loan accounts in a currency can.";
  - `reconcile.no_pending`: "This reconciliation was finished or stopped, perhaps on another device.";
  - `reconcile.not_balanced`: "The difference must be zero to finish." (§6.1's copy);
  - `reconcile.balanced`: "There's no difference to book.".

  The first, second and fourth aren't in the spec, so they're open question 3.
- The history summaries `history.start_reconciliation` ("Started reconciling '{name}' to {date}"), `history.stop_reconciliation` ("Stopped reconciling '{name}'") and `history.finish_reconciliation` ("Reconciled '{name}' to {date}").

- [ ] **Step 1: Write the failing tests:**
  - one dispatch round trip per operation with a real session;
  - "decimals stay strings in `ReconcileSummaryDto`";
  - "`reconcile_page` with `limit: 501` returns the page-size error";
  - "`finish_reconciliation` unbalanced returns `reconcile.not_balanced`";
  - one HTTP test in `apps/server/tests` for `POST /api/v1/reconcile_summary` with the session cookie and CSRF header.
- [ ] **Step 2: Run** `cargo test -p ocash-api`. Expected: FAIL.
- [ ] **Step 3: Implement** the DTOs with `From` and `TryFrom` conversions in the style of `dto/history.rs`, then the operations, the messages, the summaries and the mock handlers.
- [ ] **Step 4: Run** `just gen`, then `cargo test -p ocash-api` and `cargo test -p ocash-server`. Expected: PASS.
- [ ] **Step 5: Run `just check`, then commit:** `FEAT-RECONCILE: reconcile operations in ocash-api`

### Task 5: Route, queries, and the statement dialog

**Files:**
- Create: `ui/src/features/reconcile/present.ts`, `queries.ts`, `StatementDialog.vue`, `testing.ts`
- Modify: `ui/src/shell/router.ts`, `ui/src/features/accounts/AccountView.vue`
- Test: `present.test.ts`, `StatementDialog.test.ts`, `ui/src/shell/router.test.ts`

**Interfaces:**
- Consumes: the Task 4 types; `ODialog`, `ODateInput`, `OAmountInput`, `OInlineMessage`; `parseAmount`.
- Produces:
  - `present.ts`:
    - `canReconcile(a: AccountDto, c: CommodityDto | undefined): boolean`;
    - `balanceLabel(a: AccountDto, expert: boolean): MessageKey` (`reconcile.balance.asset`, `reconcile.balance.liability`, or `expert.reconcile.balance`);
    - `tickedText(s: ReconcileSummaryDto, fmt): string`;
    - `expertHint(typed: string, a: AccountDto, fmt): string | null` (decision 2).
  - `queries.ts`:
    - `reconcileKeys` (all under `['reconcile', accountId]`);
    - `useReconcileStart(account, sign, today)`, `useReconcileSummary(account, includeLater)`;
    - `useReconcilePages(query: Ref<ReconcileQueryDto>)`, which returns `{ rows, total, matched, loadRange, isPending, isError, refetch }` with pages of 500;
    - `refreshReconcile(accountId)`, which invalidates the reconcile keys, this account's register keys, the sidebar and the accounts query (decision 14).
  - `StatementDialog.vue`: props `{ account: AccountDto }`. It emits `continued` after `start_reconciliation` succeeds, and `close`.
  - The route `/accounts/:accountId/reconcile`, with meta `{ state: 'open', titleKey: 'reconcile.title', view: 'reconcile' }`. `AccountView` renders `ReconcileView` for it (a stub in this task, filled in Task 6).

- [ ] **Step 1: Write the failing tests:**
  - `present.test.ts`:
    - "FEAT-RECONCILE-AC13: canReconcile is false for categories, groups, Equity and security accounts";
    - "the balance label follows the class, and expert mode reads 'Ending balance (debit positive)'";
    - "FEAT-RECONCILE-AC3: the ticked text reads '+€2,400.00 in · −€42.50 out'";
    - "the expert hint for a credit card reads 'Amount owed: €312.40' for '-312.40'".
  - `StatementDialog.test.ts`:
    - "FEAT-RECONCILE-AC1: in December 2026, date 30 Nov 2026, empty balance, 'Starting from €0.00, not reconciled before'";
    - "FEAT-RECONCILE-AC2: a credit card labels the field 'Amount owed on statement' and sends 312.40 with sign plain";
    - "FEAT-RECONCILE-AC7: a pending statement pre-fills the date and balance";
    - "FEAT-RECONCILE-AC10 / FEAT-HISTORY-AC13: the warning names €2,840.10 and €2,790.10, and Show changes closes the dialog and opens `/history?account=checking&reconciled_since=<since>`";
    - "the continue button needs a date and a balance; a parse error shows the field error";
    - "a failed save keeps the dialog open with the message".
  - `router.test.ts`: "/accounts/checking/reconcile resolves to the reconcile view".
- [ ] **Step 2: Run** `pnpm -C ui vitest run src/features/reconcile src/shell/router.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** them. The starting-point line uses `formatMoney` and `formatDate`.
- [ ] **Step 4: Run it again.** Expected: PASS.
- [ ] **Step 5: Run `just check`, then commit:** `FEAT-RECONCILE: statement dialog with the changed-start warning (AC1, AC2, AC7, AC10; FEAT-HISTORY AC13)`

### Task 6: The reconcile view

**Files:**
- Create: `ui/src/features/reconcile/ReconcileView.vue`, `ReconcileSummaryBar.vue`, `StopDialog.vue`
- Test: `ReconcileView.test.ts`, using `mountShell` with the `testing.ts` handlers

**Interfaces:**
- Consumes: Task 5; `OTable`, `ViewHeader`, `OCheckbox`, `OSwitch`, `OTextInput`, `OTooltip`, `OBadge`, `OEmptyState`, `OSkeleton`; `registerColumns`, `categoryCell`, `amountTone` and `RegisterAmount` from the register; `showUndoToast`.
- Produces:
  - the view at `/accounts/:accountId/reconcile`;
  - a `ReconcileOps` interface that Task 8's commands call: `toggle(row)`, `tickAll()`, `untickAll()`, `editStatement()`, `adjust()`, `finish()`, `later()`, `stop()`, `balanced(): boolean`, `focusedRow(): ReconcileRowDto | null`;
  - the view's own `includeLater` and `text` refs. Neither goes in the URL, and both reset when the view is left.

- [ ] **Step 1: Write the failing tests:**
  - "FEAT-RECONCILE-AC3: three rows in date order, the first two ticked, Ticked '+€2,400.00 in · −€42.50 out'".
  - "FEAT-RECONCILE-AC4: ticking −950.00 flips the box at once, then shows 'Balanced' with the success icon, and enables Finish".
  - "FEAT-RECONCILE-AC5: Finish opens the register with the toast 'Reconciled Checking to 30 Nov 2026.' and Undo".
  - "FEAT-RECONCILE-AC6: an unbalanced Finish is disabled with the tooltip 'The difference must be zero to finish.'".
  - "FEAT-RECONCILE-AC7: Back keeps the pending statement and opens the register" (no stop request is sent).
  - "FEAT-RECONCILE-AC8: Stop reconciling explains, then clears and shows Undo".
  - "FEAT-RECONCILE-AC11: the toggle shows later rows below the divider 'After the statement date', and sends `include_later`".
  - "FEAT-RECONCILE-AC12: Space toggles the focused row, and Tick all with a filter sends only the matching rows in one request".
  - "FEAT-RECONCILE-AC14: a USD account shows its amounts with the USD marker".
  - "FEAT-RECONCILE-AC16: Mod+Enter finishes when balanced, and does nothing otherwise".
  - "Space in the filter field types a space and ticks nothing".
  - "the empty list shows 'Nothing to reconcile up to this date…' with Add transaction".
  - "expert mode shows Debit and Credit columns".
  - "FEAT-RECONCILE: a reconciliation finished elsewhere returns to the register" (Review Focus 2): the summary handler fails with `reconcile.no_pending`. Expect one toast and the register route.
  - "a failed list shows Try again".
- [ ] **Step 2: Run** `pnpm -C ui vitest run src/features/reconcile/ReconcileView.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** §4, §6 and decisions 11 and 14.
  - The Difference uses `--o-text-xl` and semibold. At zero, it shows `success` with `circle-check` and "Balanced".
  - The tick column is an `OCheckbox` labelled with the row's description, for screen readers.
- [ ] **Step 4: Run it again.** Expected: PASS.
- [ ] **Step 5: Run `just check`, then commit:** `FEAT-RECONCILE: reconcile view with ticks, summary, finish, later and stop (AC3–AC5, AC7, AC8, AC11, AC12, AC14, AC16)`

### Task 7: Adding, editing and the adjustment

**Files:**
- Create: `ui/src/features/reconcile/AdjustmentDialog.vue`
- Modify: `ReconcileView.vue`, `ui/src/features/register/EntryRow.vue` and `use-entry.ts` (an optional `cleared?: boolean` prop, passed to `save_entry`)
- Test: `ReconcileView.test.ts`, `AdjustmentDialog.test.ts`, `ui/src/features/register/EntryRow.test.ts` (one test for the prop)

**Interfaces:**
- Consumes: `EntryRow` (new and edit modes), `account_targets` with `reconcile_adjustment`, and `add_reconcile_adjustment`.
- Produces: the toolbar's **Add transaction** (and `N`), `Enter` to edit a row, and **Add an adjustment…** next to the difference.

- [ ] **Step 1: Write the failing tests:**
  - "FEAT-RECONCILE-AC9: a transaction saved from the entry row is sent with `cleared: true`, and appears ticked and counted".
  - "Enter on a focused row opens the edit row in place; saving refetches the list and the summary".
  - "Esc in the entry row closes it without saving".
  - `AdjustmentDialog.test.ts`:
    - "FEAT-RECONCILE-AC6: 'Book the difference of €4.20 as a transaction?', no default category, the description 'Reconciliation adjustment', and the statement date shown; saving with Bank fees sends the request and closes";
    - "Save is disabled until a category is chosen";
    - "the category list holds only the targets the core returned".
  - `EntryRow.test.ts`: "`cleared` is sent with save_entry only when set".
- [ ] **Step 2: Run** `pnpm -C ui vitest run src/features/reconcile src/features/register/EntryRow.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** §5.
  - The entry row sits above the list, for this account, with the register's columns.
  - Drafts follow the register's rules. The reconcile view's draft route is the view's path, so the shell's draft list can return to it.
- [ ] **Step 4: Run it again.** Expected: PASS.
- [ ] **Step 5: Run `just check`, then commit:** `FEAT-RECONCILE: add, edit and adjust while reconciling (AC6, AC9)`

### Task 8: Commands, entry points, badge, journey, performance, and specs

**Files:**
- Create: `ui/src/features/reconcile/commands.ts`, `ReconcileView.perf.ts`, `e2e/tests/reconcile.spec.ts`
- Modify:
  - `ui/src/features/accounts/commands.ts` (`account.reconcile`, and the tree context menu after Show history);
  - `features/register/RegisterView.vue` (the overflow menu, first item) and `RegisterSummary.vue` (the badge);
  - `e2e/helpers/views.ts` (the reconcile view in the tour);
  - `crates/ocash-devtools/tests/refbook.rs`;
  - `specs/features/FEAT-RECONCILE.md` (open questions, and the status);
  - `specs/features/FEAT-HISTORY.md` (the status);
  - `specs/features/FEAT-ACCOUNTS.md` (the context menu order);
  - `docs/superpowers/plans/2026-12-05-roadmap.md`.
- Test: `ui/src/features/reconcile/commands.test.ts`, `ui/src/features/accounts/commands.test.ts`, `ui/src/features/register/RegisterView.test.ts`

**Interfaces:**
- Consumes: `ReconcileOps` (Task 6) and `canReconcile` (Task 5).
- Produces the commands of §8, all with the context `view:reconcile` except `account.reconcile`:
  - `account.reconcile`: global, available when `canReconcile`; its label follows decision 11;
  - `reconcile.toggle` (`Space`, a row focused, not in a text field);
  - `reconcile.tickAll` and `reconcile.untickAll`;
  - `reconcile.editStatement`;
  - `reconcile.adjust` (difference ≠ 0);
  - `reconcile.finish` (`Mod+Enter`, balanced);
  - `reconcile.later` and `reconcile.stop`.

- [ ] **Step 1: Write the failing tests:**
  - "FEAT-RECONCILE-AC13: account.reconcile isn't offered for a category, a group, an Equity account or a security account, in the palette, the tree menu and the register menu".
  - "account.reconcile reads 'Continue reconciling' while a statement is pending".
  - "the register's overflow menu lists Reconcile… first".
  - "the tree context menu lists Reconcile… after Show history".
  - "FEAT-RECONCILE-AC7: the register shows the badge 'Reconciliation in progress', and its Continue opens the reconcile view".
  - "the palette lists the reconcile commands only in the reconcile view, and reconcile.adjust only while the difference isn't zero".
- [ ] **Step 2: Run** `pnpm -C ui vitest run src/features/reconcile src/features/accounts/commands.test.ts src/features/register/RegisterView.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** the commands, the menus and the badge.
- [ ] **Step 4: Run it again.** Expected: PASS.
- [ ] **Step 5: Add the AC15 checks** (run by `just perf`, not by `just check`):
  - `ReconcileView.perf.ts`: "FEAT-RECONCILE-AC15: 5,000 rows render a bounded number of rows and fetch the first page only; a tick flips the box before the request resolves". In the style of `RegisterView.perf.ts`.
  - `refbook.rs`: an `#[ignore]` test that adds 5,000 unreconciled transactions to a copy of the reference book's busiest bank account, with a pending statement. It asserts that the first `reconcile_page` holds 500 rows, and prints the durations of that page, of `reconcile_summary`, and of one `set_cleared` followed by `reconcile_summary`. It doesn't fail on time (NFR-PERFORMANCE §4, as for FEAT-HISTORY AC19).
- [ ] **Step 6: Write `e2e/tests/reconcile.spec.ts`**, which needs a real browser and server:
  - one journey: Reconcile… from the register's menu; enter the statement; tick with `Space`; add a missing transaction from the entry row; Finish with `Mod+Enter`; see the toast; Undo.
  - "FEAT-RECONCILE-AC7: ticks and the pending statement made in one context are pre-filled in another (web mode)".

  Add the reconcile view to the `tour` in `views.ts`, which covers zoom, contrast and focus.
- [ ] **Step 7: Run** `just e2e tests/reconcile.spec.ts`, then `just e2e -g tour`. Expected: PASS.
- [ ] **Step 8: Specs and roadmap:**
  - Add to FEAT-RECONCILE's open questions, each with a proposal:
    1. Show transactions after the statement date changes the sums and what Finish reconciles (decision 5). Proposal: as built.
    2. The expert hint's copy (decision 2). Proposal: "Amount owed: {amount}" and "Balance: {amount}".
    3. The new error messages and history summaries (Task 4). Proposal: as built.
    4. The badge's Continue opens the view, while Reconcile… opens the dialog (decision 11). Proposal: as built.
  - In FEAT-ACCOUNTS' UX notes, add Reconcile… to the context menu order after Show history (decision 13). It's a consequence of FEAT-RECONCILE 1.2, and the change description says so.
  - Status: if every criterion has a passing test and no open question of the spec affects behaviour, move FEAT-RECONCILE and FEAT-HISTORY to `implemented` (AGENTS.md §3.1). Otherwise leave them `accepted`, and list what's missing in the change description.
  - In the roadmap, link this plan in M7d's row.
- [ ] **Step 9: Run `just check`, then commit:** `FEAT-RECONCILE: commands, entry points, badge, journey and specs (AC7, AC13, AC15, AC16)`

Before the branch is merged, run the full `just e2e` (AGENTS.md §4.2).
