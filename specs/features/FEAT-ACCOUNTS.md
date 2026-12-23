---
id: FEAT-ACCOUNTS
title: Manage accounts and categories — create, edit, move, hide, delete, starting balances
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
    FEAT-REGISTER,
  ]
---

## Summary

How users build and maintain their account tree. It covers the plain-language **account
types**, the _Add / Edit account_ dialog, starting balances, moving and renaming in the
sidebar tree, hiding, deleting (including moving transactions elsewhere first), and the
**balances shown in the sidebar tree**, which UX-APP-SHELL 3.1 defers to this spec.

## Context & motivation

In GnuCash, creating an account means choosing from about 13 technical types, a
"commodity", a "smallest fraction" and a parent, in a dialog full of accounting terms.
Starting balances need a separate "Opening Balance" transaction against an equity
account most users don't understand. Deleting an account with transactions asks
cryptic questions about where its splits should go.

KuduCash offers one **Type** list in plain words (DOM-ACCOUNT's class and kind behind the
scenes), sets up starting balances in the same dialog, and makes delete, move and
merge undoable single actions.

## User stories

- As a new user, I want to add "Checking" with its current balance in one step.
- As a user, I want to add a category like "Coffee" under "Food" without knowing what an
  expense account is.
- As a user, I want to reorganise my accounts by dragging them, or from the keyboard.
- As a user, I want to close an old account by hiding it, without losing its history.
- As a user, I want to merge two categories by moving all transactions from one into the
  other.
- As a user, I want the sidebar to show useful numbers: account balances, and what I've
  spent per category this month.

## Behaviour

### 1. Account types (plain mode)

1. In plain mode, users pick one **Type**. Each type maps to a class and kind
   (DOM-ACCOUNT rule 2) and has a fixed icon (Lucide, UX-DESIGN-SYSTEM 10):

   | Type (plain)      | Class     | Kind          | Icon              | Sidebar group |
   | ----------------- | --------- | ------------- | ----------------- | ------------- |
   | Bank account      | Asset     | `bank`        | `landmark`        | Accounts      |
   | Cash              | Asset     | `cash`        | `wallet`          | Accounts      |
   | Investment        | Asset     | `investment`  | `chart-line`      | Accounts      |
   | Money owed to me  | Asset     | `receivable`  | `arrow-down-left` | Accounts      |
   | Other asset       | Asset     | `other`       | `circle-dot`      | Accounts      |
   | Credit card       | Liability | `credit_card` | `credit-card`     | Accounts      |
   | Loan              | Liability | `loan`        | `hand-coins`      | Accounts      |
   | Money I owe       | Liability | `payable`     | `arrow-up-right`  | Accounts      |
   | Other debt        | Liability | `other`       | `circle-dashed`   | Accounts      |
   | Spending category | Expense   | `category`    | `tag`             | Categories    |
   | Income category   | Income    | `category`    | `tag`             | Categories    |

2. **Expert mode** shows _Class_ and _Kind_ as two fields instead of Type, and also allows
   creating Equity accounts (kind `other`), with the icon `scale`. Opening-balance accounts
   are created only by KuduCash (section 4).
3. A **Group** isn't a type. It's the placeholder option (section 2.1) available for
   every type: "Use only to group other accounts".

### 2. Add / Edit account dialog

1. A short-form `KDialog` (UX-APP-SHELL 3.7) with these fields, in order:

   | Field                    | Plain label                      | Rules                                                                                                                                                                                                                          |
   | ------------------------ | -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
   | Name                     | Name                             | DOM-ACCOUNT rules 1 and 6. Duplicate check while typing: "There's already an account called 'Groceries' here."                                                                                                                 |
   | Type                     | Type                             | Section 1. Expert: Class + Kind                                                                                                                                                                                                |
   | Parent                   | Inside                           | `KCombobox` of accounts of the **same class**, plus "Top level". Placeholder and non-placeholder parents are both allowed                                                                                                      |
   | Currency                 | Currency                         | Currencies (ISO list), plus securities for types that allow them (DOM-ACCOUNT rule 3). Default: the parent's commodity, otherwise the book's default currency. **Add security…** and the Investment hint: FEAT-COMMODITIES 5.2 |
   | Starting balance         | Starting balance                 | Asset and Liability types only, and only when creating. Section 4                                                                                                                                                              |
   | Group                    | Use only to group other accounts | Placeholder flag (DOM-ACCOUNT rule 11)                                                                                                                                                                                         |
   | Code                     | Account number                   | Optional; collapsed under "More" in plain mode                                                                                                                                                                                 |
   | Description              | Description                      | Optional; under "More"                                                                                                                                                                                                         |
   | Notes                    | Notes                            | Optional; under "More"                                                                                                                                                                                                         |
   | Hidden                   | Hide from lists                  | Edit only (section 6)                                                                                                                                                                                                          |
   | Statement account number | Statement account number         | Expert mode, edit only; editable and clearable (FEAT-IMPORT-BANK 10.3)                                                                                                                                                         |
   | CSV layout               | CSV layout                       | Expert mode, edit only, when saved: "Saved" with **Forget layout** (undoable, FEAT-IMPORT-CSV 5.4)                                                                                                                             |

2. **Choosing a type limits the parent list** to accounts of the matching class.
   Choosing a parent first makes a type of the parent's class the default, but every type
   stays available. Picking a different class after choosing a parent asks nothing: the parent field is reset to
   "Top level", and an inline hint says so.
3. **Disabled fields explain themselves** (UX-PRINCIPLES P8):
   - Currency, when the account has transactions: "The currency can't change because
     this account has transactions."
   - Type, when the change would change the class while the account has children or a
     parent of another class: "Move the sub-accounts out first." or "Choose a different
     'Inside' first."
   - Group, when the account has transactions: "Accounts with transactions can't be
     groups."
     Changing the type **within** a class (e.g. Bank account → Cash) is always allowed.
4. **Saving:** `Enter` or the primary button **Add account** / **Save**. Creating opens
   the new account's register, unless the dialog was opened from the register's
   inline "Create category…" (FEAT-REGISTER 5.7), which returns to the entry instead.
   Edits apply without leaving the current view. All changes are commands with history
   entries (DOM-HISTORY).
5. **Inline rename:** `F2` on a focused tree row, or the context-menu item "Rename",
   turns the row's name into a text field. `Enter` saves, and `Esc` cancels.

### 3. The sidebar tree: order, icons, balances

1. **Order among siblings:** accounts with an account number come first, ordered by number
   (numeric-aware), then accounts without a number, ordered by name (collation of the UI
   language, NFR-I18N 8.1). There is no manual ordering.
2. Each row shows the type icon (section 1), the name, a "Draft" badge if applicable
   (UX-APP-SHELL 3.1.6), and a **balance** per the rules below. All values come from the
   core.
3. **Accounts group** (Asset and Liability):
   - **Leaf accounts in a currency:** the account's own balance as of today (no upcoming
     transactions), in its currency, with the sign rules of DOM-ACCOUNT rule 17 (debt is
     negative).
   - **Accounts holding a security:** the **value** of the holding as of today in the
     parent's currency (or the book's default currency at the top level), via DOM-PRICE
     valuation. The tooltip shows the quantity and the price with its date ("5.0000 VWCE
     × 200.00 EUR, 28 Nov 2026"). A `Stale` value shows a small `triangle-alert` icon
     whose tooltip gives the price date. A `Missing` value shows "—" and the icon with
     "No price for VWCE. Add a price." (the icon links to the commodity's row in Update
     prices, FEAT-PRICES 1.2).
   - **Accounts with sub-accounts and groups:** the total balance including descendants
     (DOM-ACCOUNT rule 16), converted into the account's own currency with DOM-PRICE
     aggregates. An incomplete aggregate shows the known total with the warning icon, and
     its tooltip lists what couldn't be converted.
4. **Categories group** (Income and Expense): the total for the **current calendar month**
   (post dates from the 1st of this month through today), with the sign rules of
   DOM-ACCOUNT rule 17 (spent and received are positive). Totals of parents include
   their sub-categories. The group header reads "Categories · This month". The period is
   an app preference, "Category totals": _This month_ (default), _This year_, _None_.
   The same preference sets the period of Overview's key figures, where _None_ means
   _This month_ (FEAT-OVERVIEW 1.6). The _None_ option carries the description "No
   totals in the sidebar. Overview shows this month."
5. **Other group** (plain mode) and Equity (expert mode): the all-time balance, like
   accounts.
6. **Group headers** show the sum of their top-level rows in the book's default currency
   (DOM-PRICE aggregate, with the same incomplete marker): "Accounts" shows net worth,
   and "Categories" shows nothing (an all-category sum means nothing).
7. **Expert mode** uses the same values, with raw signs per DOM-ACCOUNT rule 17 in the
   Liability, Equity and Income groups.

### 4. Starting balances

1. When creating an Asset or Liability account, users may enter a **Starting balance**
   (an `KAmountInput` with the direction labels of FEAT-REGISTER 4.1, defaulting to
   "Money in" for assets and "Borrowed" or "Charge" for debts) and an **As of** date
   (default: today). Accounts holding a security have no Starting balance field: an
   opening position needs a price and a value, which belong to FEAT-INVESTMENTS.
2. Saving creates the account **and** a starting-balance transaction **as one command**
   (one history entry, DOM-HISTORY rule 4):
   - The transaction has the date "As of", the description "Starting balance", and two
     splits: the new account, and the **opening-balance account** for that currency.
   - The opening-balance account (Equity, kind `opening_balance`, DOM-ACCOUNT rule 10) is
     created on first use. It is named "Starting balances" in the UI language at
     creation time, with " (USD)" appended for currencies other than the book's default.
     It's a stored name, so renaming it later is allowed.
3. A starting balance of zero, or an empty one, creates no transaction.
4. **Settings → Book → Starting balances** (UX-APP-SHELL 3.1.2) lists every account with
   a starting-balance transaction (an account, amount and date), and lets users edit or
   remove each one. Editing changes that transaction. Removing deletes it, and so does
   saving a zero or empty amount. Both are undoable. Accounts without one have an **Add** action.
5. In the register, starting-balance transactions appear like any other transaction.
   Their Category cell reads "Starting balance" in plain mode, instead of the equity
   account's name.

### 5. Moving accounts

1. **Drag and drop** in the sidebar tree moves an account (with its sub-accounts) to a new
   parent. Valid drop targets (same class, no cycle, DOM-ACCOUNT rules 5 and 8) are
   highlighted during the drag. Invalid ones show a not-allowed cursor and a tooltip
   giving the reason. Dropping between top-level rows of a group moves the account to the
   top level.
2. **Keyboard and screen-reader alternative:** the command **Move to…** opens a small
   `KDialog` with an "Inside" picker that offers the valid targets only.
3. A name collision at the target is reported inline ("There's already an account called
   'Groceries' inside Food."), and the move isn't performed.
4. After a move, a toast "Moved 'Coffee' into Food" offers **Undo**.

### 6. Hiding

1. **Hide** marks an account hidden (DOM-ACCOUNT rule 12). It disappears from the tree
   (unless "Show hidden accounts" is on, UX-APP-SHELL 3.1.4) and from pickers, but stays
   in reports and totals. A toast "Hid 'Old savings'" offers **Undo**.
2. Hiding an account with a non-zero balance is allowed, with an inline hint in the
   dialog or toast: "It still holds €120.00, which keeps counting in your totals."
3. **Unhide** is available on hidden rows (shown when "Show hidden accounts" is on) and in
   the palette, where hidden accounts are marked (UX-APP-SHELL 6.3).

### 7. Deleting

1. **An account without transactions and without sub-accounts** is deleted immediately
   with **Delete account** (`Delete` on the focused tree row, or the context menu). A
   toast "Deleted 'Coffee'" offers **Undo** (DOM-HISTORY).
2. **Any other account** opens **Delete account…**, a short `KDialog`:
   - **Transactions** (shown when it has any): "Move its 214 transactions to:", with an
     account picker of non-placeholder accounts with the **same commodity**, excluding
     the account itself and its descendants.
   - **Sub-accounts** (shown when it has any): "Move its 3 sub-accounts to:", with a
     picker of valid parents (same class) or "Top level".
   - The confirm button is labelled **Move and delete**. It runs **one command** that
     re-points the splits, moves the sub-accounts and deletes the account. It is one
     history entry and undoable as a whole, with a toast offering **Undo**. Undoing an
     operation that touched more than 1,000 entities writes a backup first (DOM-HISTORY
     rule 10).
   - Moving a split into an account that already has another split of the same
     transaction is allowed (DOM-TRANSACTION rule 7). Reconcile states are kept.
3. The dialog is an `KDialog` (a form), not an `KConfirmDialog`, because the action can
   be undone (UX-PRINCIPLES P5).
4. **Merging** two accounts is the same flow: "Delete account…" on the account to remove,
   with its transactions moved to the account to keep. The palette also offers it as
   **Merge into…**, which opens the same dialog with the explanation "Move all
   transactions into another account and remove this one."
5. Opening-balance accounts can be deleted only when they have no transactions. They
   aren't offered as merge targets in plain mode.

### 8. Commands

| Id                                | Label (plain)                               | Shortcut | Context                                                          |
| --------------------------------- | ------------------------------------------- | -------- | ---------------------------------------------------------------- |
| `account.new`                     | Add account…                                | —        | Global                                                           |
| `account.newCategory`             | Add category…                               | —        | Global                                                           |
| `account.newChild`                | Add sub-account… / Add sub-category…        | —        | Tree row or register of a non-placeholder or placeholder account |
| `account.edit`                    | Edit account…                               | —        | Tree row, register                                               |
| `account.rename`                  | Rename                                      | `F2`     | Tree row focused                                                 |
| `account.move`                    | Move to…                                    | —        | Tree row, register                                               |
| `account.merge`                   | Merge into…                                 | —        | Tree row, register                                               |
| `account.hide` / `account.unhide` | Hide / Unhide                               | —        | Tree row, register                                               |
| `account.delete`                  | Delete account / Delete account…            | `Delete` | Tree row focused                                                 |
| `account.showHidden`              | Show hidden accounts / Hide hidden accounts | —        | Global (shell command, UX-APP-SHELL 3.1.4)                       |
| `settings.startingBalances`       | Starting balances                           | —        | Global                                                           |

The tree row's context menu (`KContextMenu`, also opened with `Shift+F10`) lists, in
order: Open, Add sub-account…, Edit account…, Show history (FEAT-HISTORY), Reconcile… (FEAT-RECONCILE,
only for accounts it offers it for), Rename, Move to…, Merge into…, Hide, Delete account…. `Delete` and `F2` aren't browser-reserved (UX-APP-SHELL 7.4).

## Acceptance criteria

- **FEAT-ACCOUNTS-AC1**: Given plain mode, when the Add account dialog opens, then Type
  offers exactly the eleven types of section 1, in that order, and no field label
  contains a forbidden term (UX-PRINCIPLES-AC5).
- **FEAT-ACCOUNTS-AC2**: Given a book with default currency EUR, when "Checking" of type
  Bank account with starting balance 1,250.00 (Money in) as of 2026-11-01 is created,
  then an Asset/`bank` account in EUR exists, a "Starting balances" Equity account
  (`opening_balance`, EUR) exists, and one transaction dated 2026-11-01 has splits
  Checking +1250.00 and Starting balances −1250.00. A single undo removes all three.
- **FEAT-ACCOUNTS-AC3**: Given a USD account "Savings US" created with a starting balance of
  500.00, then the opening-balance account used is "Starting balances (USD)" in USD, and
  the EUR one is unaffected.
- **FEAT-ACCOUNTS-AC4**: Given a Credit card created with a starting balance of 312.40
  (Charge), then the card's balance is −312.40 EUR (DOM-ACCOUNT rule 17).
- **FEAT-ACCOUNTS-AC5**: Given a parent "Food" (Expense), when Type "Bank account" is chosen
  after "Inside: Food", then "Inside" resets to "Top level" with an inline hint.
- **FEAT-ACCOUNTS-AC6**: Given an account with transactions, then in Edit account the
  Currency and Group fields are disabled with their explanations, and changing Type
  from Bank account to Cash succeeds.
- **FEAT-ACCOUNTS-AC7**: Given siblings "Groceries", "Rent" (account number 1000), "Zoo"
  (account number 200) and "Ärzte", with UI language German, then the tree order is
  "Zoo", "Rent", "Ärzte", "Groceries".
- **FEAT-ACCOUNTS-AC8**: Given Checking with a balance of 3,180.25 EUR today and an upcoming
  transaction of −950.00, then its sidebar row shows €3,180.25.
- **FEAT-ACCOUNTS-AC9**: Given Groceries with 400.00 spent last month and 412.80 this month,
  then its sidebar row shows €412.80 and the group header reads "Categories · This month".
  When the "Category totals" preference is "None", then no category balances are shown.
- **FEAT-ACCOUNTS-AC10**: Given an Investment account holding 5.0000 VWCE and a VWCE→EUR price
  of 200 dated today, then its row shows €1,000.00 with the tooltip "5.0000 VWCE × 200.00
  EUR, <date>". Given the price is 30 days old, then the stale icon is shown. Given no
  price, then "—" and "No price for VWCE" are shown.
- **FEAT-ACCOUNTS-AC11**: Given Checking €3,180.25, Savings US USD 1,000.00 (USD→EUR 0.92) and
  a Credit card −€312.40, then the "Accounts" header shows €3,787.85. Given no USD price,
  then it shows €2,867.85 with the incomplete icon, and the tooltip lists USD 1,000.00.
- **FEAT-ACCOUNTS-AC12**: Given "Coffee" dragged onto the Expense group "Food", then Coffee is
  inside Food, and a toast with Undo appears. Given "Coffee" dragged onto the Asset
  "Checking", then the drop is refused with the reason in a tooltip.
- **FEAT-ACCOUNTS-AC13**: Given only the keyboard, when "Move to…" is used on "Coffee", then
  the picker lists only valid parents, and choosing "Food" moves it.
- **FEAT-ACCOUNTS-AC14**: Given a target that already contains "Groceries", when another
  "Groceries" is moved there, then the move isn't performed and the collision message
  is shown.
- **FEAT-ACCOUNTS-AC15**: Given "Old savings" with a balance of 120.00, when it is hidden,
  then it disappears from the tree and pickers, the hint about its balance is shown, the
  "Accounts" total still includes 120.00, and Undo restores its visibility.
- **FEAT-ACCOUNTS-AC16**: Given an account without transactions or sub-accounts, when `Delete`
  is pressed on its tree row, then it is deleted without a dialog and a toast with Undo
  appears.
- **FEAT-ACCOUNTS-AC17**: Given "Restaurants" with 214 transactions, when "Merge into…" is
  chosen with target "Eating out", then after "Move and delete" all 214 transactions
  belong to Eating out, Restaurants no longer exists, it was a single history entry, and
  one undo restores everything with the original split ids.
- **FEAT-ACCOUNTS-AC18**: Given an account in USD with transactions, when "Delete account…"
  opens, then the transaction target picker offers only USD accounts, excluding the
  account and its descendants.
- **FEAT-ACCOUNTS-AC19**: Given Settings → Book → Starting balances, when Checking's starting
  balance is changed from 1,250.00 to 1,300.00, then the starting-balance transaction holds
  1,300.00, and Undo restores 1,250.00.
- **FEAT-ACCOUNTS-AC20**: Given the Checking register in plain mode, then its
  starting-balance transaction's Category cell reads "Starting balance".
- **FEAT-ACCOUNTS-AC21**: Given a focused tree row, when `F2` is pressed, the name changed and
  Enter pressed, then the account is renamed. `Esc` instead leaves the name unchanged.
- **FEAT-ACCOUNTS-AC22**: Given expert mode, then the dialog shows Class and Kind instead of
  Type, Equity/`other` can be created, and `opening_balance` isn't offered as a kind.

## UX notes

- Copy (plain, English source): "Add account", "Add category", "Type", "Inside", "Top
  level", "Use only to group other accounts", "Starting balance", "As of", "Hide from
  lists", "Move its {count} transactions to:", "Move its {count} sub-accounts to:",
  "Move and delete", "Merge into…", "Categories · This month".
- Empty states: the tree's "No accounts yet." with **Add account** (UX-APP-SHELL UX
  notes). Settings → Starting balances with none: "No starting balances yet. Add one for
  any account that had money in it before you started using KuduCash."
- Large data: the tree is virtualised (UX-APP-SHELL 3.1.8). Sidebar balances are computed
  by the core in one query per tree refresh, not per row.

## Out of scope

- Book creation and starter account templates (FEAT-BOOK-CREATE).
- The price editor (FEAT-PRICES) and managing securities (FEAT-COMMODITIES).
- Manual ordering of accounts.
- Bulk editing several accounts at once.
- Account-level budgets and goals.

## Open questions

None.

## Resolved questions

1. **Category totals in the sidebar.** Show the current month's total for categories, with a
   preference for This month / This year / None (section 3.4)? All-time totals are
   meaningless for categories. (Proposal: yes, default This month.)
   _Proposal accepted_
2. **Starting balance in the dialog.** Create the account and its starting-balance
   transaction as one command (section 4.2), so that a single undo removes both?
   (Proposal: yes.)
   _Proposal accepted_
3. **Same-commodity rule when deleting.** Allow moving transactions only to accounts with
   the same commodity (section 7.2), instead of converting? (Proposal: yes. Converting
   would invent rates. Users who need it can edit the transactions.)
   _Proposal accepted_
4. **Ordering.** Sort siblings by account number, then name, with no manual ordering
   (section 3.1)? (Proposal: yes. Manual ordering can come later if users ask.)
   _Proposal accepted_
5. **Security creation before FEAT-COMMODITIES.** Allow "Add security…" inline in the
   Currency field in expert mode only? (Proposal: yes, with namespace, symbol, name and
   scale per DOM-MONEY rule 1.)
   _Proposal accepted_. _Superseded by FEAT-COMMODITIES 5.2: available in both modes._
6. **Starting balance for security accounts.** An account holding a security (an
   Investment in VWCE) has no Starting balance field, and the core refuses one
   (`account.starting_balance_needs_currency`). An opening position needs a price and a
   value, which belong to FEAT-INVESTMENTS. Leave it out until then? (Proposal: yes.)
   _Proposal accepted_
7. **Icon for Equity accounts.** Section 1.1 gives no icon for Equity, which is visible in
   expert mode and in plain mode's "Other" group. Use Lucide `scale`? (Proposal: yes.)
   _Proposal accepted_
8. **Zero when editing a starting balance.** Section 4.3 says a zero or empty starting
   balance creates no transaction. When editing an existing one in Settings → Starting
   balances, does saving zero remove it, like **Remove**? (Proposal: yes, and it's
   undoable.)
   _Proposal accepted_
9. **A parent limits the type list (section 2.2) versus AC5.** Section 2.2 says choosing
   a parent first limits the Type list to the parent's class. AC5 then chooses "Bank
   account" after "Inside: Food" (Expense), which a limited list wouldn't offer, and
   expects Inside to reset. Both can't hold. The implementation offers every type after a
   parent is chosen and resets Inside, with the hint, when the class changes. Should
   section 2.2 say instead that the parent limits only the default type? (Proposal: yes.)
   _Proposal accepted_
