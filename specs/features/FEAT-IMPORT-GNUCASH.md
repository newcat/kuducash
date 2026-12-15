---
id: FEAT-IMPORT-GNUCASH
title: Import a GnuCash book (XML and SQLite)
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-BOOK,
    DOM-ACCOUNT,
    DOM-TRANSACTION,
    DOM-PRICE,
    DOM-HISTORY,
    DOM-DATA-MODEL,
    NFR-SECURITY,
    NFR-PERFORMANCE,
    NFR-I18N,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    FEAT-BOOK-CREATE,
    FEAT-BOOK-ENCRYPTION,
    FEAT-HISTORY,
  ]
---

## Summary

A GnuCash user picks **Import from GnuCash…**, chooses their GnuCash file (XML,
compressed or not, or SQLite), and gets a **new KuduCash book** with their accounts,
securities, transactions and prices carried over exactly. Before anything is written,
KuduCash checks the whole file and shows what it found, what it will adjust and what it
can't carry over yet. If the file contains something KuduCash can't store without changing
what the book says, the import stops and lists every problem, so the user can fix it in
GnuCash and try again. After the import, KuduCash proves that every account balance
matches the GnuCash file. The GnuCash file is never changed.

## Context & motivation

README goal 6: "A clear path from GnuCash. Importing an existing GnuCash book is a
first-class feature, not an afterthought." The expert user of UX-PRINCIPLES often
comes from GnuCash, and won't switch without their history.

GnuCash stores amounts as rationals, uses about 13 flat account types, timestamps
instead of dates, and allows data that KuduCash refuses (unbalanced transactions, groups
holding transactions, duplicate names). KuduCash's model was designed to make the import
lossless where it matters (DOM-TRANSACTION). Where the models differ, this spec defines
one explicit rule per case. Every adjustment is reported, nothing is dropped silently,
and anything that would change the meaning of the book stops the import.

Until the MVP is released, only test books exist. Data that KuduCash can't hold yet
(scheduled transactions, budgets, business records, lots) is skipped and reported; as
those features arrive, importing the same GnuCash file again carries more of it over.

## User stories

- As a GnuCash user, I want to bring my whole book into KuduCash in one go, with every
  balance exactly as it was.
- As a GnuCash user, I want to know before I commit what will be imported, what will be
  adjusted and what will be left behind.
- As a GnuCash user, I want a precise list of what's wrong when my book can't be
  imported, so that I can fix it in GnuCash.
- As a cautious user, I want proof that nothing was lost, and my GnuCash file left
  untouched.
- As a web-mode user, I want to upload my GnuCash file to my KuduCash server and get a
  protected book.

## Behaviour

### 1. Entry points

1. **Import from GnuCash…** on the start screen (UX-APP-SHELL 2), in the desktop book
   menu, and in the palette (`book.importGnucash`). On desktop, from an open book, the
   flow opens in a new window, and the imported book opens there (UX-APP-SHELL 1.2).
2. **Drag and drop:** dropping a file onto the start screen or any KuduCash window that is
   recognised as a GnuCash book (section 3) starts the flow at step 2 with that file.
   This amends FEAT-BOOK-CREATE 4.4, whose message stays for files that are neither
   KuduCash nor GnuCash books.
3. The import always creates a **new book**. Importing into an existing book is out of
   scope.

### 2. The flow

1. A full-window flow like the setup flow of FEAT-BOOK-CREATE 2, with four steps and a
   step indicator ("Step 2 of 4: Check"). **Back**, **Continue**, `Enter` continues.
   `Esc` or **Cancel** leaves the flow; nothing has been created until the import runs
   (rule 6).
2. **Step 1: Choose file.**
   - Desktop: **Choose file…** opens the native file dialog via the `Platform`
     interface, filtered to `*.gnucash`, `*.xml`, `*.gz`, `*.sqlite`, `*.sqlite3`, with
     an "All files" option.
   - Web mode: an upload field (`KFileInput`-style, styled per UX-DESIGN-SYSTEM) that
     also accepts a dropped file. The file is sent to the server (section 11.4).
   - Choosing a file reads and checks it right away (section 3 to 8), with progress per
     NFR-PERFORMANCE 2.2 and **Cancel**. Then step 2 follows.
3. **Step 2: Check.** One of two results:
   - **Ready:** the file name, the date range of its transactions, and counts of
     accounts and categories, transactions, prices and securities. Below, two
     collapsible lists: **Will be adjusted** (section 9.2, with a count) and **Not
     imported** (section 10, one row per kind with its count). A warning banner when
     GnuCash may still have the file open (section 11.2). **Continue**.
   - **Blocked:** "This book can't be imported yet. Nothing was changed." followed by
     the problems (section 9.3), grouped by kind with a count per kind. Each problem
     names the transaction by date, description, account and amount, or the account or
     commodity by full name or code. **Save list…** and **Choose another file**. There
     is no Continue.
4. **Step 3: Your book.** Name, main currency and (desktop) location, with the rules of
   FEAT-BOOK-CREATE 2 step 1, except the defaults:
   - **Name:** the GnuCash file name without its extensions (`Household.gnucash` →
     "Household"; `Household.xml.gz` → "Household").
   - **Main currency:** the currency used as transaction currency by the most
     transactions; on a tie, the alphabetically first ISO code. In a book without
     transactions, the currency of the most accounts, then the default of
     FEAT-BOOK-CREATE.
5. **Step 4: Protection.** Exactly FEAT-BOOK-CREATE 2 step 2, including the
   recovery-key step of FEAT-BOOK-ENCRYPTION. The primary button reads **Import** instead
   of **Create book**. Protection is mandatory in web mode (ADR 0010).
6. **Importing.** A full-window progress view naming the current phase ("Reading the
   GnuCash file", "Checking", "Writing your book", "Checking balances") with a progress
   bar and **Cancel**. The import re-reads and re-checks the file; if the file has
   changed since step 2 and is now blocked, the flow returns to step 2 showing the new
   problems.
7. **Result.** "Import finished: 12,412 transactions added. All 87 account balances
   match GnuCash." The adjusted and not-imported lists of step 2 are shown again, with
   **Save report…** and **Open book** (primary). Opening shows the book on Overview.

### 3. Recognising the file

1. The format is detected from the content, never from the extension:
   - a gzip stream is decompressed, and its content is examined again;
   - XML whose root element is `gnc-v2` is a **GnuCash XML book**;
   - an SQLite database with GnuCash's `versions` and `gnclock` tables is a **GnuCash
     SQLite book**.
2. Anything else is rejected at step 1 with "This isn't a GnuCash book. Choose a file
   saved by GnuCash." A file that is recognised but can't be read (truncated, damaged,
   or refused by section 11.3) gets "This GnuCash file couldn't be read. It may be
   damaged." Neither message shows file content.
3. A GnuCash XML file can contain several `gnc:book` elements only in theory; a file with
   more than one book is rejected as unreadable.
4. Both formats produce **identical** results for the same book: the same check result,
   the same imported data (ids aside) and the same report.

### 4. Commodities

1. **Currencies:** a GnuCash commodity in the `CURRENCY` (`ISO4217`) namespace maps to the
   KuduCash currency with the same ISO code (DOM-MONEY rule 2).
2. **Unsupported currencies:** if a currency that isn't in KuduCash's built-in table (e.g.
   DEM, FRF, ATS, or XAU and XAG, which GnuCash files as currencies) is **used** (by an
   account, a transaction or a price), the check is **blocked**, and the problem lists
   the codes: "This book uses currencies KuduCash doesn't support yet: DEM, FRF." Unused
   ones are skipped without a report entry.
3. **Securities:** every other commodity becomes a security, except GnuCash's internal
   `template` namespace, which is skipped:
   - `namespace`: the GnuCash namespace in uppercase, with every character other than
     `A–Z`, `0–9` and `_` replaced by `_`, truncated to 32 characters (`Fonds` → `FONDS`,
     `NYSE Arca` → `NYSE_ARCA`). A namespace that changes is an adjustment.
   - `symbol`: the GnuCash mnemonic, with whitespace and control characters replaced by
     `_`, truncated to 32 characters (adjustment if it changes). If two securities end up
     with the same symbol in the same namespace (case-insensitive, DOM-MONEY rule 1),
     the later ones get `_2`, `_3`, … appended (adjustment).
   - `name`: the GnuCash full name, or the symbol if it is empty (adjustment), truncated
     to 200 characters (adjustment).
   - `scale`: from the GnuCash fraction. A fraction of 10ⁿ gives scale _n_. Otherwise,
     and also when amounts in the book are finer than the fraction (GnuCash lets an
     account use a finer unit), the scale is the **smallest** scale at which every
     amount of that security is exact (DOM-MONEY, resolved question). A scale that
     differs from 10ⁿ of the fraction is an adjustment. If no scale up to 18 makes every
     amount exact (e.g. 1/3 of a share), the check is blocked (section 9.3).
4. Quote sources, time zones and the "get online quotes" flag of GnuCash securities are
   not imported (section 10).

### 5. Accounts

1. **GnuCash's root account** is not imported; its children become top-level accounts.
   **Template accounts** (the template root of scheduled transactions and everything
   below it) are not imported.
2. **Class and kind** from the GnuCash account type:

   | GnuCash type                                | Class     | Kind                                                                                                             |
   | ------------------------------------------- | --------- | ---------------------------------------------------------------------------------------------------------------- |
   | `BANK`                                      | Asset     | `bank`                                                                                                           |
   | `CASH`                                      | Asset     | `cash`                                                                                                           |
   | `ASSET`, `CURRENCY`                         | Asset     | `other`                                                                                                          |
   | `STOCK`, `MUTUAL`                           | Asset     | `investment`                                                                                                     |
   | `RECEIVABLE`                                | Asset     | `receivable`                                                                                                     |
   | `CREDIT`                                    | Liability | `credit_card`                                                                                                    |
   | `LIABILITY`                                 | Liability | `other`                                                                                                          |
   | `PAYABLE`                                   | Liability | `payable`                                                                                                        |
   | `EQUITY`                                    | Equity    | `opening_balance` if GnuCash marks it as opening balances (slot `equity-type` = `opening-balance`), else `other` |
   | `TRADING`                                   | Equity    | `other` (always reported, DOM-ACCOUNT resolved question)                                                         |
   | `INCOME`                                    | Income    | `category`                                                                                                       |
   | `EXPENSE`                                   | Expense   | `category`                                                                                                       |
   | `CHECKING`, `SAVINGS`, `MONEYMRKT` (legacy) | Asset     | `bank`                                                                                                           |
   | `CREDITLINE` (legacy)                       | Liability | `credit_card`                                                                                                    |

   The legacy types are ones GnuCash still reads but no longer creates. Any other type
   blocks the check as a damaged file.

3. **Kind and commodity (DOM-ACCOUNT rule 3):** an Asset or Liability account whose kind
   requires a currency but whose commodity is a security gets kind `other`
   (adjustment). An Income or Expense account in a security blocks the check.
4. **One opening balance account per commodity (DOM-ACCOUNT rule 10):** if several
   accounts would be `opening_balance` in the same currency, the first in tree order
   (depth first, siblings by name) keeps the kind and the others get `other`
   (adjustment).
5. **Class mismatch (DOM-ACCOUNT rule 5):** a subtree whose class differs from its
   parent's moves to the top level of its own class (DOM-ACCOUNT, resolved question),
   e.g. a Liability "Car loan" under the Asset "Car" becomes the top-level Liability
   "Car loan" (adjustment).
6. **Attributes:** name, code, description, notes (slot `notes`), hidden (slot
   `hidden`) and placeholder (slot `placeholder`) are carried over, subject to:
   - **Names:** control characters become spaces and surrounding whitespace is trimmed.
     An empty name becomes "Unnamed account" (catalog text in the UI language). A
     name longer than 200 characters is shortened (rule 7). Each is an adjustment.
   - **Duplicate names among siblings (DOM-ACCOUNT rule 6):** after rule 5 and the
     name rules, the second and later siblings with the same name (ignoring case, NFC)
     get " (2)", " (3)", … appended, in tree order (adjustment).
   - **Placeholder with splits (DOM-ACCOUNT rule 11):** imported as an ordinary account
     (adjustment).
7. **Text longer than KuduCash allows** is shortened to the limit, and the **full original
   text** is added to the notes of the same account or transaction, on its own line as
   "{field label} in GnuCash: {full text}" (catalog text). Limits: account name 200 and
   code 32 (DOM-ACCOUNT rule 1); account description 500; transaction number 32 and
   description 500 (DOM-TRANSACTION rule 1); split memo 500 and action 32
   (DOM-TRANSACTION rule 2; their full text goes to the transaction's notes, naming the
   split's account). Each is an adjustment.
8. `last_statement` and `pending_statement` stay empty; GnuCash stores no statement
   balance. Colours, tax settings and other account options are not imported
   (section 10).

### 6. Transactions and splits

1. Every GnuCash transaction becomes one KuduCash transaction with a new id (UUIDv7).
   GnuCash GUIDs are not kept.
2. **Fields:** transaction currency, number, description, notes (slot `notes`), and per
   split: account, value, amount (GnuCash _quantity_), memo, action and reconcile
   state. Split order follows the file. Fields are imported **as stored**, also when
   the GnuCash book option "Use split action field for number" is on (GnuCash then
   shows a split's action as the number); the report notes that the option was on
   (section 13.1).
   A split's GnuCash `online_id` (the bank id of an imported statement line), or else
   its transaction's `online_id` when the transaction has exactly one split in an
   account eligible for statement import (FEAT-IMPORT-BANK 1.3), becomes that split's
   `bank_ref`, shortened to 255 characters (adjustment). _(Added with the acceptance of
   FEAT-IMPORT-BANK.)_
3. **Post date:** the GnuCash post date is a timestamp. The KuduCash post date is the
   **UTC calendar date of that timestamp plus 12 hours**. This yields the intended date
   both for GnuCash's current "neutral time" (10:59:00 UTC) and for older books that
   stored local midnight, in every time zone from UTC−11 to UTC+12, without depending on
   the time zone of the machine running the import. Examples, all → 2010-03-01:
   `2010-03-01 10:59:00 UTC`, `2010-02-28 23:00:00 UTC` (midnight in Berlin),
   `2010-03-01 05:00:00 UTC` (midnight in New York).
4. **Entered at:** GnuCash's date entered, as a UTC timestamp. If it is missing, the time
   of the import (adjustment).
5. **Amounts:** each GnuCash value and quantity is a rational _num/denom_. It is
   converted to an exact decimal at the scale of its commodity (transaction currency for
   the value, account commodity for the amount). If it isn't exactly representable at
   that scale (after section 4.3 for securities), the check is blocked. Example: `4250/100`
   in EUR → `42.50`; `12345/1000` in EUR → blocked; `125/1000` in a security with fraction
   100 → `0.125`, the security's scale becomes 3 (section 4.3).
6. **Reconcile state:**

   | GnuCash      | KuduCash        | `reconciled_on`                                                                       |
   | ------------ | --------------- | ------------------------------------------------------------------------------------- |
   | `n`          | `NotReconciled` | —                                                                                     |
   | `c`          | `Cleared`       | —                                                                                     |
   | `y`          | `Reconciled`    | GnuCash reconcile date, converted as in rule 3; the post date if missing (adjustment) |
   | `f` (frozen) | `Reconciled`    | as for `y`                                                                            |
   | `v` (voided) | `NotReconciled` | — (GnuCash has already lost the earlier state)                                        |

7. **Void:** a transaction GnuCash marks as voided (slot `void-reason`, with the
   original amounts in the splits' `void-former-value` and `void-former-amount` slots)
   becomes a voided KuduCash transaction (DOM-TRANSACTION rule 13) with the GnuCash reason
   and the original values and amounts. An empty reason becomes "Voided in GnuCash"
   (catalog text, adjustment). If the original amounts are missing, the void record
   holds zero originals (adjustment). The originals must themselves satisfy every rule
   of section 9.3 as if they were the transaction's values.
8. **Transactions without effect:** a transaction with no splits, or with a single split
   whose value and amount are zero, is skipped (adjustment, counted).
9. Transaction prices are derived from imported transactions by DOM-PRICE rule 4, as on
   any save.

### 7. Prices

1. Every price in the GnuCash price database becomes a price with source **`Import`**
   (DOM-PRICE rule 1), with its commodity, currency, value and date (converted as in
   section 6.3, also for prices: a price at 12:00 UTC or later lands on the next UTC
   date). GnuCash's own source label (user, Finance::Quote, transfer dialog, …)
   is not kept.
2. **Several prices for the same commodity, currency and date** (DOM-PRICE rule 2): the
   one with the latest GnuCash timestamp is kept, and the others are counted as merged
   (adjustment).
3. **Values:** an exact decimal when possible; otherwise rounded `HalfEven` to 16
   significant digits (as DOM-PRICE rule 4), counted as an adjustment. `1/3` →
   `0.3333333333333333`. Prices of zero or less, and prices whose commodity equals their
   currency, and prices whose currency isn't a currency (e.g. a security priced in
   another security), are skipped (adjustment, counted).
4. Prices in or of a skipped `template` commodity are skipped silently. Prices of an
   unsupported currency block the check (section 4.2).

### 8. Book settings

1. `default_currency` is the main currency chosen in step 3. The other book settings
   take their defaults (DOM-BOOK rule 2). GnuCash's book options are not imported
   (section 10).

### 9. Checking: ready, adjusted, blocked

1. The check reads the whole file and applies sections 4 to 8 **without writing
   anything**. Its result is either _ready_ (with a list of adjustments) or _blocked_
   (with a list of problems). It is computed in the core; the UI only displays it.
2. **Adjustments** change how something is stored but not what the book says. Each one
   names the item (account by full name, transaction by date and description, security
   by namespace and symbol), what changed, from what to what, and the rule. Counted
   adjustments (e.g. 214 merged prices) appear as one line with the count, and the
   saved report lists the items.
3. **Problems** block the import. Each problem kind:
   - a currency not supported by KuduCash (section 4.2);
   - a transaction that doesn't balance: its values don't sum to zero, including a
     single split with a non-zero value. Example: splits −42.50 and +42.00 EUR,
     "Doesn't balance: off by 0.50 EUR";
   - an amount or value that can't be stored exactly (sections 4.3 and 6.5), or that
     exceeds 28 significant digits (DOM-MONEY rule 7);
   - a split whose value and amount have opposite signs (DOM-TRANSACTION rule 5), or a
     split in an account of the transaction currency whose amount differs from its value
     (DOM-TRANSACTION rule 4);
   - a post date outside 1900-01-01 to 9999-12-31 (DOM-TRANSACTION rule 1);
   - a transaction currency that isn't a currency;
   - an Income or Expense account in a security (section 5.3);
   - a reference to a missing account or commodity (a damaged file).
4. **All problems are collected**, not only the first. The list is the same for both
   file formats and is ordered by kind, then by date or full name.

### 10. Not imported

1. GnuCash data that KuduCash doesn't model is skipped. Step 2 and the report list each kind
   that occurs, with its count:
   - scheduled transactions (and their template accounts and transactions);
   - budgets;
   - business records: customers, vendors, employees, jobs, invoices and bills, billing
     terms and tax tables. The transactions GnuCash posted for invoices, bills and
     payments are ordinary transactions and **are** imported;
   - lots (the splits themselves are imported);
   - linked documents (attachment links of transactions and accounts);
   - online banking import matching data (online ids are imported, section 6.2);
   - account colours, tax settings and other account options;
   - security quote settings;
   - book options and saved report settings.
2. Kinds with a count of zero aren't listed.

### 11. Safety and the source file

1. **The GnuCash file is never changed.** It is opened read-only (SQLite: read-only and
   immutable, so no lock, journal or WAL file is created next to it).
2. **Possibly open in GnuCash:** if a `<file>.LCK` file exists next to an XML book, or
   the `gnclock` table of an SQLite book has a row, step 2 shows: "GnuCash may still have
   this book open. Changes not yet saved in GnuCash won't be imported." The import may
   continue.
3. **Untrusted input (NFR-SECURITY):** the XML reader refuses DTDs and entity
   declarations, never fetches anything, and limits nesting depth. Input is limited to
   **512 MiB** as a file and **2 GiB** after decompression (constants); beyond
   that, the file is refused as unreadable with "This file is too large to import." No
   file content (names, descriptions, amounts) is ever logged (NFR-SECURITY 9.1); logs
   carry counts, phases and error codes only.
4. **How the file reaches the core.** The API contract is JSON over
   `POST /api/v1/<name>` (ADR 0003), which doesn't suit a file of hundreds of MB. So the
   import queries and commands take a short-lived **import source** token instead of
   file content, and the contract stays the same on both transports:
   - **web mode:** a streamed upload endpoint `POST /api/v1/upload` (required by this
     spec, AGENTS §5.2) takes the file and returns the token, held in the session;
   - **desktop:** the core gets the token from a file path chosen via the `Platform`
     interface.
     FEAT-IMPORT-BANK will use the same mechanism. If the implementation finds that this
     changes a module boundary (`docs/architecture.md`), an ADR is written first.
5. **Web mode:** the server keeps the uploaded file only for the duration of the flow, in
   memory or in a temporary file outside the books folder, and deletes it when the flow
   ends, is cancelled, or the session ends.

### 12. Writing the book and proving it

1. **All or nothing:** the book is built in a temporary file and renamed into place only
   when complete and verified (DOM-BOOK rule 10). Cancelling, a crash or a failed
   verification leaves no `.kuducash` file and no temporary file behind (the temporary file
   is removed on cancel and on the next start after a crash). The book never overwrites
   an existing file (DOM-BOOK rule 9); the file name follows FEAT-BOOK-CREATE 2 step 1.
2. Every imported entity passes the same domain validation as any other command
   (accounts, commodities, transactions, prices). The check (section 9) is designed so
   that this never fails; if it does, it is treated like a failed verification (rule 4).
3. **Balance check:** after writing, and before the rename, KuduCash compares for every
   imported account its own balance in the new book (DOM-ACCOUNT rule 15, all dates)
   with the sum of that account's split quantities computed independently from the
   GnuCash file (voided splits count as zero, as in GnuCash), and the number of imported
   transactions with the number in the file minus the skipped ones.
4. **If anything differs**, it's a bug in KuduCash, not in the user's data: the book is not
   kept, and the flow shows "KuduCash made a mistake importing this book, so it didn't keep
   the result. Your GnuCash file is unchanged. Please report this problem." with **Save
   details…** (counts and the account full names that differ, no amounts).
5. **History:** the new book's history holds the book creation entry and **one `Audit`
   entry** for the import (command `import_gnucash`, origin `Import(gnucash)`), with the
   summary "Imported from GnuCash: {accounts} accounts, {transactions} transactions,
   {prices} prices" and the **import report** (section 13) attached. Like book creation,
   it is not on the undo stack (DOM-HISTORY rule 13, amended below). The imported
   entities have no `Command` entry; undo starts empty. To undo an import, the user
   deletes the book.

### 13. The import report

1. The report contains: the GnuCash file name, its format, the import time, the counts
   of step 2, the balance check result, all adjustments with their items, and the
   not-imported kinds with counts. If the GnuCash book option "Use split action field
   for number" was on, a line says so (section 6.2).
2. **Save report…** (result screen) and the entry view of the import's history entry
   (FEAT-HISTORY) offer it as a UTF-8 text file in the UI language. **Save list…**
   (blocked check) saves the problem list the same way. Desktop uses the native save
   dialog via the `Platform` interface; web mode downloads the file.
3. The saved file contains account names and transaction descriptions in plain text.
   The save dialog says so: "The report contains names and descriptions from your book
   and isn't protected." (ADR 0010, plaintext exports are marked.)

### 14. Supported GnuCash versions

1. Supported: books saved by GnuCash 3.0 and later, in the XML format (`gnc-v2`,
   compressed or not) and the SQLite format. Books from older versions that use the
   same formats are read on a best-effort basis. GnuCash's PostgreSQL and MySQL
   backends are out of scope.
2. **Test fixtures:** synthetic books saved by real GnuCash 3.x and 5.x, in compressed
   XML, uncompressed XML and SQLite, are built from one scripted description with
   GnuCash's Python bindings. ~~The resulting files are committed with the script under
   `tests/fixtures/gnucash/`; blocked and damaged cases are hand-edited copies.~~
   Amended: no files saved by real GnuCash are committed. The automated tests use books
   written by a test builder in GnuCash's XML and SQLite formats; books saved by real
   GnuCash 3.x and 5.x are checked by hand.

### 15. Commands

| Id                   | Label                | Shortcut | Context                       |
| -------------------- | -------------------- | -------- | ----------------------------- |
| `book.importGnucash` | Import from GnuCash… | —        | Start screen; desktop: always |

## Acceptance criteria

- **FEAT-IMPORT-GNUCASH-AC1**: Given the start screen, when **Import from GnuCash…** is
  chosen, then step 1 opens; on desktop **Choose file…** opens the native dialog, in web
  mode an upload field is shown. Given a GnuCash file dropped on the start screen, then
  the flow opens at step 2 with that file. Given a PDF dropped, then the message of
  FEAT-BOOK-CREATE 4.4 appears.
- **FEAT-IMPORT-GNUCASH-AC2**: Given the same synthetic book in GnuCash's formats
  (section 14.2) as compressed XML, uncompressed XML and SQLite, when each is checked and imported, then
  the three check results, imported books (ids aside) and reports are identical.
- **FEAT-IMPORT-GNUCASH-AC3**: Given an `.kuducash` book, a plain SQLite database, a text
  file renamed to `.gnucash`, and a truncated GnuCash XML file, when chosen, then the
  first three get "This isn't a GnuCash book…" and the last "This GnuCash file couldn't be
  read…", and nothing is created.
- **FEAT-IMPORT-GNUCASH-AC4**: Given the fixture book with 87 accounts, 12,412
  transactions from 1998-03-01 to 2026-11-30, 3,210 prices and 4 securities, when
  checked, then step 2 shows exactly these counts and dates.
- **FEAT-IMPORT-GNUCASH-AC5**: Given one GnuCash account of each type in section 5.2,
  when imported, then each has the class and kind of the table, the root account isn't
  imported, its children are top-level, and template accounts don't exist in the book.
- **FEAT-IMPORT-GNUCASH-AC6**: Given two EUR Equity accounts marked as opening balances,
  "Opening Balances" and "Starting Balances", when imported, then "Opening Balances" is
  `opening_balance`, "Starting Balances" is `other`, and the adjustment names it. A USD
  opening-balance account stays `opening_balance`.
- **FEAT-IMPORT-GNUCASH-AC7**: Given a Liability "Car loan" with a child "Interest"
  under the Asset "Car", when imported, then "Car loan" and its child are a top-level
  Liability subtree, and the adjustment names "Car › Car loan".
- **FEAT-IMPORT-GNUCASH-AC8**: Given siblings "Groceries" and "groceries ", when imported,
  then they are "Groceries" and "groceries (2)", reported. Given an account with an
  empty name, then it is "Unnamed account", reported.
- **FEAT-IMPORT-GNUCASH-AC9**: Given a GnuCash placeholder account with two splits, when
  imported, then it isn't a placeholder, both splits are in it, and it's reported. A
  placeholder without splits stays a group.
- **FEAT-IMPORT-GNUCASH-AC10**: Given a transaction with a 40-character number and a
  split memo of 600 characters, when imported, then the number is its first 32
  characters, the memo its first 500, the transaction notes contain both full texts with
  their labels (the memo naming its account), and both are reported.
- **FEAT-IMPORT-GNUCASH-AC11**: Given values `4250/100` EUR and `-4250/100` EUR, then the
  splits are 42.50 and −42.50 EUR. Given a security with fraction 100 holding a split of
  `125/1000` shares, then its scale is 3, the amount is 0.125, and the scale change is
  reported. Given a security with fraction 1000 and amounts that are all whole
  thousandths, then its scale is 3 with no report.
- **FEAT-IMPORT-GNUCASH-AC12**: Given post-date timestamps `2010-03-01 10:59:00 UTC`,
  `2010-02-28 23:00:00 UTC` and `2010-03-01 05:00:00 UTC`, when imported on machines set
  to UTC, Europe/Berlin and America/New_York, then all three post dates are 2010-03-01 on
  every machine.
- **FEAT-IMPORT-GNUCASH-AC13**: Given a transaction entered in GnuCash at
  `2015-06-02 08:14:31 UTC`, when imported, then its `entered_at` is that instant and its
  id and split ids are UUIDv7 values not equal to the GnuCash GUIDs.
- **FEAT-IMPORT-GNUCASH-AC14**: Given splits with reconcile states `n`, `c`, `y` (dated
  2020-04-30), `f` and `v`, when imported, then they are NotReconciled, Cleared,
  Reconciled on 2020-04-30, Reconciled, and NotReconciled. A `y` split without a date is
  Reconciled on its post date, reported.
- **FEAT-IMPORT-GNUCASH-AC15**: Given a transaction of 42.50 EUR voided in GnuCash with
  reason "Duplicate", when imported, then it's voided with reason "Duplicate", its
  balances are zero, and unvoiding it restores Checking −42.50 and Groceries +42.50.
  With an empty reason, then the reason is "Voided in GnuCash", reported.
- **FEAT-IMPORT-GNUCASH-AC16**: Given GnuCash prices ACME→EUR on 2024-01-05 of 200 (from
  Finance::Quote at 09:00 UTC) and 201 (by hand at 11:00 UTC), a price of `1/3` and a price of 0,
  when imported, then one ACME price for that date exists with value 201 and source
  `Import`, the `1/3` price is `0.3333333333333333`, the zero price is skipped, and each
  is counted in the report.
- **FEAT-IMPORT-GNUCASH-AC17**: Given securities in namespaces `Fonds` and `NYSE Arca`, and
  two securities `FUND:abc` and `FUND:ABC`, when imported, then the namespaces are
  `FONDS` and `NYSE_ARCA`, the symbols are `abc` and `ABC_2`, and all three are reported.
- **FEAT-IMPORT-GNUCASH-AC18**: Given a book with an account and transactions in DEM and
  an unused FRF commodity, when checked, then the check is blocked with "This book uses
  currencies KuduCash doesn't support yet: DEM." Given the same book without the DEM
  account and transactions, then the check is ready, and FRF isn't mentioned.
- **FEAT-IMPORT-GNUCASH-AC19**: Given a book with an unbalanced transaction (−42.50 and
  +42.00 EUR on 2004-05-12, "Rent", Checking), a single-split transaction of 10.00 EUR,
  an EUR value `12345/1000`, a split of +100.00 EUR value and −1 share, a post date of
  1899-12-31, and an Expense account in a security, when checked, then the check is
  blocked, all six problems are listed (the first with "off by 0.50 EUR"), grouped by
  kind, and no file is created. **Save list…** saves all six.
- **FEAT-IMPORT-GNUCASH-AC20**: Given a book with 2 scheduled transactions, 1 budget, 1
  customer, 3 invoices with their posting transactions, and 4 lots, when imported, then
  the not-imported list shows exactly "Scheduled transactions 2", "Budgets 1", "Business
  records 4", "Lots 4", and the 3 posting transactions exist in the book. A transaction
  with a single zero split is skipped and counted.
- **FEAT-IMPORT-GNUCASH-AC21**: Given a successful import, then the result reads "Import
  finished: {n} transactions added. All {m} account balances match GnuCash.", and for
  every account the own balance equals the sum of its split quantities in the file.
  Given the balance check forced to fail (test hook in the core), then no `.kuducash` file
  and no temporary file remain, and the mistake message with **Save details…** is shown.
- **FEAT-IMPORT-GNUCASH-AC22**: Given an import in the "Writing your book" phase, when
  **Cancel** is pressed, then no `.kuducash` file and no temporary file remain. Given the
  process killed in that phase, then after restart no `.kuducash` file and no temporary
  file remain.
- **FEAT-IMPORT-GNUCASH-AC23**: Given a GnuCash XML file and an SQLite file, when each is
  checked and imported, then their bytes and modification times are unchanged, and no
  new file appears in their folder. Given a `.LCK` file next to the XML file (or a row in
  `gnclock`), then step 2 shows the "may still have this book open" warning and allows
  Continue.
- **FEAT-IMPORT-GNUCASH-AC24**: Given `Household.xml.gz` whose transactions use EUR 9,000
  times and USD 400 times, then step 3 defaults to name "Household" and main currency
  EUR. Given `Household.kuducash` already in the chosen folder, then the book is saved as
  `Household (2).kuducash`.
- **FEAT-IMPORT-GNUCASH-AC25**: Given web mode, then step 4 offers no "Don't protect"
  option and the imported book is encrypted. Given desktop with protection chosen, then
  the recovery-key step appears before the import runs. Given desktop with "Don't
  protect", then the book is unencrypted.
- **FEAT-IMPORT-GNUCASH-AC26**: Given an imported book, then its history contains the
  book creation entry and one `Audit` entry "Imported from GnuCash: 87 accounts, 12,412
  transactions, 3,210 prices" with origin `Import(gnucash)`, `peek_undo()` returns
  nothing, and the entry view offers the import report with the same content as the
  result screen.
- **FEAT-IMPORT-GNUCASH-AC27**: Given an XML file with a `<!DOCTYPE>` and an entity
  declaration, then it's refused as unreadable and nothing is fetched. Given a gzip file
  that decompresses beyond 2 GiB, then it's refused with "This file is too large to
  import." after reading at most 2 GiB. Given any import, then the captured logs contain
  none of the fixture's account names, descriptions or amounts.
- **FEAT-IMPORT-GNUCASH-AC28**: Given web mode, when an upload is checked and the flow is
  then cancelled, or the session ends, then the uploaded file no longer exists on the
  server.
- **FEAT-IMPORT-GNUCASH-AC29**: Given a file that changes between step 2 and the import so
  that it now has an unbalanced transaction, when the import runs, then nothing is
  created and the flow returns to step 2 showing the new problem.
- **FEAT-IMPORT-GNUCASH-AC30**: Given a blocked check with 5,000 problems, then step 2
  shows the counts per kind within 1 s, the list scrolls smoothly (virtualised), and
  **Save list…** contains all 5,000.
- **FEAT-IMPORT-GNUCASH-AC31**: Given the flow, then every step, the blocked list and the
  result can be completed with the keyboard only, the progress view announces the phase
  to screen readers, and no plain-mode forbidden term appears (UX-PRINCIPLES).
- **FEAT-IMPORT-GNUCASH-AC32**: Given a split with `online_id` `20261103-0042`, when
  imported, then its `bank_ref` is `20261103-0042`, and importing an OFX file with that
  `FITID` into the account shows the line as Already imported (FEAT-IMPORT-BANK).

## UX notes

- Copy (English source): "Import from GnuCash", "Choose file…", "Step {n} of 4: {step}"
  with steps "Choose file", "Check", "Your book", "Protection"; "Reading the GnuCash
  file", "Checking", "Writing your book", "Checking balances"; "Will be adjusted",
  "Not imported"; "This book can't be imported yet. Nothing was changed."; "Fix these in
  GnuCash, save, and choose the file again."; "Import"; "Import finished: {n}
  transactions added. All {m} account balances match GnuCash."; "Save report…",
  "Save list…", "Open book", "Choose another file".
- **Plain mode** describes accounts as "accounts" and "categories" (UX-PRINCIPLES P2)
  and adjustments in plain words ("Moved to the top of What you owe because it was under
  an account of another type"). **Expert mode** adds the GnuCash account types and the
  class names to adjustments and problems.
- **Loading:** the reading and checking phases show progress per NFR-PERFORMANCE 2.2. On
  desktop, the window stays responsive and other windows stay usable. As a guide, the
  NFR-PERFORMANCE reference book (100,000 transactions) should check in under a minute
  and import in a few minutes.
- **Error states:** not a GnuCash book, unreadable, too large, blocked, folder not
  writable (FEAT-BOOK-CREATE 2 step 1), disconnected (web), and the balance-check
  failure. Each says what happened and what to do next (UX-PRINCIPLES P8).
- **Empty book:** a GnuCash book with accounts but no transactions imports normally;
  the result reads "Import finished: 0 transactions added. All {m} account balances
  match GnuCash."
- **Large lists:** adjustments and problems are virtualised lists grouped by kind, with
  the count per kind visible without scrolling.
- Calm tone: no celebration after a successful import (UX-PRINCIPLES P3).

## Amendments to other specs (applied with the acceptance of this spec)

1. **DOM-HISTORY rule 13:** add "importing a book from another program into a new book
   (FEAT-IMPORT-GNUCASH)" to the operations recorded as `Audit` entries, and allow an
   `Audit` entry to carry a **details** document (for an import, its report).
2. **DOM-DATA-MODEL 2.8 `history_entry`:** add a nullable `details` column (JSON) for
   that document. Pre-MVP, the schema is edited in place without a migration.
3. **FEAT-BOOK-CREATE 4.4:** a dropped file recognised as a GnuCash book starts this
   flow (section 1.2); the message stays for other files.
4. **Glossary:** add _Import report_: the record of what an import adjusted and left
   out, kept with the import's history entry (`ImportReport`, UI: "Import report").

## Out of scope

- Importing into an existing book, merging books, or importing the same GnuCash book
  again as an update (re-importing always creates another new book).
- GnuCash's PostgreSQL and MySQL backends, and files from GnuCash 1.x (`gnc-v1`).
- The data kinds of section 10, until KuduCash has features for them.
- Keeping GnuCash GUIDs or arbitrary GnuCash slots (KVP data).
- Exporting to GnuCash (FEAT-EXPORT).
- Currencies outside KuduCash's built-in table (blocked for now, section 4.2).
- Repairing problem data inside KuduCash; problems are fixed in GnuCash.

## Open questions

None.

## Resolved questions

- A price whose currency isn't a currency (e.g. a security priced in another security)?
  (Proposal: skip it like the other skipped prices of 7.3, counted as an adjustment.
  Now section 7.3.)
  _Proposal accepted_
- Price dates and the 12-hour rule: section 7.1 dates prices as in section 6.3 (the UTC
  date of the timestamp plus 12 hours), which puts a price at 17:00 UTC on the next day.
  (Decision: keep rule 6.3 for prices; AC16's times are now 09:00 and 11:00 UTC.)
  _Decided_
- Legacy GnuCash account types `CHECKING`, `SAVINGS`, `MONEYMRKT` and `CREDITLINE`?
  (Proposal: the first three as Asset `bank`, `CREDITLINE` as Liability `credit_card`;
  any other unknown type blocks the check as a damaged file. Now section 5.2.)
  _Proposal accepted_
- Committed fixtures saved by real GnuCash (section 14.2)? (Decision: none are
  committed; real GnuCash files are tested by hand, the automated tests use the test
  builder.)
  _Decided_
- What happens to GnuCash data that KuduCash can't hold yet (scheduled transactions,
  budgets, business records, lots, linked documents)? (Proposal: skip it and report each
  kind with a count. More of it will be importable once those features exist; until
  the MVP only test books are created, so importing again is the way to get it.)
  _Proposal accepted_
- How are currencies outside KuduCash's built-in table (e.g. DEM) handled? (Decision: the
  check is blocked when one is used. Custom currencies, planned later, will remove this
  restriction.)
  _Decided_
- How is data that can't be stored without changing what the book says handled
  (unbalanced transactions, inexact amounts, opposite signs, dates out of range)?
  (Proposal: block the whole import and list every problem, so the user fixes it in
  GnuCash; no "Imbalance" accounts, no skipped transactions.)
  _Proposal accepted_
- Is the import undoable? (Proposal: no; it's recorded as one `Audit` entry with the
  report, like book creation. Storing before/after states for every imported entity
  would roughly double the book's size for an undo nobody needs; deleting the new book
  undoes it.)
  _Proposal accepted_
- Size limits? (Proposal: 512 MiB for the file and 2 GiB after decompression, as
  constants. A 100,000-transaction GnuCash XML book is roughly 100–200 MB uncompressed
  and about a tenth of that compressed.)
  _Proposal accepted_
- How does the file reach the core in web mode? (Proposal: a streamed upload endpoint
  returning an import-source token; desktop gets the token from a path; an ADR first if
  this changes a boundary. Now section 11.4.)
  _Proposal accepted_
- Where do test fixtures written by GnuCash come from? (Proposal: scripted with
  GnuCash's Python bindings for 3.x and 5.x, committed with the script; hand-edited
  copies for blocked and damaged cases. Now section 14.2.)
  _Proposal accepted_
- How is the GnuCash option "Use split action field for number" handled? (Proposal:
  import the fields as stored and note the option in the report. Now section 6.2.)
  _Proposal accepted_
