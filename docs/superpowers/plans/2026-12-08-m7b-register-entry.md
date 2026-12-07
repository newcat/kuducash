# M7b Register: entering and editing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** You can enter and edit transactions in the register, using only the keyboard. This covers:
- the entry row, with QuickFill;
- the split editor, in plain and expert mode;
- transfers between commodities, with a suggested converted amount;
- editing in place, with `Esc`, drafts and the warning for reconciled transactions;
- Duplicate, and "Create category" from inside the entry;
- the read-only register while the connection is lost.

When this plan is done, FEAT-REGISTER and FEAT-ACCOUNTS move to `implemented`.

**Architecture:**
- **The core maps the form to splits.** The register's form is in display terms: this account's total, with a direction, and the lines on the other side. A new `EntryForm` carries this to the core, and `save_entry` turns it into stored splits:
  - it applies the sign rules of FEAT-REGISTER §4.2 with the same `SignMode` as M7a;
  - it derives the other side, and the transaction currency;
  - on an edit, it keeps split ids, actions, reconcile states and notes.

  The reverse query `entry_form` builds the form from a stored transaction, for editing, Duplicate and QuickFill. The UI never negates or adds amounts to build splits.
- **Expert split editor:** it edits raw splits (Debit positive, Credit negative) and saves through the existing `create_transaction` and `update_transaction`. The UI's only job there is to put the Debit and Credit columns back into one signed value, the reverse of M7a's columns.
- **New core queries:**
  - `suggest_conversion`: the pre-filled converted amount and its rate (DOM-PRICE rule 6);
  - `description_suggestions`: QuickFill's list;
  - `quickfill`: the form copied from the most recent transaction with that exact description.
- **API:** all new operations are in the `book` scope (ADR 0003). `just gen` regenerates the types.
- **UI:** a pure form model (`entry-form.ts`) with live previews in `decimal.js`. The core's answer is authoritative (CLAUDE.md §5.4). The parts:
  - `EntryRow.vue`: the new-entry form, outside the virtualised table, at the newest edge;
  - in-place edit rows in `OTable`, through a new `editor` slot;
  - `SplitEditor.vue`;
  - drafts kept in the existing drafts store.

  `OCombobox` gains a free-text mode, a "create" option, and options that appear only when typed.

**Tech Stack:** the existing crates and UI. **No new dependency** (`decimal.js` is already one; ADR 0005 allows it for previews).

**Spec:**
- Main spec: `specs/features/FEAT-REGISTER.md`:
  - §5–7 and §10.2–10.5, 10.8, 12.3 and 12.4;
  - AC2, AC3, AC6–AC10, AC16–AC18, AC20, AC23 and AC29;
  - the rest of AC1, AC4, AC21, AC24 and AC27.
- `specs/features/FEAT-ACCOUNTS.md` §2.4, for the dialog opened from the register.
- Read together with:
  - `specs/domain/DOM-TRANSACTION.md` rules 3–6, 11, 12, 15–17;
  - `specs/domain/DOM-PRICE.md` rules 4–6;
  - `specs/domain/DOM-HISTORY.md` rule 4;
  - `specs/ux/UX-APP-SHELL.md` §4.6, 4.7, 7.1, 7.2 and 11.2;
  - `specs/ux/UX-PRINCIPLES.md` P3, P5, P6 and P8;
  - `specs/ux/UX-DESIGN-SYSTEM.md` (`OCombobox`, `OAmountInput`, `ORadioGroup`, `OTable`);
  - `specs/nfr/NFR-I18N.md` §4 and §8.3;
  - `specs/nfr/NFR-PERFORMANCE.md` §2 and §3.
- The M7a plan (`2026-12-07-m7a-register-view.md`) for the register's query, rows and commands.

### Acceptance criteria in M7b

| Spec | Criteria |
|------|----------|
| FEAT-REGISTER | AC2, AC3, AC6, AC7, AC8, AC9, AC10, AC16, AC17, AC18, AC20, AC23, AC29. The rest of AC1 ("Add transaction" in the empty state), AC4 (new entries default to "Charge"), AC21 (a placeholder's entry requires a descendant), AC24 (the expert split editor) and AC27 (keyboard and palette for entry and editing). |
| FEAT-ACCOUNTS | No criterion left. §2.4's "returns to the entry" is the last behaviour. The spec becomes `implemented`. |

### Decisions this plan makes (raise any you disagree with at review)

1. **`EntryForm`** (in `ocash-app/src/queries/entry.rs`) is the register form in display terms:
   ```rust
   pub struct EntryForm {
       pub transaction: Option<TransactionId>, // None: a new transaction
       pub account: AccountId,                 // the account whose register this is (a non-placeholder)
       pub sign: SignMode,
       pub post_date: Date,
       pub number: Option<String>,
       pub description: String,
       pub total: EntryAmount,                 // this account's split
       pub memo: String,                       // the memo of this account's split
       pub lines: Vec<EntryLine>,              // the other side, at least one
   }
   pub struct EntryAmount {
       pub value: Decimal,          // signed, display convention of `account` under `sign`, in the transaction currency
       pub amount: Option<Decimal>, // magnitude in the split account's commodity; Some exactly when it differs from the currency
   }
   pub struct EntryLine { pub split: Option<SplitId>, pub account: AccountId, pub portion: EntryAmount, pub memo: String }
   ```
   - A line's `portion.value` uses the **same** direction convention as `total` (§7.2). So a receipt of −100.00 with lines −70.00 and −18.00 has 12.00 **left to assign** (`total − Σ portions = −12.00`, the same sign as the total). A line with the opposite sign is a refund within the receipt.
   - **Transaction currency:** the account's commodity when it's a currency. For a security, it's the book's default currency (§5.6).
   - **Stored splits**, with `d(x)` meaning "negate for Income and Equity in `Plain`" (the M7a rule):
     - this account's split: value `d(total.value)`, and amount `d(total.value)`, or `total.amount` with the value's sign;
     - each line: value `−d(portion.value)`, and amount likewise.
     - When a value is zero and an amount isn't, the amount keeps the sign the user gave. This case is rare in the plain form, and the domain accepts it (rule 5).
2. **`save_entry(origin, form) -> Committed<TransactionEdit>`** checks in this order:
   1. `total − Σ portions ≠ 0` → `AppError::Unassigned { remaining: Money }`, where `remaining` is display-signed in the transaction currency;
   2. the domain's `validate`. A placeholder or missing account comes back as the domain's error, so a placeholder register's entry without a descendant fails as DOM-TRANSACTION says (AC21).

   Then:
   - **A new transaction** goes through the existing `new_transaction` path, with summary `history.create_transaction`.
   - **An edit** goes through `update_transaction`'s path, with summary `history.update_transaction` and the `reconciled_split_changed` flag:
     - splits named by `split` ids keep their action and reconcile state;
     - this account's split is the first split of `account` in the stored order;
     - splits that the form no longer contains are removed;
     - new lines are `NotReconciled`;
     - `notes` are kept.
   - `Committed<TransactionEdit>` is reused for both. A create always has `reconciled_split_changed: false`.
3. **`entry_form(transaction, account, sign) -> EntryForm`** is the inverse of decision 1:
   - The **first** split of `account` is the total.
   - Every other split becomes a line, including further splits of `account` (their `portion.value` is `−d(value)`). So the form is lossless, and its "left to assign" is zero.
   - `amount` is filled exactly when the split's commodity differs from the currency.
   - It refuses a voided transaction with `transaction.voided` (rule 15).
   - `EntryFormView { form, reconciled: bool }`: `reconciled` is true when any split of `account` is Reconciled. The UI uses it for the warning in §10.5. The row's status, which shows the lowest state, can't answer that.
4. **Sub-account registers.**
   - A new entry's `account` is the register's account. A placeholder's register has no default, and the entry row shows a required **Account** field listing the scope's non-placeholder accounts (§8.2).
   - Editing a row uses M7a's `rowAccount(entry, scope)`. When a row touches several scope accounts, the edit uses the first scope account in split order. The others become lines, which is lossless (decision 3).
5. **`suggest_conversion`**:
   ```rust
   pub struct ConversionRequest { pub commodity: CommodityId, pub currency: CommodityId, pub date: Date, pub value: Option<Decimal>, pub amount: Option<Decimal> }
   pub struct Conversion { pub rate: Decimal, pub rate_date: Date, pub value: Decimal, pub amount: Decimal }
   ```
   - The request gives exactly one of `value` (in `currency`) and `amount` (in `commodity`). Otherwise it's `AppError::InvalidRequest`.
   - `rate = price_at(commodity, currency, date, book policy)`, and `rate_date` is the earliest date among the prices used (as in `sidebar_balances`).
   - The missing side: `amount = |value| / rate` rounded `HalfEven` to the commodity's scale, or `value = |amount| × rate` rounded `HalfEven` to the currency's scale. Both magnitudes.
   - `None` when no price exists.
   - The UI labels it "Suggested from the rate on {date}: 1 {commodity} = {rate} {currency}".

   AC10 example: 920.00 EUR with USD→EUR 0.92 dated 2026-11-20 gives `amount` 1000.00 and `rate_date` 2026-11-20.

   In a security register, the Amount field holds shares, and the converted field holds the value ("Amount in EUR"). The same request with `amount` given fills `value`.
6. **QuickFill in the core.**
   - `description_suggestions(account, query, limit ≤ 8) -> Vec<String>`:
     - Every word of `search_key(query)` must be a prefix of some word of `search_key(description)`, in any order.
     - Ranking: used in `account`, then the number of uses, then the latest canonical position, then `search_key` (so ties are stable).
     - An empty query returns nothing.
     - Storage gives one `DescriptionStat { description, uses, last: CanonicalKey, in_account: bool }` per distinct non-empty description, from one `GROUP BY description`. The filter runs in Rust. There's no cache and no index: NFR-PERFORMANCE §3.5 says "measure before optimising", and Task 2 measures it.
   - `quickfill(account, sign, description) -> Option<EntryForm>`:
     - The source is the most recent transaction (canonical order, voided ones excluded) with exactly that description that has a split in `account`. Failing that, the most recent with exactly that description anywhere.
     - From a source in `account`, it's `entry_form`, with `transaction`, the split ids, the date and the number cleared.
     - From a source elsewhere, the source's first split whose account has the **same class** as `account` stands in for this account's split. With none, it returns `None`, and only the description is set.
     - The splits are copied "exactly as recorded" (§6.2), never scaled.
7. **The UI form model** (`ui/src/features/register/entry-form.ts`) holds strings: `DecimalText` magnitudes plus a `direction: 'plus' | 'minus'` per amount.
   - It builds `EntryFormDto` by putting the sign on each magnitude. That's the direction control's meaning, the same as M7a's labels, and not accounting.
   - "Left to assign" while typing is a `decimal.js` preview. On Enter, the core's `entry.unassigned` decides, and its `remaining` fills the "Put the rest in…" line.
   - The form also tracks which fields the user has **touched**, for QuickFill (§6.2), and compares itself with its initial state for the reconciled warning (§10.5).
8. **The amount field's sign** (§5.3) comes from `directionFromInput(text, parse)`:
   - an explicit leading `+` gives `plus`, and a leading `−` or `-` gives `minus`;
   - a negative arithmetic result gives `minus`;
   - otherwise the direction stays as it is.

   The magnitude is the absolute value of the parsed result, using `decimal.js`. `OAmountInput` stays as it is. `EntryAmountField.vue` wraps it with the `ORadioGroup` and shows the signed value once the field loses focus: `+2,400.00`, or `−42.50` for "Money out".
9. **Where the rows go.**
   - The **entry row** is a form region (`role="group"`, labelled "New transaction") **outside** `OTable`: above the grid in newest-first order, and below it in oldest-first order (§2.3). This keeps the virtualiser's rows uniform.
   - An **edit row** replaces its row inside `OTable`. `OTable` gets the props `editing: string | null` and an `editor` slot that renders full-width in place of that row's cells, measured like any other row.
10. **Expert mode.**
    - The simple row's direction control uses the labels "Debit" and "Credit" (`expert.register.debit` and `expert.register.credit`) with `sign: Expert`.
    - The expert split editor (§7.3) lists every split, including this account's own: Account · Memo · Action · R · Debit · Credit, plus Amount when the commodity differs. It has a transaction-currency field. It saves a `TransactionDraftDto` through `create_transaction` or `update_transaction`.
    - The imbalance footer is a `decimal.js` preview of `Σ value`. The core's `transaction.unbalanced` decides, and its `imbalance` fills "Put the rest in…".
    - Switching between plain and expert mode while editing discards nothing: the form reloads from `entry_form` or the transaction.
11. **Drafts** use the existing `useDraftsStore`.
    - Route: `/accounts/<account_id>`. `data`: `{ kind: 'edit' | 'new', transactionId: string | null, form: EntryFormState }`. `accountId` gives the sidebar badge (UX-APP-SHELL AC20). Close and lock already ask through `DiscardDraftsDialog` (UX-APP-SHELL 4.7).
    - A row becomes a draft when the user leaves it while it's invalid (§10.3), or leaves it with changes while the connection is read-only (decision 13).
    - A valid row that the user leaves is saved. That includes navigating away: `RegisterView`'s `onBeforeRouteLeave` and `onBeforeRouteUpdate` save first and never block navigation. A failed save becomes a draft.
    - Coming back to the register restores the draft row in edit state, with its "Draft" badge and its errors.
12. **The session's register state** lives in a new Pinia store `registerSession`, in memory only:
    - `lastDate: Record<accountId, DateText>`: the entry date default (§5.2.1);
    - `lastRegister: string | null`: the account of the last register shown. The global `N` uses it.

    **`N` outside a register** opens `lastRegister`'s register and starts an entry. With no `lastRegister`, the command is unavailable with "Open an account to add a transaction." Overview's quick entry is out of scope (§5.1). Task 12 records this in FEAT-REGISTER's open questions.
13. **Disconnected** (§12.3, AC29): while `useConnectionStore().readOnly` is true:
    - the entry row's fields are disabled, with the `OField` hint "Editing is paused until the connection is back.";
    - `transaction.edit`, `transaction.new`, `transaction.duplicate` and `transaction.save` are unavailable, with the same explanation;
    - an open edit row stays as it is, and leaving it keeps a draft.

    When the connection is back, the draft is still there. Nothing saves on its own.
14. **"Create category…"** with an ellipsis opens the existing `AccountDialog` in category mode (`useAccountDialogs().openAdd({ category: true, name, returnTo: 'entry' })`). That's FEAT-ACCOUNTS §2.4's "returns to the entry", and it serves as FEAT-REGISTER §5.7's short dialog to pick the parent and class. When it's created, the new account is put into the field that opened it, and focus goes back there.

    The bare **"Create category 'Coffee'"** calls `create_account` directly:
    - top level, named "Coffee", in the transaction currency;
    - Expense when the direction is `minus` in an Asset or Liability register, or `plus` in an Expense register;
    - otherwise Income.

    Each creation is its own history entry (DOM-HISTORY rule 4, AC20).
15. **The filter toast** (AC23): after a save, `register_position_of` runs with the active filtered query. `null` means the row is hidden, and the toast "Saved. It's hidden by the current filter." appears with **Show**, which clears the filters and selects the row by URL (M7a decision 11).
16. **QuickFill can be turned off.** `Prefs.quickFill: boolean` (default `true`) appears in Settings as "Suggest from previous transactions" (§6.4). When it's off, the Description field is a plain text field.

## Global Constraints

- **Layers:** the UI does no accounting. Stored signs, the other side, conversions, suggestions and QuickFill sources all come from the core. The UI computes only `decimal.js` previews ("left to assign", the imbalance, the implied rate), and the core's answer replaces them.
- **Money:** decimals are `DecimalText` strings in the UI, never `number` (ESLint enforces it). Rounding in the core names its rule (`HalfEven`) and its precision.
- **Commands:** every change is one application command with one history entry. Creating a category and saving the transaction are two entries. Undo goes through `useUndoRedo().undo()`. No `OConfirmDialog`, so `ALLOWED_CONFIRM_USERS` doesn't change.
- **Copy:** every user-visible string is a catalog key in `en.json` and `de.json`, with a translator note for placeholders. The English source texts are FEAT-REGISTER's, verbatim:
  - "Add transaction", "Split", "Split across several categories", "Add note", "Left to assign", "{amount} left to assign", "{amount} too much assigned", "Put the rest in…", "Remove line";
  - "Assign the remaining {amount}, or change the total.";
  - "Enter an amount.", "Choose a category or account.", "Enter the amount in {commodity}.", "This transaction has no amount.";
  - "Amount in {commodity}", "Shares of {commodity}", "Suggested from the rate on {date}: {rate}";
  - "Create category '{name}'", "Create category…";
  - "Saved. It's hidden by the current filter.", "Show";
  - "Draft", "Finish or discard this transaction first.", "Go to draft", "Discard draft", "Changes discarded";
  - "This transaction is reconciled. Changing it means your balance will no longer match the bank statement you reconciled.", "Reconciled transaction changed";
  - "Editing is paused until the connection is back.", "Suggest from previous transactions";
  - every command label of the Commands table that this plan registers.

  Copy that the spec doesn't give is listed in Task 12's open questions:
  - "{amount} too much assigned. Change a line or the total." (the error when too much is assigned);
  - "Choose which account this is for." (a placeholder register's Account field);
  - "Open an account to add a transaction." (`N` with no register).
- **Plain mode:** no forbidden term in any new key (the lint already runs). "Debit", "Credit", "Action", "R", "Edit splits" and the imbalance footer exist only under `expert.`-prefixed keys.
- **Errors:** inline, with a next step, never a raw code (P8). The new codes `entry.unassigned` and `entry.conversion_request` get en/de messages through `message-keys.json`. A save error from the core keeps the row in edit state (§12.4).
- **Keyboard:** Tab order per §5.2. `Enter` saves from any field of an entry or edit row, except when an open combobox list takes the `Enter` to choose an option. `Esc` closes an open list first, and discards only when no list is open. Single-key shortcuts don't fire in fields (UX-APP-SHELL 7.1).
- **Tests:**
  - Test-first at the unit, component or integration layer (AGENTS.md §4.2).
  - End-to-end tests only in Task 12.
  - Run targeted tests while working, and `just check` once per task, before committing.
- **Commits:** start with `FEAT-REGISTER:` (or `FEAT-ACCOUNTS:`) and end with the session's attribution lines.

## Review Focus

1. **Editing a transaction with several splits in this account, or a line in another commodity, then saving without changes.**
   - Expected: the stored transaction is unchanged: the same split ids, values, amounts, reconcile states, actions and notes. No history entry beyond the identical update is written, and no price changes.
   - Task 1 pins it with `entry_form_round_trips_losslessly`, a property test over random balanced transactions: `save_entry(entry_form(t)) == t`.
2. **Enter while a combobox list is open** (Category or Description).
   - Expected: `Enter` chooses the highlighted option and doesn't save. The next `Enter` saves.
   - Task 6 pins it with "Enter on an open category list picks the option and doesn't save".
3. **Leaving an edit row by navigating to another account, while the save fails** (for example, the core refuses the transaction).
   - Expected: navigation proceeds, the edit is kept as a draft with the core's error, and the sidebar shows the badge.
   - Task 9 pins it with "a failed save on route leave keeps a draft with the error".
4. **QuickFill after the user typed only the date.**
   - Expected: the date is the user's and was never QuickFill's to copy, so category, amount, direction and memo are filled.
   - Typing into the amount, then clearing it again, still counts as touched (§6.2: "fields the user has already typed into").
   - Task 7 pins it with "a touched-then-cleared amount isn't overwritten".
5. **A suggested converted amount after the user changes the main amount or the date.**
   - Expected: the suggestion follows until the user types into the converted field. After that, the field is theirs and the label switches to the live implied rate.
   - Task 6 pins it with "the converted field follows the amount until typed into".

---

## File structure

Rust (new or changed):

| File | Responsibility |
|------|----------------|
| `crates/ocash-app/src/queries/entry.rs` (new) | `EntryForm`, `EntryAmount`, `EntryLine`, `EntryFormView`, `entry_form`, the form ↔ splits mapping |
| `crates/ocash-app/src/commands/entry.rs` (new) | `save_entry` |
| `crates/ocash-app/src/queries/quickfill.rs` (new) | `description_suggestions`, `quickfill` |
| `crates/ocash-app/src/queries/conversion.rs` (new) | `suggest_conversion` |
| `crates/ocash-app/src/{error.rs,ports.rs}` | `AppError::Unassigned`; `StoreRead::description_stats` and `latest_with_description` |
| `crates/ocash-storage-sqlite/src/{store.rs,sql/queries.rs}` | The storage side of the above |
| `crates/ocash-api/src/dto/entry.rs` (new), `dto/requests.rs`, `operations.rs`, `dispatch.rs`, `message_keys.rs` | DTOs and operations |

UI (new unless marked):

| File | Responsibility |
|------|----------------|
| `ui/src/design-system/components/OCombobox.vue` (changed), `menu.ts` (changed) | Free-text mode, create option, options shown only when typed |
| `ui/src/design-system/components/OTable.vue` (changed) | `editing` prop and `editor` slot |
| `ui/src/features/register/entry-form.ts` | Form state, conversion to and from DTOs, touched fields, previews, validation, reconciled-change check |
| `ui/src/features/register/entry-options.ts` | Category or account options and account options for the scope |
| `ui/src/features/register/EntryAmountField.vue` | Amount, direction and the sign in the field |
| `ui/src/features/register/ConvertedField.vue` | The converted amount, its suggestion and the implied rate |
| `ui/src/features/register/EntryFields.vue` | The fields shared by the entry row and edit rows |
| `ui/src/features/register/EntryRow.vue` | The new-entry form region |
| `ui/src/features/register/SplitEditor.vue`, `ExpertSplitEditor.vue` | §7.2 and §7.3 |
| `ui/src/features/register/use-entry.ts` | One row's editing session: load, save, discard, draft, toasts |
| `ui/src/stores/register-session.ts` | `lastDate`, `lastRegister` |
| `ui/src/stores/prefs.ts` (changed), `ui/src/features/settings/SettingsView.vue` (changed) | `quickFill` |
| `ui/src/features/register/{RegisterView.vue,commands.ts}` (changed) | Wiring, commands |
| `ui/src/features/accounts/{dialogs.ts,AccountDialog.vue,AccountDialogHost.vue}` (changed) | `name` and `returnTo: 'entry'` |
| `ui/src/commands/global.ts` (changed) | `transaction.new` (`N`) |
| `ui/src/i18n/locales/{en,de}.json`, `ui/src/i18n/notes.json` (changed) | Copy |

---

### Task 1: `EntryForm`, `entry_form` and `save_entry` in the core

**Files:**
- Create: `crates/ocash-app/src/queries/entry.rs`, `crates/ocash-app/src/commands/entry.rs`
- Modify: `crates/ocash-app/src/{queries/mod.rs,commands/mod.rs,error.rs,lib.rs}`
- Test: `crates/ocash-app/tests/entry.rs` (new), `crates/ocash-app/tests/properties.rs`

**Interfaces:**
- Consumes: `SignMode`, the class-based sign rule of `queries/register.rs` (move it to a `pub(crate) fn display_sign(class: AccountClass, sign: SignMode) -> Decimal` if it isn't one already), `new_transaction`, `replace`, `build_transaction`, `transaction::check_edit`, `TransactionEdit`.
- Produces:
  - The types of decision 1, plus `pub struct EntryFormView { pub form: EntryForm, pub reconciled: bool }`.
  - `BookSession::entry_form(&self, transaction: TransactionId, account: AccountId, sign: SignMode) -> Result<EntryFormView, AppError>`.
  - `BookSession::save_entry(&self, origin: Origin, form: EntryForm) -> Result<Committed<TransactionEdit>, AppError>`.
  - `AppError::Unassigned { remaining: Money }`, with code `entry.unassigned` and params `amount` (display-signed `DecimalText`) and `commodity`.
  - `pub(crate) fn form_to_draft(form: &EntryForm, ctx: …) -> Result<TransactionDraft, AppError>` and `pub(crate) fn transaction_to_form(…) -> EntryForm`. Task 2 reuses both.

- [ ] **Step 1: Write the failing tests** in `tests/entry.rs` (reuse `tests/common` book builders):
```rust
#[test]
fn feat_register_ac2_saves_checking_to_groceries() {
    // form { account: Checking, sign: Plain, date: today, description: "REWE Markt",
    //   total: { value: -42.50 }, lines: [{ account: Groceries, portion: { value: -42.50 } }] }
    // → stored splits Checking value/amount -42.50 EUR, Groceries +42.50 EUR; summary history.create_transaction
}

#[test]
fn feat_register_ac3_money_in_is_a_debit() {
    // total +2400.00, line Salary +2400.00 → Checking +2400.00, Salary -2400.00
}

#[test]
fn feat_register_ac4_charge_on_a_credit_card_is_a_credit() {
    // Visa (credit_card), total -20.00, line Groceries -20.00 → Visa -20.00, Groceries +20.00
}

#[test]
fn income_register_plain_entry_negates() {
    // Salary register (Plain), total +2400.00 "Received", line Checking +2400.00 → Salary -2400.00, Checking +2400.00;
    // the same form with sign: Expert, total -2400.00 → the same stored splits
}

#[test]
fn feat_register_ac8_unassigned_remainder_is_refused_then_saved() {
    // total -100.00, lines Groceries -70.00, Household -18.00
    // → Err(Unassigned { remaining: -12.00 EUR }), nothing stored, no history entry;
    // add line Household Misc -12.00 → Ok, 4 splits: Checking -100.00, +70.00, +18.00, +12.00
}

#[test]
fn over_assigned_remainder_has_the_opposite_sign() {} // total -100, lines -70, -40 → remaining +10.00

#[test]
fn feat_register_ac10_currency_transfer_stores_rule_12_and_records_the_price() {
    // Checking EUR → Savings US USD, date 2026-11-28, total -920.00,
    // line { Savings US, portion { value: -920.00, amount: Some(1000.00) } }
    // → Checking value -920.00 amount -920.00; Savings US value 920.00 amount 1000.00 USD;
    // one price USD→EUR 0.92 source Transaction dated 2026-11-28
}

#[test]
fn security_register_entry_uses_the_default_currency() {
    // VWCE account register: total { value: 1000.00, amount: Some(5.0000) }, line Brokerage cash EUR { value: 1000.00 }
    // → currency EUR; Depot value 1000.00 amount 5.0000 VWCE; Brokerage cash -1000.00
}

#[test]
fn feat_register_ac21_placeholder_account_is_refused() {
    // form.account = placeholder Food → Err(Transaction([PlaceholderAccount { .. }]))
}

#[test]
fn zero_amount_is_allowed() {} // total 0.00, line Groceries 0.00 → stored, two zero splits

#[test]
fn edit_keeps_split_ids_states_actions_and_notes() {
    // stored: Checking (Cleared, action "ATM"), Groceries; notes "n"
    // entry_form → change total to -50.00 and line to -50.00 → save_entry → same split ids,
    // Checking still Cleared with action "ATM", notes "n", summary history.update_transaction
}

#[test]
fn edit_removes_dropped_lines_and_adds_new_ones_not_reconciled() {}

#[test]
fn feat_register_ac16_edit_of_a_reconciled_split_flags_it() {
    // Checking split Reconciled; entry_form(..).reconciled == true; amount edited → reconciled_split_changed true
}

#[test]
fn entry_form_puts_further_own_splits_into_lines() {
    // txn: Checking -60, Checking -40, Groceries +100 (stored order)
    // assert: total.value == -60.00; lines == [(Checking, +40.00), (Groceries, -100.00)] in display signs;
    // total - Σ portions == 0
}

#[test]
fn entry_form_of_a_voided_transaction_is_refused() {} // → AppError code transaction.voided
```
`tests/properties.rs`:
```rust
proptest! {
    #[test]
    fn entry_form_round_trips_losslessly(t in balanced_transaction(2..6), sign in sign_mode()) {
        // store t; for each account a of t: save_entry(entry_form(t, a, sign).form) leaves t unchanged
        // (ids, values, amounts, states, actions, notes) and no derived price changes
    }

    #[test]
    fn feat_register_ac9_save_entry_never_stores_an_unbalanced_transaction(form in any_entry_form()) {
        // random totals, lines (0..5), accounts (incl. placeholders) and amounts:
        // after save_entry, Ok ⇒ the stored transaction sums to zero; Err ⇒ the store is unchanged;
        // and the account count never changes
    }
}
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `cargo test -p ocash-app --test entry --test properties`. Expected: compile errors (`EntryForm`, `save_entry` and `entry_form` missing).

- [ ] **Step 3: Implement** decisions 1–3:
  - The remainder check adds the display-signed decimals in Rust with `checked_add`. Overflow maps to `TransactionError::Overflow`.
  - Order of an edit's splits: this account's split first, then the lines in form order. Ids are kept where named.

- [ ] **Step 4: Run them, expecting a pass.** Run: `cargo test -p ocash-app`. Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: entry forms and save_entry in the core (AC2, AC3, AC4, AC8, AC9, AC10, AC16 core)`

---

### Task 2: Conversion suggestions and QuickFill in the core

**Files:**
- Create: `crates/ocash-app/src/queries/conversion.rs`, `crates/ocash-app/src/queries/quickfill.rs`
- Modify: `crates/ocash-app/src/ports.rs`, `crates/ocash-storage-sqlite/src/{store.rs,sql/queries.rs}`
- Test: `crates/ocash-app/tests/entry.rs`, `crates/ocash-storage-sqlite/tests/store.rs` (or the crate's existing store-read test file)

**Interfaces:**
- Consumes: `PriceTable::price_at`, `search_key`, `transaction_to_form` (Task 1), `round_significant`/`RoundingRule::HalfEven`, the book's `price_policy`.
- Produces:
  - `ConversionRequest` and `Conversion` (decision 5). `BookSession::suggest_conversion(&self, req: ConversionRequest) -> Result<Option<Conversion>, AppError>`. Both or neither of `value`/`amount` → `AppError::InvalidRequest` with code `entry.conversion_request`.
  - `pub struct DescriptionStat { pub description: String, pub uses: u64, pub last: CanonicalKey, pub in_account: bool }`. `StoreRead::description_stats(&self, account: AccountId) -> Result<Vec<DescriptionStat>, AppError>` (non-voided, non-empty descriptions). Its `Debug` is redacted.
  - `StoreRead::latest_with_description(&self, description: &str, account: Option<AccountId>) -> Result<Option<TransactionId>, AppError>`: the latest in canonical order, voided excluded. With `Some(account)`, only transactions with a split in it.
  - `BookSession::description_suggestions(&self, account: AccountId, query: &str, limit: u8) -> Result<Vec<String>, AppError>`. `limit` is clamped to 1..=8.
  - `BookSession::quickfill(&self, account: AccountId, sign: SignMode, description: &str) -> Result<Option<EntryForm>, AppError>` (decision 6).

- [ ] **Step 1: Write the failing tests** in `tests/entry.rs`:
```rust
#[test]
fn feat_register_ac10_suggests_1000_usd_from_the_rate_of_2026_11_20() {
    // price USD→EUR 0.92 dated 2026-11-20 (User); request { commodity: USD, currency: EUR,
    //   date: 2026-11-28, value: Some(920.00), amount: None }
    // → Some(Conversion { rate: 0.92, rate_date: 2026-11-20, value: 920.00, amount: 1000.00 })
}

#[test]
fn feat_register_ac10_no_price_means_no_suggestion() {} // → None

#[test]
fn suggestion_from_shares_fills_the_value() {
    // VWCE→EUR 200 → { commodity: VWCE, currency: EUR, amount: Some(5.0000) } → value 1000.00
}

#[test]
fn suggestion_rounds_half_even_to_the_target_scale() {
    // rate 0.92, value 1.00 → amount 1.09 (1.0869… → 1.09); JPY scale 0 rounds to whole units
}

#[test]
fn conversion_request_needs_exactly_one_side() {} // both / neither → code entry.conversion_request

#[test]
fn feat_register_ac6_suggestions_match_word_prefixes_accent_insensitively() {
    // descriptions "REWE Markt", "Café Rewe", "Rewind Records", "Sparkasse"
    // query "rew" → contains the first three, not "Sparkasse"; query "cafe re" → ["Café Rewe"];
    // query "" → []
}

#[test]
fn suggestions_rank_this_account_then_uses_then_recency_and_stop_at_8() {
    // "REWE City" used 5× in Visa only; "REWE Markt" used 2× in Checking → in Checking: Markt before City;
    // 12 matching descriptions → 8 returned
}

#[test]
fn feat_register_ac6_quickfill_copies_category_amount_direction_and_memo() {
    // previous "REWE Markt": Checking -42.50 memo "weekly", Groceries +42.50 → quickfill(Checking, Plain, "REWE Markt")
    // → Some(form) with transaction None, split ids None, number None, total -42.50, memo "weekly",
    //   lines [Groceries -42.50]; date is the source's but the UI ignores it (asserted in Task 7)
}

#[test]
fn feat_register_ac7_quickfill_copies_three_splits_exactly() {
    // source: Checking -100.00, Groceries 70.00, Household 30.00 → total -100.00, lines [-70.00, -30.00]
}

#[test]
fn quickfill_prefers_a_source_in_this_account() {} // newer "REWE Markt" in Visa, older in Checking → Checking's

#[test]
fn quickfill_from_another_account_maps_the_same_class_split() {
    // only source: Visa (Liability) -42.50 / Groceries 42.50, used from Checking (Asset) → None;
    // source Savings -42.50 / Groceries, used from Checking (both Asset) → total -42.50, lines [Groceries -42.50]
}

#[test]
fn quickfill_ignores_voided_sources() {}
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `cargo test -p ocash-app --test entry`. Expected: compile errors.

- [ ] **Step 3: Implement.**
  - `description_stats`: one `SELECT description, COUNT(*), MAX(ord_post_date || …)` grouped by description. Take the max canonical key the way the M7a register queries order (`ord_post_date`, `ord_entered_at`, `txn_id`), and compute `in_account` with `MAX(EXISTS …)`, or with a second grouped query for the account, merged in Rust.
  - Then measure `description_suggestions` once on the reference book (`just refbook`, then a scratch timing in `ocash-devtools` that isn't committed). Record the time in the commit message. If it's over 1 s (the search budget of NFR-PERFORMANCE §2), stop and report: don't add a cache.

- [ ] **Step 4: Run them, expecting a pass.** Run: `cargo test -p ocash-app && cargo test -p ocash-storage-sqlite`. Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: conversion suggestions and QuickFill in the core (AC6, AC7, AC10 core)`

---

### Task 3: API operations and generated types

**Files:**
- Create: `crates/ocash-api/src/dto/entry.rs`
- Modify: `crates/ocash-api/src/dto/{mod.rs,requests.rs}`, `crates/ocash-api/src/{operations.rs,dispatch.rs,message_keys.rs}`, `ui/src/api/generated/*` (by `just gen`)
- Test: `crates/ocash-api/tests/dispatch.rs`, `crates/ocash-api/tests/message_keys.rs`

**Interfaces:**
- Consumes: Tasks 1 and 2.
- Produces (TS names as generated):
  - `EntryAmountDto { value: DecimalText, amount: DecimalText | null }`;
  - `EntryLineDto { split: IdText | null, account: IdText, portion: EntryAmountDto, memo: string }`;
  - `EntryFormDto { transaction: IdText | null, account: IdText, sign: SignModeDto, post_date: DateText, number: string | null, description: string, total: EntryAmountDto, memo: string, lines: EntryLineDto[] }`;
  - `EntryFormViewDto { form: EntryFormDto, reconciled: boolean }`;
  - `ConversionDto { rate: DecimalText, rate_date: DateText, value: DecimalText, amount: DecimalText }`.
  - Operations (book scope):
    - `save_entry: SaveEntryRequest { form: EntryFormDto } => CommittedDto<TransactionEditDto>`;
    - `entry_form: EntryFormRequest { transaction, account, sign } => EntryFormViewDto`;
    - `suggest_conversion: SuggestConversionRequest { commodity, currency, date, value: DecimalText | null, amount: DecimalText | null } => ConversionDto | null`;
    - `description_suggestions [list]: DescriptionSuggestionsRequest { account, query, limit } => string[]` (`limit` ≤ 8, so the list cap of 500 holds);
    - `quickfill: QuickfillRequest { account, sign, description } => EntryFormDto | null`.
  - `entry.unassigned` carries the params `amount` and `commodity` in `ApiError.params`.

- [ ] **Step 1: Write the failing tests** in `tests/dispatch.rs`:
```rust
#[test]
fn save_entry_round_trips_and_reports_unassigned_with_params() {
    // unbalanced form → ApiError { code: "entry.unassigned", params: { amount: "-12.00", commodity: <EUR id> } }
    // balanced form → CommittedDto with transaction.splits as strings
}

#[test]
fn entry_form_and_quickfill_return_display_signed_strings() {}

#[test]
fn suggest_conversion_returns_null_without_a_price() {}

#[test]
fn requests_reject_unknown_fields() {} // e.g. save_entry with "extra": 1 → request error
```
The `message_keys.rs` test already requires en/de messages for every code: add `entry.unassigned` and `entry.conversion_request` to the expectations.

- [ ] **Step 2: Run them, expecting a failure.** Run: `cargo test -p ocash-api`. Expected: FAIL (unknown operations).

- [ ] **Step 3: Implement.** Add the DTOs with `deny_unknown_fields` on requests, the dispatch handlers and the message keys. Then run `just gen`.

- [ ] **Step 4: Run them, expecting a pass.** Run: `cargo test -p ocash-api && just gen && pnpm -C ui vue-tsc --noEmit`. Expected: PASS. Commit the regenerated `ui/src/api/generated`.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: entry, conversion and QuickFill operations in ocash-api`

---

### Task 4: `OCombobox` free text and create option; `OTable` editor slot

**Files:**
- Modify: `ui/src/design-system/components/{OCombobox.vue,menu.ts,OTable.vue,index.ts}`, the gallery page that shows `OCombobox` (add the two new variants)
- Test: `ui/src/design-system/components/selection.test.ts` (where the `OCombobox` tests are; check the file), `ui/src/design-system/components/table.test.ts`

**Interfaces:**
- Produces:
  - `ComboOption<T>` gains `untilTyped?: boolean`: the option is listed only when the search text matches it (§5.2.4, hidden accounts). Its `hint` shows the "hidden" marker.
  - `OCombobox` new props:
    - `create?: (query: string) => string | null`: the label of a "create" option shown last when no option matches and the query isn't empty, for example "Create category 'Coffee'". Choosing it emits `create: [query: string]`, and the model doesn't change.
    - `freeText?: boolean`: the model is the input text itself (`string`), and the options are suggestions. Choosing an option sets the text and emits `pick: [value: T]`. Typing emits `update:modelValue` on every input. An empty `options` list shows no popup.
  - The list's `Enter` and `Esc` are consumed by the combobox while it's open (`stopPropagation`). While it's closed, both bubble to the row.
  - `OTable` new prop `editing?: string | null` and slot `editor: { row: Row }`. The row whose key equals `editing` renders the slot in one full-width cell (`role="gridcell"`, `aria-colspan` = the column count). Grid navigation skips into the slot's own Tab order. While `editing` is set, `OTable`'s Enter and arrow handling is off for that row.

- [ ] **Step 1: Write the failing tests.**

`selection.test.ts`:
```ts
it('untilTyped options appear only when the query matches them', ...)
it('create option appears when nothing matches and emits create with the query', ...)
it('freeText: typing updates the model; picking a suggestion sets the text and emits pick', ...)
it('Enter and Esc on an open list do not reach the parent', ...)
it('Enter and Esc on a closed list reach the parent', ...)
```
`table.test.ts`:
```ts
it('renders the editor slot in place of the editing row, full width', ...)
it('keyboard inside the editor slot does not move the grid selection', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/design-system/components/selection.test.ts src/design-system/components/table.test.ts`. Expected: FAIL.

- [ ] **Step 3: Implement.** `OCombobox`'s free-text mode keeps Reka's `ComboboxRoot`, with the `ComboboxInput` value as the model (no `display-value`). It sets `open` only while `options.length > 0`.

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: OCombobox free text and create option, OTable editor rows`

---

### Task 5: The entry form model and options (pure)

**Files:**
- Create: `ui/src/features/register/entry-form.ts`, `ui/src/features/register/entry-options.ts`, `ui/src/stores/register-session.ts`
- Modify: `ui/src/stores/prefs.ts`, `ui/src/i18n/locales/{en,de}.json`, `ui/src/i18n/notes.json`
- Test: `ui/src/features/register/entry-form.test.ts`, `ui/src/features/register/entry-options.test.ts`, `ui/src/stores/prefs.test.ts`

**Interfaces:**
- Consumes: the Task 3 DTOs, `directionsFor` (M7a `present.ts`), the sidebar tree order (`shell/tree.ts`), `parseAmount`.
- Produces in `entry-form.ts`:
  ```ts
  export type Direction = 'plus' | 'minus'
  export interface AmountState { magnitude: DecimalText | null; direction: Direction }
  export interface LineState { key: string; split: string | null; account: string | null; portion: AmountState; converted: DecimalText | null; convertedTouched: boolean; memo: string }
  export interface EntryFormState {
    transaction: string | null; account: string | null; date: DateText; number: string; description: string
    total: AmountState; totalConverted: DecimalText | null; memo: string; lines: LineState[]
    touched: ReadonlySet<'date' | 'number' | 'category' | 'amount' | 'memo' | 'split'>
  }
  ```
  - `newForm(opts: { account: string | null; date: DateText; defaultDirection: Direction }): EntryFormState`: one empty line.
  - `fromDto(dto: EntryFormDto, accounts: ReadonlyMap<string, AccountDto>): EntryFormState`: the sign becomes the direction, and the magnitude is the string without its sign. An empty `touched`.
  - `toDto(s: EntryFormState, sign: SignModeDto, needsConverted: (account: string) => boolean): EntryFormDto`: drops the trailing empty line (no account and no magnitude). A `null` magnitude is never sent, because `validate` runs first.
  - `applyQuickfill(s: EntryFormState, dto: EntryFormDto, accounts): EntryFormState`: copies category or lines, amount, direction and memo only for fields not in `touched`. Never the date or the number. With several lines, it sets `lines` (and the split editor opens, Task 8).
  - `directionFromInput(text: string, parsed: AmountParse, current: Direction): { direction: Direction; magnitude: DecimalText | null }` (decision 8).
  - `leftToAssign(s: EntryFormState): { amount: DecimalText; kind: 'left' | 'too_much' | 'none' }`: a `decimal.js` preview.
  - `validate(s, opts: { needsAccount: boolean; needsConverted: (account: string) => boolean }): FieldErrors`, with keys `register.error.amount_missing`, `register.error.category_missing`, `register.error.converted_missing` (param `commodity`) and `register.error.account_missing` (placeholder scope), plus the warning `register.warning.zero_amount`.
  - `touchesReconciled(initial: EntryFormState, current: EntryFormState): boolean`: compares the date, the total, and the lines' accounts, portions and converted amounts. It ignores the description, the number and memos (§10.5).
  - `isDirty(initial, current): boolean`.
- Produces in `entry-options.ts`:
  - `categoryOptions(accounts: readonly AccountDto[], opts: { self: ReadonlySet<string>; expert: boolean; order: readonly string[] }): ComboOption<string>[]`:
    - every non-placeholder account not in `self`, labelled with its path ("Food › Groceries");
    - in plain mode, grouped Categories (Expense, then Income), then Accounts, then Other (Equity), each in sidebar order;
    - in expert mode, in sidebar order, grouped by class;
    - hidden accounts get `untilTyped: true` and the hint "Hidden".
  - `scopeAccountOptions(accounts, scope: ReadonlySet<string>): ComboOption<string>[]`: the scope's non-placeholder accounts (§8.2).
  - `defaultDirection(a: AccountDto): Direction` (§4.1's last column: Money out, Charge, Paid, Spent, Received, Increase).
  - `createCategoryClass(register: AccountDto, direction: Direction): 'expense' | 'income'` (decision 14).
- Produces: `useRegisterSession()` (decision 12) and `Prefs.quickFill: boolean` (default `true`, with a validator).

- [ ] **Step 1: Write the failing tests.**

`entry-form.test.ts`:
```ts
it('FEAT-REGISTER-AC2: 42,50 with the default Money out becomes total -42.50 and a Groceries line -42.50', ...)
it('FEAT-REGISTER-AC3: "+2400" sets plus and magnitude 2400', ...)          // directionFromInput
it('a leading "-" or "−" sets minus; "10-20" sets minus with magnitude 10', ...)
it('fromDto(toDto(s)) keeps every field', ...)
it('FEAT-REGISTER-AC6: applyQuickfill fills category, amount, direction and memo, not date', ...)
it('FEAT-REGISTER-AC6: applyQuickfill keeps a touched amount', ...)
it('a touched-then-cleared amount isn\'t overwritten', ...)
it('FEAT-REGISTER-AC7: applyQuickfill with three splits gives two lines -70.00 and -30.00', ...)
it('FEAT-REGISTER-AC8: lines 70 and 18 of 100 leave 12.00 to assign', ...)  // { amount: '12.00', kind: 'left' }
it('70 and 40 of 100 is 10.00 too much', ...)
it('validate: missing amount, missing category, missing converted amount, zero warning', ...)
it('touchesReconciled: amount and date yes; memo and description no', ...)
```
`entry-options.test.ts`:
```ts
it('plain mode lists categories first, then accounts, with paths, without self or placeholders', ...)
it('hidden accounts are untilTyped with the Hidden hint', ...)
it('FEAT-REGISTER-AC4: a credit card defaults to minus (Charge); an asset to minus (Money out); income to plus', ...)
it('FEAT-REGISTER-AC20: Money out in an asset register creates an expense category; Money in an income one', ...)
it('FEAT-REGISTER-AC21: scope account options exclude placeholders', ...)
```
`prefs.test.ts`:
```ts
it('quickFill defaults to true and falls back when invalid', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register/entry-form.test.ts src/features/register/entry-options.test.ts src/stores/prefs.test.ts`. Expected: FAIL.

- [ ] **Step 3: Implement**, and add the catalog keys of this task (error, warning, hint and group labels) with en/de text and notes.

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: entry form model and options (AC2, AC3, AC4, AC6–AC8 UI logic)`

---

### Task 6: The entry row

**Files:**
- Create: `ui/src/features/register/{EntryAmountField.vue,ConvertedField.vue,EntryFields.vue,EntryRow.vue,use-entry.ts}`
- Modify: `ui/src/features/register/{RegisterView.vue,commands.ts}`, `ui/src/commands/global.ts`, `ui/src/i18n/locales/{en,de}.json`, `ui/src/i18n/notes.json`
- Test: `ui/src/features/register/EntryRow.test.ts` (an integration test with `mountShell` and a mock client), `ui/src/features/register/commands.test.ts`

**Interfaces:**
- Consumes: Task 5, `ODateInput`, `OTextInput`, `OAmountInput`, `ORadioGroup`, `OCombobox`, `OButton`, `OField`, `useOcashMutation`, `useToast`, `useRegisterSession`, `useConnectionStore`, `register_position_of`.
- Produces:
  - `EntryFields` with props `form: EntryFormState`, `register: AccountDto`, `scope: ReadonlySet<string>`, `placeholderScope: boolean`, `showNumber: boolean`, `errors: FieldErrors` and `disabled: boolean`. It emits `update:form`, `save`, `discard`, `create-category: [query, lineKey]` and `open-split`. The Tab order is Date, Number, Account (placeholder scope only), Description, Category, Amount, direction, the converted field, Split, Memo (behind "Add note" unless used or in expert mode).
  - `EntryAmountField`: decision 8. The direction labels come from `directionsFor`, or Debit and Credit in expert mode.
  - `ConvertedField` with props `commodity: CommodityDto`, `currency: CommodityDto`, `date`, `value: AmountState`, `model`, `touched`:
    - while untouched, it calls `suggest_conversion`, debounced by 200 ms, and shows "Suggested from the rate on {date}: 1 {commodity} = {rate} {currency}";
    - once typed into, it shows the live implied rate (`decimal.js` value ÷ amount, rounded to 6 significant digits for display, NFR-I18N 3.4);
    - with no price, it starts empty and is required.

    Labels: "Amount in {commodity}" for a currency, and "Shares of {commodity}" for a security.
  - `useEntry(opts: { register: Ref<AccountDto>; scope; query: Ref<RegisterQueryDto>; sign: Ref<SignModeDto> })` returns:
    - `form: Ref<EntryFormState>`, `errors`, `initial`;
    - `start(form?: EntryFormState)`;
    - `save(): Promise<'saved' | 'invalid' | 'failed'>`;
    - `discard()`;
    - `coreError: Ref<OcashError | null>`.

    After a save:
    - it records `lastDate`;
    - on a new entry, it resets to a fresh form with the same date, and focus moves to Description;
    - it runs the filter check (decision 15) and shows the reconciled toast when `reconciled_split_changed` (Task 9 uses it);
    - otherwise there's no toast (P3).
  - `EntryRow`: the form region of decision 9, labelled "New transaction". The account is preselected; in a placeholder scope it's empty and required.
  - In `RegisterView`:
    - the header's primary action **Add transaction** and the empty state's **Add transaction** (AC1) both run `transaction.new`;
    - `registerSession.lastRegister` is set on mount.
  - Commands:
    - `transaction.new` (`N`, global, in `global.ts`): in a register, it focuses the entry row's Description field. Elsewhere it does what decision 12 says.
    - `transaction.save` (`Enter`, while editing);
    - `transaction.discardChanges` (`Esc`, while editing). In the entry row, Esc clears the form back to a fresh entry.

    All three are unavailable while read-only (decision 13).

- [ ] **Step 1: Write the failing tests** in `EntryRow.test.ts`:
```ts
it('FEAT-REGISTER-AC1: the empty state offers Add transaction, which focuses the entry row', ...)
it('FEAT-REGISTER-AC2: N, "REWE Markt", Tab, "Groceries", Tab, "42,50", Enter in de-DE saves the form and refocuses Description with the date kept', ...)
// assert save_entry was called with total {value:'-42.50'}, lines [{account: groceries, portion:{value:'-42.50'}}], post_date today;
// the mock's next register page shows the row −42,50 untinted; no toast
it('FEAT-REGISTER-AC3: "+2400" with Salary switches the direction to Money in and saves +2400.00', ...)
it('FEAT-REGISTER-AC4: a credit card entry defaults to Charge; 20 saves total -20.00', ...)
it('the date defaults to the last date entered in this register this session, else today', ...)
it('FEAT-REGISTER-AC10: choosing Savings US shows "Amount in USD" pre-filled with 1.000,00 and the rate label; Enter saves amount 1000.00', ...)
it('FEAT-REGISTER-AC10: without a price the USD field is empty and Enter shows "Enter the amount in USD."', ...)
it('the converted field follows the amount until typed into', ...)
it('validation: Enter without an amount shows "Enter an amount."; without a category "Choose a category or account."', ...)
it('a zero amount saves with the hint "This transaction has no amount."', ...)
it('Enter on an open category list picks the option and doesn\'t save', ...)
it('FEAT-REGISTER-AC21: a placeholder register shows a required Account field; Enter without it shows the error', ...)
it('FEAT-REGISTER-AC23: saving last year\'s transaction under "This month" shows the hidden toast; Show clears the filter and selects it', ...)
it('a core error keeps the row in edit state with the message inline', ...)
it('oldest first puts the entry row below the table', ...)
it('N from Overview opens the last register and focuses its entry row; with none it is unavailable', ...)
it('the Number field appears in expert mode or when the register has numbers', ...)
```
`commands.test.ts`: extend the AC27 palette test with `transaction.new`, `transaction.save` and `transaction.discardChanges`.

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register`. Expected: FAIL.

- [ ] **Step 3: Implement.** `RegisterView.vue` is already 829 lines, so keep the new logic in the new files: `RegisterView` only places `EntryRow` and passes props.

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: the entry row (AC1, AC2, AC3, AC4, AC10, AC21, AC23 UI)`

---

### Task 7: QuickFill in the Description field

**Files:**
- Modify: `ui/src/features/register/{EntryFields.vue,use-entry.ts}`, `ui/src/api/queries.ts` (`queryKeys.descriptionSuggestions`), `ui/src/features/settings/SettingsView.vue`, `ui/src/i18n/locales/{en,de}.json`
- Test: `ui/src/features/register/EntryRow.test.ts`, `ui/src/features/settings/settings.test.ts`

**Interfaces:**
- Consumes: `OCombobox` `freeText` (Task 4), `applyQuickfill` (Task 5), and the `description_suggestions` and `quickfill` operations.
- Produces:
  - The Description field is an `OCombobox` with `freeText`. Typing queries `description_suggestions` (limit 8), debounced by 100 ms (NFR-PERFORMANCE §3.4).
  - On `pick`, it calls `quickfill(account, sign, description)` and applies the result with `applyQuickfill`. Then focus goes to the amount field with its text selected (§6.3).
  - With `Prefs.quickFill` off, it's a plain `OTextInput`.
  - Settings → Preferences gets the switch "Suggest from previous transactions".

- [ ] **Step 1: Write the failing tests.**
```ts
it('FEAT-REGISTER-AC6: "rew" suggests "REWE Markt"; accepting it fills Groceries, 42,50, Money out and "weekly", keeps the date, and selects the amount', ...)
it('FEAT-REGISTER-AC6: an amount typed first isn\'t overwritten', ...)
it('a touched-then-cleared amount isn\'t overwritten', ...)
it('FEAT-REGISTER-AC7: a three-split source opens the split editor with lines 70,00 and 30,00', ...) // asserts the lines; Task 8 renders the editor
it('Tab on a highlighted suggestion accepts it', ...)
it('suggestions are debounced: typing "rewe" quickly sends one request', ...)
it('with "Suggest from previous transactions" off, no suggestions are requested', ...)
```
`settings.test.ts`:
```ts
it('the QuickFill preference toggles Prefs.quickFill', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register/EntryRow.test.ts src/features/settings`. Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: QuickFill (AC6, AC7)`

---

### Task 8: The split editor, plain and expert

**Files:**
- Create: `ui/src/features/register/SplitEditor.vue`, `ui/src/features/register/ExpertSplitEditor.vue`
- Modify: `ui/src/features/register/{EntryFields.vue,use-entry.ts,entry-form.ts,commands.ts}`, `ui/src/i18n/locales/{en,de}.json`, `ui/src/i18n/notes.json`
- Test: `ui/src/features/register/SplitEditor.test.ts` (component), `ui/src/features/register/EntryRow.test.ts`

**Interfaces:**
- Consumes: Task 5's model, `ConvertedField`, `categoryOptions`, `OIconButton`, `OInlineMessage`, and the core's `entry.unassigned` and `transaction.unbalanced` errors.
- Produces:
  - **`SplitEditor`** (plain, §7.2), with props `form`, `register`, `errors`, `remaining: OcashError | null`. It emits `update:form`, `save` and `collapse`.
    - The first line is this account's total and direction.
    - Then one row per line: Category, Memo, amount with direction (`EntryAmountField`), `ConvertedField` when the line's commodity differs, and the remove button "Remove line".
    - An empty line is always last. `Enter` in the last line's amount adds a line and doesn't save.
    - Footer: "Left to assign" with `leftToAssign`. When it isn't zero, it's in the `warning` colour, with the `triangle-alert` icon and "{amount} left to assign" or "{amount} too much assigned".
  - On Enter with a remainder, the core answers `entry.unassigned`. The editor shows "Assign the remaining {amount}, or change the total." (or the too-much text, see Global Constraints) and the quick action **Put the rest in…**. That action focuses a category picker in a new line whose portion is the error's `amount` param.
  - Removing a line that leaves one line collapses the editor back to the simple row (§7.5). The palette command `transaction.removeSplitLine` acts on the focused line.
  - **`ExpertSplitEditor`** (§7.3, decision 10):
    - lines of `{ split, account, memo, action, reconcile, debit, credit, amount }`;
    - the transaction currency is an `OSelect` of currencies. A change is refused inline when a split's account commodity would then break rule 4; the core's error decides;
    - the footer shows the imbalance preview, and the core's `transaction.unbalanced` `imbalance` feeds "Put the rest in…";
    - it saves via `create_transaction` or `update_transaction`.
  - The **Split** button's label is "Split" in plain mode (with the description "Split across several categories"), and "Edit splits" in expert mode. It runs `transaction.split`, unavailable while read-only.
  - An edit row opens the editor directly when the transaction has more than two splits, or when its form has more than one line (§7.1).

- [ ] **Step 1: Write the failing tests.**

`SplitEditor.test.ts`:
```ts
it('FEAT-REGISTER-AC8: 100,00 with 70,00 and 18,00 shows "⚠ 12,00 € left to assign" with the warning icon', ...)
it('too much assigned reads "… too much assigned"', ...)
it('Enter in the last line\'s amount adds a line', ...)
it('a line can be entered with the opposite direction (refund)', ...)
it('Remove line is in the Tab order after the line amount; removing to one line collapses', ...)
it('a USD line shows the converted field with the suggestion', ...)
it('FEAT-REGISTER-AC24: the expert editor lists this account\'s split with Action and R, Debit and Credit', ...)
it('the expert editor shows Amount for a split in another commodity and the imbalance footer', ...)
```
`EntryRow.test.ts`:
```ts
it('FEAT-REGISTER-AC8: Enter with 12,00 left shows the error and Put the rest in…; Household Misc adds 12,00; Enter saves four splits', ...)
// assert: first save_entry rejected with entry.unassigned {amount:'-12.00'}; second has lines [-70.00,-18.00,-12.00]
it('FEAT-REGISTER-AC24: an expert edit saves through update_transaction with Debit positive and Credit negative', ...)
it('FEAT-REGISTER-AC27: the split editor is usable by keyboard only: open, fill two lines, remove one, save', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register`. Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: split editor (AC8, AC24)`

---

### Task 9: Editing rows: Esc, drafts, reconciled warning, Duplicate

**Files:**
- Modify: `ui/src/features/register/{RegisterView.vue,use-entry.ts,commands.ts}`, `ui/src/i18n/locales/{en,de}.json`
- Test: `ui/src/features/register/EditRow.test.ts` (new, `mountShell`), `ui/src/features/register/commands.test.ts`

**Interfaces:**
- Consumes: the `OTable` `editing` and `editor` slot, `EntryFields`, `SplitEditor`, `entry_form`, `useDraftsStore`, `touchesReconciled`, `isDirty`, `useToast`, `useUndoRedo`.
- Produces:
  - `transaction.edit` (`Enter`, or a double click on a selected row) loads `entry_form(txn, rowAccount ?? first scope account, sign)` and puts that row into edit state. It's unavailable on voided rows (the existing explanation) and while read-only.
  - **Leaving the row** (decision 11): selecting another row, Arrow keys out of the row, a click elsewhere in the grid, or route leave. A valid, dirty edit saves. A clean one just closes. An invalid one becomes the draft, with the `OBadge` "Draft" and its inline errors.
  - **One draft per register:** while a draft exists, `transaction.edit`, `transaction.new` and `transaction.duplicate` don't start. Instead the draft row shows `OInlineMessage` "Finish or discard this transaction first." with **Go to draft** (scroll, select and focus the draft) and **Discard draft**.
  - **`Esc`** reverts and closes the row. If it was dirty, the toast "Changes discarded" offers **Undo**. That undo is local: it reopens the edit with the discarded state and isn't part of DOM-HISTORY.
  - **Reconciled warning:** while `view.reconciled && touchesReconciled(initial, form)`, the row shows the inline warning (§10.5 copy). Saving is allowed. After a save with `reconciled_split_changed`, the toast "Reconciled transaction changed" offers **Undo** (the history undo).
  - **`transaction.duplicate`**: `entry_form` of the selected row with `transaction`, split ids and number cleared, and `date: localToday()`, put into the entry row. Nothing is saved until `Enter`. Every line's reconcile state is `NotReconciled`, because `save_entry` creates new splits as `NotReconciled`.
  - The row context menu adds Edit and Duplicate.

- [ ] **Step 1: Write the failing tests** in `EditRow.test.ts`:
```ts
it('Enter on a selected row opens it for editing with its values', ...)
it('FEAT-REGISTER-AC12: Edit is unavailable on a voided row with "Unvoid this transaction to edit it."', ...)
it('FEAT-REGISTER-AC18: Esc shows the stored values again; "Changes discarded" Undo restores the edit', ...)
it('FEAT-REGISTER-AC17: an unbalanced edit left by clicking another row stays a draft with the badge, also in the sidebar', ...)
it('FEAT-REGISTER-AC17: a second edit shows "Finish or discard this transaction first" with Go to draft and Discard draft', ...)
it('FEAT-REGISTER-AC17: a valid edit saves when the row is left', ...)
it('the draft survives navigating to another account and back', ...)
it('a failed save on route leave keeps a draft with the error', ...)
it('FEAT-REGISTER-AC16: editing the amount of a reconciled transaction shows the warning, saves without a dialog, and toasts "Reconciled transaction changed" with Undo', ...)
it('editing only the memo of a reconciled transaction shows no warning', ...)
it('Duplicate pre-fills the entry row with today\'s date and no number, and saves nothing until Enter', ...)
it('closing the book with a draft asks through the existing dialog', ...) // UX-APP-SHELL-AC24 still holds
```
`commands.test.ts`: extend AC27 with `transaction.edit`, `transaction.duplicate`, `transaction.split` and `transaction.removeSplitLine`.

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register`. Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: edit rows, drafts, reconciled warning and Duplicate (AC16, AC17, AC18)`

---

### Task 10: Create a category from the entry

**Files:**
- Modify: `ui/src/features/accounts/{dialogs.ts,AccountDialog.vue,AccountDialogHost.vue}`, `ui/src/features/register/{EntryFields.vue,SplitEditor.vue,use-entry.ts}`
- Test: `ui/src/features/register/EntryRow.test.ts`, `ui/src/features/accounts/AccountDialog.test.ts`

**Interfaces:**
- Consumes: the `OCombobox` `create` prop, `createCategoryClass`, the `create_account` operation, `AccountDialog`.
- Produces:
  - The Category combobox (in the row and in split lines) offers "Create category '{name}'" when nothing matches, and always offers "Create category…" last.
  - "Create category '{name}'" calls `create_account` (decision 14) and puts the new id into that field.
  - `AccountDialogState`'s `add` gains `name?: string` and `returnTo?: 'entry'`. `openAdd` passes them through. With `returnTo: 'entry'`, creating doesn't open the new account's register (FEAT-ACCOUNTS §2.4). The host resolves a promise from `useAccountDialogs().openAddForEntry(opts): Promise<string | null>` with the new id, or `null` when cancelled, and focus goes back to the field that opened it.

- [ ] **Step 1: Write the failing tests.**

`EntryRow.test.ts`:
```ts
it('FEAT-REGISTER-AC20: "Coffee" with Money out offers Create category \'Coffee\'; choosing it creates a top-level Expense category in EUR and selects it', ...)
it('FEAT-REGISTER-AC20: after saving, the first Undo removes the transaction and the second the category', ...)
// assert two history-backed undo calls against the mock: delete txn, then delete account
it('FEAT-REGISTER-AC9: only the create action calls create_account', ...) // spy over a full entry, QuickFill and split flow
it('Create category… opens the account dialog in category mode with the name, and returns to the entry with it selected', ...)
```
`AccountDialog.test.ts`:
```ts
it('opened for the entry, creating returns the id and doesn\'t navigate', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register/EntryRow.test.ts src/features/accounts/AccountDialog.test.ts`. Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: create a category from the entry (AC9, AC20); FEAT-ACCOUNTS §2.4`

---

### Task 11: Disconnected register and the keyboard-only check

**Files:**
- Modify: `ui/src/features/register/{EntryRow.vue,EntryFields.vue,use-entry.ts,commands.ts,RegisterView.vue}`
- Test: `ui/src/features/register/EditRow.test.ts`, `ui/src/features/register/commands.test.ts`

**Interfaces:**
- Consumes: `useConnectionStore().readOnly`.
- Produces: decision 13. Also, the AC27 palette test now covers every command of the Commands table except `transaction.history`, which stays hidden until FEAT-REGISTER's open question 1 is settled (see Task 12).

- [ ] **Step 1: Write the failing tests.**

`EditRow.test.ts`:
```ts
it('FEAT-REGISTER-AC29: when the connection drops, the entry row is disabled with the hint and rows can\'t be edited', ...)
it('FEAT-REGISTER-AC29: an open edit stays; leaving it keeps a draft; the draft is still there when the connection returns', ...)
```
`commands.test.ts`:
```ts
it('FEAT-REGISTER-AC27: every command of the Commands table is in the palette with its shortcut', ...)
// the full list from FEAT-REGISTER's Commands table minus transaction.history
it('FEAT-REGISTER-AC27: a whole entry, edit, discard and save can be done with the keyboard only', ...)
```

- [ ] **Step 2: Run them, expecting a failure.** Run: `pnpm -C ui vitest run src/features/register`. Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them, expecting a pass.** Expected: PASS.

- [ ] **Step 5: Run `just check`, then commit**: `FEAT-REGISTER: disconnected register and keyboard coverage (AC27, AC29)`

---

### Task 12: End-to-end journey, spec status and roadmap

**Files:**
- Modify: `e2e/tests/register.spec.ts`, `crates/ocash-devtools/src/e2e_book.rs` (only if the journey needs data it lacks, such as a USD account with a price), `specs/features/FEAT-REGISTER.md`, `specs/features/FEAT-ACCOUNTS.md`, `specs/index.md`, `docs/superpowers/plans/2026-12-05-roadmap.md`

- [ ] **Step 1: Extend the journey** in `register.spec.ts` with one entry test, in web mode against the e2e book:
  - open Checking, press `N`, type "REWE", accept the suggestion, change the amount, press Enter → the row appears;
  - press Enter on it, change the amount, press `Esc` → "Changes discarded" → Undo → press Enter to save;
  - make an unbalanced split, click another row → the "Draft" badge appears in the row and the sidebar → Discard draft.

  It needs a real browser for focus movement across the virtualised table, and for the session's drafts across a reload being **discarded** (drafts are memory only). Everything else is covered lower.
- [ ] **Step 2: Run only the affected specs**, once: `just e2e tests/register.spec.ts tests/a11y.spec.ts`. Expected: PASS.
- [ ] **Step 3: Spec notes.** Add to FEAT-REGISTER's **Open questions** (with proposals as in decisions 12 and 14 and the Global Constraints):
  4. **`N` with no register open.** (Proposal: decision 12.)
  5. **Copy the spec doesn't give:** "{amount} too much assigned. Change a line or the total.", "Choose which account this is for." (Proposal: these texts.)
  6. **"Create category…" dialog.** §5.7's short dialog and FEAT-ACCOUNTS §2.4. (Proposal: the Add account dialog in category mode, as FEAT-ACCOUNTS §2.4 says.)
- [ ] **Step 4: Status.** Stop here and ask the human before moving any spec. Moving FEAT-REGISTER to `implemented` needs every criterion covered, and AC27 includes `transaction.history`, which open question 1 proposes to hide. Ask the human to settle open questions 1–6 (accepting the proposals moves them to Resolved questions). Then:
  - move FEAT-REGISTER and FEAT-ACCOUNTS to `implemented` in their front matter and in `specs/index.md`;
  - in the change description, list every criterion with its test names (AGENTS.md §3.1).

  If the questions aren't settled, leave both specs `accepted` and list what's missing.
- [ ] **Step 5: Roadmap.** Link this plan in the M7b row and mark it done.
- [ ] **Step 6: Run `just check`, then the full `just e2e`** (this plan ends the feature branch, AGENTS.md §4.2). Then commit: `FEAT-REGISTER: entry journey, open questions, status and roadmap`
