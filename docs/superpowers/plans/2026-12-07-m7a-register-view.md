# M7a Register: view and row actions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `/accounts/<id>` becomes the register. It shows an account's transactions (or those of the account and its sub-accounts) in canonical order. Every row has its running balance, plain or expert columns, security columns, the "Upcoming" divider and voided rows. The view has the summary strip, the filter bar and the empty states, and it works for registers of any size. The row actions that don't need an edit row work too: delete, void, unvoid, mark as cleared, go to the other account, go to date and reverse order.

**Architecture:**
- **Core first.** Everything the register shows comes from the core:
  - rows and running balances, for one account or for a set of accounts;
  - amounts in display signs, the row status, voided amounts, and the implied price;
  - filtering, which never changes balances;
  - the summary;
  - the new `set_cleared` command.

  `register_page`, `register_go_to_date` and `register_position_of` take a `RegisterQuery` (scope, order, sign mode, filter) in place of `(account, order)`.
- **Storage:**
  - The register reads take a set of accounts. A set of one keeps today's checkpoint path.
  - A filtered page is computed from one search scan of the scope's rows, then balances at the matching positions.
  - No schema change: statement columns and reconcile states already exist (schema v1).
- **API:** every new or changed operation is in the `book` scope, so both transports route it through `call_book` with no transport code (ADR 0003). `just gen` regenerates the TS types.
- **UI:** `features/register/` holds:
  - the data composable `useRegister` (sparse pages around the visible range);
  - a pure presentation module;
  - `RegisterView.vue`, which `AccountView.vue` renders;
  - the row commands and `useTransactionActions` (mutations, toasts, Undo).

  `OTable` gains placeholder rows and a `range` event.

**Tech Stack:** the existing crates and UI. **No new dependency.** Accent folding uses `icu_normalizer`'s decomposition and canonical combining class data, which is already a dependency.

**Spec:**
- Main spec: `specs/features/FEAT-REGISTER.md` (§1–4, §8–12, the Commands table, AC1, AC4, AC5, AC11–AC15, AC19, AC21, AC22, AC24–AC28, AC30).
- `specs/features/FEAT-ACCOUNTS.md` §4.5 and AC20.
- Read together with:
  - `specs/domain/DOM-TRANSACTION.md` rules 9, 11, 13–15, 18 and 19;
  - `specs/domain/DOM-ACCOUNT.md` rules 15–17;
  - `specs/domain/DOM-DATA-MODEL.md` §3.3 (checkpoints);
  - `specs/nfr/NFR-PERFORMANCE.md` §3 and §4 (P1);
  - `specs/nfr/NFR-I18N.md` §3 and §8.3;
  - `specs/ux/UX-DESIGN-SYSTEM.md` §3.3 and §11 (`OTable`);
  - `specs/ux/UX-APP-SHELL.md` §3.6, §4.1, §5 and §7;
  - `specs/ux/UX-PRINCIPLES.md` P3, P5, P8 and AC5.

### How M7 is split

M7 is three milestones, each with its own plan written when the previous one is done, as M6 was:

| Milestone | Builds | Criteria |
|-----------|--------|----------|
| **M7a Register: view and row actions** (this plan) | Register view, columns, signs, summary, filters, sub-accounts, large registers, delete, void, unvoid, cleared, go to other account, go to date | see the table below |
| **M7b Register: entering and editing** | Entry row, QuickFill, split editor, other commodities, edit, Esc, drafts, reconciled warning, duplicate, "Create category", disconnected state | FEAT-REGISTER AC2, AC3, AC6–AC10, AC16–AC18, AC20, AC23, AC29, and the rest of AC1, AC4, AC21, AC24 and AC27. FEAT-ACCOUNTS becomes `implemented`. |
| **M7c Reconcile** | Statement dialog, reconcile view, ticks, adjustment, finish, pause, stop | FEAT-RECONCILE AC1–AC16 |

### Acceptance criteria in M7a

| Spec | Done in M7a | Partly (finished in M7b) |
|------|-------------|--------------------------|
| FEAT-REGISTER | AC5, AC11, AC12, AC13, AC14, AC15, AC19, AC22, AC25, AC26, AC28, AC30 | **AC1**: the empty state and summary are here, but "Add transaction" needs the entry row, so it's in M7b. **AC4**: the −312,40 € balance and the stored −20.00 charge shown as −20,00 are here; the default direction "Charge" for a new entry is in M7b. **AC21**: the sub-account view and the placeholder toggle are here; "a new entry requires picking a descendant" is in M7b. **AC24**: the Debit/Credit columns and the raw balance are here; the split editor is in M7b. **AC27**: the keyboard and palette for this plan's actions are here; the rest is in M7b. |
| FEAT-ACCOUNTS | AC20 | FEAT-ACCOUNTS stays `accepted` until M7b adds "Create category…" (FEAT-REGISTER 5.7). |
| UX-PRINCIPLES | AC3 for transactions (delete and void toasts with Undo) | — |

### Decisions this plan makes (raise any you disagree with at review)

1. **The register query.** `RegisterQuery { scope: RegisterScope, order, sign: SignMode, filter: Option<RegisterFilter> }` with `RegisterScope { account, include_subaccounts: bool }`.
   - For a placeholder account, the core always includes sub-accounts, whatever the flag says (§8.2).
   - The scope's accounts are the account plus, when included, all its descendants, hidden ones too.
   - `SignMode` is the existing one from `queries/sidebar.rs`. `Plain` negates Income and Equity (§4.2, DOM-ACCOUNT rule 17); `Expert` gives raw debit-positive signs. All descendants share the account's class (DOM-ACCOUNT), so one sign rule fits the whole scope.
2. **Row contents.** `RegisterEntry` becomes:
   - `transaction: Transaction`;
   - `amounts: Vec<Money>`: the sum of the scope's split amounts **per commodity**, in display signs, ordered by commodity id. In a single-commodity scope this is always exactly one entry, zero included.
   - `balance: Option<Decimal>`: the running balance in display signs. It's `None` when the scope's accounts don't share one commodity (§8.3).
   - `status: RowStatus { NotReconciled, Cleared, Reconciled }`: the lowest state among the scope's splits in the transaction. Reconciled only if all are Reconciled; Cleared if all are Cleared or Reconciled. The status icon and the status filter both use it.
   - `voided_amounts: Vec<Money>`: for a voided transaction, the scope's original amounts from the void record, summed per commodity in display signs. Otherwise empty.
   - `security: Option<SecurityColumns { value: Decimal, price: Option<Decimal> }>`: only when the scope's commodity is a security.
     - `value` is the sum of the scope's split values, in the transaction currency, display signs.
     - `price` is `|value| / |amount|`, rounded `HalfEven` to `PRICE_DIGITS` significant digits, like `transaction_prices` does (DOM-TRANSACTION rule 11). It's `None` when either is zero.

   The UI sums nothing and divides nothing.
3. **Mixed-commodity scopes** (§8.3): `balance` is `None` on every row. The UI then hides the Balance column and shows each entry of `amounts` with its commodity marker. The summary gives totals per commodity.
4. **Filtering lives in the core:** `RegisterFilter { from: Option<Date>, to: Option<Date>, text: Option<String>, amount: Option<Decimal>, status: Option<RowStatus> }`.
   - **Period:** the UI turns Period into `from`/`to`. That's calendar arithmetic with the book's `fiscal_year_start` for the "Fiscal year" variants, not accounting.
   - **Text** matches with `search_key` containment against: the description, the number, any split's memo, and the names of the transaction's accounts outside the scope.
   - **Amount text:** when the UI's `parseAmount` accepts the filter text in the scope's commodity, the UI also sends `amount`. The row then matches if any of its `amounts`, or any split value, has that magnitude. So a row matches when the text matches **or** the amount matches.
   - **Status** matches `RowStatus` exactly. "Not cleared" is `NotReconciled`.
   - **Balances are never filtered:** they are the balances over the complete history (§9.2). The page returns `total` (all rows) and `matched` (rows that pass the filter).
5. **`search_key(s)`** in `ocash-domain/src/text.rs`: NFD, drop every code point whose canonical combining class isn't 0, then full case folding. It's the core's counterpart of the UI's `normalise` (NFR-I18N 8.3). The two differ only in edge cases (spacing marks with combining class 0, `ß` folding to `ss`). Matching always happens in the core, so the difference is never visible as a disagreement.
6. **Filtered pages in storage:**
   - `register_search_rows(accounts, from, to)` returns, in canonical order, one `SearchRow` per row in the date range. Each carries its canonical position, the transaction id, number, description, memos, the ids of the accounts outside the scope, the per-account amounts in scope, the split values, and the states.
   - The app filters those rows, slices the page, and asks `register_rows_at(accounts, positions)` for the balances.
   - `register_rows_at` seeds the first position from the per-account checkpoints, then scans the scope's split amounts sequentially up to the last position, adding in Rust (SQL never adds decimals, DOM-DATA-MODEL §1.3).
   - NFR-PERFORMANCE §3 forbids new caches without a missed budget, so nothing is cached. Filter speed is checked by using the app with the reference book (NFR-PERFORMANCE §4: no new hot-path test).
7. **Unfiltered pages of a set of accounts** use the same two calls with the whole range. A set of one keeps today's `register_rows` checkpoint path, so P1 doesn't change.
8. **`register_summary(scope, sign, today) -> RegisterSummary`**:
   - `balance: Vec<Money>`: as of `today`, per commodity;
   - `cleared: Vec<Money>`: the sum of splits that are Cleared or Reconciled. It's empty for Income and Expense scopes, which are categories (§1.3);
   - `including_upcoming: Option<Vec<Money>>`: `Some` only when a row is dated after `today`;
   - `has_numbers: bool`: any row in the scope has a number. This drives the Number column (§3.1), because the UI only sees loaded pages;
   - `mixed: bool`.

   `today` is the device's local date, as `sidebar_balances` already takes it.
9. **`set_cleared(account, transactions: Vec<TransactionId>, cleared: bool)`** is one command with one history entry:
   - For each transaction, it sets every split of `account` to `Cleared` (when `cleared`) or `NotReconciled`.
   - If any of those splits is `Reconciled`, it refuses with `transaction.reconciled_not_toggled` and changes nothing.
   - Summary keys: `history.mark_cleared` and `history.mark_not_cleared`, with `count`, and `description` when there is one transaction.
   - It uses the existing `replace` path, so the derived prices stay untouched.
   - The register sends one transaction. M7c's Tick all sends many through the same command (FEAT-RECONCILE 4.6).
10. **The status of a row in a sub-account register** acts on the splits of the row's own account. `C` is available only when the row has splits in exactly one account of the scope. Otherwise it's unavailable, with the explanation "This transaction touches several of these accounts. Open one of them to change it."
11. **The selection lives in the URL.**
    - Selecting a row `router.replace`s to `/accounts/<id>/transactions/<txn>`, and opening that URL selects and scrolls to the row (`register_position_of`).
    - So `J` pushes the other account's transaction URL, and Back returns to the same selection (AC19).
    - A transaction id the register doesn't contain falls back to `/accounts/<id>`, without an error.
12. **The register's per-device preferences** are added to `Prefs`:
    - `registerOrder: 'newest_first' | 'oldest_first'` (default `newest_first`), for the whole app (§2.2);
    - `includeSubaccounts: Record<string, boolean>` (default `{}`), keyed by account id (§8.1). Entries for deleted accounts are harmless and are dropped on load once there are more than 500.

    Filters live in a session-only Pinia store `registerFilters`, keyed by account id (§9.3).
13. **Upcoming** means `post_date > localToday()`, the same `today` as the summary request. The UI compares two date strings to place the divider, which is not accounting.
14. **Category cell** (§3.1, §3.2), from the transaction's splits outside the scope and the accounts list:
    - one other account: its name, with the parent path as tooltip. In plain mode, an opening-balance account reads "Starting balance" (FEAT-ACCOUNTS §4.5, AC20);
    - more than one: "Several categories ({count})" when all are Income or Expense, otherwise "Several accounts ({count})";
    - expert mode: the full name, or "– split transaction –";
    - none (all splits in the scope, e.g. a transfer between two sub-accounts): "Within these accounts".

      The spec doesn't cover this last case. Task 10 adds it to FEAT-REGISTER's open questions.
15. **"Add transaction" and Reconcile… aren't in M7a.** The header's primary action and the empty state's button arrive with the entry row in M7b, and Reconcile… arrives in M7c. The overflow menu holds only what works.
16. **"Show history" is left out until FEAT-HISTORY exists.** The overflow menu's *Show history* and `transaction.history` need a history view, and FEAT-HISTORY is only planned. Task 10 adds an open question to FEAT-REGISTER proposing to hide them until then, as was done for "Import…" (resolved question 7). FEAT-RECONCILE's "Show changes" (AC10) has the same dependency, and M7c's plan must settle it.
17. **The row height is fixed**, so the virtualiser stays exact: one line, plus the memo line when a row has one. `OTable` keeps measuring rows as it does today.
18. **No collator yet.** The M5 plan expected the ICU4X collator to arrive with "sort by description" in M7. FEAT-REGISTER has no such sort: only date order, and sorting across transactions is FEAT-SEARCH. The collator waits for FEAT-SEARCH.

## Global Constraints

- **Layers:** the UI does no accounting (CLAUDE.md §5.4). Balances, sums, signs per class, the row status, voided amounts, prices and filter matches all come from the core. The UI only chooses labels, colours and columns.
- **Money:** decimals stay strings in the UI (`DecimalText`). No `number` for amounts (ESLint already enforces it).
- **Commands:** every change is one application command with one history entry. Every toast for an undoable action offers **Undo**, which calls `useUndoRedo().undo()`. No `OConfirmDialog` (UX-PRINCIPLES P5), so `ALLOWED_CONFIRM_USERS` doesn't change.
- **Copy:** every user-visible string is a catalog key in `en.json` and `de.json`, with a translator note for placeholders. The English source texts are FEAT-REGISTER's, verbatim, including:
  - "Balance", "Cleared", "Including upcoming", "Upcoming", "Voided", "Amount ({currency})", "Several categories ({count})", "Several accounts ({count})", "– split transaction –";
  - "No transactions yet.", "No transactions match these filters.", "Clear filters", "Showing {shown} of {total} transactions";
  - "Why are you voiding this transaction?", "Deleted transaction '{description}'", "Unvoid this transaction to edit it.", "Reconciled transactions are changed during reconciliation.";
  - "Balances aren't shown because these accounts use different currencies.";
  - the direction labels of §4.1, and every command label of the Commands table that this plan registers.
- **Plain mode:** no forbidden term in any new key (UX-PRINCIPLES-AC5; the lint already runs). "Debit", "Credit", "Transfer", "R" and "– split transaction –" exist only under `expert.`-prefixed keys.
- **Errors:** inline, with a next step, never raw codes (UX-PRINCIPLES P8). `transaction.reconciled_not_toggled` gets en/de messages; the catalog check enforces it through `message-keys.json`.
- **Keyboard:** single-key shortcuts (`C`, `J`, `F`) follow UX-APP-SHELL 7.1 and the `singleKeyShortcuts` preference. The existing keyboard model already ignores them in text fields.
- **Tests:**
  - Test-first at the unit, component or integration layer (AGENTS.md §4.2).
  - End-to-end tests only in Task 10.
  - `just check` once per task, before committing.
- **Commits:** start with `FEAT-REGISTER:` (or `FEAT-ACCOUNTS:` for AC20) and end with the session's attribution lines.

## Review Focus

1. **A transfer between two accounts of the same scope** (Food › Groceries → Food › Restaurants, with Include sub-accounts on in Food).
   - Expected: one row, with an amount of 0 and an unchanged running balance. The Category cell reads "Within these accounts". The row is counted once in `total`.
   - Task 1 pins it with `subaccount_register_nets_a_transfer_inside_the_scope`. Task 6 pins the cell with "transfer inside the scope reads Within these accounts".
2. **A filter matching rows on both sides of a checkpoint** (positions 1,020–1,030 of a long account), and a filtered page whose rows are years apart.
   - Expected: every balance equals the unfiltered balance at the same row.
   - Task 2 pins it with `filtered_balances_equal_unfiltered_across_checkpoints`, a property test over random filters.
3. **A voided transaction inside a filter or a sub-account scope.**
   - Expected: it contributes zero, it shows its original amount struck through, and it still matches text and its original amount.
   - Task 2 pins it with `voided_rows_match_by_original_amount`.
4. **Undo after delete when the deleted row was selected.**
   - Expected: the row comes back with its id. The URL selection, still pointing at it, selects it again. No "not found" flash appears.
   - Task 9 pins it with "delete then Undo selects the restored row".
5. **`C` on a split transaction whose splits in this account have mixed states** (one Cleared, one NotReconciled).
   - Expected: the row shows Not cleared (the lowest state), and `C` sets all of them to Cleared. Pressing `C` again sets all of them back to NotReconciled.
   - Task 3 pins it with `set_cleared_sets_every_split_of_the_account`.

---

## File structure

Rust (new or changed):

| File | Responsibility |
|------|----------------|
| `crates/ocash-domain/src/text.rs` | `search_key` |
| `crates/ocash-app/src/queries/register.rs` | `RegisterQuery`, `RegisterScope`, `RegisterFilter`, `RowStatus`, entries, pages, filtering, positions, `register_summary` |
| `crates/ocash-app/src/commands/transaction.rs` | `set_cleared` |
| `crates/ocash-app/src/{ports.rs,error.rs,summary.rs}` | Set-of-accounts register reads, `SearchRow`, `own_balance_as_of`, `state_balances`, `has_rows_after`, `has_numbers`; error code and history keys |
| `crates/ocash-storage-sqlite/src/{checkpoint.rs,store.rs,sql/queries.rs,repo/transaction.rs}` | The storage side of the above |
| `crates/ocash-api/src/dto/{register.rs,requests.rs}`, `operations.rs`, `dispatch.rs` | DTOs and operations |
| `crates/ocash-devtools/tests/hot_paths.rs` | P1 uses `RegisterQuery` |

UI (new unless marked):

| File | Responsibility |
|------|----------------|
| `ui/src/design-system/components/OTable.vue` (changed) | Placeholder rows, `range` event, `scrollToKey` |
| `ui/src/features/register/use-register.ts` | Sparse pages around the visible range, summary, invalidation keys |
| `ui/src/features/register/present.ts` | Direction labels, tint, category cell, status icon, columns per mode and scope |
| `ui/src/features/register/period.ts` | Period → `from`/`to` (calendar, fiscal year) |
| `ui/src/features/register/RegisterView.vue` | Header, summary strip, filter bar, table, divider, states |
| `ui/src/features/register/RegisterSummary.vue`, `FilterBar.vue`, `VoidDialog.vue`, `GoToDateDialog.vue` | The parts of the view |
| `ui/src/features/register/actions.ts` | `useTransactionActions`: delete, void, unvoid, set cleared, with toasts and Undo |
| `ui/src/features/register/commands.ts` | The `transaction.*` and `register.*` commands of this plan |
| `ui/src/stores/register-filters.ts` | Session-only filters per account |
| `ui/src/stores/prefs.ts` (changed) | `registerOrder`, `includeSubaccounts` |
| `ui/src/features/accounts/AccountView.vue` (changed) | Renders `RegisterView` |
| `ui/src/i18n/locales/{en,de}.json`, `ui/src/i18n/notes.json` (changed) | Copy |

---

### Task 1: Registers over a set of accounts, with display rows

**Files:**
- Modify: `crates/ocash-domain/src/text.rs`, `crates/ocash-app/src/queries/register.rs`, `crates/ocash-app/src/ports.rs`, `crates/ocash-storage-sqlite/src/{checkpoint.rs,store.rs,sql/queries.rs}`, `crates/ocash-devtools/tests/hot_paths.rs`
- Test: `crates/ocash-domain/tests/text.rs` (new), `crates/ocash-app/tests/register.rs`, `crates/ocash-storage-sqlite/tests/checkpoint.rs`

**Interfaces:**
- Consumes: `SignMode` (`queries/sidebar.rs`), `AccountTree::descendants`, `round_significant`, `PRICE_DIGITS`, `RoundingRule::HalfEven`.
- Produces:
  - `pub fn search_key(s: &str) -> String` in `ocash_domain::text`.
  - In `queries/register.rs`:
    - `pub struct RegisterScope { pub account: AccountId, pub include_subaccounts: bool }`;
    - `pub enum RowStatus { NotReconciled, Cleared, Reconciled }`;
    - `pub struct SecurityColumns { pub value: Decimal, pub price: Option<Decimal> }`;
    - `pub struct RegisterQuery { pub scope: RegisterScope, pub order: RegisterOrder, pub sign: SignMode, pub filter: Option<RegisterFilter> }`. `RegisterFilter` is defined here, but filtering is Task 2; this task treats `Some` as `None`.
    - `pub struct RegisterEntry { pub transaction: Transaction, pub amounts: Vec<Money>, pub balance: Option<Decimal>, pub status: RowStatus, pub voided_amounts: Vec<Money>, pub security: Option<SecurityColumns> }`;
    - `pub struct RegisterPage { pub total: u64, pub matched: u64, pub offset: u64, pub rows: Vec<RegisterEntry> }`. Without a filter, `matched == total`.
    - `BookSession::register_page(&self, q: &RegisterQuery, offset: u64, limit: u32) -> Result<RegisterPage, AppError>`;
    - `BookSession::register_go_to_date(&self, q: &RegisterQuery, date: Date) -> Result<u64, AppError>`;
    - `BookSession::register_position_of(&self, q: &RegisterQuery, txn: TransactionId) -> Result<Option<u64>, AppError>`;
    - `pub(crate) fn scope_accounts(r: &dyn StoreRead, scope: &RegisterScope) -> Result<ScopeInfo, AppError>`, where `ScopeInfo { accounts: Vec<AccountId>, class: AccountClass, commodities: Vec<CommodityId>, security: bool }`.
  - `StoreRead`: `register_len`, `register_rows`, `register_position_of_date` and `register_position_of_txn` take `accounts: &[AccountId]`. For more than one account, `register_rows` returns `RegisterRow.amount` as the sum over the set (meaningful only when they share a commodity), and the app discards it when `mixed`.

- [ ] **Step 1: Write the failing tests**

`crates/ocash-domain/tests/text.rs`:
```rust
#[test]
fn search_key_folds_case_and_accents() {
    assert_eq!(search_key("Café"), search_key("cafe"));
    assert_eq!(search_key("CAFE\u{301}"), "cafe");
    assert_eq!(search_key("Straße"), "strasse");
    assert_eq!(search_key("REWE Markt"), "rewe markt");
}
```

`crates/ocash-app/tests/register.rs` (extend; reuse its book builders):
```rust
#[test]
fn feat_register_ac4_credit_card_balance_is_negative_in_plain_signs() {
    // Visa (liability/credit_card): charge -312.40 (Visa split -312.40, Groceries +312.40),
    // then a charge of 20.00 → Plain page rows: amounts [-20.00], balance -332.40; previous row balance -312.40
}

#[test]
fn feat_register_ac5_expense_register_shows_spent_positive() {
    // Groceries rows in Plain: purchase +42.50, refund -10.00 (balances 42.50, 32.50)
}

#[test]
fn income_register_negates_in_plain_and_not_in_expert() {
    // Salary: 2400.00 received → Plain amounts [+2400.00]; Expert amounts [-2400.00]
}

#[test]
fn feat_register_ac12_voided_row_has_zero_effect_and_its_original_amount() {
    // Checking: -42.50 voided between two others → amounts [0.00], voided_amounts [-42.50],
    // balance equals the previous row's balance
}

#[test]
fn row_status_is_the_lowest_state_of_the_scopes_splits() {
    // one txn with two Checking splits: Cleared + NotReconciled → NotReconciled;
    // Cleared + Reconciled → Cleared; Reconciled + Reconciled → Reconciled
}

#[test]
fn feat_register_ac21_subaccount_register_shows_the_total_balance() {
    // Expenses › Food (group, not placeholder) 10.00, child Groceries 42.50 and 7.50
    // include_subaccounts: true → 3 rows, balances 10.00 / 52.50 / 60.00 (oldest first), total 3
    // include_subaccounts: false → 1 row
}

#[test]
fn placeholder_register_always_includes_subaccounts() {
    // placeholder Food with child Groceries, include_subaccounts: false → Groceries' rows are listed
}

#[test]
fn subaccount_register_nets_a_transfer_inside_the_scope() {
    // Groceries → Restaurants 5.00 under Food: one row, amounts [0.00], balance unchanged, total counts it once
}

#[test]
fn mixed_commodity_scope_has_no_balance_and_amounts_per_commodity() {
    // Assets › Savings (EUR) and Assets › Savings US (USD), Include on in Assets →
    // every balance None; a row with both a EUR and a USD split in scope has two amounts (by commodity id)
}

#[test]
fn feat_register_ac25_security_row_has_shares_value_and_price() {
    // VWCE (scale 4) bought: Depot +5.0000 VWCE for value +1000.00 EUR → amounts [5.0000 VWCE],
    // security { value: 1000.00, price: Some(200) }, balance (shares held) 5.0000
}

#[test]
fn register_query_on_a_missing_account_is_not_found() {}
```

`crates/ocash-storage-sqlite/tests/checkpoint.rs`:
```rust
#[test]
fn set_register_rows_match_a_naive_sum_across_checkpoints() {
    // two accounts with 1,500 splits each, interleaved dates: rows of the set at offsets
    // 0, 1023, 1024, 2999 equal a naive running sum over all their splits in canonical order
}
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-domain --test text && cargo test -p ocash-app --test register && cargo test -p ocash-storage-sqlite --test checkpoint`
Expected: compile errors (`search_key`, `RegisterQuery` and `RegisterScope` missing).

- [ ] **Step 3: Implement**
  - `search_key`: decompose with `icu_normalizer::DecomposingNormalizer::new_nfd()`, drop chars with `CanonicalCombiningClassMap::new().get(c) != 0`, then `CaseMapper::new().fold_string`.
  - Storage, set of accounts:
    - Distinct `(ord_post_date, ord_entered_at, txn_id)` over `account_id IN (…)`. A set of one keeps the existing statements.
    - The balance before a page is the sum, over the accounts, of `balance_before(account, first_key)`. Then add the page's amounts in Rust.
  - App:
    - Resolve the scope with `scope_accounts`.
    - Build entries from rows and transactions.
    - Apply the sign: negate amounts, balances, values and voided amounts for Income and Equity in `Plain`.
    - Compute `status`, `voided_amounts` and `security` in Rust.
  - Update `hot_paths.rs` P1 to build a `RegisterQuery { scope: { account, include_subaccounts: false }, order: NewestFirst, sign: Plain, filter: None }`.

- [ ] **Step 4: Run them, expecting a pass**

Run: `cargo test -p ocash-domain && cargo test -p ocash-app && cargo test -p ocash-storage-sqlite && cargo test -p ocash-devtools --no-run`. Expected: PASS (P1 compiles; it runs only under `just perf`).

- [ ] **Step 5: Commit**: `FEAT-REGISTER: registers over sub-accounts with display rows in the core (AC4, AC5, AC12, AC21, AC25 core)`

---

### Task 2: Filtering with full-history balances

**Files:**
- Modify: `crates/ocash-app/src/queries/register.rs`, `crates/ocash-app/src/ports.rs`, `crates/ocash-storage-sqlite/src/{checkpoint.rs,store.rs,sql/queries.rs}`
- Test: `crates/ocash-app/tests/register.rs`, `crates/ocash-app/tests/properties.rs`

**Interfaces:**
- Consumes: Task 1's query types and `search_key`.
- Produces:
  - `pub struct RegisterFilter { pub from: Option<Date>, pub to: Option<Date>, pub text: Option<String>, pub amount: Option<Decimal>, pub status: Option<RowStatus> }`. `text` is trimmed, and empty means none.
  - `pub struct SearchRow { pub position: u64, pub transaction: TransactionId, pub number: Option<String>, pub description: String, pub memos: Vec<String>, pub other_accounts: Vec<AccountId>, pub amounts: Vec<(AccountId, Decimal)>, pub values: Vec<Decimal>, pub states: Vec<ReconcileState>, pub voided: bool }`. For a voided row, `amounts` and `values` are the originals from `void_amount`/`void_value`. Its `Debug` is redacted like `RegisterRow`'s.
  - `StoreRead::register_search_rows(&self, accounts: &[AccountId], from: Option<Date>, to: Option<Date>) -> Result<Vec<SearchRow>, AppError>`, in canonical order, with positions in the unfiltered register.
  - `StoreRead::register_rows_at(&self, accounts: &[AccountId], positions: &[u64]) -> Result<Vec<RegisterRow>, AppError>`. `positions` are ascending and canonical. It seeds from checkpoints at the first position, then scans sequentially (decision 6).
  - With a filter: `register_page` pages over the matching rows (`matched`), `register_go_to_date` returns the display position among matching rows, and `register_position_of` returns `None` for a row the filter hides.

- [ ] **Step 1: Write the failing tests**

`tests/register.rs`:
```rust
#[test]
fn feat_register_ac22_filter_keeps_full_history_balances() {
    // Checking: 40 rows over 2025–2026, 3 of them "REWE Markt" in Nov 2026.
    // filter { from: 2026-11-01, to: 2026-11-30, text: "rewe" } → matched 3, total 40;
    // each row's balance == the balance of the same transaction in the unfiltered page
}

#[test]
fn text_matches_memo_number_and_other_account_name_accent_insensitively() {
    // memo "Wöchentlich" matches "wochent"; number "1042" matches "104";
    // other account "Café Central" matches "cafe"; this account's own name doesn't match
}

#[test]
fn amount_filter_matches_magnitude() {
    // amount Some(42.50) matches the -42.50 row and a split value of 42.50 in a three-split row
}

#[test]
fn status_filter_uses_the_row_status() {} // Cleared filter: only rows whose status is Cleared

#[test]
fn voided_rows_match_by_original_amount() {
    // voided -42.50 "REWE" matches text "rewe" and amount 42.50; its balance is the previous row's
}

#[test]
fn go_to_date_and_position_of_respect_the_filter() {
    // filter text "rewe": go_to_date(2026-11-15) → position among matches; a non-matching txn → None
}
```

`tests/properties.rs`:
```rust
proptest! {
    #[test]
    fn filtered_balances_equal_unfiltered_across_checkpoints(seed in any::<u64>(), keep in 1u8..8) {
        // 1,200 random splits in one account (crossing the 1,024 checkpoint);
        // filter by status/text so roughly 1 in `keep` rows match;
        // every filtered row's balance equals the unfiltered row's balance with the same txn id
    }
}
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-app --test register --test properties`
Expected: FAIL (filters ignored, so `matched == total`).

- [ ] **Step 3: Implement**
  - Storage: one SELECT over `split` joined to `txn`, restricted to the scope's accounts and the date range, in canonical order. The memos, out-of-scope accounts, values and states of each transaction come from a second SELECT over its splits, in batches of 500 ids.
    - The position is the row's index plus the number of rows before `from` (`register_position_of_date` of the day before).
  - `register_rows_at`: decision 6.
  - App: fold `text` once with `search_key`. Match lazily (description first). Collect the matching positions, then page and reverse them for `NewestFirst`.

- [ ] **Step 4: Run them, expecting a pass**

Run: `cargo test -p ocash-app && cargo test -p ocash-storage-sqlite`. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-REGISTER: filtering that keeps full-history balances (AC22 core)`

---

### Task 3: Register summary and `set_cleared`

**Files:**
- Modify: `crates/ocash-app/src/queries/register.rs`, `crates/ocash-app/src/commands/transaction.rs`, `crates/ocash-app/src/{ports.rs,error.rs,summary.rs}`, `crates/ocash-storage-sqlite/src/{checkpoint.rs,store.rs,sql/queries.rs}`
- Test: `crates/ocash-app/tests/register.rs`, `crates/ocash-app/tests/transactions.rs`

**Interfaces:**
- Consumes: `scope_accounts`, `replace`.
- Produces:
  - `pub struct RegisterSummary { pub balance: Vec<Money>, pub cleared: Vec<Money>, pub including_upcoming: Option<Vec<Money>>, pub has_numbers: bool, pub mixed: bool }`, and `BookSession::register_summary(&self, scope: &RegisterScope, sign: SignMode, today: Date) -> Result<RegisterSummary, AppError>` (decision 8).
  - `StoreRead::own_balance_as_of(&self, account: AccountId, date: Date) -> Result<Decimal, AppError>`, which exposes the existing private `balance_as_of`.
  - `pub struct StateBalances { pub cleared: Decimal, pub reconciled: Decimal }` and `StoreRead::state_balances(&self, account: AccountId) -> Result<StateBalances, AppError>`. Voided splits count as zero. M7c uses `reconciled` for its starting balance.
  - `StoreRead::has_rows_after(&self, accounts: &[AccountId], date: Date) -> Result<bool, AppError>` and `StoreRead::has_numbers(&self, accounts: &[AccountId]) -> Result<bool, AppError>`.
  - `BookSession::set_cleared(&self, origin: Origin, account: AccountId, transactions: &[TransactionId], cleared: bool) -> Result<Committed<Vec<Transaction>>, AppError>` (decision 9).
  - Error code `transaction.reconciled_not_toggled`.
  - Summary keys `history.mark_cleared` and `history.mark_not_cleared`, with params `count`, plus `description` when `count` is 1.

- [ ] **Step 1: Write the failing tests**

`tests/register.rs`:
```rust
#[test]
fn feat_register_ac11_summary_separates_upcoming() {
    // today 2026-12-07; Checking 100.00 on 12-06, -20.00 on 12-07, -50.00 on 12-14
    // → balance [80.00], including_upcoming Some([30.00]); without the 12-14 row → None
}

#[test]
fn feat_register_ac1_empty_account_summary_is_zero() {
    // new Checking (EUR) → balance [0.00 EUR], cleared [0.00 EUR], including_upcoming None, has_numbers false
}

#[test]
fn cleared_sums_cleared_and_reconciled_and_is_empty_for_categories() {
    // Checking: +2400 Cleared, -42.50 Reconciled, -950 NotReconciled → cleared [2357.50];
    // Groceries summary → cleared []
}

#[test]
fn summary_of_a_mixed_scope_is_per_commodity() {} // mixed true; balance has a EUR and a USD entry

#[test]
fn has_numbers_reflects_any_row_with_a_number() {}
```

`tests/transactions.rs`:
```rust
#[test]
fn feat_register_ac15_set_cleared_toggles_and_undoes() {
    // Checking split NotReconciled → set_cleared(Checking, [t], true): Cleared, one history entry,
    // summary history.mark_cleared {count: 1, description}; set_cleared(.., false) → NotReconciled;
    // the other account's split state is untouched
}

#[test]
fn set_cleared_sets_every_split_of_the_account() {
    // two Checking splits, Cleared + NotReconciled → both Cleared; again with false → both NotReconciled
}

#[test]
fn set_cleared_refuses_a_reconciled_split() {
    // Reconciled split → Err transaction.reconciled_not_toggled; nothing changed, no history entry
}

#[test]
fn set_cleared_on_many_transactions_is_one_entry() {} // 3 txns → one entry, count 3
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-app --test register --test transactions`
Expected: compile errors (`register_summary`, `set_cleared` missing).

- [ ] **Step 3: Implement**
  - `state_balances`: one SELECT of `amount, reconcile_state` for the account where the state isn't `not_reconciled` and `void_amount IS NULL`, summed in Rust.
  - `set_cleared`: for each transaction, clone it and set the account's splits. Refuse on Reconciled. Then `replace` and record all the changes in one `command`.

- [ ] **Step 4: Run them, expecting a pass**

Run: `cargo test -p ocash-app && cargo test -p ocash-storage-sqlite`. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-REGISTER: register summary and set_cleared in the core (AC1, AC11, AC15 core)`

---

### Task 4: API operations and generated types

**Files:**
- Modify: `crates/ocash-api/src/dto/{register.rs,requests.rs}`, `crates/ocash-api/src/{operations.rs,dispatch.rs,message_keys.rs}`, `ui/src/api/generated/*` (by `just gen`), `ui/src/api/mock.ts`
- Test: `crates/ocash-api/tests/dispatch.rs`, `crates/ocash-api/tests/contract.rs`, `crates/ocash-api/tests/message_keys.rs`

**Interfaces:**
- Consumes: Tasks 1–3.
- Produces (TS names as generated):
  - `RegisterScopeDto { account: IdText, include_subaccounts: boolean }`;
  - `RowStatusDto = 'not_reconciled' | 'cleared' | 'reconciled'`;
  - `RegisterFilterDto { from: DateText | null, to: DateText | null, text: string | null, amount: DecimalText | null, status: RowStatusDto | null }`;
  - `RegisterQueryDto { scope: RegisterScopeDto, order: RegisterOrderDto, sign: SignModeDto, filter: RegisterFilterDto | null }`;
  - `RegisterEntryDto { transaction: TransactionDto, amounts: MoneyDto[], balance: DecimalText | null, status: RowStatusDto, voided_amounts: MoneyDto[], security: { value: DecimalText, price: DecimalText | null } | null }`;
  - `RegisterPageDto { total: u64, matched: u64, offset: u64, rows: RegisterEntryDto[] }`;
  - `RegisterSummaryDto { balance: MoneyDto[], cleared: MoneyDto[], including_upcoming: MoneyDto[] | null, has_numbers: boolean, mixed: boolean }`.
  - Operations (book scope):
    - `register_page [list]: RegisterPageRequest { query: RegisterQueryDto, offset, limit } => RegisterPageDto`;
    - `register_go_to_date: { query, date } => u64`;
    - `register_position_of: { query, transaction } => Option<u64>`;
    - `register_summary: RegisterSummaryRequest { scope, sign, today } => RegisterSummaryDto`;
    - `set_cleared: SetClearedRequest { account, transactions: IdText[], cleared: bool } => CommittedDto<Vec<TransactionDto>>`.
  - `createMockClient` gains no special code. Tests pass handlers for the new operations.

- [ ] **Step 1: Write the failing tests**

`tests/dispatch.rs`:
```rust
#[test]
fn register_page_round_trips_a_filtered_query() {
    // call_book("register_page", {query: {scope, order: "newest_first", sign: "plain",
    //   filter: {text: "rewe", from: null, to: null, amount: null, status: null}}, offset: 0, limit: 50})
    // → JSON rows with amounts as strings, matched <= total
}

#[test]
fn set_cleared_on_a_reconciled_split_reports_its_code() {
    // → ApiError code "transaction.reconciled_not_toggled", no message text from serde
}

#[test]
fn register_summary_takes_the_devices_today() {}
```
`tests/contract.rs`: the existing "every list operation caps its page" check covers `register_page`. Add `set_cleared` and `register_summary` to the expected operation names, if that test lists them.

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-api`. Expected: FAIL (unknown operations, request shape).

- [ ] **Step 3: Implement** the DTOs with `deny_unknown_fields` on requests, the dispatch handlers, the `message_keys.rs` entry for the new error code, then `just gen`.

- [ ] **Step 4: Run them, expecting a pass**

Run: `cargo test -p ocash-api`, then `just gen` (commit the regenerated `ui/src/api/generated`), then `pnpm -C ui vue-tsc --noEmit`. Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: register queries and set_cleared in ocash-api`

---

### Task 5: `OTable` placeholder rows and the register data composable

**Files:**
- Modify: `ui/src/design-system/components/OTable.vue`, `ui/src/design-system/components/table.ts`, `ui/src/api/queries.ts`, `ui/src/stores/prefs.ts`
- Create: `ui/src/features/register/use-register.ts`, `ui/src/stores/register-filters.ts`
- Test: `ui/src/design-system/components/table.test.ts`, `ui/src/features/register/use-register.test.ts`, `ui/src/stores/prefs.test.ts`

**Interfaces:**
- Consumes: the Task 4 types, `useClient`, `localToday`, `usePrefs`.
- Produces:
  - `OTable` props: `rows: readonly (Row | null)[]`, where `null` renders `OSkeleton` cells with `aria-busy="true"` on the row. New emit `range: [start: number, end: number]`, the visible index range after overscan, emitted on scroll and resize, and debounced to one per animation frame. Exposed method `scrollToIndex(i: number, align?: 'start' | 'center' | 'auto')`.
  - `queryKeys.register(q: RegisterQueryDto)`, which is `['register', q]`, and `queryKeys.registerSummary(scope, sign, today)`, which is `['register_summary', scope, sign, today]`. Existing invalidation (`invalidateQueries()` after commands and undo) covers them.
  - `useRegister(query: Ref<RegisterQueryDto>)` returns:
    - `rows: Ref<readonly (RegisterEntryDto | null)[]>`, of length `matched`;
    - `total: Ref<number>` and `matched: Ref<number>`;
    - `isPending`, `isError` and `refetch()`;
    - `setRange(start: number, end: number): void`;
    - `positionOf(txnId: string): Promise<number | null>` and `positionOfDate(date: DateText): Promise<number>`.

    Pages are 200 rows, aligned to multiples of 200. The pages covering `[start − 200, end + 200]` are fetched, and at most 8 pages stay in memory (the least recently used are dropped).
  - `useRegisterSummary(scope: Ref<RegisterScopeDto>, sign: Ref<SignModeDto>)`.
  - `Prefs.registerOrder: 'newest_first' | 'oldest_first'` and `Prefs.includeSubaccounts: Record<string, boolean>` (decision 12), with validators.
  - `useRegisterFilters()`: a Pinia store `{ byAccount: Record<string, RegisterFilterState> }` with `get(id)`, `set(id, f)` and `clear(id)`, in memory only. `RegisterFilterState { period: PeriodChoice, custom: { from: DateText | null, to: DateText | null }, text: string, status: RowStatusDto | null }`.
  - `export type PeriodChoice = 'all' | 'this_month' | 'last_month' | 'this_year' | 'last_year' | 'this_fiscal_year' | 'last_fiscal_year' | 'custom'`, in `register-filters.ts` (Task 6 imports it).

- [ ] **Step 1: Write the failing tests**

`table.test.ts`:
```ts
it('renders skeleton cells for null rows and marks them busy', ...)        // rows [a, null, b]
it('emits range for the visible rows after scrolling', ...)                // 10,000 rows, scrollTop → range includes the index
it('UX-DESIGN-SYSTEM-AC18: 100,000 placeholder rows still render a bounded number', ...)
```
`use-register.test.ts` (mock client counting calls):
```ts
it('fetches the first page, then only the pages around a new range', ...) // setRange(5000, 5040) → offsets 4800, 5000
it('keeps at most 8 pages', ...)
it('rows outside loaded pages are null', ...)
it('refetches after invalidation and keeps the length', ...)
```
`prefs.test.ts`:
```ts
it('registerOrder and includeSubaccounts fall back when invalid', ...)
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `pnpm -C ui vitest run src/design-system/components/table.test.ts src/features/register src/stores/prefs.test.ts`. Expected: FAIL.

- [ ] **Step 3: Implement.** Each page is one TanStack `useQueries` entry with key `[...queryKeys.register(q), offset]`. `matched` and `total` come from the most recent page answered.

- [ ] **Step 4: Run them, expecting a pass** (same command). Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: sparse register pages and OTable placeholder rows (AC26 UI)`

---

### Task 6: Register presentation (pure)

**Files:**
- Create: `ui/src/features/register/present.ts`, `ui/src/features/register/period.ts`
- Modify: `ui/src/features/accounts/account-types.ts` (export `directionsFor(account)`), `ui/src/i18n/locales/{en,de}.json`, `ui/src/i18n/notes.json`
- Test: `ui/src/features/register/present.test.ts`, `ui/src/features/register/period.test.ts`

**Interfaces:**
- Consumes: `AccountDto`, `RegisterEntryDto`, `iconFor`, and the M6b `Directions` type.
- Produces:
  - `directionsFor(a: AccountDto): { plus: MessageKey; minus: MessageKey }`, covering all six rows of §4.1. Equity uses `register.direction.increase` and `register.direction.decrease`.
  - `amountTone(a: AccountDto, amount: DecimalText): 'positive' | 'text'`: `positive` only for a positive amount in an Asset or Liability register (§4.3).
  - `categoryCell(entry, scope: ReadonlySet<string>, accounts: ReadonlyMap<string, AccountDto>, expert: boolean): { text: string; tooltip: string | null }` (decision 14). It takes the i18n `t` as its last parameter.
  - `statusIcon(s: RowStatusDto): { icon: 'check' | 'lock' | null; label: MessageKey }`.
  - `registerColumns(opts: { expert: boolean; security: boolean; category: boolean; numbers: boolean; subaccounts: boolean; mixed: boolean }): ColumnId[]`, where `ColumnId = 'date' | 'number' | 'description' | 'account' | 'category' | 'status' | 'amount' | 'debit' | 'credit' | 'shares' | 'price' | 'value' | 'balance' | 'held'`. It follows §3.1–3.3 and §8: Status is hidden for categories, Balance is hidden when `mixed`, and Account appears when `subaccounts`.
  - `rowAccount(entry, scope): string | null`: the single scope account of the row, or `null` when there are several (decision 10).
  - `periodRange(choice: PeriodChoice, today: DateText, fiscalYearStart: { month: number; day: number }, custom?: { from: DateText | null; to: DateText | null }): { from: DateText | null; to: DateText | null }`, with `PeriodChoice` from Task 5.

- [ ] **Step 1: Write the failing tests**

`present.test.ts`:
```ts
it('FEAT-REGISTER-AC5: an expense register labels + as Spent and − as Refund, untinted', ...)
it('FEAT-REGISTER-AC4: a credit card labels + Payment and − Charge', ...)
it('money in is tinted only in asset and liability registers', ...)
it('FEAT-REGISTER-AC30: a split transaction reads Several categories (3)', ...)
it('Several accounts when the other splits are not all categories', ...)
it('FEAT-ACCOUNTS-AC20: a starting-balance transaction reads Starting balance in plain mode', ...)
it('expert mode shows the full name or – split transaction –', ...)
it('transfer inside the scope reads Within these accounts', ...)
it('columns: plain currency, expert, security, sub-accounts, mixed', ...)
// e.g. registerColumns({expert:false, security:false, category:true, numbers:false, subaccounts:false, mixed:false})
//   → ['date','description','category','amount','balance']
// expert → ['date','description','category','status','debit','credit','balance'] for an account (category:false)
// security plain → ['date','description','category','shares','price','value','held']
it('FEAT-REGISTER-AC30: no register key contains a plain-mode forbidden term', ...) // over every register.* key
```
`period.test.ts`:
```ts
it('this month, last month, this year, last year from 2026-12-07', ...)
it('fiscal years use the book start: 04-01 → 2026-04-01..2027-03-31', ...)
it('last month in January is December of the previous year', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register/present.test.ts src/features/register/period.test.ts`. Expected: FAIL.

- [ ] **Step 3: Implement**, and add the catalog keys with en/de text and notes.

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: register presentation rules (AC5, AC30) and FEAT-ACCOUNTS AC20`

---

### Task 7: `RegisterView`: header, summary, table, divider and states

**Files:**
- Create: `ui/src/features/register/RegisterView.vue`, `ui/src/features/register/RegisterSummary.vue`
- Modify: `ui/src/features/accounts/AccountView.vue`, `ui/src/shell/router.ts` (comments only; both routes already point at `AccountView`)
- Test: `ui/src/features/register/RegisterView.test.ts` (an integration test with `mountShell` and a mock client)

**Interfaces:**
- Consumes: `useRegister`, `useRegisterSummary`, `present.ts`, `OTable`, `OAmount`, `ODate`, `OBadge`, `OEmptyState`, `OSkeleton`, `OInlineMessage`, `ViewHeader`, and `usePrefs` (`expert`, `registerOrder`, `includeSubaccounts`).
- Produces: `RegisterView` with props `account: AccountDto` and `transactionId: string | null`. It emits nothing; it navigates with the router.
  - **Header:** parent path, `h1`, and the overflow menu (decisions 15 and 16) with *Edit account…* (the existing `account.edit` command), *Include sub-accounts* (toggle; on and disabled for placeholders), *Show oldest first / Show newest first*, and *Go to date…* (Task 8).
  - **Summary strip:** Balance, Cleared (accounts only) and Including upcoming (when present), as `OAmount`. For mixed scopes: the note plus totals per commodity.
  - **Table:**
    - Upcoming rows come first in newest-first order and last in oldest-first order. They're separated by a full-width divider row "Upcoming", rendered as an `OTable` row with `role="row"` and one `role="columnheader"` cell, so it doesn't break grid navigation, and their text uses `text-muted`.
    - A voided row shows the `OBadge` "Voided", and its `voided_amounts` struck through, with the screen-reader text "voided, was {amount}".
    - The status icon has an accessible name.
    - The memo line appears under the description.
    - Every amount has the direction label as its tooltip, and as the start of its screen-reader text: "Charge, 42 euros 50" (§4.4, using `directionsFor` and the existing `amountSpeech`).
  - **Selection:** `select` → `router.replace` to the transaction URL (decision 11). When `transactionId` changes, the view calls `positionOf` and `scrollToIndex`.
  - **States:** loading (skeleton rows); error (`OInlineMessage` with Retry); empty ("No transactions yet."); a filter with no results (Task 8). The empty state has no action yet (decision 15).

- [ ] **Step 1: Write the failing tests**
```ts
it('FEAT-REGISTER-AC1: an empty account shows the empty state and a €0.00 balance', ...)
it('FEAT-REGISTER-AC4: the credit card balance shows −312,40 € in de-DE; a charge row reads "Charge, …"', ...)
it('FEAT-REGISTER-AC5: a Groceries purchase shows +42,50 untinted with the tooltip Spent; a refund shows − with Refund', ...)
it('FEAT-REGISTER-AC11: next week is above the Upcoming divider, muted; summary shows Including upcoming', ...)
it('FEAT-REGISTER-AC12: a voided row has the badge, the struck original and "voided" speech', ...)
it('FEAT-REGISTER-AC21: Include sub-accounts adds the Account column; placeholder toggle is on and disabled', ...)
it('FEAT-REGISTER-AC24: expert mode shows Debit and Credit with unsigned amounts and a raw balance', ...)
it('FEAT-REGISTER-AC25: a VWCE row shows Shares +5.0000, Price 200 EUR, Value 1,000.00 and Shares held', ...)
it('mixed currencies hide the Balance column and show the note', ...)
it('the Number column appears only when has_numbers', ...)
it('opening /accounts/a/transactions/t selects and scrolls to t; an unknown id falls back to /accounts/a', ...)
it('FEAT-REGISTER-AC26: a 100,000-row register renders a bounded number of rows and fetches one page', ...)
it('a failed page shows Retry and keeps loaded rows', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register/RegisterView.test.ts`. Expected: FAIL.

- [ ] **Step 3: Implement.** `AccountView.vue` keeps its loading, error and not-found handling, and renders `RegisterView` in place of the bare `ViewHeader`.

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: the register view (AC1, AC4, AC11, AC12, AC21, AC24, AC25, AC26 UI)`

---

### Task 8: Filter bar and Go to date

**Files:**
- Create: `ui/src/features/register/FilterBar.vue`, `ui/src/features/register/GoToDateDialog.vue`
- Modify: `ui/src/features/register/RegisterView.vue`
- Test: `ui/src/features/register/FilterBar.test.ts`, `ui/src/features/register/RegisterView.test.ts`

**Interfaces:**
- Consumes: `useRegisterFilters`, `periodRange`, `parseAmount`, `commodityView`, `useRegister.positionOfDate`, `ODateInput`, `OSelect`, `OTextInput`, `ODialog`.
- Produces:
  - `FilterBar` with props `accountId: string`, `category: boolean` (hides Status) and `commodity: CommodityDto`. It reads and writes the filters store. It exposes `focusText()`.
    - Text input is debounced by 200 ms before it reaches the query.
    - `amount` is sent when `parseAmount(text, formats, commodityView(commodity))` succeeds (decision 4).
  - `RegisterView` builds `RegisterFilterDto | null` from the store (`null` when everything is at its default). It shows "Showing {shown} of {total} transactions" and **Clear filters** while a filter is active, and the no-results empty state.
  - `GoToDateDialog`: a short `ODialog` with one `ODateInput`. Confirming calls `positionOfDate` and scrolls to the position and selects it.

- [ ] **Step 1: Write the failing tests**
```ts
it('FEAT-REGISTER-AC22: This month + "rewe" sends from/to/text and shows "Showing 3 of 40 transactions"; balances equal the unfiltered ones', ...)
it('typing an amount in de-DE ("42,50") also sends amount 42.50', ...)
it('Status is hidden in a category register', ...)
it('Clear filters resets the store and the query', ...)
it('filters are kept per account for the session', ...)
it('no results shows "No transactions match these filters." with Clear filters', ...)
it('Go to date selects the row the core returns and scrolls to it', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register`. Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: filter bar and Go to date (AC22 UI)`

---

### Task 9: Row commands: delete, void, unvoid, cleared, go to other account

**Files:**
- Create: `ui/src/features/register/actions.ts`, `ui/src/features/register/commands.ts`, `ui/src/features/register/VoidDialog.vue`
- Modify: `ui/src/features/register/RegisterView.vue`
- Test: `ui/src/features/register/commands.test.ts`, `ui/src/features/register/RegisterView.test.ts`

**Interfaces:**
- Consumes: `useOcashMutation`, `useToast`, `useUndoRedo`, `useCommandRegistry`, `defineCommand`, `OMenu`, `ODialog`, `OTextInput`, and `present.rowAccount`.
- Produces:
  - `useTransactionActions()` returns `{ remove(entry), void(entry, reason), unvoid(entry), setCleared(accountId, entry, cleared) }`. Each calls its operation and then `invalidateQueries()`. The toasts:
    - delete: "Deleted transaction '{description}'", with Undo;
    - void: "Voided transaction '{description}'", with Undo;
    - unvoid: no toast (calm, P3);
    - set cleared: no toast; the icon updates optimistically within 100 ms (UX-PRINCIPLES P6) and rolls back on error, with the inline error.
  - `registerCommands(ctx: { selected: () => RegisterEntryDto | null; account: () => AccountDto; scope: () => ReadonlySet<string>; ops: RegisterOps }): Command[]` with `context: 'view:register'`. The ids, labels and shortcuts come from the spec's Commands table:
    - `transaction.delete`: `{ other: 'Delete', mac: 'Mod+Backspace' }`;
    - `transaction.void`;
    - `transaction.unvoid`;
    - `transaction.toggleCleared`: `C`. Its label switches between "Mark as cleared" and "Mark as not cleared". It's unavailable for categories, for Reconciled rows (with the explanation) and for rows of several scope accounts (decision 10).
    - `transaction.goToOther`: `J`. With one other account, it `router.push`es its transaction URL. With several, it opens an `OMenu` of them anchored at the row.
    - `register.filter`: `F`, which focuses the text filter;
    - `register.clearFilters`;
    - `register.includeSubaccounts`, available when the account has children;
    - `register.goToDate`;
    - `register.reverseOrder`.

    The edit commands (`transaction.edit`, `transaction.duplicate`, and the rest) come in M7b. Unavailable commands carry their explanation through the registry's existing mechanism; check how `features/accounts/commands.ts` explains unavailability, and do the same.
  - `RegisterView` registers the commands on mount and removes them on unmount. Clicking a row's status icon runs `transaction.toggleCleared`. The row context menu lists the same commands.
  - `VoidDialog`: a required Reason field ("Why are you voiding this transaction?"). Confirm is disabled while the field is empty or only whitespace.

- [ ] **Step 1: Write the failing tests**

`commands.test.ts`:
```ts
it('FEAT-REGISTER-AC27: every command of this plan is in the palette with its shortcut', ...)
it('FEAT-REGISTER-AC12: edit-like commands are unavailable on a voided row with "Unvoid this transaction to edit it."', ...)
// (transaction.void unavailable on voided; transaction.unvoid available)
it('toggleCleared is unavailable for categories, reconciled rows (with explanation) and multi-account rows', ...)
```
`RegisterView.test.ts`:
```ts
it('FEAT-REGISTER-AC13: Delete removes the row without a dialog and shows the toast; Undo restores it', ...)
it('delete then Undo selects the restored row', ...)
it('FEAT-REGISTER-AC14: Void… requires a reason; "cheque cancelled" is sent; toast with Undo', ...)
it('FEAT-REGISTER-AC15: C marks the row cleared, updates the Cleared summary, C again reverts', ...)
it('FEAT-REGISTER-AC15: C on a reconciled row does nothing and the palette shows the explanation', ...)
it('FEAT-REGISTER-AC19: J opens Groceries with the transaction selected; Back returns to Checking with the same selection', ...)
it('J on a split transaction opens a menu of the other accounts', ...)
it('FEAT-REGISTER-AC28: typing C, J or F in the filter text enters the characters and runs no command', ...)
it('Mod+Backspace deletes on macOS and Delete elsewhere', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register`. Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: row commands (AC13, AC14, AC15, AC19, AC27, AC28)`

---

### Task 10: End-to-end journey, spec notes and roadmap

**Files:**
- Create: `e2e/tests/register.spec.ts`
- Modify: `e2e/helpers/views.ts` (the register in `SHELL_VIEWS`), `crates/ocash-devtools/src/e2e_book.rs` (only if the journey needs rows it lacks: a voided transaction, an upcoming one, a Cleared one), `specs/features/FEAT-REGISTER.md` (Open questions), `docs/superpowers/plans/2026-12-05-roadmap.md`

- [ ] **Step 1: Write the journey.** One test, in web mode against the e2e book:
  - open Checking;
  - the summary strip and the Upcoming divider are visible;
  - filter "rewe" → "Showing n of m";
  - clear the filter;
  - select a row, press `C` → the status icon becomes the check;
  - press `J` → the Groceries register with the row selected;
  - Back → Checking with the selection;
  - `Delete` → toast → Undo → the row is back.

  The register joins the `tour` for axe, zoom and contrast. No other e2e test is added: everything else is covered lower (AGENTS.md §4.2).
- [ ] **Step 2: Run only the affected specs**, once: `just e2e tests/register.spec.ts tests/a11y.spec.ts tests/i18n-layout.spec.ts`. Expected: PASS.
- [ ] **Step 3: Spec notes.** Add to FEAT-REGISTER's **Open questions**:
  1. **Show history before FEAT-HISTORY.** §1.2's *Show history* and the command `transaction.history` need a history view, which FEAT-HISTORY will specify. (Proposal: hide both until FEAT-HISTORY is implemented, as with "Import…".)
  2. **A transaction entirely inside a sub-account scope.** With Include sub-accounts on, a transfer between two of the included accounts has no "other side". (Proposal: the Category cell reads "Within these accounts", and the amount is 0.)
  3. **Status of a row with splits in several included accounts.** §10.9 toggles "this account's splits". In a sub-account register a row can touch several. (Proposal: show the lowest state; `C` is unavailable with "This transaction touches several of these accounts. Open one of them to change it.")
- [ ] **Step 4: Roadmap.** Replace the M7 row with the three rows of "How M7 is split" above. Link M7a's plan, and mark M7b and M7c "to be written".
- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: register journey, open questions and roadmap for M7b/M7c`

Do **not** move FEAT-REGISTER or FEAT-ACCOUNTS to `implemented`. Both still have criteria open in M7b.
