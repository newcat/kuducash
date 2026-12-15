---
id: FEAT-BOOK-CREATE
title: Create and open a book — setup flow, starter templates, opening, migration screen
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-BOOK,
    DOM-ACCOUNT,
    DOM-HISTORY,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
    FEAT-ACCOUNTS,
    FEAT-BOOK-ENCRYPTION,
    FEAT-UNLOCK,
    NFR-SECURITY,
  ]
---

## Summary

The first thing a new user does: create a book. A short setup flow asks for a name and a
main currency, sets up protection (encryption, on by default, ADR 0010), adds the
user's real accounts with their current balances, and offers starter categories. Within
a couple of minutes the user is in a working book. This spec also covers opening
existing books on desktop (file dialog, recent books, file association, drag and drop)
and the **migration screen** shown when a book needs upgrading (UX-APP-SHELL 1).

## Context & motivation

GnuCash's "New Account Hierarchy Setup" assistant asks for a currency, then shows a long
list of US-centric account templates with accounting terms, and opening balances must
be typed into a tree table. Saving the book is a separate step with a choice of storage
backends. Many users abandon it there.

KuduCash asks only what's needed, in plain words, with good defaults (UX-PRINCIPLES P7).
The book exists and is saved from the first moment (DOM-BOOK rule 16). There's no tour
(UX-PRINCIPLES, resolved): helpful empty states take over after setup.

## User stories

- As a new user, I want to create a book in a minute or two, with my bank accounts and
  their current balances already in it.
- As a new user, I want sensible categories to start with, which I can adjust later.
- As a user, I want my book protected with a passphrase without having to understand
  encryption.
- As a user, I want to open my books quickly: from a recent list, by double-clicking the
  file, or by dragging it onto KuduCash.
- As a user upgrading KuduCash, I want a clear explanation before a book is upgraded, and a
  backup in case something goes wrong.

## Behaviour

### 1. Entry points

1. **Create a book** on the start screen (UX-APP-SHELL 2), in the desktop book menu, and in
   the palette (`book.create`). On desktop, from an open book, the new book opens in a
   new window (UX-APP-SHELL 1.2).
2. **Web mode:** "Create a book" creates the book in the server's books folder. Protection
   is mandatory there (ADR 0010).

### 2. The setup flow

1. A full-window flow in the main area (not a dialog), with four short **steps** and a
   step indicator ("Step 2 of 4: Protection"). It's one of the flows with real
   dependencies that UX-PRINCIPLES P7 allows to be multi-step. **Back** and **Continue**
   buttons, `Enter` continues, and steps 3 and 4 can be skipped. `Esc` or **Cancel**
   leaves the flow without creating anything, as long as step 2 hasn't finished.
2. **The book is created at the end of step 2.** Steps 3 and 4 then work on the real,
   saved book. Leaving the flow after step 2 leaves a valid book with whatever was set up
   so far, and the flow isn't shown again for that book.

#### Step 1: Your book

| Field                       | Rules                                                                                                                                                                                                                                                                                                    |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Name**                    | 1–200 characters (DOM-BOOK rule 1). Default: "My finances" (from the catalog, in the UI language)                                                                                                                                                                                                        |
| **Main currency**           | `KCombobox` of ISO 4217 currencies, showing code and name in the UI language. Default: the currency of the Formats region (NFR-I18N 1.1; e.g. `de-DE` → EUR, `en-US` → USD, `en-GB` → GBP), falling back to EUR. Hint: "Used for totals and reports. You can add accounts in other currencies any time." |
| **Location** (desktop only) | The folder where the book file is saved, shown as a path with a **Change…** button (native folder dialog via the `Platform` interface). Default: the user's Documents folder. Below it, a preview of the file name: "Saved as My finances.kuducash"                                                      |

1. **File name:** derived from the name. Characters not allowed in file names on any
   supported OS (`<>:"/\|?*` and control characters) are replaced by `-`, leading and
   trailing dots and spaces are removed, and the result is truncated to 100 characters.
   If the file exists, " (2)", " (3)", … is appended. KuduCash never overwrites a file
   (DOM-BOOK rule 9).
2. **Web mode:** no location field. The file goes into the server's books folder, with the
   same naming rules.
3. Errors appear inline, for example "KuduCash can't save in this folder. Choose another
   one." when the folder isn't writable.

#### Step 2: Protection

1. **Protect this book with a passphrase** is selected by default (ADR 0010), as one option
   of an `KRadioGroup`:
   - **Protect with a passphrase (recommended):** "Your book is encrypted on disk. Only
     someone with the passphrase can open it."
   - **Don't protect this book** (desktop only): "Anyone with access to the file can read
     it. You can add a passphrase later in Book settings."
2. Choosing protection shows the **passphrase fields** from FEAT-BOOK-ENCRYPTION
   (passphrase, confirmation, strength feedback and the rules of NFR-SECURITY), and on
   desktop the checkbox **Remember on this device** (off by default, ADR 0010).
3. **Create book** (the primary button of this step) creates the book (DOM-BOOK
   `CreateBook`), with an `KPending` indicator while the key is derived. Creation
   failures (e.g. the folder disappeared) are shown inline, and the user stays on the
   step.
4. **Recovery key:** after creating a protected book, the recovery-key step of
   FEAT-BOOK-ENCRYPTION is shown before step 3 (showing the key, offering to save or
   print it, confirming it was saved, or skipping with a clear warning).

#### Step 3: Your accounts

1. Title: "Which accounts do you have?" Hint: "Add the accounts you want to track, with
   what's in them today. You can add more later."
2. An editable list of rows. Each row has **Type** (the Accounts-group types from
   FEAT-ACCOUNTS 1.1), **Name**, **Currency** (default: the main currency), and **Balance
   today** (an `KAmountInput` with the direction labels of FEAT-REGISTER 4.1).
3. It starts with two suggested rows, "Checking" (Bank account) and "Cash" (Cash), with
   empty balances. Users can rename or remove them, and add rows with **Add another
   account** (`Enter` in the last row's balance also adds a row).
4. **Continue** creates all rows with a name, each with its starting balance as of today
   (FEAT-ACCOUNTS 4), as **one command** ("Set up accounts", one history entry). Rows
   without a name are ignored. A row with a name and no balance creates the account
   without a starting balance. Validation (duplicate names, too many decimals) is
   inline per row.
5. **Skip** continues without creating accounts.

#### Step 4: Categories

1. Title: "Start with some categories?" with three options in an `KRadioGroup`:
   - **Everyday (recommended):** the template in section 3.
   - **Minimal:** the short template in section 3.
   - **None:** "I'll create my own."
2. Beside the options, a **preview tree** of the selected template, with a checkbox per
   category (all checked). Unchecking a parent unchecks its children. Users can uncheck
   categories they don't want. Editing names happens later in the tree.
3. **Finish** creates the checked categories as **one command** ("Set up categories", one
   history entry) and opens the book on **Overview**. **Skip** (equivalent to None)
   opens the book without categories.

#### After setup

1. The book opens in the open-book state (UX-APP-SHELL 1) on Overview. Overview's empty
   state takes over: "Add your first transaction, or import a bank statement."
   (Overview's content belongs to its own spec.)
2. A successful setup shows no celebration (UX-PRINCIPLES P3), only a toast: "Your book is
   ready."

### 3. Starter templates

1. Templates are data in the core (one file per template), identified by stable keys.
   Category **names come from the message catalog** in the UI language at creation time
   (NFR-I18N 7). After creation, they are ordinary account names (user data).
2. Parent categories are **ordinary categories** (not groups), so a transaction can be
   assigned to "Food" directly or to "Groceries".
3. **Everyday** (English source names; German in the catalog):
   - **Income:** Salary · Interest and dividends · Gifts received · Refunds and
     reimbursements · Other income
   - **Spending:**
     - Housing › Rent or mortgage, Utilities, Household supplies
     - Food › Groceries, Eating out
     - Transport › Public transport, Car and fuel
     - Health
     - Insurance
     - Phone and internet
     - Shopping › Clothing, Electronics
     - Leisure › Hobbies, Holidays, Subscriptions
     - Gifts and donations
     - Education
     - Fees and charges
     - Taxes
     - Other spending
4. **Minimal:**
   - **Income:** Salary · Other income
   - **Spending:** Housing · Groceries · Transport · Other spending
5. All template categories use the book's main currency.

### 4. Opening existing books (desktop)

1. **Open a book…** (`Mod+O`, desktop only, UX-APP-SHELL 7.2) opens the native file dialog
   via the `Platform` interface, filtered to `*.kuducash` (with an "All files" option).
2. **Recent books** (UX-APP-SHELL 2.2): a book is added or moved to the top when it's
   created or opened. The list holds at most 10 entries. "Remove from list" is offered on
   every entry, not only missing ones. The list stores paths and book names only, never
   keys (ADR 0010).
3. **File association:** the desktop installers register the `.kuducash` extension. Opening a
   `.kuducash` file from the OS opens it in KuduCash. If it's already open, its window is
   focused (DOM-BOOK rule 13).
4. **Drag and drop:** dropping a `.kuducash` file onto the start screen, or onto any KuduCash
   window, opens it (in a new window if one is already open). Dropping a file recognised
   as a GnuCash book starts the GnuCash import at its check step (FEAT-IMPORT-GNUCASH 1.2).
   Dropping any other file shows an inline message: "That's not a KuduCash book. To bring
   in data from GnuCash or your bank, use Import." _(GnuCash files added with the
   acceptance of FEAT-IMPORT-GNUCASH.)_
5. **Outcomes** follow UX-APP-SHELL 1. `NeedsKey` leads to the unlock screen (FEAT-UNLOCK),
   and `NeedsMigration` to the migration screen (section 5). The others are shown inline
   with a next step.
6. **Close book** (book menu, desktop) closes the book and shows the start screen in the
   same window. Closing the window closes its book. On Windows and Linux, closing the last
   window quits KuduCash. On macOS, KuduCash keeps running, following the platform convention,
   and shows the start screen when activated again.

### 5. Migration screen

1. Shown when opening returns `NeedsMigration` (DOM-BOOK rule 17). For encrypted books,
   this happens after unlocking, because the format version is inside the encrypted
   file.
2. Content (a calm full-window message, P8):
   - Title: "Upgrade this book"
   - "This book was made with an older version of KuduCash. To open it, KuduCash needs to
     upgrade it."
   - "A backup copy is saved first: **My finances.backup-20261205-143000-migration.kuducash**"
     (the actual name per DOM-BOOK rule 18).
   - "After upgrading, older versions of KuduCash can't open this book."
   - Buttons: **Upgrade and open** (danger-styled, labelled with the action) and
     **Cancel**, which has initial focus. This is the confirmation for book migration
     listed in UX-PRINCIPLES P5, presented as a screen with `KConfirmDialog` semantics
     (UX-DESIGN-SYSTEM).
3. **Upgrade and open** shows `KPending` (with progress when the migration reports it). On
   success, the book opens. On failure, the screen shows "The upgrade didn't work. Your
   book wasn't changed, and the backup is at <path>." with **Show in folder** (desktop)
   and **Copy details** (technical details for a bug report, without any book data), and
   the book isn't opened.
4. **Cancel** returns to the start screen and changes nothing.
5. **Web mode:** the same screen appears after unlocking. "Show in folder" isn't offered,
   and the backup path is shown relative to the books folder.

### 6. Commands

| Id                   | Label            | Shortcut               | Context                            |
| -------------------- | ---------------- | ---------------------- | ---------------------------------- |
| `book.create`        | Create a book…   | —                      | Start screen, global               |
| `book.open`          | Open a book…     | `Mod+O` (desktop only) | Start screen, global (desktop)     |
| `book.close`         | Close book       | —                      | Global (desktop)                   |
| `book.recent.remove` | Remove from list | —                      | Start screen, recent entry focused |

## Acceptance criteria

- **FEAT-BOOK-CREATE-AC1**: Given Formats `de-DE` and UI language German on desktop, when the
  setup flow opens, then the name defaults to the German catalog text for "My finances",
  the main currency to EUR, and the location to the user's Documents folder, with the file
  name preview.
- **FEAT-BOOK-CREATE-AC2**: Given the name `Haus: 2026/27?`, then the file name preview is
  `Haus- 2026-27-.kuducash`. Given that file already exists, then it is `Haus- 2026-27- (2).kuducash`,
  and the existing file is never modified.
- **FEAT-BOOK-CREATE-AC3**: Given step 1 completed and Cancel pressed in step 2 before
  creating, then no file exists in the chosen folder.
- **FEAT-BOOK-CREATE-AC4**: Given protection selected with a valid passphrase, when Create
  book is pressed, then an encrypted book exists (opening it without a key returns
  `NeedsKey`), and the recovery-key step follows. Given "Don't protect this book", then an
  unencrypted book is created and no recovery-key step is shown.
- **FEAT-BOOK-CREATE-AC5**: Given web mode, then step 2 offers no "Don't protect" option and
  no "Remember on this device", and step 1 has no location field.
- **FEAT-BOOK-CREATE-AC6**: Given step 3 with rows "Checking" (Bank account, balance 1,250.00,
  Money in), "Cash" (no balance) and an unnamed row, when Continue is pressed, then the
  accounts Checking and Cash exist, Checking has a starting-balance transaction of
  1,250.00 dated today, Cash has none, the unnamed row is ignored, and it's all a single
  history entry.
- **FEAT-BOOK-CREATE-AC7**: Given step 3 with a Credit card row with balance 312.40 (Charge),
  then the card's balance is −312.40 after Continue (FEAT-ACCOUNTS-AC4).
- **FEAT-BOOK-CREATE-AC8**: Given step 4 with Everyday selected and "Education" and "Leisure"
  unchecked, when Finish is pressed, then every other Everyday category exists with the
  hierarchy of section 3, Education, Leisure and Leisure's children don't exist, parents
  aren't groups, and it's a single history entry.
- **FEAT-BOOK-CREATE-AC9**: Given UI language German at creation, then the Everyday categories
  are created with their German names. Switching the UI language to English later
  doesn't rename them.
- **FEAT-BOOK-CREATE-AC10**: Given the user closes the window during step 3 (after the book
  was created), then the book exists and opens normally, with no setup flow shown.
- **FEAT-BOOK-CREATE-AC11**: Given Finish, then the book opens on Overview, a toast "Your book
  is ready." appears, and the window title is "<name> — KuduCash".
- **FEAT-BOOK-CREATE-AC12**: Given eleven books opened over time, then the recent list shows
  the ten most recent, newest first. "Remove from list" removes an entry without touching
  the file.
- **FEAT-BOOK-CREATE-AC13**: Given KuduCash installed on desktop, when a `.kuducash` file is opened
  from the OS file manager, then KuduCash opens it. If it is already open, its window is
  focused.
- **FEAT-BOOK-CREATE-AC14**: Given the start screen, when a `.kuducash` file is dropped on it,
  then it opens. When a `.csv` file is dropped, then the inline message pointing to Import
  appears.
- **FEAT-BOOK-CREATE-AC15**: Given a book with an older format version, when it's opened,
  then the migration screen shows the backup file name and the warning about older
  versions, and Cancel has initial focus. Cancel returns to the start screen with the
  file unchanged.
- **FEAT-BOOK-CREATE-AC16**: Given the migration screen, when "Upgrade and open" is pressed
  and the migration succeeds, then the backup exists and the book opens. Given a
  migration that fails (simulated), then the failure message with the backup path is
  shown, the original file is unchanged, and "Copy details" yields no book data (no
  account names, descriptions or amounts).
- **FEAT-BOOK-CREATE-AC17**: Given an encrypted book that needs migration, then the unlock
  screen appears first, and the migration screen after a successful unlock.
- **FEAT-BOOK-CREATE-AC18**: Given the setup flow, when it is completed using only the
  keyboard (Tab, arrows, Enter), then every step can be completed, and every field has a
  visible label and focus indicator (UX-PRINCIPLES-AC2).
- **FEAT-BOOK-CREATE-AC19**: Given plain mode, then no text in the setup flow or migration
  screen contains a forbidden term (UX-PRINCIPLES-AC5). For example, "Starting balances" is
  used, never "Opening balance equity".
- **FEAT-BOOK-CREATE-AC20**: Given desktop on Windows with one window open, when "Close book"
  is chosen, then the window shows the start screen. When that window is then closed,
  then KuduCash quits.

## UX notes

- Copy (English source): "Create a book", "Your book", "Main currency", "Saved as {file}",
  "Protection", "Protect with a passphrase (recommended)", "Don't protect this book",
  "Which accounts do you have?", "Balance today", "Add another account", "Start with
  some categories?", "Everyday (recommended)", "Minimal", "None", "Your book is ready.",
  "Upgrade this book", "Upgrade and open".
- Layout: the flow uses one centred column limited to `--k-measure`. The step indicator
  is text plus a thin progress bar, not numbered bubbles.
- Large data: n/a. The migration of a large book shows progress (UX-PRINCIPLES P6).

## Out of scope

- Passphrase fields, strength rules and the recovery-key step themselves
  (FEAT-BOOK-ENCRYPTION, NFR-SECURITY). This spec only places them in the flow.
- The unlock screen (FEAT-UNLOCK).
- Importing a GnuCash book, which is offered on the start screen but has its own flow
  (FEAT-IMPORT-GNUCASH).
- The Overview view.
- "Save a copy as", backups and moving the book file (a future FEAT-BACKUP).
- Templates for businesses or specific countries.

## Open questions

None.

## Resolved questions

1. **Four steps.** Is name/currency → protection → accounts → categories the right flow,
   with steps 3 and 4 skippable and the book created after step 2? (Proposal: yes.
   Creating the book early means nothing is lost if the user stops halfway.)
   _Proposal accepted_
2. **Default location.** A `KuduCash` folder in Documents? (Proposal: yes. It's visible,
   backed up by most OS backup tools, and easy to find. It's not hidden app data.)
   _Changed: the Documents folder itself, with no `KuduCash` subfolder, because most users
   have only one book._
3. **Default main currency** from the Formats region? (Proposal: yes, with EUR as the
   fallback.)
   _Proposal accepted_
4. **Template content.** Are the Everyday and Minimal lists in section 3 a good start?
   (Proposal: yes. Translators may adapt names, but not the structure.)
   _Proposal accepted_
5. **Recent books limit** of 10? (Proposal: yes.)
   _Proposal accepted_
