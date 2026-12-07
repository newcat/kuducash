# M6b Accounts Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Users can manage their account tree after setup: add and edit accounts and categories (with starting balances), rename inline, move by drag and drop or from the keyboard, hide and unhide, delete and merge. The sidebar shows the balances, holdings, totals and warnings of FEAT-ACCOUNTS §3, and Settings → Book → Starting balances lists and edits starting balances.

**Architecture:**
- **Core first.** Every rule lives in `ocash-app` and `ocash-domain`:
  - starting balances on `create_account` and a new `set_starting_balance`;
  - new commands `rename_account`, `move_account`, `set_account_hidden` and `delete_account_moving` (delete, and merge);
  - three small queries the UI uses so that it doesn't have to copy rules: `account_usage`, `account_targets` and `account_name_free`.
  - The starting-balance helpers M6a wrote in `commands/setup.rs` move to a shared module, so setup and the dialog build the same transaction.
- **API:** every new operation is in the `book` scope, so both transports route it through `call_book` with no transport code (ADR 0003). `just gen` regenerates the TS types.
- **UI:** `features/accounts/` gets the dialogs, the commands and one `useAccountActions` composable (commands, toasts, Undo). `shell/AccountTree.vue` gets icons, the new order, balance markers, the context menu, F2, Delete and drag and drop. Settings gets the Starting balances subsection.

**Tech Stack:** the existing crates and UI. **No new dependency.** Drag and drop uses the native HTML5 drag events.

**Spec:**
- Main spec: `specs/features/FEAT-ACCOUNTS.md`.
- Read together with:
  - `specs/domain/DOM-ACCOUNT.md` (rules 1–17);
  - `specs/domain/DOM-TRANSACTION.md` rule 7;
  - `specs/domain/DOM-PRICE.md` rules 11 and 13 (stale prices, aggregates);
  - `specs/domain/DOM-HISTORY.md` rules 4 and 10;
  - `specs/ux/UX-APP-SHELL.md` §3.1, §3.7, §5, §6.3 and §7.4;
  - `specs/ux/UX-PRINCIPLES.md` P5, P8 and AC5;
  - `specs/features/FEAT-REGISTER.md` §4.1 (direction labels).

### Acceptance criteria in M6b

| Spec | Done in M6b | Partly (finished later) |
|------|-------------|-------------------------|
| FEAT-ACCOUNTS | AC1–AC19, AC21, AC22 | **AC20** (the register's Category cell reads "Starting balance") needs the register, so it's done in M7. So is §2.4's "Create category…" from the register (FEAT-REGISTER 5.7). |

**FEAT-ACCOUNTS stays `accepted`** at the end of M6b, because AC20 is still open. M7 moves it to `implemented`. Task 11 records this in the roadmap.

### Decisions this plan makes (raise any you disagree with at review)

1. **The starting balance is part of `create_account`.** `CreateAccountRequest` gains `starting_balance: Option<StartingBalanceDto>`, with the amount, the As-of date and the localised labels (M6a decision 3).
   - The core creates the account, the opening-balance account if needed, and the transaction in **one command** (one history entry, §4.2).
   - The amount uses M6a decision 4's sign rule: the plain-sign balance, which is the raw split amount for Asset and Liability. The UI's direction labels produce the sign (`toStartingBalance`, which already exists).
   - The opening-balance account and the two-split transaction are built by helpers moved out of `commands/setup.rs` into `commands/starting_balance.rs`. Setup and the dialog share them.
2. **A starting balance needs a currency account.** For an account holding a security, the dialog doesn't show the field, and the core refuses one with `account.starting_balance_needs_currency`. A holding's opening position needs a price and a value, which is FEAT-INVESTMENTS. The spec doesn't address this; Task 11 adds it as an open question on FEAT-ACCOUNTS.
3. **`opening_balance` is reserved for ocash** (§1.2). `create_account` and `update_account` refuse it with `account.kind_reserved`, both to set it and to change an account's kind away from it. Only the starting-balance helpers create such accounts.
4. **What counts as a starting-balance transaction:** exactly two splits, one of them in an Equity account of kind `opening_balance`.
   - `starting_balances()` returns one row per such transaction (an account rarely has more than one), sorted by account name.
   - `set_starting_balance(account, transaction: Option<id>, amount, as_of, labels)` creates one (`None`) or replaces both splits of an existing one (`Some`). The split ids and the transaction id stay the same.
   - An amount of zero removes the transaction (§4.3 read for edits). Remove in the UI is the existing `delete_transaction`.
5. **Rename, move and hide are commands of their own**, not `update_account` calls with a full DTO:
   - `rename_account(id, name)`, `move_account(id, parent: Option<id>)` and `set_account_hidden(id, hidden)`.
   - Reasons: their history summaries say what happened ("Moved account 'Coffee'"), and a row action can't overwrite fields with a stale copy from the list.
   - The Edit dialog keeps using `update_account`.
6. **The UI doesn't copy account rules. It asks three queries:**
   - `account_usage(id) -> { transactions: u64, children: u64, balances: Vec<Money> }`. `transactions` counts distinct transactions with a split in the account itself. `balances` is the total including descendants as of today, per commodity, in plain signs. It feeds the disabled-field explanations (§2.3), the counts of the Delete dialog (§7.2), and the hint when hiding (§6.2).
   - `account_targets(id, purpose) -> Vec<id>`, with purpose:
     - `parent`: valid new parents. Same class, not the account or its descendants, not hidden.
     - `transactions`: valid targets for its splits. Same commodity, not a placeholder, not the account or its descendants, not hidden.
     - `children`: valid parents for its sub-accounts. Same class, not the account or its descendants, not hidden.

     Plain-mode exclusion of opening-balance accounts as merge targets (§7.5) is a UI filter on `kind`.
   - `account_name_free(parent: Option<id>, name, except: Option<id>) -> bool`, using `AccountName::key()`. The dialog calls it with a 150 ms debounce for the "There's already an account called…" hint. JS can't do the same case folding (`ß`), so the UI must not compare names itself.

   The only rule the UI applies itself is "parent and type have the same class" (§2.2). That uses `class` from `AccountDto`. The core still validates every command.
7. **Delete-and-move is one command:** `delete_account_moving(id, transactions_to: Option<id>, children_to: Option<ParentChoice>)`, where `ParentChoice` is `TopLevel` or `Account(id)`.
   - It re-points every split of the account to `transactions_to`, keeping split ids, values, amounts, memos and reconcile states. It moves every child to `children_to`, then deletes the account. The whole thing is one history entry.
   - Errors:
     - `account.delete_needs_target`: a target is missing while the account has transactions or children;
     - `account.invalid_target`: the target isn't in the list `account_targets` returns;
     - `account.duplicate_name`: a moved child collides at the target. Its `name` parameter names the child;
     - `account.opening_balance_in_use`: an opening-balance account with transactions (§7.5).
   - Merge (§7.4) is the same command. The existing `BULK_UNDO_THRESHOLD` backup (DOM-HISTORY rule 10) already applies, because the entry counts every transaction change.
   - Plain `delete_account` stays for the no-dialog path (§7.1).
8. **The sidebar holding tooltip needs data the core doesn't send yet.** `SidebarValue::Valued` gains `holding: Holding { quantity: Money, unit_price: Option<Money>, price_date: Option<Date> }`.
   - `unit_price` comes from `PriceTable::price_at`. It's `None` when the price is `Missing`.
   - The UI formats "5.0000 VWCE × 200.00 EUR, 28 Nov 2026" from it with the commodity scales. It computes nothing.
9. **"Category totals" is a new app preference:** `categoryTotals: 'this_month' | 'this_year' | 'none'`, default `'this_month'`, in Settings → Preferences. `AccountTree` passes it to `sidebar_balances`, replacing today's fixed `ref('this_month')`. The group header reads:
   - "Categories · This month" for `this_month`;
   - "Categories · This year" for `this_year`;
   - "Categories" for `none`.
10. **Icons:** `features/accounts/account-types.ts` replaces `features/book/create/account-types.ts`, and the setup flow imports it from the new place. It holds all eleven types of §1.1, so the two category types join. `iconFor(account)` maps class and kind to the §1.1 icon.
    - Equity accounts have no icon in the spec. They get Lucide `scale`, which is visible only in expert mode and in plain mode's "Other" group.
    - Task 11 adds this as an open question on FEAT-ACCOUNTS.
11. **Starting balances is a subsection of `/settings/book`**, below Protection, with the anchor `#starting-balances`. The command `settings.startingBalances` navigates there and focuses its heading. No new route.
12. **After creating, the app opens `/accounts/<id>`**, the account view that M7 turns into the register (§2.4).
    - After deleting or merging the account whose view is open, the app goes to the merge target, or to Overview after a plain delete.
    - Undo restores the account. It doesn't navigate back.
13. **Drag and drop:**
    - At `dragstart`, the tree asks `account_targets(id, 'parent')`. Valid rows get `aria-dropeffect="move"` and a highlight. Every other row shows `dropEffect = 'none'`, and a tooltip with the reason:
      - "Only accounts of the same type group can hold it." (class mismatch);
      - "An account can't go inside itself." (self or descendant).
    - A drop on a group header of the account's own group moves it to the top level. That covers "between top-level rows" (§5.1): the group header is the drop zone for the top level.
    - The keyboard and screen-reader alternative is "Move to…" (§5.2).
14. **`account.showHidden`** becomes a palette command toggling the existing `showHidden` preference (UX-APP-SHELL 3.1.4). Until now that preference had only the switch.

## Global Constraints

- **Layers:** the UI does no accounting and applies no account rule except the class match of decision 6. Every count, balance, target list and name check comes from the core (CLAUDE.md §5.2, §5.4).
- **Money:** decimals stay strings in the UI. Starting balances go through `OAmountInput` and `toStartingBalance`, never through `number`.
- **Commands:** every change is one application command with one history entry. Every toast for an undoable action offers **Undo**, which calls the existing `useUndoRedo().undo()`.
- **Copy:** every user-visible string is a catalog key in `en.json` and `de.json`, with a translator note for placeholders. The English source texts are FEAT-ACCOUNTS's, verbatim, including:
  - "Add account", "Add category", "Type", "Inside", "Top level", "Use only to group other accounts", "Starting balance", "As of", "Hide from lists", "Account number", "Description", "Notes", "More";
  - "There's already an account called '{name}' here.", "There's already an account called '{name}' inside {parent}.";
  - "The currency can't change because this account has transactions.", "Move the sub-accounts out first.", "Choose a different 'Inside' first.", "Accounts with transactions can't be groups.";
  - "Moved '{name}' into {parent}", "Hid '{name}'", "Deleted '{name}'", "It still holds {amount}, which keeps counting in your totals.";
  - "Move its {count} transactions to:", "Move its {count} sub-accounts to:", "Move and delete", "Merge into…", "Move all transactions into another account and remove this one.";
  - "Categories · This month", "No price for {symbol}. Add a price.";
  - "No starting balances yet. Add one for any account that had money in it before you started using ocash."
  - Every command label of §8, and the history summaries of the new commands.
- **Plain mode:** no forbidden term in any new key (UX-PRINCIPLES-AC5; the lint already runs). Class and Kind labels exist only under `expert.`-prefixed keys.
- **Dialogs:** Add/Edit, Move to… and Delete account… are `ODialog` forms. `OConfirmDialog` is not used, because everything is undoable (§7.3), and `ALLOWED_CONFIRM_USERS` doesn't change.
- **Errors:** inline, with a next step, never raw codes (UX-PRINCIPLES P8). Every new error code gets en/de messages (the catalog check enforces it through `message-keys.json`).
- **Tests:**
  - Test-first at the unit, component or integration layer (AGENTS.md §4.2).
  - End-to-end tests only in Task 11.
  - `just check` once per task, before committing.
- **Commits:** start with `FEAT-ACCOUNTS:` and end with the session's attribution lines.

## Review Focus

1. **Merging into an account that already has a split of the same transaction** (DOM-TRANSACTION rule 7). Example: a transfer Restaurants → Eating out, then Restaurants merged into Eating out.
   - Expected: the transaction keeps both splits, now both in Eating out. It still balances. Eating out's balance is unchanged by that transaction. Undo restores both accounts.
   - Task 3 pins it with `merge_keeps_a_transaction_that_already_touches_the_target`.
2. **Sub-accounts moved to a target with a sibling of the same name** (delete with "Move its 3 sub-accounts to: Top level", while the top level already has "Savings").
   - Expected: nothing changes, and the error names the colliding child.
   - Task 3 pins it with `delete_moving_children_into_a_name_collision_changes_nothing`.
3. **A starting balance for a security account** (Investment in VWCE).
   - Expected: no starting-balance field in the dialog. A direct API call is refused, and nothing is created.
   - Task 1 pins it with `starting_balance_on_a_security_account_is_refused`. Task 7 pins it with "no starting balance field for a security".
4. **Hiding a parent whose children are visible**, and pickers after hiding.
   - Expected: the subtree leaves the tree (DOM-ACCOUNT rule 12), and the hidden accounts disappear from every `account_targets` list.
   - Task 2 pins it with `targets_leave_out_hidden_accounts_and_their_subtrees`.
5. **Inline rename to an empty, whitespace-only or duplicate name.**
   - Expected: the field stays in edit mode with the inline error, and nothing is saved. `Esc` restores the old name.
   - Task 8 pins it with "F2 rename refuses an empty or duplicate name and stays editing".

---

## File structure

Rust (new or changed):

| File | Responsibility |
|------|----------------|
| `crates/ocash-app/src/commands/starting_balance.rs` (new) | Opening-balance account, the starting-balance transaction, `set_starting_balance`, `starting_balances` |
| `crates/ocash-app/src/commands/setup.rs` | Uses the shared helpers |
| `crates/ocash-app/src/commands/account.rs` | `create_account` with a starting balance, `rename_account`, `move_account`, `set_account_hidden`, `delete_account_moving`, kind reservation |
| `crates/ocash-app/src/queries/accounts.rs` (new) | `account_usage`, `account_targets`, `account_name_free` |
| `crates/ocash-app/src/queries/sidebar.rs` | `Holding` on valued rows |
| `crates/ocash-app/src/ports.rs`, `crates/ocash-storage-sqlite/src/{store.rs,repo/transaction.rs,sql/queries.rs}` | `transactions_with_splits_in`, `transaction_count` |
| `crates/ocash-app/src/{session.rs,error.rs,summary.rs}` | Types, error codes, history keys |
| `crates/ocash-api/src/dto/{account.rs,sidebar.rs,requests.rs}`, `operations.rs`, `dispatch.rs` | DTOs and operations |

UI (new unless marked):

| File | Responsibility |
|------|----------------|
| `ui/src/features/accounts/account-types.ts` (moved from `features/book/create/`) | All eleven types, `iconFor`, directions |
| `ui/src/features/accounts/actions.ts` | `useAccountActions`: every account mutation with toasts and Undo |
| `ui/src/features/accounts/commands.ts` | The §8 commands and the tree context menu's items |
| `ui/src/features/accounts/account-form.ts` | Pure form state: type↔parent reset, defaults, draft building |
| `ui/src/features/accounts/AccountDialog.vue`, `SecurityDialog.vue` | Add / Edit account; expert "Add security…" |
| `ui/src/features/accounts/MoveDialog.vue`, `DeleteAccountDialog.vue` | Move to…; Delete account… / Merge into… |
| `ui/src/features/accounts/dialogs.ts` | Opening the dialogs from commands (one host in `AppShell`) |
| `ui/src/features/settings/StartingBalancesSection.vue` | Settings → Book → Starting balances |
| `ui/src/shell/tree.ts` (changed) | Order by account number, then name |
| `ui/src/shell/sidebar-values.ts` | Presentation of sidebar values: amount, marker, tooltip parts |
| `ui/src/shell/AccountTreeRow.vue` | One row: icon, name, badges, amount, marker, inline rename |
| `ui/src/shell/AccountTree.vue` (changed) | Context menu, keys, drag and drop, group totals, empty state |
| `ui/src/stores/prefs.ts`, `ui/src/features/settings/SettingsView.vue` (changed) | `categoryTotals` |

---

### Task 1: Starting balances in the core

**Files:**
- Create: `crates/ocash-app/src/commands/starting_balance.rs`
- Modify: `crates/ocash-app/src/commands/{setup.rs,account.rs,mod.rs}`, `crates/ocash-app/src/{session.rs,error.rs,summary.rs,ports.rs}`, `crates/ocash-storage-sqlite/src/{store.rs,repo/transaction.rs,sql/queries.rs}`
- Test: `crates/ocash-app/tests/accounts.rs`, `crates/ocash-app/tests/starting_balances.rs` (new)

**Interfaces:**
- Consumes: `StartingBalanceLabels { account_name, description }` from M6a; `Working`, `opening_balance_account`, and the two-split transaction code in `set_up_row`.
- Produces:
  - `pub struct StartingBalance { pub amount: Decimal, pub as_of: Date, pub labels: StartingBalanceLabels }` in `session.rs`.
  - `BookSession::create_account(&self, origin, draft: AccountDraft, starting: Option<StartingBalance>) -> Result<Committed<Account>, AppError>`. Every existing caller passes `None`.
  - `pub struct StartingBalanceRow { pub account: AccountId, pub transaction: TransactionId, pub amount: Decimal, pub date: Date }`. `amount` is the account's split amount (the plain sign for Asset and Liability).
  - `BookSession::starting_balances(&self) -> Result<Vec<StartingBalanceRow>, AppError>`, sorted by account name key, then date.
  - `BookSession::set_starting_balance(&self, origin, account: AccountId, transaction: Option<TransactionId>, amount: Decimal, as_of: Date, labels: StartingBalanceLabels) -> Result<Committed<Option<TransactionId>>, AppError>`. It returns `None` when a zero amount removed the transaction. Summary key: `history.set_starting_balance`, with param `name`.
  - `StoreRead::transactions_with_splits_in(&self, accounts: &[AccountId]) -> Result<Vec<TransactionId>, AppError>`: distinct ids, in canonical order.
  - New error codes:
    - `account.starting_balance_needs_currency`;
    - `account.starting_balance_not_allowed` (a class other than Asset or Liability);
    - `account.kind_reserved`;
    - `account.not_a_starting_balance` (the transaction given isn't one, or isn't this account's).

- [ ] **Step 1: Write the failing tests**

In `tests/accounts.rs`:
```rust
#[test]
fn feat_accounts_ac2_create_with_starting_balance_is_one_undoable_entry() {
    // EUR book. create_account("Checking", Asset/bank, EUR) with
    //   StartingBalance { amount: 1250.00, as_of: 2026-11-01, labels: ("Starting balances", "Starting balance") }
    // assert: Checking is Asset/bank in EUR; "Starting balances" is Equity/opening_balance in EUR;
    //   one transaction dated 2026-11-01, description "Starting balance",
    //   splits Checking +1250.00 and Starting balances -1250.00;
    //   history_count grew by 1; one undo removes the account, the equity account and the transaction.
}

#[test]
fn feat_accounts_ac3_usd_account_uses_its_own_starting_balances_account() {
    // EUR book with "Starting balances" (EUR) already created by an earlier account.
    // "Savings US" in USD, 500.00 → a new "Starting balances (USD)" in USD; the EUR one has no new split.
}

#[test]
fn feat_accounts_ac4_credit_card_charge_is_a_negative_balance() {
    // Liability/credit_card, amount -312.40 → own_balance == -312.40
}

#[test]
fn zero_starting_balance_creates_no_transaction() {}

#[test]
fn starting_balance_on_a_security_account_is_refused() {
    // Asset/investment in a security → Err code account.starting_balance_needs_currency; nothing stored
}

#[test]
fn starting_balance_on_a_category_is_refused() {} // account.starting_balance_not_allowed

#[test]
fn opening_balance_kind_is_reserved() {
    // create_account(kind OpeningBalance) → account.kind_reserved;
    // update_account changing the "Starting balances" account's kind to Other → account.kind_reserved
}
```

In `tests/starting_balances.rs`:
```rust
#[test]
fn starting_balances_lists_each_starting_balance_transaction() {
    // Checking 1250.00 (2026-11-01), Visa -312.40, Cash without one, plus an ordinary
    // transaction Checking → Groceries → rows exactly [Checking 1250.00, Visa -312.40] (name order)
}

#[test]
fn feat_accounts_ac19_editing_a_starting_balance_changes_that_transaction_and_undoes() {
    // set_starting_balance(Checking, Some(txn), 1300.00, same date) → same txn id and split ids,
    // Checking +1300.00 and equity -1300.00; one undo → 1250.00 again
}

#[test]
fn adding_a_starting_balance_to_an_existing_account() {} // transaction None → creates; opening account reused

#[test]
fn zero_amount_removes_the_starting_balance() {} // returns None; transaction gone; undo restores

#[test]
fn another_transaction_is_not_a_starting_balance() {} // account.not_a_starting_balance
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-app --test accounts --test starting_balances`
Expected: compile errors (`create_account` takes two arguments, `starting_balances` missing).

- [ ] **Step 3: Implement**
  - Move `Working`, `opening_balance_account` and the transaction part of `set_up_row` into `commands/starting_balance.rs` as `pub(crate)` helpers. `setup.rs` calls them; its tests stay green unchanged.
  - Add the third parameter to `create_account` and the kind checks to `create_account` and `update_account`.
  - Storage: `transactions_with_splits_in` is one `SELECT DISTINCT transaction_id FROM splits WHERE account_id IN (…)` joined for canonical order. `starting_balances` reads the opening-balance accounts' transactions with it and keeps the two-split ones.

- [ ] **Step 4: Run them, expecting a pass**

Run: `cargo test -p ocash-app && cargo test -p ocash-storage-sqlite`. Expected: PASS (`setup.rs` included).

- [ ] **Step 5: Commit**: `FEAT-ACCOUNTS: starting balances on create and edit in the core (AC2-AC4, AC19 core)`

---

### Task 2: Rename, move, hide and the account queries

**Files:**
- Create: `crates/ocash-app/src/queries/accounts.rs`
- Modify: `crates/ocash-app/src/commands/account.rs`, `crates/ocash-app/src/queries/mod.rs`, `crates/ocash-app/src/{session.rs,summary.rs}`, `crates/ocash-app/src/ports.rs`, `crates/ocash-storage-sqlite/src/{store.rs,repo/transaction.rs,sql/queries.rs}`
- Test: `crates/ocash-app/tests/accounts.rs`, `crates/ocash-app/tests/account_queries.rs` (new)

**Interfaces:**
- Consumes: `AccountTree::{validate_update, descendants}`, `own_balances_as_of`, `total_balance`, `plain_display`.
- Produces:
  - `BookSession::rename_account(&self, origin, id, name: AccountName) -> Result<Committed<Account>, AppError>`. Summary `history.rename_account` with `old` and `name`.
  - `BookSession::move_account(&self, origin, id, parent: Option<AccountId>) -> Result<Committed<Account>, AppError>`. Summary `history.move_account` with `name`.
  - `BookSession::set_account_hidden(&self, origin, id, hidden: bool) -> Result<Committed<Account>, AppError>`. Summary `history.hide_account` or `history.unhide_account` with `name`.
  - `pub struct AccountUsage { pub transactions: u64, pub children: u64, pub balances: Vec<Money> }`, and `BookSession::account_usage(&self, id, today: Date) -> Result<AccountUsage, AppError>`. `balances` has plain signs and leaves out zero amounts.
  - `pub enum TargetPurpose { Parent, Transactions, Children }` and `BookSession::account_targets(&self, id, purpose) -> Result<Vec<AccountId>, AppError>` (decision 6).
  - `BookSession::account_name_free(&self, parent: Option<AccountId>, name: &AccountName, except: Option<AccountId>) -> Result<bool, AppError>`.
  - `StoreRead::transaction_count(&self, account: AccountId) -> Result<u64, AppError>`, counting distinct transactions.

- [ ] **Step 1: Write the failing tests**

`tests/accounts.rs`:
```rust
#[test]
fn feat_accounts_ac21_rename_is_one_entry_and_refuses_a_sibling_name() {
    // rename Groceries → "Supermarket": stored, summary history.rename_account {old, name};
    // rename to "rent" next to "Rent" → account.duplicate_name
}

#[test]
fn feat_accounts_ac13_move_into_a_same_class_parent() {} // Coffee (Expense) into Food → parent == Food

#[test]
fn feat_accounts_ac12_move_into_another_class_is_refused() {} // Coffee into Checking → account.class_mismatch

#[test]
fn feat_accounts_ac14_move_into_a_name_collision_is_refused() {
    // Food has Groceries; top-level Groceries moved into Food → account.duplicate_name; nothing changed
}

#[test]
fn move_below_itself_is_refused() {} // account.cycle

#[test]
fn feat_accounts_ac15_hidden_account_still_counts_in_net_worth() {
    // Old savings 120.00 hidden → account.hidden; sidebar_balances net_worth unchanged;
    // one undo → hidden false
}
```

`tests/account_queries.rs`:
```rust
#[test]
fn usage_counts_transactions_children_and_balances() {
    // Restaurants with 3 transactions, one of them with two splits in Restaurants → transactions == 3;
    // children == 2; balances == [plain total incl. children as of today]
}

#[test]
fn feat_accounts_ac13_parent_targets_are_same_class_without_self_and_descendants() {
    // Coffee (Expense, under Food/Drinks): targets(Parent) == every Expense account except Coffee and
    // its subtree; no Asset, Income or Equity account
}

#[test]
fn feat_accounts_ac18_transaction_targets_have_the_same_commodity_and_no_placeholder() {
    // USD account with children: targets(Transactions) == USD non-placeholder accounts,
    // without the account and its descendants
}

#[test]
fn targets_leave_out_hidden_accounts_and_their_subtrees() {}

#[test]
fn name_free_folds_case_and_ignores_the_account_itself() {
    // "GROCERIES" under Food where "Groceries" exists → false; with except = Groceries → true;
    // "Straße" vs existing "STRASSE" → false (full case folding)
}
```

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-app --test accounts --test account_queries`
Expected: compile errors.

- [ ] **Step 3: Implement** the three commands with `AccountTree::validate_update` on the changed copy. Implement the queries in `queries/accounts.rs` inside one `store().read`. Storage: `transaction_count` is `SELECT COUNT(DISTINCT transaction_id) FROM splits WHERE account_id = ?`.

- [ ] **Step 4: Run them, expecting a pass**

Run: `cargo test -p ocash-app`. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-ACCOUNTS: rename, move, hide and account queries in the core (AC12-AC15, AC18, AC21 core)`

---

### Task 3: Delete and merge in one command

**Files:**
- Modify: `crates/ocash-app/src/commands/account.rs`, `crates/ocash-app/src/{session.rs,error.rs,summary.rs}`
- Test: `crates/ocash-app/tests/account_delete.rs` (new), `crates/ocash-app/tests/properties.rs`

**Interfaces:**
- Consumes: `account_targets` (Task 2), `transactions_with_splits_in` (Task 1), `transaction::validate`, `StoreContext`.
- Produces:
  - `pub enum ParentChoice { TopLevel, Account(AccountId) }`
  - `BookSession::delete_account_moving(&self, origin, id, transactions_to: Option<AccountId>, children_to: Option<ParentChoice>) -> Result<Committed<()>, AppError>`.
    - Summary: `history.merge_account` with `name` and `target` when `transactions_to` is set; otherwise `history.delete_account`.
    - Errors per decision 7.
  - Change order inside the entry: transaction updates, child account updates, then the account delete. Undo replays them in reverse, so the account exists again before its splits point back.

- [ ] **Step 1: Write the failing tests** (`tests/account_delete.rs`):

```rust
#[test]
fn feat_accounts_ac17_merge_moves_all_transactions_in_one_undoable_entry() {
    // Restaurants with 214 transactions (some reconciled), Eating out with 10.
    // delete_account_moving(Restaurants, Some(Eating out), None)
    // → Eating out register_len == 224; Restaurants gone; history grew by 1;
    //   reconcile states unchanged; undo → Restaurants back, each split back with its original split id.
}

#[test]
fn merge_keeps_a_transaction_that_already_touches_the_target() {
    // transfer 50.00 Restaurants → Eating out, then merge: the transaction has 2 splits in Eating out,
    // still balances; Eating out's balance is the sum of both accounts' balances; undo restores both
}

#[test]
fn delete_moving_children_to_the_top_level() {} // children's parent == None; account gone

#[test]
fn delete_moving_children_into_a_name_collision_changes_nothing() {
    // child "Savings" moved to top level where "Savings" exists → account.duplicate_name {name: "Savings"};
    // history_count unchanged
}

#[test]
fn delete_without_a_needed_target_is_refused() {} // account.delete_needs_target, both cases

#[test]
fn feat_accounts_ac18_a_target_in_another_commodity_is_refused() {} // account.invalid_target

#[test]
fn opening_balance_account_with_transactions_cannot_be_deleted() {} // account.opening_balance_in_use

#[test]
fn undoing_a_merge_of_more_than_1000_transactions_writes_a_backup_first() {
    // 1001 transactions; undo → a BulkUndo backup file exists (DOM-HISTORY rule 10)
}
```

In `tests/properties.rs`, extend the operation generator with `MergeAccount(i, j)` (same-commodity pairs only) so that "any sequence keeps the book balanced and undo restores the previous state" covers merges.

- [ ] **Step 2: Run them, expecting a failure**

Run: `cargo test -p ocash-app --test account_delete --test properties`. Expected: compile errors.

- [ ] **Step 3: Implement** in `account.rs`:
  - Check the targets against `account_targets`.
  - Rewrite each affected transaction's splits whose `account == id`, validating each with `transaction::validate`.
  - Move the children with the tree's position check, against the tree as it is after the earlier moves.
  - Then delete the account.
  - Derived prices don't change, because the commodity is the same. Assert this with `debug_assert`, and with a test assertion in the 214-transaction test: `prices_for(txn)` is unchanged.

- [ ] **Step 4: Run them, expecting a pass**

Run: `cargo test -p ocash-app`. Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-ACCOUNTS: delete and merge with moved transactions and sub-accounts (AC17, AC18 core)`

---

### Task 4: Sidebar holdings and net-worth details in the core

**Files:**
- Modify: `crates/ocash-app/src/queries/sidebar.rs`
- Test: `crates/ocash-app/tests/sidebar.rs`

**Interfaces:**
- Produces:
  - `pub struct Holding { pub quantity: Money, pub unit_price: Option<Money>, pub price_date: Option<Date> }`
  - `SidebarValue::Valued { valuation: Valuation, holding: Holding }`, which replaces `Valued(Valuation)`.

- [ ] **Step 1: Extend and add the failing tests**
  - Extend `feat_accounts_ac10_a_holding_is_valued_with_its_price` with these assertions:
    - `holding.quantity == 5.0000 VWCE`;
    - `unit_price == 200.00 EUR`;
    - `price_date == today`;
    - status `Stale` with a 30-day-old price;
    - `unit_price == None` and status `Missing` without a price.
  - Add `feat_accounts_ac11_net_worth_converts_and_lists_what_is_missing`:
    - Checking 3180.25 EUR, Savings US 1000.00 USD with USD→EUR 0.92, Credit card −312.40.
    - Then `net_worth.known == 3787.85 EUR`.
    - Without the USD price: `known == 2867.85 EUR`, `is_incomplete()`, and `unconverted == [1000.00 USD]`.
  - `feat_accounts_ac8` and `ac9` exist already. Leave them.

- [ ] **Step 2: Run, expecting a failure**: `cargo test -p ocash-app --test sidebar` (compile error on `holding`).

- [ ] **Step 3: Implement** with `PriceTable::price_at(security, target, today, policy)`. It's the same lookup `value_of` uses, so the two can't disagree.

- [ ] **Step 4: Run, expecting a pass.**

- [ ] **Step 5: Commit**: `FEAT-ACCOUNTS: holding details for sidebar tooltips (AC10, AC11 core)`

---

### Task 5: API contract for M6b

**Files:**
- Modify: `crates/ocash-api/src/dto/{account.rs,sidebar.rs,requests.rs,mod.rs}`, `crates/ocash-api/src/{operations.rs,dispatch.rs,message_keys.rs}`, `ui/src/api/generated/*` (via `just gen`)
- Test: `crates/ocash-api/tests/account_ops.rs` (new), `apps/server/tests/smoke.rs`, `apps/desktop/tests/ipc.rs`

**Interfaces:**
- Produces these operations, all in the `book` scope:

| Operation | Request | Response |
|-----------|---------|----------|
| `create_account` (changed) | `{ draft: AccountDraftDto, starting_balance: StartingBalanceDto \| null }` | `CommittedDto<AccountDto>` |
| `rename_account` | `{ id, name }` | `CommittedDto<AccountDto>` |
| `move_account` | `{ id, parent: IdText \| null }` | `CommittedDto<AccountDto>` |
| `set_account_hidden` | `{ id, hidden }` | `CommittedDto<AccountDto>` |
| `delete_account_moving` | `{ id, transactions_to: IdText \| null, children_to: ParentChoiceDto \| null }` | `CommittedDto<()>` |
| `account_usage` | `{ id, today: DateText }` | `AccountUsageDto { transactions: u64, children: u64, balances: MoneyDto[] }` |
| `account_targets` [list] | `{ id, purpose: 'parent' \| 'transactions' \| 'children' }` | `IdText[]` |
| `account_name_free` | `{ parent: IdText \| null, name, except: IdText \| null }` | `bool` |
| `starting_balances` [list] | `EmptyRequest` | `StartingBalanceRowDto[]` (`account, transaction, amount: DecimalText, date: DateText`) |
| `set_starting_balance` | `{ account, transaction: IdText \| null, amount: DecimalText, as_of: DateText, labels: StartingBalanceLabelsDto }` | `CommittedDto<IdText \| null>` |

  - `StartingBalanceDto { amount: DecimalText, as_of: DateText, labels: StartingBalanceLabelsDto }`, reusing M6a's labels DTO.
  - `ParentChoiceDto` is `{ kind: 'top_level' } | { kind: 'account', id }`.
  - `SidebarValueDto::Valued` gains `holding: HoldingDto { quantity: MoneyDto, unit_price: MoneyDto | null, price_date: DateText | null }`.
  - `account_targets` returns at most the book's account count, so it isn't paged. `[list]` marks it as a read for the transports' read-only rules, as `list_accounts` is marked.
  - `account_name_free` with an invalid name returns `account.invalid_name`, which the dialog shows as the field's error.

- [ ] **Step 1: Write the failing tests** in `tests/account_ops.rs`, through `dispatch` on a real book, as in `setup_ops.rs`:
  - `create_account_with_starting_balance_round_trips`;
  - `delete_account_moving_maps_parent_choice`;
  - `account_targets_rejects_unknown_purpose` (a serde error, mapped to `api.bad_request`);
  - `set_starting_balance_zero_returns_null`;
  - `sidebar_valued_row_has_holding`.

  Transports: in each of `apps/server/tests/smoke.rs` and `apps/desktop/tests/ipc.rs`, add one test, `m6b_account_operations_are_routed`, that calls `account_usage` and `rename_account` through the transport.

- [ ] **Step 2: Run, expecting a failure**: `cargo test -p ocash-api --test account_ops`.

- [ ] **Step 3: Implement** the DTOs and dispatch functions. Each dispatch function only converts. Add every new error code and summary key to `message_keys.rs`. Run `just gen`.

- [ ] **Step 4: Run, expecting a pass**: `cargo test -p ocash-api -p ocash-server -p ocash-desktop`, then `just gen` and check that `git status` shows the regenerated files.

- [ ] **Step 5: Commit**: `FEAT-ACCOUNTS: API operations for managing accounts and starting balances` (includes `ui/src/api/generated`, and en/de stubs for the new keys so that the catalog check passes; the final copy lands with the UI tasks)

---

### Task 6: UI: account types, tree order, icons and sidebar values

**Files:**
- Create: `ui/src/features/accounts/account-types.ts` (moved, with its test), `ui/src/shell/sidebar-values.ts`, `ui/src/shell/AccountTreeRow.vue`
- Modify: `ui/src/shell/{tree.ts,AccountTree.vue}`, `ui/src/stores/prefs.ts`, `ui/src/features/settings/SettingsView.vue`, `ui/src/features/book/create/StepAccounts.vue` (import path), `ui/src/i18n/locales/{en,de}.json`
- Test: `ui/src/features/accounts/account-types.test.ts`, `ui/src/shell/tree.test.ts`, `ui/src/shell/sidebar-values.test.ts`, `ui/src/shell/shell.test.ts`, `ui/src/features/settings/settings.test.ts`

**Interfaces:**
- Produces:
  - `account-types.ts`:
    - `AccountType` gains `group: 'accounts' | 'categories'`, and `class` widens to all five classes.
    - `ACCOUNT_TYPES` lists the eleven types of §1.1 in order, with keys `bank, cash, investment, receivable, other_asset, credit_card, loan, payable, other_debt, spending, income`.
    - `ASSET_DEBT_TYPES` is the first nine. The setup flow uses it.
    - `typeOf(class, kind): AccountType | null`, and `iconFor(a: Pick<AccountDto,'class'|'kind'>): Component`. Equity uses `Scale` (decision 10).
  - `tree.ts`: `TreeNode` gains `code: string | null`, `class: AccountClassDto` and `kind: AccountKindDto`. Siblings sort by `code` first (numeric-aware collator), then by name.
  - `sidebar-values.ts`:
    - `presentValue(v: SidebarValueDto, commodities: Map<string, CommodityDto>): RowValue | null`, where `RowValue = { amount: MoneyDto | null; marker: 'stale' | 'missing' | 'incomplete' | null; tooltip: TooltipParts }`.
    - `TooltipParts` is one of:
      - `{ kind: 'holding'; quantity; unitPrice; date }`;
      - `{ kind: 'stale'; date }`;
      - `{ kind: 'missing'; symbol }`;
      - `{ kind: 'incomplete'; unconverted: MoneyDto[] }`;
      - `{ kind: 'none' }`.
    - `AccountTreeRow` turns the parts into text with `formatMoney` and `formatDate`.
  - `Prefs.categoryTotals: 'this_month' | 'this_year' | 'none'` (decision 9).
  - `AccountTreeRow.vue` props: `{ node, value: RowValue | null, active, selected, depth, expanded, renaming }`.

- [ ] **Step 1: Write the failing tests**
  - `tree.test.ts`: `FEAT-ACCOUNTS-AC7: numbered siblings first by number, then names by German collation`. Input: Groceries, Rent (1000), Zoo (200), Ärzte, with language `de`. Expected order: `['Zoo','Rent','Ärzte','Groceries']`.
  - `account-types.test.ts`: `FEAT-ACCOUNTS-AC1: eleven types in the spec order` (class/kind pairs), and `iconFor maps every type to its §1.1 icon`.
  - `sidebar-values.test.ts`:
    - `FEAT-ACCOUNTS-AC10: holding tooltip parts, stale marker, missing shows no amount`;
    - `FEAT-ACCOUNTS-AC11: incomplete aggregate keeps the known total and lists unconverted`.
  - `shell.test.ts` (with `mountShell`):
    - `FEAT-ACCOUNTS-AC8: Checking row shows €3,180.25` (the mock returns the core's value; the UI shows it as given);
    - `FEAT-ACCOUNTS-AC9: category header reads "Categories · This month" and "None" hides category amounts`. The second asserts that the request's `period` is `none` and no amount is rendered on category rows;
    - `FEAT-ACCOUNTS-AC11: Accounts header shows net worth €3,787.85, and with a missing USD price €2,867.85 with the incomplete icon whose tooltip lists USD 1,000.00`;
    - `FEAT-ACCOUNTS-AC10: investment row tooltip reads "5.0000 VWCE × 200.00 EUR, <date>"`;
    - `rows show the type icon` (Checking → `landmark`, Groceries → `tag`).
  - `settings.test.ts`: `Category totals preference has This month, This year, None and is stored`.

- [ ] **Step 2: Run, expecting a failure**: `pnpm -C ui vitest run src/shell src/features/accounts src/features/settings`.

- [ ] **Step 3: Implement**
  - Move `account-types.ts` with `git mv` and update the setup flow's import.
  - Split the row out of `AccountTree.vue` into `AccountTreeRow.vue`.
  - Group headers: "Accounts" shows `net_worth` with the incomplete marker. "Categories" shows no amount. "Other" shows none in plain mode (§3.6).
  - Markers use `OIcon` `triangle-alert` inside `OTooltip`. The icon has screen-reader text: the tooltip's sentence.

- [ ] **Step 4: Run, expecting a pass.**

- [ ] **Step 5: `just check`, then commit**: `FEAT-ACCOUNTS: sidebar order, icons, balances and category totals preference (AC1 types, AC7-AC11)`

---

### Task 7: UI: Add / Edit account dialog and the account commands

**Files:**
- Create: `ui/src/features/accounts/{account-form.ts,actions.ts,commands.ts,dialogs.ts,AccountDialog.vue,SecurityDialog.vue}`
- Modify: `ui/src/shell/AppShell.vue` (dialog host and command registration), `ui/src/shell/AccountTree.vue` (empty state's **Add account** enabled), `ui/src/features/accounts/AccountView.vue` (registers view-context account commands for the open account), locales
- Test: `ui/src/features/accounts/account-form.test.ts`, `ui/src/features/accounts/AccountDialog.test.ts`, `ui/src/features/accounts/commands.test.ts`

**Interfaces:**
- Consumes: `create_account`, `update_account`, `account_usage`, `account_name_free`, `create_security`; `ACCOUNT_TYPES`, `toStartingBalance` and `defaultDirection`; `useUndoRedo`; `useToast`; and the book create flow's ISO currency list (`features/book/create/currencies.ts`).
- Produces:
  - `account-form.ts`:
    - `interface AccountForm { name; typeKey: string | null; cls: AccountClassDto; kind: AccountKindDto; parent: string | null; currency: CommodityChoiceDto; startingAmount: DecimalText | null; direction: Direction; asOf: DateText; placeholder; code; description; notes; hidden }`.
    - `initialForm(opts: { mode: 'create' | 'edit'; account?: AccountDto; parent?: AccountDto; category?: boolean; defaultCurrency: string }): AccountForm`.
    - `chooseType(f, type, accounts): { form; parentReset: boolean }`. It resets `parent` to `null` when the class differs (§2.2, AC5).
    - `typesFor(parent: AccountDto | null, expert: boolean): AccountType[]`.
    - `toDraft(f): AccountDraftDto`, `toStartingBalanceDto(f, labels): StartingBalanceDto | null` and `toUpdated(f, account): AccountDto`. `toStartingBalanceDto` uses `toStartingBalance` from `account-types.ts` for the sign.
  - `actions.ts`, `useAccountActions()`, with:
    - `create(draft, starting)`: navigates to `/accounts/<id>` (decision 12);
    - `update(dto)`, `rename(id, name)`, `move(id, parent)`, `setHidden(id, hidden)`, `remove(id)`, and `deleteMoving(id, txTo, childrenTo)`.
    - Each invalidates the accounts, sidebar and peek queries, and shows the §5.4/§6.1/§7.1 toast with Undo where the spec asks for one.
  - `dialogs.ts`, `useAccountDialogs()`, with `openAdd({ category?, parent? })`, `openEdit(id)`, `openMove(id)`, `openDelete(id, { merge?: boolean })` and `startRename(id)`. One host component in `AppShell` renders the open dialog.
  - `commands.ts`:
    - `accountCommands(ctx: () => { accountId: string | null })` returns the §8 commands: `account.new`, `account.newCategory`, `account.newChild`, `account.edit`, `account.rename`, `account.move`, `account.merge`, `account.hide`, `account.unhide`, `account.delete`, `account.showHidden` and `settings.startingBalances`.
    - `treeMenuItems(account, ctx)` returns the context menu in §8's order.

- [ ] **Step 1: Write the failing tests**
  - `account-form.test.ts`:
    - `FEAT-ACCOUNTS-AC5: choosing Bank account inside Food resets Inside to Top level`;
    - `typesFor a parent of class Expense offers only Spending category`;
    - `starting balance Charge 312.40 becomes -312.40` (AC4 UI half);
    - `default currency is the parent's commodity, else the book's`.
  - `AccountDialog.test.ts` (component, mock client):
    - `FEAT-ACCOUNTS-AC1: plain Type lists the eleven types in order and no label has a forbidden term`. Read the forbidden terms from `ui/src/i18n/terms/en.json`, as `StepCategories.test.ts` (FEAT-BOOK-CREATE-AC19) does, and move that list into a shared `ui/src/test/terms.ts` helper used by both tests;
    - `FEAT-ACCOUNTS-AC2: Checking with 1,250.00 Money in as of 2026-11-01 sends one create_account with starting_balance {amount: "1250.00", as_of: "2026-11-01"}`, then navigates to `/accounts/<id>`;
    - `FEAT-ACCOUNTS-AC5: inline hint after the parent reset`;
    - `FEAT-ACCOUNTS-AC6: with account_usage.transactions > 0, Currency and Group are disabled with their explanations, and Type Bank → Cash sends update_account`;
    - `FEAT-ACCOUNTS-AC22: expert mode shows Class and Kind, offers Equity/other, never opening_balance`;
    - `duplicate name hint from account_name_free after the debounce`. Fake timers; one call per pause;
    - `no starting balance field for a security, and none when editing or for categories`;
    - `Enter submits once while pending`;
    - `server error account.duplicate_name shows inline on Name`;
    - `expert "Add security…" opens SecurityDialog and selects the created security`.
  - `commands.test.ts`:
    - `context menu items are Open, Add sub-account…, Edit account…, Rename, Move to…, Merge into…, Hide, Delete account… in order`;
    - `account.newChild on a category reads "Add sub-category…"`;
    - `account.unhide is available only for hidden accounts`.

- [ ] **Step 2: Run, expecting a failure**: `pnpm -C ui vitest run src/features/accounts`.

- [ ] **Step 3: Implement** with `ODialog`, `OField`, `OTextInput`, `OSelect` (Type, Class, Kind), `OCombobox` (Inside, Currency; options with `depth` for the tree), `OAmountInput`, `ODateInput` and `OCheckbox`. Account number, Description and Notes go under a "More" disclosure in plain mode.
  - Labels for the core come from the catalog: `starting_balance.account_name` and `starting_balance.description`, which M6a added.
  - Edit uses `account_usage` for the disabled states. Type changes that would change the class are disabled when `children > 0` ("Move the sub-accounts out first.") or the account has a parent ("Choose a different 'Inside' first.").

- [ ] **Step 4: Run, expecting a pass.**

- [ ] **Step 5: `just check`, then commit**: `FEAT-ACCOUNTS: Add/Edit account dialog, account commands and actions (AC1, AC2, AC4-AC6, AC22)`

---

### Task 8: UI: tree interactions — context menu, rename, hide, move and drag and drop

**Files:**
- Create: `ui/src/features/accounts/MoveDialog.vue`
- Modify: `ui/src/shell/{AccountTree.vue,AccountTreeRow.vue}`, `ui/src/features/accounts/{dialogs.ts,commands.ts}`, locales
- Test: `ui/src/shell/AccountTree.test.ts` (new), `ui/src/features/accounts/MoveDialog.test.ts`

**Interfaces:**
- Consumes: `useAccountActions`, `useAccountDialogs`, `treeMenuItems`, `account_targets`, `account_usage`.
- Produces:
  - `AccountTree` handles these keys on the active node row, in addition to M5's: `F2` runs `account.rename`, `Delete` runs `account.delete`, and `Shift+F10` or the Menu key opens `OContextMenu`.
  - Rows are `draggable="true"`. The tree keeps `dragState: { id; targets: Set<string> } | null` while dragging.
  - `MoveDialog` props: `{ accountId }`. It's an "Inside" `OCombobox` of `account_targets(id,'parent')` plus "Top level", and the primary button **Move**.

- [ ] **Step 1: Write the failing tests**
  - `AccountTree.test.ts` (component, mock client):
    - `FEAT-ACCOUNTS-AC21: F2 turns the name into a field; Enter sends rename_account; Esc sends nothing and restores`;
    - `F2 rename refuses an empty or duplicate name and stays editing`. The duplicate is the core's `account.duplicate_name` from the mock, shown inline;
    - `FEAT-ACCOUNTS-AC16: Delete on an account without transactions or children sends delete_account, with no dialog, and a toast with Undo`. `account_usage` returns zeros;
    - `Delete on an account with transactions opens Delete account…` (Task 9's dialog, stubbed here);
    - `FEAT-ACCOUNTS-AC12: dragging Coffee onto Food sends move_account(Food) and shows "Moved 'Coffee' into Food" with Undo`. Synthetic `dragstart`, `dragover` and `drop` events with a `DataTransfer` stub;
    - `FEAT-ACCOUNTS-AC12: dragging Coffee over Checking sets dropEffect none and shows the reason tooltip; drop sends nothing`;
    - `dropping on the own group header moves to top level`;
    - `FEAT-ACCOUNTS-AC15: Hide removes the row, shows "Hid 'Old savings'" with the balance hint, and Undo sends undo`;
    - `Shift+F10 opens the context menu with the §8 items`.
  - `MoveDialog.test.ts`:
    - `FEAT-ACCOUNTS-AC13: picker lists only account_targets plus Top level, keyboard selection of Food sends move_account`;
    - `FEAT-ACCOUNTS-AC14: account.duplicate_name shows "There's already an account called 'Groceries' inside Food." and keeps the dialog open`.

- [ ] **Step 2: Run, expecting a failure**: `pnpm -C ui vitest run src/shell/AccountTree src/features/accounts/MoveDialog`.

- [ ] **Step 3: Implement.**
  - The inline rename field lives in `AccountTreeRow`. While it is open, the tree's own key handling pauses. Focus returns to the tree afterwards.
  - The hide hint uses `account_usage.balances` formatted with `formatMoney`. Several commodities are joined with ", ".
  - Drag and drop follows decision 13. The invalid-target tooltip is an `OTooltip` positioned at the hovered row, with its text in a live region for screen readers.

- [ ] **Step 4: Run, expecting a pass.**

- [ ] **Step 5: `just check`, then commit**: `FEAT-ACCOUNTS: tree context menu, inline rename, hide, move dialog and drag and drop (AC12-AC16, AC21)`

---

### Task 9: UI: Delete account… and Merge into…

**Files:**
- Create: `ui/src/features/accounts/DeleteAccountDialog.vue`
- Modify: `ui/src/features/accounts/{dialogs.ts,actions.ts}`, locales
- Test: `ui/src/features/accounts/DeleteAccountDialog.test.ts`

**Interfaces:**
- Consumes: `account_usage`, `account_targets(id,'transactions')`, `account_targets(id,'children')`, `delete_account_moving`.
- Produces: `DeleteAccountDialog` props `{ accountId, merge: boolean }`. The `merge` form shows the explanation "Move all transactions into another account and remove this one." and puts the transactions picker first.

- [ ] **Step 1: Write the failing tests**
  - `FEAT-ACCOUNTS-AC17: Restaurants (214 transactions) merged into Eating out sends one delete_account_moving with transactions_to = Eating out and shows "Deleted 'Restaurants'" with Undo`;
  - `FEAT-ACCOUNTS-AC18: the transaction picker offers exactly account_targets(transactions)`;
  - `plain mode leaves opening-balance accounts out of the targets` (§7.5);
  - `counts read "Move its 214 transactions to:" and "Move its 3 sub-accounts to:"`, with a pluralised catalog message;
  - `sections appear only when the account has transactions / sub-accounts`;
  - `Move and delete is disabled until every shown picker has a value`;
  - `deleting the open account navigates to the merge target, or to Overview` (decision 12);
  - `account.duplicate_name from the core names the child inline` (Review Focus 2, UI half).

- [ ] **Step 2: Run, expecting a failure.**

- [ ] **Step 3: Implement.** It's an `ODialog` with **Move and delete** as the primary button (§7.3).

- [ ] **Step 4: Run, expecting a pass.**

- [ ] **Step 5: `just check`, then commit**: `FEAT-ACCOUNTS: Delete account and Merge into dialog (AC17, AC18)`

---

### Task 10: UI: Settings → Book → Starting balances

**Files:**
- Create: `ui/src/features/settings/StartingBalancesSection.vue`
- Modify: `ui/src/features/settings/SettingsView.vue`, `ui/src/features/accounts/commands.ts` (`settings.startingBalances`), locales
- Test: `ui/src/features/settings/StartingBalancesSection.test.ts`

**Interfaces:**
- Consumes: `starting_balances`, `set_starting_balance`, `delete_transaction`, `useAllAccounts`, `ASSET_DEBT_TYPES` (directions).
- Produces: a table (`OTable`) with columns Account, Amount (in the direction labels of the account's type) and Date, and the actions **Edit** and **Remove** per row.
  - Edit is a small `ODialog` with `OAmountInput`, direction and As of.
  - Below the table, **Add** opens the same dialog with an account picker of Asset and Liability currency accounts without a starting balance.

- [ ] **Step 1: Write the failing tests**
  - `FEAT-ACCOUNTS-AC19: changing Checking from 1,250.00 to 1,300.00 sends set_starting_balance with its transaction id and "1300.00"; the toast offers Undo`;
  - `Remove sends delete_transaction for that row, with Undo`;
  - `Add offers only currency accounts of Asset/Liability without a starting balance and sends transaction null`;
  - `empty state text` (UX notes);
  - `loading skeleton and error with Retry`;
  - `settings.startingBalances opens /settings/book and focuses the Starting balances heading`.

- [ ] **Step 2: Run, expecting a failure.**

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run, expecting a pass.**

- [ ] **Step 5: `just check`, then commit**: `FEAT-ACCOUNTS: Settings Starting balances (AC19)`

---

### Task 11: End-to-end journey, documentation and roadmap

**Files:**
- Create: `e2e/tests/accounts.spec.ts`
- Modify: `e2e/helpers/views.ts` (the tour opens the Add account dialog once for axe), `specs/features/FEAT-ACCOUNTS.md` (open questions), `docs/superpowers/plans/2026-12-05-roadmap.md`, `docs/architecture.md` if module boundaries are named there

- [ ] **Step 1: Write the end-to-end test.** It's one journey against the real web server, because these need a real browser: native drag and drop, and the toast and focus flow.
  - Add "Checking" with 1,250.00 → the URL is `/accounts/<id>` and the sidebar shows €1,250.00.
  - Add the categories "Food" and "Coffee".
  - Drag Coffee onto Food → "Moved 'Coffee' into Food", then Undo, then drag again.
  - F2-rename Coffee to "Café".
  - Delete Café (Food stays) → toast, then Undo.

  The tour gains the Add account dialog for the axe and contrast checks.

- [ ] **Step 2: Run only the affected specs**: `just e2e tests/accounts.spec.ts tests/a11y.spec.ts`. Expected: PASS.

- [ ] **Step 3: Documentation**
  - FEAT-ACCOUNTS, Open questions: add three proposals.
    1. A starting balance for security accounts: not offered until FEAT-INVESTMENTS (decision 2)?
    2. The icon for Equity accounts: Lucide `scale` (decision 10)?
    3. An amount of zero when editing a starting balance removes it (decision 4)?
  - Roadmap:
    - M6b links this plan;
    - FEAT-ACCOUNTS AC20 and FEAT-REGISTER 5.7's "Create category…" move to M7's row;
    - FEAT-ACCOUNTS moves to `implemented` at the end of M7.
  - `specs/index.md` doesn't change (FEAT-ACCOUNTS stays `accepted`).

- [ ] **Step 4: `just check`.** Expected: PASS.

- [ ] **Step 5: Commit**: `FEAT-ACCOUNTS: end-to-end journey, open questions and roadmap for M6b`

The change description lists:
- FEAT-ACCOUNTS AC1–AC19, AC21 and AC22, with their test names;
- AC20, deferred to M7;
- the three open questions;
- the new operations.
