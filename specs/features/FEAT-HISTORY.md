---
id: FEAT-HISTORY
title: "History views: book-wide list and per-entity changes"
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-HISTORY,
    DOM-ACCOUNT,
    DOM-TRANSACTION,
    DOM-PRICE,
    DOM-BOOK,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
    NFR-PERFORMANCE,
    FEAT-REGISTER,
    FEAT-ACCOUNTS,
    FEAT-RECONCILE,
  ]
---

## Summary

The history views show what changed in a book, when, and how. They use the change
history that DOM-HISTORY records. The **book-wide history** lists every change, newest
first. Changes can be filtered by period, by type and by account. The **history of a
transaction, account or price** shows every change to that one item, field by field.
The views are for **looking only**. Undo and redo stay where they are (`Mod+Z`, the
toasts and the palette), and the history view offers no other way to revert changes. One
action changes data: **Shorten history…**, the user-facing form of DOM-HISTORY
compaction, which permanently removes old entries.

## Context & motivation

GnuCash writes `.log` files that hardly anyone can read, and its undo is lost when the
book is closed. KuduCash already records a structured history for every change
(DOM-HISTORY). These views make it visible, so users can answer questions like these:

- "Why is my balance different from last week?"
- "When did I void this payment, and what was it before?"
- "What changed since I last reconciled?" (FEAT-RECONCILE 3.2)

Two accepted specs wait for this one. The register's _Show history_ is hidden until
FEAT-HISTORY is implemented (FEAT-REGISTER resolved question 8). Reconcile's **Show
changes** needs a list of changes to reconciled transactions (FEAT-RECONCILE AC10).

## User stories

- As a user, I want to see the most recent changes to my book, so that I can tell what
  happened since I last looked.
- As a user, I want to see how a transaction looked before each edit, so that I can fix
  a mistake by hand.
- As a user, I want to see the changes that affect one account, so that I can explain a
  changed balance.
- As a user who reconciles, I want to see which reconciled transactions changed since my
  last reconciliation, so that I can find why the starting point moved.
- As a privacy-conscious user, I want to remove old history permanently, knowing exactly
  what I give up.
- As an expert, I want to see the raw details of every change: command, origin, sequence
  number and debit/credit values.

## Behaviour

### 1. Where history is reached

1. **Book-wide history:** **Show book history** in the book menu (UX-APP-SHELL 3.2),
   and the palette command `history.open`, with the same label in both (UX-APP-SHELL-AC12). UX-APP-SHELL resolved question 5 keeps History out of
   the sidebar's main areas.
2. **A transaction's history:** _Show history_ in the register row's action menu and
   context menu, and the command `transaction.history` (FEAT-REGISTER 1.2 and its UX
   notes).
   Once FEAT-HISTORY is implemented, these are no longer hidden (FEAT-REGISTER resolved
   question 8).
3. **An account's history:** _Show history_ in the register's overflow menu
   (FEAT-REGISTER 1.2), the account tree row's context menu (added after Edit account…,
   amending FEAT-ACCOUNTS' UX notes), and the command `account.history`.
4. **A price's history:** the route in 2.1 is defined here. FEAT-PRICES adds the entry
   point in the price editor.
5. **Reconcile:** **Show changes** in the statement dialog (FEAT-RECONCILE 3.2) opens
   the book-wide history with the reconcile filter (section 6).

### 2. Routes

1. Routes (UX-APP-SHELL 4.1), all under the new prefix `/history`:
   - `/history`: the book-wide history. Filters are query parameters, so Back and
     reload restore them: `from`, `to` (calendar dates), `type`, `account` (an account
     id) and `reconciled_since` (section 6).
   - `/history/entries/<seq>`: one history entry and its changes (section 4).
   - `/history/transactions/<transaction_id>`, `/history/accounts/<account_id>`,
     `/history/prices/<price_id>`: the history of one item (section 5).
2. Routes hold only ids, sequence numbers, dates and type names, never descriptions or
   amounts (UX-APP-SHELL 4.1).
3. An entity id that never existed, or a `seq` that was never recorded or has been
   removed by shortening, shows the shell's "not found" message (UX-APP-SHELL 4.5). A
   deleted entity still has a history (5.6).

### 3. The book-wide history view

1. **View header:** the title "History". There is no primary action. The overflow menu
   holds **Shorten history…** (section 7).
2. **Filter bar** below the header:
   - **Period**: All (default), Today, Last 7 days, Last 30 days, or Custom (from and
     to dates). The period applies to `recorded_at` in the user's time zone
     (NFR-I18N 5.3), not to post dates.
   - **Type**: All (default), Transactions, Accounts and categories (expert: Accounts),
     Prices, or Book. Book covers book settings, the book's name, protection, migration,
     checks and shortening. An entry matches a type if any of its changes is about an
     entity of that type. Audit entries count as Book.
   - **Account**: an `KCombobox` with accounts and categories. It keeps entries that
     changed the account itself, or a transaction that had a split in the account before
     or after the change. Sub-accounts aren't included.
   - **Clear filters** appears while any filter is set.
     The filters combine with AND. The URL keeps a preset's dates, not its name, so a
     shared or reloaded link shows the same changes on a later day.
3. **The list** is an `KTable`, newest first, with day headings ("Today", "Yesterday",
   then the date per NFR-I18N) in the user's time zone. Each row shows:
   - the **time** of `recorded_at`. Within the last hour it is relative ("5 minutes
     ago"), otherwise the time of day. The full date and time are in a tooltip and in
     screen-reader text (NFR-I18N 5.3);
   - the **summary** (DOM-HISTORY rule 2). Undo and redo entries read "Undid: …" and
     "Redid: …" (the existing `history.undo` and `history.redo` copy);
   - a neutral `KBadge` **"Undone"** on a `Command` entry that is currently undone and
     not redone (DOM-HISTORY rule 6), so the list shows what Redo would bring back;
   - **"Can't be undone"** in `text-muted` on `Audit` entries (DOM-HISTORY rule 13);
   - the **origin** when it is an import ("Imported from {importer}"). In expert mode,
     the origin is always shown, and so are the `seq` (as "#1234") and the command name.
4. **Opening an entry:** `Enter` or a click on a row opens `/history/entries/<seq>`.
   Back returns to the list with its filters, scroll position and selection restored
   (UX-APP-SHELL 4.2).
5. **Paging:** the list loads pages on demand as the user scrolls (NFR-PERFORMANCE 3.1).
   The first page is visible within 1 s with the reference book.
6. **Freshness:** the list includes changes made in this window or tab, and changes from
   other tabs (DOM-HISTORY rule 12), whenever the view is opened or regains focus. An
   open list doesn't move under the user's pointer. When newer entries exist, a line
   at the top reads "{count} newer changes. Show them.", and activating it loads them.
7. **End of the list:** if the history was shortened, the last row reads "Changes before
   {date} were removed on {removal date}." Otherwise the last row is the book's creation
   (`create_book`).
8. **Empty state** (only possible with filters): "No changes match these filters." with
   **Clear filters** (UX-PRINCIPLES-AC11).
9. **Loading and errors:** `KSkeleton` rows while the first page loads. A failed query
   shows an `KInlineMessage` with **Try again** (UX-PRINCIPLES P8).

### 4. An entry's changes

1. **View header:** the entry's summary as the title. Below it, in `text-muted`, the
   full date and time, plus in expert mode the kind, `seq`, command and origin. For
   `Undo` and `Redo` entries, a link "Show the original change" opens the entry named by
   `target`, if it still exists.
2. **Content:** one block per changed entity (DOM-HISTORY rule 2, `changes`), in the
   order recorded. Each block shows the entity's name, a link to its own history
   (section 5), and its field changes as described in section 5.3.
3. Derived changes are listed under the change that caused them. A transaction price
   created by a currency transfer appears under that transaction (DOM-HISTORY rule 3)
   with the heading "Exchange rate saved from this transaction".
4. **Many changes:** an entry can touch thousands of entities (an import, a merge, or
   undoing either of them). The blocks load in pages of at most 100. The header shows
   the count ("2,000 transactions added"). Field details of a block are collapsed when
   the entry has more than 20 changes, and shown when the block is expanded.
5. **Audit entries** have no before/after data. Their content reads "This is a change
   to the book file itself. It isn't kept in a form that can be undone.", followed by
   the summary's details, such as the versions of a migration.

### 5. The history of one item

1. **View header:** "History of '{description}'" for a transaction, "History of
   '{name}'" for an account or category, and "History of the {commodity} price on
   {date}" for a price. The name comes from the item's current state, or from its last
   recorded state if it was deleted. Below the title:
   - a link to the item: **Go to transaction** (its register, with the transaction
     selected; FEAT-REGISTER 1.1), **Go to account**, or **Go to price** (the
     price list of its commodity, FEAT-PRICES 4);
   - or, if the item no longer exists, the text "This transaction was deleted on
     {date}." (or "account", "price").
     For an account, a further link **Show changes to its transactions** opens the
     book-wide history filtered by that account (3.2).
2. **The list:** every entry that touched the item (DOM-HISTORY rule 14,
   `history_for`), newest first, with the row content of 3.3. Each entry shows that
   item's field changes inline. Selecting an entry's summary opens the whole entry
   (section 4).
3. **Field changes** compare the item's before and after state:
   - **Created** (no before state): "Created" followed by the fields of the after state
     that have a value.
   - **Deleted** (no after state): "Deleted" followed by the fields of the before state.
   - **Changed:** only the fields that differ, as rows of _field, before, after_. The
     before value is struck through, with screen-reader text "was {before}, now
     {after}". Colour is never the only marker (UX-PRINCIPLES P10).
     Fields, with their plain labels from the glossary and the dialogs that edit them:
   - **Transaction:** Date, Description, Number, Note, Currency (expert mode, or when
     it changed), Voided (with the reason), and the lines. Lines are matched by split
     id. A line shows the account or category (by its current path), its amount, its
     memo and its status (Cleared, Reconciled). An added line shows as "Added line", a
     removed one as "Removed line". In plain mode the amount follows the sign rules of
     that account's register (FEAT-REGISTER section 4). Expert mode shows the value and
     the amount with debit and credit signs, plus `reconciled_on` and `entered_at`.
   - **Account:** the fields of the Add/Edit account dialog (FEAT-ACCOUNTS), plus
     Parent (as a path), Hidden, Group (expert: Placeholder), and the statement
     information (FEAT-RECONCILE 2.1: last and pending statement). A starting balance is
     a transaction and appears in that transaction's history.
   - **Price:** Date, Price (with both commodities), and in expert mode its source and
     type (DOM-PRICE).
   - **Book:** the book's name; the book settings' default currency, fiscal year start,
     price policy and the two staleness limits.
   - **Commodity:** its name, symbol, ISIN, exchange (`OTHER` shows as "—") and smallest
     unit.
4. **References to other items** (a split's account, an account's parent, a price's
   commodity) are shown by their current name. If that item no longer exists, by its
   name in the most recent recorded state, followed by "(deleted)".
5. **Amounts** use `KAmount` in the commodity of the state they come from. The UI does
   no arithmetic on them (CLAUDE.md §5.4), and differences aren't computed.
6. **Deleted items** keep a history that can still be opened, from the entry that
   deleted them, until shortening removes those entries. If no entry touches the item
   anymore, the route shows "not found".
7. **Shortened history:** if the item's oldest remaining entry isn't its creation, the
   list ends with "Older changes were removed on {removal date}."

### 6. Changes since the last reconciliation

1. FEAT-RECONCILE 3.2's **Show changes** opens `/history?account=<id>&reconciled_since=<seq>`.
   Here `<seq>` is the most recent history entry that changed this account's
   `last_statement`, meaning the entry that finished the last reconciliation, or an
   undo or redo of one. This replaces "since that date" in FEAT-RECONCILE 3.2 with an
   exact point. A date would miss changes made on the day of the reconciliation, or
   include changes made before it on that same day.
2. The filter keeps entries recorded after that point in which a transaction had a split
   in this account whose reconcile state was `Reconciled` **before or after** the
   change. That covers edits, deletions, voids, unreconciling, and restoring by undo.
3. The filter bar shows it as a removable chip: "Reconciled transactions in {account}
   changed since your last reconciliation on {statement date}". The other filters still
   apply. When the account has never been reconciled, it reads "Reconciled transactions
   in {account} changed since an earlier reconciliation", and in expert mode "…
   changed since entry #{seq}".
4. If the entry that finished the last reconciliation was removed by shortening, the
   filter starts at the oldest remaining entry, and the chip adds "(older changes were
   removed)".

### 7. Shorten history (compaction)

1. **Shorten history…** in the history view's overflow menu, and the palette command
   `history.compact`. It isn't available while the connection is lost
   (UX-APP-SHELL 11.2).
2. **Step 1, choose:** an `KDialog` "Shorten history" with one field, "Remove changes
   recorded before" (`KDateInput`). It defaults to the first day of the month one year
   ago (on 9 Dec 2026: 1 Dec 2025), and must not be later than today. Beneath it, the
   count from the core: "1,240 changes will be removed." or "There are no changes
   before this date." (in which case Continue is disabled). **Continue** closes this
   dialog and opens step 2. Dialogs are never stacked (UX-APP-SHELL 3.7).
3. **Step 2, confirm:** an `KConfirmDialog` (UX-PRINCIPLES P5), titled "Remove history
   before {date}?". Its sentence: "You can't undo changes from before {date} anymore, and
   deleted data from that time will be gone from this book for good. A backup with the
   full history is saved first." The confirm button is **Remove history** (danger).
   Cancel has the initial focus.
4. **Running:** this is a long operation (NFR-PERFORMANCE 2.2) and can't be cancelled
   once started, because the database is rewritten (DOM-HISTORY rule 15). An `KPending`
   indicator is shown in the history view. Navigation isn't blocked. Other changes wait
   until it has finished.
5. **Result:** a toast "Removed 1,240 changes from the history. A backup was saved
   first." with no Undo. The list then ends with the line from 3.7, and the new `Audit`
   entry ("Shortened the history before {date}") is at the top.
6. **Failure:** if the backup can't be written, nothing is removed, and the history view
   shows an `KInlineMessage`: "The history wasn't shortened, because the backup
   couldn't be saved. Check that there's enough free space, then try again."
7. After shortening, undo stops at the shortening point (DOM-HISTORY rule 15). The Undo
   command is then unavailable once that point is reached (UX-APP-SHELL 5.4).

### 8. Core and API additions

Like everything else, these views get their data from the core (CLAUDE.md §5.4). Beyond
DOM-HISTORY rule 14, they need the following queries. Each is added to `kuducash-api` and
exposed through both transports.

1. **Book-wide page, lightweight:** each entry without its before and after states, but
   with the number of changes and whether it is currently undone (3.3). This keeps a
   page of 100 entries small, even when one of them is an import of 10,000 transactions.
2. **Filters** on the book-wide page, beyond date range, origin and command: entity type
   (3.2), account (3.2), and reconciled-since (section 6).
3. **One entry's changes**, paginated (4.4).
4. **The count of entries before a date**, for the shorten dialog (7.2).
5. **The point of the last reconciliation** of an account: the `seq` of 6.1.

Rules 1–3 are part of DOM-HISTORY rule 14 (amended with this spec). The account filter
needs an index of the accounts each entry touched. Before the MVP release it is added
to the schema directly, without a migration or a new book format version.

### 9. Modes

1. **Plain mode** uses plain labels (UX-PRINCIPLES P2): "line" instead of "split",
   "Group" instead of "placeholder", "Money in" and "Money out" for amounts. It doesn't
   show `seq`, command names, non-import origins, ids or `entered_at`.
2. **Expert mode** adds the details listed in 3.3, 4.1 and 5.3.

## Acceptance criteria

- **FEAT-HISTORY-AC1**: Given a book where "REWE Markt" (−42.50 EUR, Checking → Groceries)
  was added, then changed to −45.00 EUR, when the book-wide history is opened, then the
  first two rows are "Changed transaction 'REWE Markt'" and "Added transaction 'REWE
  Markt'", newest first, under the heading "Today", and the last row is the book's
  creation.
- **FEAT-HISTORY-AC2**: Given the transaction of AC1, when _Show history_ is chosen on
  its register row, then `/history/transactions/<id>` opens, showing two entries. The
  newer one shows only the changed amount, as "42.50" struck through and "45.00" in the
  Groceries and Checking lines, with screen-reader text "was …, now …". The older one is
  "Created", with Date, Description and both lines.
- **FEAT-HISTORY-AC3**: Given the transaction of AC1 voided with the reason "Duplicate",
  then deleted, when its history is opened from the deletion entry, then the header says
  "This transaction was deleted on {date}.", there is no Go to transaction link, and the
  list shows four entries: Deleted, Voided (Voided: no → yes, reason "Duplicate"),
  Changed, Created.
- **FEAT-HISTORY-AC4**: Given a deletion that was undone, then the book-wide list shows
  "Undid: Deleted transaction 'REWE Markt'" above the deletion entry, and the deletion
  entry shows the badge "Undone". When the deletion is redone, then the badge is gone,
  and "Redid: Deleted transaction 'REWE Markt'" is the newest row.
- **FEAT-HISTORY-AC5**: Given entries on several days, of all types, when Period "Last 7
  days" and Type "Accounts and categories" are set, then only account and category
  changes from the last 7 days are listed, the URL holds both filters, and after a
  reload the same filters and rows are shown.
- **FEAT-HISTORY-AC6**: Given changes to Checking, to a transaction between Savings and
  Groceries, and to a transaction between Checking and Groceries, when the Account
  filter is set to Checking, then the Checking change and the Checking–Groceries
  transaction are listed, and the Savings–Groceries transaction isn't. Given a
  transaction that was moved from Checking to Savings, then it is listed for both
  accounts.
- **FEAT-HISTORY-AC7**: Given filters that match nothing, then the view shows "No
  changes match these filters." and Clear filters, and Clear filters restores the full
  list.
- **FEAT-HISTORY-AC8**: Given an account renamed from "Food" to "Groceries" and moved
  under "Household", when its history is opened from the register's overflow menu, then
  it shows Name "Food" → "Groceries" and Parent "(top level)" → "Household" in separate
  entries, plus the link Show changes to its transactions, which opens `/history` with
  the Account filter set to it.
- **FEAT-HISTORY-AC9**: Given a transaction whose category "Coffee" was later deleted
  by merging it into "Eating out", when the transaction's history is opened, then the
  line in its creation entry shows "Coffee (deleted)", and the merge entry shows the
  line's account changing from "Coffee (deleted)" to "Eating out".
- **FEAT-HISTORY-AC10**: Given a currency transfer of 1,000.00 USD for 920.00 EUR that
  saved an exchange rate, when its creation entry is opened, then the entry shows the
  transaction and, under the heading "Exchange rate saved from this transaction", the
  price 1 USD = 0.92 EUR.
- **FEAT-HISTORY-AC11**: Given an import entry that added 2,000 transactions, when it is
  opened, then the header shows "2,000 transactions added", the first page shows at most
  100 collapsed blocks, more load on scrolling, and no API response of the view contains
  more than 100 changes.
- **FEAT-HISTORY-AC12**: Given a passphrase change, then its row shows "Can't be undone",
  and its entry reads "This is a change to the book file itself…" with no field
  changes.
- **FEAT-HISTORY-AC13** (FEAT-RECONCILE AC10): Given Checking reconciled up to a
  statement ending at €2,840.10, then a reconciled transaction of 50.00 deleted, an
  unreconciled transaction edited, and a reconciled transaction in Savings edited, when
  Show changes is chosen in the statement dialog, then the history lists only the
  deletion, under the chip "Reconciled transactions in Checking changed since your last
  reconciliation on {date}". Given a reconciled transaction that was changed earlier on
  the same day as the reconciliation, but before it, then it isn't listed.
- **FEAT-HISTORY-AC14**: Given a book with changes recorded before and after 1 Dec 2025,
  1,240 of them before, when Shorten history… is chosen with that date, then step 1
  shows "1,240 changes will be removed.", Continue opens the confirmation (cancel
  focused), and Remove history writes a `compaction` backup, removes those entries, and
  shows the toast without Undo. Afterwards the list ends with "Changes before 1 Dec 2025
  were removed on 9 Dec 2026.", and its newest row is "Shortened the history before
  1 Dec 2025".
- **FEAT-HISTORY-AC15**: Given a date before the oldest entry, then step 1 says "There are
  no changes before this date." and Continue is disabled. Given a backup that fails,
  then no entries are removed and the failure message of 7.6 is shown.
- **FEAT-HISTORY-AC16**: Given a deleted transaction whose entries were all removed by
  shortening, when `/history/transactions/<id>` is opened, then the "not found" message
  is shown. Given an existing account whose creation was removed, then its history ends
  with "Older changes were removed on {date}."
- **FEAT-HISTORY-AC17**: Given the book-wide history open in web mode tab 1, when tab 2
  adds a transaction and tab 1 regains focus, then tab 1 shows "1 newer change. Show
  them." without moving the rows, and activating it shows the new entry at the top.
- **FEAT-HISTORY-AC18**: Given plain mode, then no history view shows `seq`, command
  names, ids, `entered_at` or a forbidden term (UX-PRINCIPLES-AC5). Given expert mode,
  then rows show "#{seq}", the command and the origin, and transaction lines show debit
  and credit values.
- **FEAT-HISTORY-AC19**: Given the NFR-PERFORMANCE reference book (history of 100,000
  transactions), then the first page of the book-wide history, the same page with the
  Account filter on its busiest account, and a transaction's history each appear within
  1 s, and every history query returns at most one page (≤ 500 items). The times are
  measured and printed by `just perf`; only the page sizes are asserted, because
  NFR-PERFORMANCE section 4 limits timed assertions to its hot paths.
- **FEAT-HISTORY-AC20**: Given any history view, then it can be used with the keyboard
  alone: arrow keys move through rows, Enter opens an entry, Back returns with the
  selection restored, the filter bar and links are reachable with Tab, and the palette
  lists `history.open`, `account.history`, `transaction.history` and `history.compact`
  where they apply (UX-PRINCIPLES-AC1, AC2).
- **FEAT-HISTORY-AC21**: Given an unknown `seq`, transaction id, account id or price id
  in a `/history` route, then the "not found" message with a link to Overview is shown,
  and no history route ever contains a description or amount.

## UX notes

### Commands

| Id                     | Label (plain)                                          | Shortcut     | Context                                  |
| ---------------------- | ------------------------------------------------------ | ------------ | ---------------------------------------- |
| `history.open`         | Show book history                                      | `G` then `H` | Global                                   |
| `history.clearFilters` | Clear filters                                          | —            | Book-wide history, filter active         |
| `history.compact`      | Shorten history…                                       | —            | Book-wide history; global in the palette |
| `account.history`      | Show account history (category: Show category history) | —            | Register of an account; tree row         |
| `transaction.history`  | Show history                                           | —            | Row selected (FEAT-REGISTER)             |

`G` then `H` follows the existing `G` sequences (UX-APP-SHELL 7.2). It isn't
browser-reserved, because only `Mod+H` is (UX-APP-SHELL 7.4).

### Copy (plain mode, English source)

"History", "History of '{description}'", "Show changes to its transactions", "Go to
transaction", "This transaction was deleted on {date}.", "Undone", "Can't be undone",
"Imported from {importer}", "Created", "Deleted", "Added line", "Removed line", "was
{before}, now {after}", "Exchange rate saved from this transaction", "{count} newer
changes. Show them.", "No changes match these filters.", "Changes before {date} were
removed on {removal date}.", "Older changes were removed on {removal date}.", "Shorten
history…", "Remove changes recorded before", "{count} changes will be removed.", "There
are no changes before this date.", "Remove history before {date}?", "Remove history",
"Removed {count} changes from the history. A backup was saved first."

### Illustrative layout (book-wide, comfortable, plain)

```
History                                                                    ⋯
Period: All ▾   Type: All ▾   Account: Any ▾
──────────────────────────────────────────────────────────────────────────────
 Today
 5 minutes ago   Changed transaction 'REWE Markt'
 10:12           Undid: Deleted transaction 'IKEA'
 10:11           Deleted transaction 'IKEA'                      [Undone]
 Yesterday
 18:40           Marked 12 transactions as cleared
 18:02           Imported 214 transactions          Imported from bank file
 08 Dec 2026
 21:15           Passphrase changed                        Can't be undone
 …
 Changes before 1 Dec 2025 were removed on 9 Dec 2026.
```

### Illustrative layout (a transaction's history)

```
History of 'REWE Markt'
Go to transaction
──────────────────────────────────────────────────────────────────────────────
 Today, 5 minutes ago   Changed transaction 'REWE Markt'
     Checking     Money out   42.50  →  45.00
     Groceries    Spent       42.50  →  45.00
 Today, 09:30           Added transaction 'REWE Markt'
     Created   Date 28.11.2026 · Description REWE Markt
               Checking −42.50 · Groceries 42.50
```

## Out of scope

- Reverting an older change from the history (restoring a deleted transaction, or going
  back to an earlier version). DOM-HISTORY allows undoing only the most recent change.
  Users copy old values by hand.
- Text search in summaries or field values (FEAT-SEARCH covers transactions as they are
  now).
- Exporting the history or audit trail (DOM-HISTORY out of scope; FEAT-EXPORT).
- History of commodities and securities as views of their own. Their changes appear in
  the book-wide list with type Book.
- Automatic or scheduled shortening (DOM-HISTORY resolved question 2).
- A sidebar entry for History (UX-APP-SHELL resolved question 5).

## Open questions

None.

## Resolved questions

1. **Act on history, or only look?** Should the history offer actions such as restoring
   a deleted transaction as a new change? (Proposal: allow restoring deleted
   transactions.)
   _Rejected: the use case doesn't justify the implementation effort. The history views
   are for looking only, plus Go to links and Shorten history._
2. **Views, not a detail panel.** Should an item's history be a view with its own route
   (section 5), rather than a detail panel beside the register? UX-APP-SHELL 3.7 allows
   detail panels, but the design system has no such component yet. (Proposal: a view.
   Back returns to the register, links can be shared within the book, and no new
   component or `UX-` spec is needed. A panel can come later.)
   _Proposal accepted_
3. **Amending DOM-HISTORY rule 14.** The Account, Type and reconciled-since filters, the
   lightweight list and the paginated changes (section 8) go beyond rule 14's queries.
   (Proposal: amend rule 14 to add filtering by entity type and by account, and loading
   an entry's changes in pages. Reconciled-since stays a FEAT-HISTORY query built on
   them.) The account filter needs an index of the accounts each entry touched, to meet
   AC19.
   _Proposal accepted. The index is added to the schema directly: before the MVP release,
   schema changes need no migration and no new book format version._
4. **Reconcile's "since that date".** FEAT-RECONCILE 3.2 says "changed since that date".
   Section 6 uses the history entry that finished the last reconciliation instead. Can
   FEAT-RECONCILE 3.2 be clarified this way? (Proposal: yes, as a wording change with
   no new criterion. AC13 covers it.)
   _Proposal accepted_
5. **"Undone" badge.** Should undone entries be marked in the list (3.3)? This needs the
   core to report the undo state per entry. (Proposal: yes. Without it, an undone change
   and its "Undid:" row look like two unrelated changes.)
   _Proposal accepted_
6. **Where Shorten history… lives.** It is in the history view's overflow menu and the
   palette (7.1). Should it also be in Settings → Book? (Proposal: no. It belongs with
   the history it removes, and appearing in one place is enough.)
   _Proposal accepted_
7. **Default shortening date.** The first day of the month one year ago (7.2)?
   (Proposal: yes. It keeps a year of undo, and a date has to be chosen anyway.)
   _Proposal accepted_
8. **Tree context menu.** Section 1.3 adds _Show history_ to the account tree row's
   context menu, which FEAT-ACCOUNTS lists in a fixed order. (Proposal: add it after
   Edit account…, as a one-line amendment to FEAT-ACCOUNTS' UX notes.)
   _Proposal accepted_
9. **Shortcut.** Is `G` then `H` for the book-wide history wanted? It's the only new
   shortcut. (Proposal: yes, consistent with `G O`, `G R`, `G I`.)
   _Proposal accepted_
10. **Fields of book settings, book meta and commodities.** Section 4 lists the fields
    shown for transactions, accounts and prices only. (Proposal: as built in M7c: the
    book's name; the book settings' default currency, fiscal year start, price policy and
    the two staleness limits; a commodity's symbol and smallest unit.)
    _Proposal accepted_. _FEAT-COMMODITIES added a commodity's name, ISIN and exchange._
11. **Reconcile chip without a reconciliation.** When the account has never been
    reconciled and no shortened history hides one, section 6 doesn't say what the chip
    reads. (Proposal: as built, "Reconciled transactions in {account} changed since an
    earlier reconciliation", and in expert mode "… changed since entry #{seq}".)
    _Proposal accepted_
12. **Period after a reload on another day.** The URL keeps the dates of a preset, so
    "Last 7 days" opened from a link on a later day shows the same dates as Custom.
    (Proposal: keep this: a shared or reloaded link shows the same changes. A preset
    could be stored by name instead if users expect it to move with the day.)
    _Proposal accepted_
13. **AC19 is measured, not asserted.** NFR-PERFORMANCE section 4 limits the timed tests
    to its hot paths, so `just perf` prints AC19's timings on the reference book and
    asserts only page sizes. (Proposal: keep it so, or add the history list as a hot path
    to NFR-PERFORMANCE.)
    _Proposal accepted: keep it so (AC19 amended to say so)._
14. **The book menu's label.** Section 1.1 names the book menu item "History", but the
    UX notes' command table labels `history.open` "Show book history", and
    UX-APP-SHELL-AC12 requires a command to have the same label in every menu. (Proposal:
    as built, the book menu reads "Show book history"; or label the command "History"
    everywhere.)
    _Proposal accepted: the book menu reads "Show book history" (section 1.1 amended)._
15. **Labels of notes and memos.** The glossary now calls the transaction's notes "Note"
    and a split's memo "Memo" (FEAT-REGISTER resolved question 22). (Proposal: the
    transaction's fields list "Note", and a line shows its "memo".)
    _Proposal accepted (section 5 amended)._
