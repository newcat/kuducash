---
id: FEAT-REGISTER
title: Account register — view, enter, edit, split, void and delete transactions
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-ACCOUNT,
    DOM-TRANSACTION,
    DOM-PRICE,
    DOM-HISTORY,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
  ]
---

## Summary

The register is the view of one account (or category): its transactions in order, with a
running balance. It is where daily work happens: entering a transaction in a few
keystrokes, splitting a receipt across categories, recording a currency transfer, fixing
mistakes, marking transactions as cleared, voiding and deleting. This spec defines the
view at `/accounts/<account_id>`, its columns in plain and expert mode, entry and editing
in place, the split editor, and the register's commands and shortcuts.

## Context & motivation

GnuCash's register is powerful but intimidating:

- Its labels change by account type without explanation.
- A transaction with several splits needs a different view mode ("Transaction Journal").
- An unbalanced entry silently creates an "Imbalance" account.
- The "Enter" and "Record" semantics are confusing.

What users love about it:

- Fast keyboard entry.
- **QuickFill**: typing a known description fills in the rest.
- One place to see and fix everything.

KuduCash keeps the speed and QuickFill and drops the rest:

- Plain labels that match the account's kind.
- One row per transaction, with a split editor that opens in place.
- Unbalanced transactions can't be saved and are explained as "left to assign".
- No Save button (DOM-BOOK rule 16).
- Undo for everything (DOM-HISTORY).

## User stories

- As a primary user, I want to record "42.50 at REWE for groceries from Checking" in a
  few seconds, using only the keyboard.
- As a primary user, I want KuduCash to remember how I recorded a payee last time, so that
  repeated entries are almost automatic.
- As a primary user, I want to split one receipt across several categories and see
  how much is still left to assign.
- As a user with a USD account, I want to transfer EUR to it and enter both amounts.
- As a user, I want to see my balance after every transaction, and which transactions are
  upcoming (dated in the future).
- As a user, I want to fix, void or delete a transaction, and undo it if I was wrong.
- As an expert, I want debit/credit columns and full control over every split.

## Behaviour

### 1. The register view

1. **Route:** `/accounts/<account_id>` shows the register of that account.
   `/accounts/<account_id>/transactions/<transaction_id>` shows the same register with
   that transaction selected and scrolled into view (UX-APP-SHELL 4.1).
2. **View header** (UX-APP-SHELL 3.6): the account's parent path in `text-muted`; the
   account name as `h1`; the primary action **Add transaction**; and an overflow menu with
   _Reconcile…_ (FEAT-RECONCILE), _Edit account…_ (FEAT-ACCOUNTS), _Include
   sub-accounts_ (toggle, section 8), _Show history_ (DOM-HISTORY), _Go to date…_.
3. **Summary strip** below the header, with `KAmount` values and plain labels:
   - **Balance**: the account's balance as of today (post dates up to and including
     today).
   - **Cleared**: the sum of splits that are `Cleared` or `Reconciled` (accounts only,
     not categories).
   - **Including upcoming**: the balance including future-dated transactions. Shown
     only when such transactions exist.
     All values come from the core. The UI does no accounting (CLAUDE.md §5.4).
4. **Filter bar** (section 9) below the summary strip, then the register table
   (`KRegister`, built on `KTable`, UX-DESIGN-SYSTEM).

### 2. Rows

1. **One row per transaction** that has at least one split in this account. If a
   transaction has several splits in this account, the row's amount is their sum.
2. **Order:** canonical order (DOM-TRANSACTION rule 19), **newest first** by default. A
   column-header control on the Date column reverses the order (oldest first). The
   choice is an app preference per device. No other sort orders exist in the register,
   because the running balance only makes sense in date order (searching and sorting
   across transactions is FEAT-SEARCH).
3. **The entry row** for new transactions is always at the edge where the newest
   transactions are: at the top when newest-first, at the bottom when oldest-first.
4. **Upcoming transactions** (post date after today, in the device's local date) are
   separated from the rest by a labelled divider, "Upcoming", and their text uses
   `text-muted`.
5. **Voided transactions** stay in place with an `KBadge` "Voided". The original amount
   is shown struck through, with the screen-reader text "voided, was minus 42 euros 50".
   They contribute zero to the running balance (DOM-TRANSACTION rule 13).
6. **Reconcile state** is shown as an icon with a tooltip and accessible name: empty for
   `NotReconciled`, `check` for "Cleared", `lock` for "Reconciled".
7. **Expanding a transaction.** A row can be expanded to show its transaction's lines
   without editing it, when it has more than one split on the other side (its Category
   cell reads "Several categories (3)"), in expert mode more than two splits ("– split
   transaction –"), or when **any of its splits has a memo** (resolved question 20).
   Voided rows don't expand.
   - A disclosure button (`KIconButton`, chevron) at the start of the Category cell
     expands and collapses the row. Its accessible name is "Show categories" or "Hide
     categories" ("Show splits" or "Hide splits" in expert mode), and it carries
     `aria-expanded`.
   - With such a row selected, `Space` expands or collapses it (command
     `transaction.toggleLines`). The arrow keys keep moving between cells
     (UX-DESIGN-SYSTEM, `KTable`), so they don't expand.
   - Expanded, the row shows one read-only **line** per split below its main line, in
     the register's columns: the memo in the Description column (indented, `text-muted`),
     the account in the Category (Transfer) column with its path in a tooltip as in 3.1,
     and the amount in the Amount column. Date, Status and Balance stay empty.
   - In **plain mode** the lines are the splits on the other side. Their amounts use this
     account's direction convention, as in the split editor (7.2), so they add up to the
     row's amount: a −210.00 purchase from Checking shows lines −150.00, −35.00 and
     −25.00. When this account's split has a memo, a line for it comes first: the memo in
     the Description column, this account's name in the Category column, and no amount,
     because the row already shows it.
   - In **expert mode** the lines are all the splits, this account's own included. Each
     shows the split's own value in the Debit or Credit column (raw signs), its reconcile
     state in the R column, and its Action in the Number column when that column is
     shown.
   - In a security register, a line's amount goes in the Value column (expert: Debit or
     Credit). A line in another commodity than its column shows the currency marker
     (NFR-I18N 3.2). The core computes the lines' signed amounts; the UI does no
     accounting.
   - Lines aren't selectable on their own: selection, the context menu and the row
     commands act on the whole transaction. The expanded lines are also part of the
     Category cell's accessible text ("Furniture, minus 150 euros; Household, …").
   - **Which rows are expanded:** in plain mode, none by default. In expert mode, every
     row that can expand, by default ("all splits expanded", UX-PRINCIPLES P2); the
     overflow menu's **Show all splits** (expert mode only, an app preference per device,
     default on) turns that off. Expanding or collapsing a single row overrides the
     default for that row until the register is left.
   - Editing an expanded row that has more than two splits opens the split editor (7.1)
     in the same place: the lines turn into fields where their text was. A two-split row
     that expands only because of its memos opens the simple edit row (7.1).

### 3. Columns

#### 3.1 Plain mode, account in a currency

| Column      | Content                                                                                                                                                                                                                                                                               |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Date        | Post date, short style (NFR-I18N 5.2)                                                                                                                                                                                                                                                 |
| Number      | Shown only if any transaction in this account has a number                                                                                                                                                                                                                            |
| Description | Transaction description; the transaction's note is shown below it in `text-muted` if present. A note of several lines shows its first line ending in "…", with the full text in a tooltip and in the cell's accessible text. Memos appear only in the expanded row (2.7)              |
| Category    | The other side: the single other account's name (with its parent path in a tooltip); or "Several categories (3)" when there is more than one other split (the label says "accounts" instead of "categories" when the others aren't all categories), with the disclosure button of 2.7 |
| Status      | Reconcile-state icon (accounts only; hidden for categories)                                                                                                                                                                                                                           |
| Amount      | Signed amount per section 4, right-aligned                                                                                                                                                                                                                                            |
| Balance     | Running balance after this transaction, per section 4                                                                                                                                                                                                                                 |

Amounts in this account's currency are shown without a currency marker, because the
account has one currency (NFR-I18N 3.2). The column header names it, e.g. "Amount
(EUR)".

#### 3.2 Expert mode, account in a currency

Date · Number · Description · Transfer (other account's full name, or "– split
transaction –") · R (reconcile state) · **Debit** · **Credit** · Balance. Debit and credit
show unsigned amounts in their columns (UX-DESIGN-SYSTEM 3.3). The balance uses raw
signs (debit positive, DOM-ACCOUNT rule 17).

#### 3.3 Account holding a security

Date · Description · Account (other side) · **Shares** (signed quantity) · **Price**
(implied price `value / amount`, DOM-TRANSACTION rule 11, shown per NFR-I18N 3.4;
empty when either is zero) · **Value** (in the transaction currency) · **Shares held**
(running balance of quantity). In expert mode, the Value column splits into Debit and
Credit.

### 4. Signs, labels and colours in plain mode

1. Each register shows amounts from the point of view of its own account, and each
   account class has its own **direction labels**:

   | Account                                           | `+` means    | `−` means     | Default for a new entry |
   | ------------------------------------------------- | ------------ | ------------- | ----------------------- |
   | Asset (bank, cash, investment, receivable, other) | **Money in** | **Money out** | Money out               |
   | Liability: credit card                            | **Payment**  | **Charge**    | Charge                  |
   | Liability: loan, payable, other                   | **Paid**     | **Borrowed**  | Paid                    |
   | Expense category                                  | **Spent**    | **Refund**    | Spent                   |
   | Income category                                   | **Received** | **Returned**  | Received                |
   | Equity (shown in the plain "Other" group)         | **Increase** | **Decrease**  | Increase                |

2. **Mapping to stored signs** (debit-positive, DOM-TRANSACTION rule 9):
   - Asset, Liability and Expense registers show the stored sign: `+` = debit.
   - Income and Equity registers show the negated stored sign: `+` = credit.
   - As a result, **debt shows as a negative balance** (a credit card owing 312.40 shows
     a balance of `−312.40`, matching the sidebar in UX-APP-SHELL), spending categories
     show what was spent as positive, and income categories show what was received as
     positive. DOM-ACCOUNT rule 17 was amended to match (Resolved questions 1).
3. **Colour** (UX-DESIGN-SYSTEM 3.3): in registers of Asset and Liability accounts,
   `+` amounts use the `positive` tint ("money in"), and `−` amounts use `text`. In
   category and Equity registers, all amounts use `text`, because "+ Spent" isn't money
   coming in. Balances always use `text`. A sign is always shown on amounts, and on
   balances only when negative.
4. The direction labels are used for the entry row's direction control (section 5.4),
   in screen-reader text ("Charge, 42 euros 50"), and as tooltips on amounts.

### 5. Entering a transaction

1. **Starting:**
   - `N` (global, UX-APP-SHELL 7.2) or **Add transaction** focuses the entry row with
     this account preselected.
   - Clicking into the entry row also starts an entry.
   - From another view, `N` opens the last used account's register, or Overview's quick
     entry if there isn't one (Overview is out of scope here).
2. **Fields, in Tab order:**
   1. **Date** (`KDateInput`). Default: the date of the last transaction entered in this
      register during this session, otherwise today. That way a batch of old receipts
      keeps its date.
   2. **Number**: only in expert mode, or when the Number column is visible.
   3. **Description** (`KCombobox` with free text), with QuickFill suggestions (section 6).
   4. **Category / account** (`KCombobox`): every non-placeholder account except this
      one. Categories are listed first in plain mode, grouped as in the sidebar, as
      `KCombobox` tree options (UX-DESIGN-SYSTEM 11): a tree of names, with
      placeholder accounts and the parents of listed accounts as heading rows that
      can't be chosen, while nothing is typed; name and parent path while searching;
      the closed field shows the account's name. Hidden accounts are listed only when the typed text matches them, and
      are marked as hidden. A "Create category '…'" option is offered when nothing
      matches (section 5.7).
   5. **Amount** (`KAmountInput`, NFR-I18N 4), followed by the **direction control**: a
      two-option `KRadioGroup` with the labels from section 4.1, defaulting to the
      account's default direction.
   6. **Split**: a button (in plain mode labelled "Split", described as "Split across
      several categories") that opens the split editor (section 7).
   7. **Note** (the transaction's notes): collapsed behind "Add note" unless the notes
      aren't empty or expert mode is on. The field grows with its text; `Shift+Enter`
      starts a new line. Memos are edited in the split editor (7.2, 7.3).
3. **Sign in the amount field:** the field holds a magnitude.
   - A leading `+` sets the direction to the `+` option, and a leading `−` or `-` sets
     the `−` option. The sign is then removed from the field.
   - An arithmetic result that is negative sets the `−` option and keeps the magnitude.
   - What you type matches what you'll see: `+2400` is shown as `+2,400.00`, and `42.50`
     with the default direction "Money out" is shown as `−42.50`.
4. **Direction control keyboard:** arrow keys switch between the two options, per
   `KRadioGroup`. It is in the Tab order.
5. **Saving:** `Enter` in any field of the entry row saves, when the transaction is
   valid, in the Note field too (`Shift+Enter` starts a new line there). On success:
   - the new row appears in order,
   - a fresh entry row is focused at the Description field, with the date kept,
   - no toast is shown (calm, UX-PRINCIPLES P3); undo works through `Mod+Z`.
     If the new transaction falls outside the active filter, a toast says "Saved. It's
     hidden by the current filter." with a **Show** action that clears the filter.
6. **What gets saved** (two splits, DOM-TRANSACTION):
   - Transaction currency: this account's currency. For a security account, the book's
     default currency. Duplicate (10.8) and QuickFill (6.2) instead keep the transaction
     currency of the transaction they copy, because its values are in that currency.
   - This account's split: the amount with the sign from section 4.2.
   - The other account's split: the negated value.
   - If the other account uses a different commodity, its amount comes from the
     **converted amount** field (section 5.8).
   - The note goes into the transaction's notes. The splits' memos are empty unless set
     in the split editor (7) or by QuickFill (6.2).
7. **Creating a category inline:** choosing "Create category 'Coffee'" creates a
   top-level Expense category (when the direction is the `−` side of an asset or
   liability account) or a top-level Income category (when it's the `+` side) named
   "Coffee", in the transaction currency. It's then selected in the field.
   "Create category…" (with an ellipsis) opens a short `KDialog` to pick the parent and
   class instead. Account creation is its own command and its own history entry
   (DOM-HISTORY rule 4).
8. **Different commodities:** when the chosen other account's commodity differs from this
   account's, an extra field appears after Amount, labelled with the other commodity
   ("Amount in USD", or "Shares of VWCE").
   - It is **pre-filled** using `price_at` (DOM-PRICE rule 6, the book's policy, the
     entry's date) and labelled "Suggested from the rate on 28 Nov 2026: 1 USD = 0.92
     EUR".
   - With no price available, it starts empty and is required.
   - The implied rate of the entered numbers is shown live ("1 USD = 0.92 EUR").
   - Saving records the price automatically (DOM-PRICE rule 4).
9. **Validation** (inline, UX-PRINCIPLES P8, messages from catalog keys):
   - Amount missing → "Enter an amount."
   - Category missing → "Choose a category or account."
   - Invalid date or amount → the NFR-I18N errors.
   - Converted amount missing → "Enter the amount in USD."
     An amount of zero is allowed, but shows a warning hint ("This transaction has no
     amount.").

10. **Layout: fields sit in the register's columns.** The entry row and the edit row use
    the register's column grid, so a value never moves between viewing and editing it:
    - **Main line:** Date, Number, Account (8.2), Description, Category and Amount each sit
      in their own column, at the same horizontal position as the values in the rows
      below. In expert mode the amount spans the Debit and Credit columns; in a security
      register it sits in the Shares column and the converted amount (5.8) in the Value
      column.
    - **No visible label above each field.** The column header is the visible label; each
      field's accessible name repeats it ("Amount (EUR)"). Hints and errors appear
      directly below their field, in its column.
    - **Second line,** under the column each belongs to: the note ("Add note") under
      Description, where a row shows its note; the **Split** button under Category; the
      direction control under Amount, right-aligned with it; a converted amount (5.8)
      under Amount. The Number field, when shown without a Number column, goes under Date.
    - **Footer strip** at the bottom of the row: messages about the whole transaction
      (reconciled warning, draft notice, errors from the core) on the left, and the
      buttons **Discard** (edit row, or an entry row with something typed; same as `Esc`)
      and **Save** (same as `Enter`) on the right.
    - **Spacing in three steps:** tight between a field and its hint or error; the
      register's cell padding between columns; a larger step with a `border-subtle`
      divider between the main lines, the split lines (7) and the footer strip.
    - **The edit row is marked, not moved:** it keeps the row's position and the cells'
      padding, with the selected row's accent bar and a `surface-raised` background. No
      card padding shifts its fields sideways.
    - **Narrow widths:** when the register's columns don't fit (they scroll sideways, as
      at 200 % zoom, UX-PRINCIPLES-AC10), or when there is no table to align with (an
      empty register, or a filter with no results), the entry row shows its fields in
      the same order with visible labels, wrapping in groups: date, number and
      description; category and Split; amount and direction; the note; then the footer
      strip. An edit row is always inside the table and keeps the column layout, scrolling
      sideways with it.

### 6. QuickFill (description suggestions)

1. While the Description field is typed in, it suggests previous descriptions from the
   whole book. Matching is by word prefix, case- and accent-insensitive (NFR-I18N 8.3).
   Ranking puts first a previous description equal to what was typed (ignoring case and
   accents), so `Tab` on "Rent" doesn't take a more frequent "Rent garage". After it come
   descriptions used in this account, then frequency, then recency. At most 8 are shown. The core computes the suggestions, so they work at book scale.
2. **Choosing a suggestion** (`Enter` or `Tab` on a highlighted suggestion, or a click)
   sets the description. If the user hasn't typed anything into the other fields of this
   entry yet, it also copies these fields from the **most recent transaction with that
   exact description** (preferably one involving this account):
   - the category (or the full set of splits, scaled exactly as recorded, never
     proportionally), each split with its memo,
   - the amount and direction,
   - the note (the transaction's notes).
     It never copies the date, number, reconcile state or void state. Fields the user has
     already typed into are never overwritten.
3. QuickFilled values are ordinary field values: the user can change them before saving.
   The amount field is selected after QuickFill, so typing a new amount replaces it.
4. QuickFill can be turned off with the app preference "Suggest from previous
   transactions" (default on).

### 7. Split editor

1. **Opening:** with the **Split** button in the row being edited, or by editing a row
   whose transaction already has more than two splits. Editing a two-split row whose
   splits have memos opens the simple edit row, and the memos stay as they are unless
   the user opens **Split**. The editor expands **in place**
   below the row's main line. It is not a dialog, so the register stays visible. Its
   lines use the register's columns like the expanded row (2.7) and the edit row (5.10):
   a line's fields sit where the expanded line shows the same values.
2. **Plain mode layout:**
   - The first line is **this account's total**: the row's amount and direction.
   - Below it, **this account's line** holds the memo of this account's split: a memo
     field in the Description column, this account's name (not editable) in the Category
     column, and no amount, as in the expanded row (2.7).
   - Below it come the **lines**, each with Memo (in the Description column),
     Category/account (in the Category column), and an amount (in the Amount column) in
     the same direction convention as this account's total. A line's amount can be
     entered with the opposite direction (e.g. a refund within a receipt), using the
     line's sign rules from section 5.3: typing `+` or `−`, or the line's **direction
     button** after the amount (an `KIconButton` named after the direction it switches
     to, e.g. "Switch to Money in"). The line shows its amount signed. The line's remove
     button follows it.
   - A footer, right-aligned with the Amount column, shows **"Left to assign"**: total minus the sum of the lines. When it isn't
     zero, it uses the `warning` colour plus the `triangle-alert` icon and text ("⚠
     €12.00 left to assign" or "⚠ €12.00 too much assigned").
   - An empty line is always available at the end. `Enter` in the last line's amount
     adds a new line.
3. **Expert mode layout:** one line per split, **including this account's own splits**.
   Each line has Account (Transfer column) · Memo (Description column) · Action (Number
   column, or the Date column when there is no Number column) · R (R column) · Debit ·
   Credit (their columns), plus **Amount** in the account's commodity when it differs
   from the transaction currency (below the line's Debit and Credit).
   A transaction-level field shows the **transaction currency**, which can be changed
   only while it's consistent with DOM-TRANSACTION rule 4. The footer shows the
   imbalance in the transaction currency.
4. **Saving requires balance.** `Enter` with a non-zero "left to assign" doesn't save.
   It shows the inline error "Assign the remaining €12.00, or change the total." with a
   quick action **"Put the rest in…"**, which focuses a category picker that adds a line
   for the remainder. KuduCash never creates an imbalance account (DOM-TRANSACTION, Out
   of scope).
5. Removing a line: the line's remove button (an `KIconButton` "Remove line", in the Tab
   order after the line's amount) or the palette command. There is no shortcut, because
   `Mod+Delete` and `Cmd+Backspace` already edit text inside fields. A transaction can't
   be reduced to fewer than two splits: the editor then collapses back to the simple
   row.
6. A line whose account has a different commodity shows the converted-amount field and
   the rate suggestion from section 5.8.

### 8. Sub-accounts and placeholder accounts

1. **Include sub-accounts** (toggle in the overflow menu, remembered per account on this
   device; off by default) shows the transactions of this account and all its
   descendants. It adds an **Account** column (which descendant), and the Balance
   column shows the running **total** balance (DOM-ACCOUNT rule 16).
2. The register of a **placeholder** account always includes sub-accounts (the toggle is
   on and disabled). New entries must choose a specific, non-placeholder descendant in
   the Account column.
3. If the included accounts don't all share one commodity, the Balance column is hidden,
   and a note in the summary strip says "Balances aren't shown because these accounts use
   different currencies." Totals per commodity appear in the summary strip.

### 9. Filtering

1. The filter bar has:
   - **Period**: All (default), This month, Last month, This year, Last year, Custom
     range. It uses the book's `fiscal_year_start` for "year" choices only if the user
     picks the "Fiscal year" variants.
   - **Text**: matches description, note, memo, number, category name and amount text, word
     by word, with quoted phrases, using the text rules of FEAT-SEARCH 3.1.
   - **Status**: All, Not cleared, Cleared, Reconciled (accounts only).
     `F` (single key, outside text fields) focuses the text filter.
2. Filtering hides rows but **never changes balances**: the Balance column still shows
   the running balance over the complete history. A filtered register shows "Showing 23
   of 1,402 transactions" and a **Clear filters** action.
3. Filters are remembered per account for the session.

### 10. Editing, voiding, deleting

1. **Selecting:** arrow keys, Home and End, and Page Up and Page Down move the selected
   row (`KTable` grid navigation). A single click selects.
2. **Editing:** `Enter` or a double click on a selected row turns it into an edit row with
   the same fields as the entry row (section 5) and the split editor if needed.
   - `Enter` focuses the Description field.
   - A double click focuses the field of the column that was double-clicked, with its text
     selected: double-clicking the amount focuses the amount field, the date the date
     field. A column without a field (Status, Balance) focuses Description. A double
     click on an expanded line (2.7) focuses that line's field in the split editor.
   - `Enter` saves (when valid).
   - `Esc` reverts the row to its stored state and leaves edit mode. If something had
     changed, a toast "Changes discarded" with **Undo** restores the unsaved edit (this
     undo is local to the UI and not part of DOM-HISTORY).
3. **Leaving an edit row** (clicking or arrowing to another row, or navigating away):
   - If the edit is valid, it is saved.
   - If it's invalid (e.g. not balanced), it stays as the register's **draft**
     (UX-APP-SHELL 4.6): the row keeps its edit state with a "Draft" badge and its
     inline errors, and the sidebar shows the account's "Draft" badge.
4. **One unsaved transaction per register.** While a draft exists, starting to edit
   another row, or a new entry, shows an inline message on the draft row: "Finish or
   discard this transaction first." It offers **Go to draft** and **Discard draft**.
   Viewing, selecting, filtering and scrolling stay possible.
5. **Reconciled transactions:** when an edit changes the date, amount, account or splits of
   a transaction with a `Reconciled` split in this account, an inline warning appears
   in the row before saving: "This transaction is reconciled. Changing it means your
   balance will no longer match the bank statement you reconciled." Saving is allowed,
   with no confirmation dialog (UX-PRINCIPLES P5). After saving, a toast "Reconciled
   transaction changed" offers **Undo** (DOM-TRANSACTION rule 17).
6. **Delete:** `Delete` (Windows, Linux) or `Cmd+Backspace` (macOS) on a selected row,
   or via the menu. The transaction is deleted immediately, and a toast "Deleted
   transaction 'REWE Markt'" offers **Undo** (UX-PRINCIPLES P5, DOM-HISTORY).
7. **Void…** opens a short `KDialog` with a required **Reason** field ("Why are you
   voiding this transaction?"). Confirming voids it (DOM-TRANSACTION rule 13), and the
   toast offers **Undo**. **Unvoid** runs immediately. Voided rows can't be edited until
   they're unvoided (rule 15); the edit command is unavailable, with the explanation
   "Unvoid this transaction to edit it."
8. **Duplicate** creates a new entry pre-filled with all fields of the selected
   transaction except number, reconcile state and void state. The date is today. The
   new entry isn't saved until the user presses `Enter`.
9. **Mark as cleared / not cleared:** `C` on a selected row, or clicking the status icon,
   toggles this account's splits in that transaction between `NotReconciled` and
   `Cleared`. `Reconciled` splits can't be toggled here: the command is unavailable
   with the explanation "Reconciled transactions are changed during reconciliation."
   (FEAT-RECONCILE). In expert mode, the split editor's R field can change any state,
   with the reconciled warning from 10.5.
10. **Go to other account:** `J` on a selected row with a single other account opens that
    account's register with this transaction selected (`/accounts/<other>/transactions/<id>`).
    For split transactions, it opens a menu of the other accounts.

### 11. Large registers

1. The register is virtualised (`KTable`). The core delivers rows in pages, **with the
   running balance already computed for each row**, for any position in the
   account's history. Jumping to a date or to a transaction loads only the pages
   around it. "Go to date…" lands on the last transaction on or before that date in
   canonical order, whose running balance is the balance as of that date; if there is
   none, it lands on the oldest transaction.
2. With the reference book of NFR-PERFORMANCE, opening the register shows the first rows
   within 1 s, scrolling stays smooth, and "Go to date…" lands within 1 s
   (NFR-PERFORMANCE budgets).
3. While a page loads, `KSkeleton` rows are shown in its place (UX-DESIGN-SYSTEM).

### 12. States

1. **Empty account** (`KEmptyState`): "No transactions yet. Add one, or import a bank
   statement." with **Add transaction** (primary) and **Import…** (FEAT-IMPORT-BANK).
   **Import…** opens the statement import for this account.
2. **Filter with no results:** "No transactions match these filters." with **Clear
   filters**.
3. **Disconnected** (web mode, UX-APP-SHELL 11.2): the register is read-only, the entry
   row is disabled with the hint "Editing is paused until the connection is back.", and
   an open draft is kept.
4. **Errors from the core** on save are shown inline on the row, following P8. The row
   stays in edit state so nothing typed is lost.

## Acceptance criteria

- **FEAT-REGISTER-AC1**: Given Checking (EUR, bank) with no transactions, when the register
  opens, then the empty state with "Add transaction" and "Import…" (section 12.1) is
  shown, and the
  summary strip shows a balance of €0.00.
- **FEAT-REGISTER-AC2**: Given the Checking register, when the user presses `N`, types
  "REWE Markt", Tab, "Groceries", Tab, "42,50" (de-DE) and Enter, then a transaction is
  stored with splits Checking −42.50 EUR and Groceries +42.50 EUR, dated today. The row
  shows `−42,50` in `text` colour, the balance decreases by 42.50, and a new entry row is
  focused at Description with the same date.
- **FEAT-REGISTER-AC3**: Given the Checking register, when the amount `+2400` is entered
  with category Salary, then the direction becomes "Money in", the stored split for
  Checking is +2400.00, and the row shows `+2.400,00` (de-DE) in the `positive` tint.
- **FEAT-REGISTER-AC4**: Given a Credit card (liability) owing 312.40, then its balance
  shows `−312,40 €`, a new entry defaults to "Charge", and a charge of 20.00 is stored as
  a credit of −20.00 on the card and shown as `−20,00`, with the balance becoming
  `−332,40 €`.
- **FEAT-REGISTER-AC5**: Given the Groceries (expense) register, then a 42.50 purchase
  shows `+42,50` labelled "Spent" in `text` colour (no tint), and a refund shows `−` with
  the label "Refund".
- ~~**FEAT-REGISTER-AC6**: Given a previous transaction "REWE Markt" with category Groceries,
  amount 42.50 and memo "weekly", when the user types "rew" in a new entry's Description
  and accepts the suggestion, then category, amount, direction and memo are filled from
  it, the date is not changed, and the amount field is selected. Given the user had
  already typed an amount, then the amount isn't overwritten.~~ (retired: QuickFill
  copies the note and the memos, resolved question 23; replaced by AC38)
- **FEAT-REGISTER-AC7**: Given QuickFill from a transaction with three splits (Checking
  −100.00, Groceries 70.00, Household 30.00), then the new entry has the same three
  splits with exactly those amounts.
- **FEAT-REGISTER-AC8**: Given an entry of 100.00 from Checking with the split editor open,
  lines Groceries 70.00 and Household 18.00, then the footer shows "⚠ €12.00 left to
  assign" with the warning icon. Enter doesn't save and shows the error with "Put the
  rest in…". Choosing Household Misc adds a 12.00 line, and Enter then saves a balanced
  four-split transaction.
- **FEAT-REGISTER-AC9**: Given any sequence of entry and edit actions in the UI, then no
  unbalanced transaction is ever stored, and no account is created except via an
  explicit "Create category" action.
- **FEAT-REGISTER-AC10**: Given Checking (EUR) and Savings US (USD) and a USD→EUR price of
  0.92 dated 2026-11-20, when a transfer of 920.00 EUR to Savings US dated 2026-11-28 is
  entered, then "Amount in USD" is pre-filled with 1000.00 and labelled with the rate
  and its date. Saving stores the transaction from DOM-TRANSACTION rule 12 and records
  the price. Given no USD price at all, then the field is empty and required.
- **FEAT-REGISTER-AC11**: Given transactions dated yesterday, today and next week, then
  next week's transaction is above (newest-first) an "Upcoming" divider, in `text-muted`.
  The summary shows Balance (excluding it) and "Including upcoming" (including it).
- **FEAT-REGISTER-AC12**: Given a voided transaction of 42.50, then its row shows the
  "Voided" badge and the struck-through original amount, its screen-reader text says
  "voided", it contributes zero to the running balance, and Edit is unavailable with
  the explanation.
- **FEAT-REGISTER-AC13**: Given a selected transaction, when `Delete` (or `Cmd+Backspace`
  on macOS) is pressed, then it is deleted without a confirmation dialog, and a toast
  "Deleted transaction 'REWE Markt'" with Undo appears. Undo restores it with its
  original ids.
- **FEAT-REGISTER-AC14**: Given a selected transaction, when "Void…" is chosen and the
  reason "cheque cancelled" is confirmed, then the transaction is voided with that
  reason. Confirming without a reason isn't possible.
- **FEAT-REGISTER-AC15**: Given a selected transaction with a not-reconciled split in this
  account, when `C` is pressed, then the split becomes Cleared and the "Cleared" summary
  updates. Pressing `C` again reverts it. Given a Reconciled split, then `C` is
  unavailable with the explanation.
- **FEAT-REGISTER-AC16**: Given a transaction with a Reconciled split, when its amount is
  edited, then an inline warning appears before saving, no confirmation dialog appears,
  saving succeeds, and a toast with Undo says "Reconciled transaction changed".
- **FEAT-REGISTER-AC17**: Given an edit row that is unbalanced, when the user clicks
  another row, then the edit stays as a draft with a "Draft" badge (also in the sidebar),
  and starting a second edit shows "Finish or discard this transaction first" with "Go to
  draft" and "Discard draft". Given a valid edit, then leaving the row saves it.
- **FEAT-REGISTER-AC18**: Given an edited row, when `Esc` is pressed, then the stored values
  are shown again, and a "Changes discarded" toast with Undo restores the unsaved edit.
- **FEAT-REGISTER-AC19**: Given a transaction from Checking to Groceries selected in
  Checking, when `J` is pressed, then the Groceries register opens with that transaction
  selected, and Back returns to Checking with the same selection.
- **FEAT-REGISTER-AC20**: Given the category field and the text "Coffee" that matches no
  account, when "Create category 'Coffee'" is chosen while the direction is "Money out",
  then a top-level Expense category "Coffee" exists and is selected. Undo after saving
  the transaction first removes the transaction, then (on a second undo) the category.
- **FEAT-REGISTER-AC21**: Given Expenses › Food with child Groceries, when "Include
  sub-accounts" is on in Food, then Groceries' transactions appear with an Account column,
  and the balance column shows the total balance. Given a placeholder account, then the
  toggle is on and disabled, and a new entry requires picking a descendant.
- **FEAT-REGISTER-AC22**: Given a filter "This month" and text "rewe", then only matching
  rows are shown, their Balance values equal those shown without the filter, and the bar
  says "Showing n of m transactions".
- **FEAT-REGISTER-AC23**: Given an active filter "This month", when a transaction dated last
  year is saved, then a toast says it's hidden by the filter, and Show clears the filter
  and selects it.
- **FEAT-REGISTER-AC24**: Given expert mode, then the register shows Debit and Credit columns
  with unsigned amounts and a raw-signed balance, and the split editor lists this
  account's own split and shows Action and R per line.
- **FEAT-REGISTER-AC25**: Given an account holding the security VWCE with a purchase of
  5.0000 VWCE for 1,000.00 EUR, then the row shows Shares `+5.0000`, Price `200 EUR`,
  Value `1,000.00`, and Shares held updated accordingly.
- **FEAT-REGISTER-AC26**: Given the largest account of the NFR-PERFORMANCE reference book,
  when its register is opened, then the first rows are visible within 1 s. "Go to date…"
  for a date ten years back shows that position within 1 s with correct running
  balances, and the number of rendered rows stays bounded (hot-path test P1).
- **FEAT-REGISTER-AC27**: Given the register, when it is used with the keyboard only, then
  every action in this spec (enter, QuickFill, split, save, edit, discard, delete, void,
  clear, go to other account, filter) can be completed without a mouse, and every command
  in section "Commands" appears in the palette with its shortcut (UX-PRINCIPLES-AC1).
- **FEAT-REGISTER-AC28**: Given focus in a register text field, when `C`, `J` or `F` is typed,
  then the characters are entered and no command runs (UX-APP-SHELL 7.1).
- **FEAT-REGISTER-AC29**: Given web mode and a lost connection, then the entry row is
  disabled with the hint, existing rows can't be edited, and an open draft is kept until
  the connection returns.
- **FEAT-REGISTER-AC30**: Given plain mode, then no register text (column headers, labels,
  messages) contains a plain-mode forbidden term (UX-PRINCIPLES-AC5). Given a split
  transaction, then its Category cell reads "Several categories (n)".
- ~~**FEAT-REGISTER-AC31**: Given a −210.00 transaction from Checking split into Furniture
  150.00, Household 35.00 and Food 25.00, in plain mode, when its disclosure button is
  clicked or `Space` is pressed with the row selected, then three lines appear below it
  with the categories in the Category column and −150.00, −35.00 and −25.00 in the Amount
  column, and the button's name changes to "Hide categories". Pressing `Space` again hides
  them. A transaction with one other split shows no disclosure button.~~ (retired:
  a transaction with one other split expands when a split has a memo, resolved question
  20; replaced by AC39)
- **FEAT-REGISTER-AC32**: Given expert mode and the transaction of AC31, then it is expanded
  by default with four lines, including Checking's own, each with its value in the Debit
  or Credit column. When **Show all splits** is turned off, it is collapsed.
- **FEAT-REGISTER-AC33**: Given an edit row in a register wide enough for its columns, then
  the Date, Description, Category and Amount fields each start within the horizontal
  bounds of their column's header, and the fields show no visible label of their own but
  have the column's name as accessible name.
- **FEAT-REGISTER-AC34**: Given a selected row, when its amount is double-clicked, then the
  edit row opens with focus in the amount field and its text selected; when its date is
  double-clicked, focus is in the date field.
- ~~**FEAT-REGISTER-AC35**: Given an edit row, then its memo field (or "Add note") is below
  Description, the Split button below Category, the direction control below Amount, and
  Discard and Save at the end of its footer strip. Discard does what `Esc` does.~~ (retired: the field
  below Description is the note, resolved question 19; replaced by AC40)
- **FEAT-REGISTER-AC36**: Given the split editor of AC31, then each line's memo, category and
  amount fields are in the Description, Category and Amount columns, and a line's direction
  button switches its direction: the line −25.00 becomes +25.00 and "left to assign"
  updates.
- **FEAT-REGISTER-AC37**: Given an empty register, or a register narrower than its columns,
  then the entry row shows its fields with visible labels, in the order of 5.2, and stays
  usable.
- **FEAT-REGISTER-AC38**: Given a previous transaction "REWE Markt" with category Groceries,
  amount 42.50, the note "weekly" and the memo "milk" on its Groceries split, when the
  user types "rew" in a new entry's Description and accepts the suggestion, then
  category, amount, direction, the note "weekly" and the Groceries memo "milk" are filled
  from it, the date is not changed, and the amount field is selected. Given the user had
  already typed an amount, then the amount isn't overwritten.
- **FEAT-REGISTER-AC39**: Given a −210.00 transaction from Checking split into Furniture
  150.00, Household 35.00 and Food 25.00, in plain mode, when its disclosure button is
  clicked or `Space` is pressed with the row selected, then three lines appear below it
  with the categories in the Category column and −150.00, −35.00 and −25.00 in the Amount
  column, and the button's name changes to "Hide categories". Pressing `Space` again hides
  them. A transaction with one other split and no memos shows no disclosure button.
- **FEAT-REGISTER-AC40**: Given an edit row, then its note field (or "Add note") is below
  Description, the Split button below Category, the direction control below Amount, and
  Discard and Save at the end of its footer strip. Discard does what `Esc` does.
- **FEAT-REGISTER-AC41**: Given a transaction "REWE Markt" whose notes are "Weekly shop"
  and whose Checking split has the memo "card 4711", then its row in Checking shows
  "Weekly shop" below the description in `text-muted`, and "card 4711" isn't shown on
  the row's main lines. Given notes "Line one" and "Line two" on two lines, then the row
  shows "Line one…", and the tooltip and the cell's accessible text contain both lines.
- **FEAT-REGISTER-AC42**: Given the Checking register in plain mode, when the user enters
  "REWE Markt", Groceries, 42.50, chooses "Add note", types "Weekly", `Shift+Enter`,
  "shop" and presses `Enter`, then the transaction is saved with the notes
  "Weekly\nshop", and the memos of both splits are empty.
- **FEAT-REGISTER-AC43**: Given a two-split transaction from Checking to Groceries, in plain
  mode, whose Checking split has the memo "card 4711" and whose Groceries split has the
  memo "milk", then the row shows the disclosure button. Expanded, its first line shows
  "card 4711" with Checking in the Category column and no amount, and its second line
  "milk" with Groceries and the amount. Editing the row opens the simple edit row, and
  saving it without opening **Split** keeps both memos.
- **FEAT-REGISTER-AC44**: Given the split editor in plain mode for a transaction from
  Checking, then below the total a line shows Checking (not editable) with a memo field
  in the Description column. Typing "card 4711" there and saving stores it as the memo of
  the Checking split.
- **FEAT-REGISTER-AC45**: Given a transaction whose notes contain "birthday" and no other
  field does, when the register's text filter is "birthday", then the transaction is
  shown.
- **FEAT-REGISTER-AC46**: Given the categories Expenses (placeholder) › Insurance
  (placeholder) › Liability, when the user opens the Category field of the entry row,
  then "Expenses" and "Insurance" are listed as headings that can't be chosen and
  "Liability" is indented below them; when the user types "insur", then "Liability"
  is listed with "Expenses › Insurance" below it; after it is chosen, the field shows
  "Liability". The split editors' account fields behave the same.

## UX notes

### Commands

All commands are registered in the command registry (UX-APP-SHELL 5). Their shortcuts
were checked against the global and browser-reserved lists.

| Id                            | Label (plain)                                                         | Shortcut                           | Context                                         |
| ----------------------------- | --------------------------------------------------------------------- | ---------------------------------- | ----------------------------------------------- |
| `transaction.new`             | Add transaction                                                       | `N` (global)                       | Global; preselects the account in a register    |
| `transaction.edit`            | Edit transaction                                                      | `Enter`                            | Row selected, not voided                        |
| `transaction.save`            | Save transaction                                                      | `Enter`                            | Editing                                         |
| `transaction.discardChanges`  | Discard changes                                                       | `Esc`                              | Editing                                         |
| `transaction.split`           | Split across several categories (expert: Edit splits)                 | —                                  | Editing                                         |
| `transaction.removeSplitLine` | Remove line                                                           | —                                  | Focus in a split line                           |
| `transaction.toggleLines`     | Show categories / Hide categories (expert: Show splits / Hide splits) | `Space`                            | Row selected that can expand (2.7), not editing |
| `transaction.delete`          | Delete transaction                                                    | `Delete` / `Cmd+Backspace` (macOS) | Row selected, not editing                       |
| `transaction.duplicate`       | Duplicate transaction                                                 | —                                  | Row selected                                    |
| `transaction.void`            | Void transaction…                                                     | —                                  | Row selected, not voided                        |
| `transaction.unvoid`          | Unvoid transaction                                                    | —                                  | Row selected, voided                            |
| `transaction.toggleCleared`   | Mark as cleared / Mark as not cleared                                 | `C`                                | Row selected (accounts only)                    |
| `transaction.goToOther`       | Go to other account                                                   | `J`                                | Row selected                                    |
| `transaction.history`         | Show history                                                          | —                                  | Row selected                                    |
| `register.filter`             | Filter transactions                                                   | `F`                                | Register                                        |
| `register.clearFilters`       | Clear filters                                                         | —                                  | Register, filter active                         |
| `register.includeSubaccounts` | Include sub-accounts                                                  | —                                  | Register, account has children                  |
| `register.goToDate`           | Go to date…                                                           | —                                  | Register                                        |
| `register.reverseOrder`       | Show oldest first / Show newest first                                 | —                                  | Register                                        |
| `register.showAllSplits`      | Show all splits (expert only)                                         | —                                  | Register, expert mode                           |

`Delete` and `Cmd+Backspace` aren't browser-reserved (UX-APP-SHELL 7.4 reserves only
`Backspace` outside fields). Single-key shortcuts follow UX-APP-SHELL 7.1.

### Copy (plain mode, English source)

"Add transaction", "Add note", "Note", "Memo", "Amount (EUR)", "Several categories (3)",
"Show categories", "Hide categories", "Switch to {direction}", "Discard", "Save", "Left
to assign", "Put the rest in…", "Upcoming", "Including upcoming", "Cleared", "Voided", "Why are you voiding
this transaction?", "Suggested from the rate on {date}: {rate}", "Finish or discard this
transaction first.", "Showing {shown} of {total} transactions".

### Illustrative layout (comfortable, plain, newest first)

```
Checking                                              [+ Add transaction]  ⋯
Balance €3,180.25 · Cleared €3,012.75 · Including upcoming €2,230.25
Period: All ▾   Filter…  ⌕                       Status: All ▾
──────────────────────────────────────────────────────────────────────────────
 Date        Description            Category                 Amount     Balance
 [28.11.26]  [Description…       ]  [Category…         ]   [       ]
             Add note               [Split]                 (Out | In)
                                                         [Discard] [Save]
 ── Upcoming ─────────────────────────────────────────────────────────────────
 01.12.2026  Rent December          Housing                 −950.00    2,230.25
 ─────────────────────────────────────────────────────────────────────────────
 28.11.2026  REWE Markt             Groceries            ✓   −42.50    3,180.25
             weekly
 27.11.2026  Salary November        Salary                 +2,400.00   3,222.75
 25.11.2026  IKEA                 ▾ Several categories (3)   −210.00     822.75
               shelves              Furniture                −150.00
               candles              Household                 −35.00
                                    Food                      −25.00
```

The same transaction in the edit row: every value stays where it was.

```
┃[25.11.26]  [IKEA               ]                          [ −210.00]
┃            Add note                                        (Out | In)
┃            [Memo…              ]  Checking
┃            [shelves            ]  [Furniture         ]    [ −150.00]  ⇅ ✕
┃            [candles            ]  [Household         ]    [  −35.00]  ⇅ ✕
┃            [                   ]  [Food              ]    [  −25.00]  ⇅ ✕
┃            [                   ]  [Category…         ]    [        ]
┃                                         Left to assign: €0.00
┃                                                         [Discard] [Save]
```

## Out of scope

- Search across all accounts and sorting by other columns (FEAT-SEARCH).
- Reconciliation workflow (FEAT-RECONCILE).
- Scheduled and recurring transactions.
- Dedicated buy/sell/dividend forms for investments (security transactions use the split
  editor in MVP; a future FEAT-INVESTMENTS adds forms, lots and gains).
- Attachments (receipts), tags, and payee management.
- Quick entry on the Overview.
- Date-field keyboard tricks (e.g. `+`/`-` to change the day), because they conflict with
  typing separators in `KDateInput`.
- Printing the register, and exporting it (FEAT-EXPORT).

## Open questions

None.

## Resolved questions

1. **Sign convention across specs.** Section 4.2 shows debt as a negative balance in
   plain mode (credit card `−312.40`), matching the UX-APP-SHELL sidebar. DOM-ACCOUNT
   rule 17 currently negates **Liability**, Equity and Income balances in plain mode,
   which would show the card as `+312.40`. (Proposal: amend DOM-ACCOUNT rule 17 so plain
   mode negates only **Income and Equity**. Assets and liabilities then show their
   effect on your money, so net worth is simply their sum, and categories show positive
   "spent" and "received" totals. Update DOM-ACCOUNT-AC11 to match. FEAT-ACCOUNTS then
   reuses this rule.)
   _Proposal accepted_
2. **Newest first.** Should the register default to newest first (like online banking)
   rather than GnuCash's oldest first? (Proposal: newest first, with a per-device toggle.)
   _Proposal accepted_
3. **No tint in categories.** UX-DESIGN-SYSTEM 3.3 tints "money in" in registers. Should
   category registers (where `+` means "spent" or "received") stay neutral, as section
   4.3 says? (Proposal: yes; record it as a clarification in UX-DESIGN-SYSTEM 3.3.)
   _Proposal accepted_
4. **Saving when leaving a row.** Should a valid edit save automatically when focus leaves
   the row (section 10.3), like GnuCash, or only on `Enter`? (Proposal: save on leaving.
   There's no Save button anywhere else in KuduCash, and undo covers mistakes.)
   _Proposal accepted_
5. **One draft per register.** Is it acceptable to block a second edit while a draft
   exists (section 10.4), instead of allowing several drafts? (Proposal: yes. It's
   simpler to understand, and the draft is one click away.)
   _Proposal accepted_
6. **Where "Go to date…" lands.** Section 11.1 didn't say which row a date selects.
   (Proposal: the last transaction on or before the date in canonical order, so its
   running balance is the balance as of that date; the oldest transaction if there is
   none.)
   _Proposal accepted_
7. **Import… before bank import exists.** Section 12.1 offers **Import…** in the empty
   state, but FEAT-IMPORT-BANK isn't written or built yet. (Proposal: hide the action, and
   the "or import a bank statement" part of the text, until FEAT-IMPORT-BANK is
   implemented, rather than show a button that does nothing.)
   _Proposal accepted_
8. **Show history before FEAT-HISTORY.** §1.2's _Show history_ and the command
   `transaction.history` need a history view, which FEAT-HISTORY will specify.
   (Proposal: hide both until FEAT-HISTORY is implemented, as with "Import…" in
   resolved question 7.)
   _Proposal accepted_
9. **A transaction entirely inside a sub-account scope.** With Include sub-accounts on,
   a transfer between two of the included accounts (Food › Groceries → Food ›
   Restaurants in Food's register) has no "other side". (Proposal: one row whose amount
   is 0 and whose Category cell reads "Within these accounts"; the running balance
   doesn't change.)
   _Proposal accepted_
10. **Status of a row with splits in several included accounts.** §10.9 toggles "this
    account's splits", but in a sub-account register a row can touch several of the
    included accounts. (Proposal: the row shows the lowest state of those splits, and
    `C` is unavailable with "This transaction touches several of these accounts. Open
    one of them to change it.")
    _Proposal accepted_
11. **`N` with no register open.** §5.1 sends `N` from another view to the last used
    account's register, or to Overview's quick entry, which is out of scope. (Proposal:
    `N` opens the register shown last in this session and starts an entry; with none,
    the command is unavailable with "Open an account to add a transaction.")
    _Proposal accepted_
12. **Copy the spec doesn't give.** (Proposal: the error when the lines exceed the total
    reads "{amount} too much assigned. Change a line or the total."; a placeholder
    register's required Account field reports "Choose which account this is for.")
    _Proposal accepted_
13. **The "Create category…" dialog.** §5.7 asks for a short dialog to pick the parent
    and class; FEAT-ACCOUNTS §2.4 says the Add account dialog opened from the register
    returns to the entry. (Proposal: the Add account dialog in category mode, pre-filled
    with the typed name, returning to the entry with the new category selected.)
    _Proposal accepted_
14. **A Save button on the entry row.** Resolved question 4 says there's no Save button
    anywhere in KuduCash, but a mouse user can't finish a new entry without one: only `Enter`
    saves it, and leaving the entry row keeps it unsaved. (Proposal: keep a visible
    **Save** button at the end of the entry row and the edit row, beside `Enter`. "No Save
    button" in the motivation then means no Save for the book, as DOM-BOOK rule 16 says.)
15. **Copy the spec doesn't give.** (Proposal: the entry row's accessible name is "New
    transaction", and "Edit transaction" when it edits a row; each split line is a group
    named "Line {n}"; the expert split editor shows "Balanced" when nothing is left; the
    preference "Suggest from previous transactions" (§6.4) has the description "Choosing a
    suggested description fills in the category, amount and note from the last
    transaction with that description.")
    _Proposal accepted_
16. **The verb "Split" in plain mode.** The plain-mode term list (UX-PRINCIPLES-AC5)
    forbids "split", while §5.2.6 names the button "Split" with the description "Split
    across several categories". (Proposal: the verb is allowed where §5.2.6 and the
    Commands table use it; the noun stays forbidden in plain mode. Record the exception in
    UX-PRINCIPLES' term list.)
    _Proposal accepted_
17. **What the final review of M7b added.** Two refinements:
    - **Ranking (§6.1).** A previous description equal to what was typed (ignoring case and
      accents) comes first, before descriptions used in this account. `Tab` takes the
      first suggestion, and would otherwise turn "Rent" into a more frequent "Rent garage"
      and QuickFill from it. (Proposal: add it to §6.1.)
    - **Currency of a copy (§5.6, §10.8).** Duplicate and QuickFill keep the transaction
      currency of the transaction they copy. Its values are in that currency, and a
      register in another currency would otherwise store them as its own. (Proposal: add
      it to §5.6.)
      _Proposal accepted_
18. **Expand split transactions, and the layout of the entry and edit rows.** (Raised
    2026-12-09.) Split transactions could only be seen by editing them, UX-PRINCIPLES P2's
    "all splits expanded" for expert mode had no behaviour, and the entry and edit rows
    wrapped their fields regardless of the columns, so an edited amount appeared far from
    where it was shown. (Proposal: §2.7 expanding rows, §5.10 fields in the register's
    columns, §7.1–7.3 split lines in the same columns, §10.2 double click focuses the
    clicked field, AC31–AC37. Arrow keys already move between cells, so `Space` expands
    instead of `→`/`←`.)
    _Proposal accepted_
19. **"Note" means the transaction's notes, not this account's memo.** Today "Add note"
    (5.2.7) edits the memo of this account's split, and a row shows that memo under its
    description (3.1). The glossary's plain label for Memo is "Note" (de "Notiz"). Users
    who know GnuCash expect "Note" to be the transaction's **notes**, which GnuCash's
    double-line mode shows on the second line. A GnuCash import fills the notes, so a
    note from GnuCash is stored but shown nowhere in the register, while a "note" typed in
    KuduCash is really a memo. (Proposal:
    - **Row:** the second line under Description shows the transaction's notes in
      `text-muted`. Notes with several lines show their first line, ending in "…", with
      the full text in a tooltip and in the cell's accessible text. The memo of this
      account's split is no longer shown on the row's main lines.
    - **Entry and edit rows:** "Add note" and the field under Description (5.10,
      AC35) edit the transaction's notes. The field grows with its text. `Shift+Enter`
      starts a new line, and `Enter` saves, as in every other field (5.5). It is collapsed
      behind "Add note" unless the notes aren't empty or expert mode is on, as the memo
      field is today (UX-PRINCIPLES P7).
    - **Memos** are shown only in a transaction's lines: the expanded row (2.7) and the
      split editor (7). See question 20.)
      _Proposal accepted_
20. **Where memos are shown and edited.** After question 19, a memo is visible only in
    the expanded lines. In plain mode, though, a two-split transaction can't expand
    (2.7), and the lines are only the other side, so this account's own memo would be
    hidden. (Proposal:
    - In plain mode, a row can also expand when **any of its splits has a memo**, with
      the same disclosure button, `Space` and accessible names as 2.7.
    - In plain mode, when this account's split has a memo, the expanded row shows it
      first as a line with the memo in the Description column, this account's name in
      the Category column and no amount (the row already shows it). The other-side lines
      follow as today.
    - Memos are edited in the split editor (7). In plain mode its first line, this
      account's total, gets a memo field in the Description column for this account's
      split. Each line keeps its memo field. Expert mode is unchanged: every line shows
      and edits its memo.
    - Editing a two-split row whose splits have memos opens the simple edit row as
      today. The memos stay unchanged unless the user opens **Split**.)
      _Proposal accepted_. This account's memo field sits on a line of its own below the
      total (7.2), because the total is on the edit row's main line, whose Description
      column holds the description.
21. **Bank and CSV imports put the payment text in the memo.** FEAT-IMPORT-BANK 4.4 and
    FEAT-IMPORT-CSV store the payment text ("REWE SAGT DANKE 4711") as the memo of the
    target account's split. Today the row shows it under the description. After
    question 19 it would be visible only in the expanded row. (Proposal: amend
    FEAT-IMPORT-BANK 4.4 and the CSV Memo role so the payment text becomes the **first
    line of the transaction's notes**. Batch texts (4.7) and full texts of shortened
    fields (4.8) follow on the next lines. The target split's memo stays empty. The
    bank reference and the duplicate check don't change, because they read the file,
    not the stored memo. Alternative: keep the payment text in the memo and accept that
    it only shows when expanded.)
    _Proposal accepted_
22. **Labels.** (Proposal: amend the glossary:
    - Memo's plain label becomes **"Memo"** (de "Memo"), the same as in expert mode.
    - Add a row **Notes**: "Free text on a transaction.", code name `Transaction.notes`,
      plain label **"Note"** (de "Notiz"). "Add note" (de "Notiz hinzufügen") then names
      what it edits.
    - FEAT-HISTORY's field list (§191) uses "Note" for the transaction's notes.
    - UX-PRINCIPLES P7 already lists notes and per-split memos as separate advanced
      fields and needs no change.)
      _Proposal accepted_
23. **QuickFill and the text filter.** QuickFill (6.2) copies the memo, and the text
    filter (9.1) matches the memo but not the notes. (Proposal: QuickFill copies the
    notes, and each split's memo along with the splits. The text filter matches notes
    too, as FEAT-SEARCH's search already does. Matching memos stays, so a filtered row
    may show its match only when expanded.)
    _Proposal accepted_
24. **Memos already typed as "notes".** Books created before this change hold memos
    that their users typed as "notes". (Proposal: no conversion. Before the MVP release
    the schema and data stay as they are. Those texts stay memos and appear in the
    expanded row of question 20.)
    _Proposal accepted_
25. **Reading deep categories.** The Category / account field labels each option with
    its full path, so the closed field cuts off the category's name and the open list
    repeats parent names on every row. (Proposal: tree options of UX-DESIGN-SYSTEM 11 in
    the Category / account field and the split editors' account fields; section 5.2
    item 4 amended; new criterion **FEAT-REGISTER-AC46**.)
    _Proposal accepted_
