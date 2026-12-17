---
id: FEAT-IMPORT-BANK
title: Import bank statements (OFX/QFX, CAMT.053)
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-ACCOUNT,
    DOM-TRANSACTION,
    DOM-HISTORY,
    DOM-DATA-MODEL,
    NFR-SECURITY,
    NFR-PERFORMANCE,
    NFR-I18N,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    FEAT-ACCOUNTS,
    FEAT-REGISTER,
    FEAT-RECONCILE,
    FEAT-IMPORT-GNUCASH,
  ]
---

## Summary

The user picks **Import statement…** in an account, chooses a statement file downloaded
from their bank (OFX, QFX or CAMT.053), and sees every line of it in a **review table**
before anything is saved. Each line is either **new**, a **match** for a transaction
already in the account, or **already imported**. Matches show how sure KuduCash is ("3 of
4") and, on hover or focus, which criteria agreed and how the values differ. For a match
the user keeps their own transaction or takes the bank's version. A new line needs a
category from the user. Then **Import** saves the ready lines as one change that can be
undone in one step. Importing the same or an overlapping statement again adds nothing
twice.

CSV files are covered by FEAT-IMPORT-CSV, which plugs a column mapping into this flow as
one more file format.

## Context & motivation

README goal: "Everyday tasks (entering a transaction, categorising an import, reconciling
a statement) take few steps." Typing what the bank already knows is slow and error-prone.

GnuCash imports OFX/QFX and CAMT (via AqBanking) through its "generic import matcher":

- a line whose bank id (OFX `FITID`, stored as the split's `online_id`) is already in the
  account is skipped as a duplicate;
- otherwise each existing transaction in the account gets a score from amount, date and
  description, and the best one above a threshold is proposed as a match;
- the score is shown as coloured bars with no explanation, so the user can't tell _why_
  something was matched.

KuduCash keeps both layers, and improves on GnuCash in three ways:

- the score is shown as a number of matching criteria, and the details say which
  criteria matched and how the values differ;
- the user decides per match whether their own version or the bank's wins;
- the whole import is one undoable change (DOM-HISTORY-AC9).

KuduCash suggests the category of a new line from the book's past transactions
(FEAT-IMPORT-RULES): confident suggestions make the line ready, the others wait for the
user, and without a suggestion the user fills the category in.

## User stories

- As a user, I want to load my bank's statement file instead of typing each payment.
- As a user, I want to see every line before it's saved, and give each one a category.
- As a user who enters some payments by hand, I want those recognised in the statement,
  so they aren't added twice, and to choose whether my version or the bank's is kept.
- As a user, I want to know why KuduCash thinks two transactions are the same.
- As a user who downloads overlapping statements, I want lines I imported before to be
  skipped automatically.
- As a user, I want to undo an import in one step if I picked the wrong account or file.
- As a web-mode user, I want to upload a statement from my browser.

## Behaviour

### 1. Entry points and target account

1. **Import statement…** (`account.importStatement`) in the register toolbar, in the
   account's context menu in the sidebar, in the register's empty state (FEAT-REGISTER
   12.1, "Import…"), and in the palette. From a register or the sidebar, that account is
   the **target account**.
2. From the palette without a register, and from Overview's empty state (FEAT-OVERVIEW
   5.1), the flow asks for the target account first.
3. **Eligible target accounts** are non-placeholder accounts of kind `bank`, `cash`,
   `credit_card` or `loan`, in a currency.
   The command is unavailable elsewhere, with the explanation "Statements can be
   imported only into bank, cash, card and loan accounts in a currency."
4. **Drag and drop:** a file dropped on a window with an open book that is recognised as a
   statement (section 3) starts the flow with that file. The target account is the open
   register's account if it is eligible, otherwise the flow asks. GnuCash books keep
   starting FEAT-IMPORT-GNUCASH; other files keep the message of FEAT-BOOK-CREATE 4.4.
5. **Remembered statement account:** a statement names the bank account it belongs to (OFX
   `ACCTID`, CAMT IBAN or other `Id`). After an import, the target account remembers that
   identifier (`statement_ref`, section 10). When a file is chosen whose identifier is
   remembered by an eligible account, that account is proposed as the target, also when
   the flow started from another account; the user sees "This statement is for
   Checking." with **Use Checking** (primary) and **Keep Savings**.
6. **Import a statement…** (`import.statement`, `G` then `I`) is the sidebar's Import
   main area (UX-APP-SHELL 3.2.3), and is also in the palette and, on macOS, the File
   menu. It is available whenever a book is open. As with drag and drop (rule 4), the
   target account is the open register's account if it is eligible (rule 3), otherwise
   the flow asks for it first (rule 2). Unlike **Import statement…**, it is never
   unavailable because of the open view.

### 2. The flow

1. The import is a view in the main area (route `/accounts/:id/import`), like the
   reconcile view. Its parts:
   - **Choose file:** desktop **Choose file…** opens the native dialog via the `Platform`
     interface, filtered to `*.ofx`, `*.qfx`, `*.xml`, `*.camt`, with "All files"; web mode
     shows an upload field that also accepts a dropped file (ADR 0012).
   - **Review** (section 5), shown as soon as the file is read and matched.
   - **Result** (section 8).
2. The file is read and matched in the core. While that takes longer than 300 ms, progress
   and **Cancel** are shown (UX-PRINCIPLES P6). Nothing is written before **Import**.
3. **Only one statement per import.** If an OFX file holds several statements (several
   `STMTRS`/`CCSTMTRS`) or a CAMT file several `Stmt` elements, the user first picks one
   from a list showing each statement's account identifier, currency, date range and
   number of lines. Another statement of the same file is imported by running the flow
   again.
4. **Currency:** a statement whose currency (OFX `CURDEF`, CAMT `Acct/Ccy`, or the
   currency of its amounts if that is absent) differs from the target account's currency
   can't be imported into it: "This statement is in USD, but Checking is in EUR. Choose
   an account in USD." with **Choose another account**.
5. **Leaving** the view with decisions not yet imported (any category set, match changed,
   or line skipped) asks "Discard this import? The categories you chose will be lost."
   with **Discard** and **Keep working**. The review state is held for the current window
   (desktop) or session (web mode) only; it isn't saved in the book.

### 3. Recognising and reading the file

1. The format is detected from the content, never from the extension:
   - **OFX 1.x** (SGML): a header beginning with `OFXHEADER:100`, followed by an `<OFX>`
     element. Unclosed leaf elements are accepted, as OFX 1.x allows;
   - **OFX 2.x** (XML): an `<?OFX …?>` processing instruction and an `<OFX>` root;
   - **QFX** is OFX with additional Intuit elements, which are ignored;
   - **CAMT.053**: an XML `Document` whose namespace is
     `urn:iso:std:iso:20022:tech:xsd:camt.053.001.NN`, versions 02 to 13.
2. Anything else gets "KuduCash can't read this file. Choose an OFX, QFX or CAMT.053
   statement from your bank." A recognised file that can't be read gets "This statement
   couldn't be read. It may be damaged." Neither message shows file content. Once
   FEAT-IMPORT-CSV is implemented, a text file that is none of the above goes to its
   column mapping instead.
3. **Character encoding:** OFX 1.x follows its `ENCODING` and `CHARSET` headers
   (`USASCII`, `UTF-8`, Windows code page `1252`, ISO-8859-1); XML follows its declaration
   and defaults to UTF-8. Invalid sequences make the file unreadable.
4. **Limits:** at most **64 MiB** and **100,000 lines** per statement (constants). Beyond
   that: "This file is too large to import."

### 4. From statement line to import candidate

Every line of the chosen statement becomes an **import candidate** with a date, an
amount in the account's currency, a description, and optionally a number, a payment
text and a bank reference.

1. **Amount and sign:** the amount is stored debit-positive from the target account's
   point of view (DOM-TRANSACTION rule 9), so money into the account is positive.
   - OFX: `TRNAMT` as written (OFX signs it from the account holder's view). OFX allows
     `,` as the decimal separator: an amount without `.` and with exactly one `,` is read
     with it (`-42,50` → −42.50); an amount with both, or with several `,`, makes the file
     unreadable. The same applies to `LEDGERBAL`. `-42.50` in a
     checking account → −42.50 (money out). In a credit card account, a purchase
     `-19.99` → −19.99 (the amount owed grows); a payment `+300.00` → +300.00.
   - CAMT: `Amt` with `CdtDbtInd` `CRDT` → positive, `DBIT` → negative. A reversal
     (`RvslInd` true) is taken as its `CdtDbtInd` says.
   - An amount with more decimal places than the currency allows (`42.505` in EUR) makes
     the line a **problem** (rule 8). A zero amount is skipped and counted.
2. **Date:** the calendar date as written in the file, without time-zone conversion.
   OFX: the first 8 digits of `DTPOSTED` (`20261103120000[-5:EST]` → 2026-11-03). CAMT:
   `BookgDt/Dt`, or the date part of `BookgDt/DtTm`; if missing, `ValDt`. A date
   outside 1900-01-01 to 9999-12-31 makes the line a problem.
3. **Description:** the counterparty name; if empty, the start of the payment text.
   OFX: `NAME`, or `PAYEE/NAME`. CAMT: for a debit the creditor's name (`RltdPties/Cdtr`),
   for a credit the debtor's name (`RltdPties/Dbtr`), from the entry's only `TxDtls`.
   Whitespace runs become one space and the text is trimmed.
4. **Payment text:** OFX: `MEMO`. CAMT: `RmtInf/Ustrd` lines joined by spaces, or else
   `AddtlNtryInf`. It becomes the first line of the transaction's notes (7.1); the
   target account's split gets no memo (FEAT-REGISTER resolved question 21).
5. **Number:** OFX `CHECKNUM`, or else `REFNUM`. CAMT: none.
6. **Bank reference:** OFX `FITID`. CAMT `AcctSvcrRef` of the entry. The value
   `NOTPROVIDED` and empty values count as no reference.
7. **Batch entries:** a CAMT entry with several `TxDtls` (e.g. a collective direct debit)
   is **one** candidate with the entry's amount, because the account moved once. Its
   description is "{n} payments" (catalog text), and the counterparties and payment
   texts of each `TxDtls` go to the transaction's notes, one per line, after the payment
   text if there is one.
8. **Problems:** a line that breaks rules 1 or 2 is shown in the review with the reason
   and can't be imported; the other lines can. Texts longer than KuduCash allows are
   shortened as in FEAT-IMPORT-GNUCASH 5.7, with the full text in the transaction's
   notes, after the lines of rules 4 and 7.
9. **Not read:** pending entries (CAMT `Sts` other than `BOOK`/`Book`), OFX
   `<PENDING>`-style Intuit extensions, OFX investment statements (`INVSTMTRS`), and
   amounts in another currency carried as extra information (OFX `ORIGCURRENCY`, CAMT
   `InstdAmt`/`TxAmt`) beyond what rule 1 needs. Skipped entries are counted in the
   review summary ("4 pending payments weren't imported").
10. **Statement balance:** if the file states a closing balance (OFX `LEDGERBAL`, CAMT
    `Bal` of type `CLBD`) and its date, the review shows it (section 5.6).

### 5. The review table

1. A virtualised `KTable` with one row per candidate, ordered by date, then file order.
   Columns: **Status**, **Date**, **Description**, **Category**, **Amount** (with the
   money in/out convention of FEAT-REGISTER 4), and **Match**. The Description cell
   shows the line's payment text below the description, as the register shows notes
   (FEAT-REGISTER 3.1): in `text-muted`, a payment text of several lines as its first
   line ending in "…", with the full text in a tooltip and in the cell's accessible
   text.
2. **Statuses** (with icon and text, never colour alone):
   - **New:** no match. Needs a category before it can be imported, unless its category
     was suggested with confidence (FEAT-IMPORT-RULES 4.2).
   - **Match:** an existing transaction in the account is proposed (section 6). Ready
     with the choice **Keep mine** by default.
   - **Already imported:** an existing split in the account carries the same bank
     reference (section 6.1). Skipped; shown greyed out, filtered away by default.
   - **Skipped:** the user excluded the line (`Delete` or **Skip**). Restorable with
     **Include**.
   - **Problem:** can't be imported (section 4.8). The reason is shown in the row.
3. **Category** for a New line: the same `KCombobox` as the register's Category / account
   field (FEAT-REGISTER 5.2 item 4), including "Create category '…'", but listing only
   accounts in the target account's currency. A transfer to another account is chosen
   the same way. A New line starts with the category suggested by FEAT-IMPORT-RULES, or
   empty.
4. **Several lines at once:** rows can be multi-selected (`Shift`+arrows, `Space`,
   `Ctrl`/`Cmd`+click). **Set category…** (`K`) applies one category to every selected
   New line. **Skip** and **Include** also work on a selection.
5. **Filters:** All, Needs a category, Suggested (FEAT-IMPORT-RULES 4.6), Matches,
   Already imported, Skipped, Problems, each with its count. A text filter matches description and payment text.
6. **Summary bar:** "212 lines: 180 new, 25 matches, 7 already imported", "Ready to
   import: 195", the suggestion count of FEAT-IMPORT-RULES 4.7, money in and money out
   of the ready lines, and, when the file states a
   closing balance (section 4.10): "The statement says {balance} on {date}. After this
   import, Checking will be {balance} on that date." The second balance is computed in
   the core as if every ready line were imported. A difference is shown neutrally, not as
   an error, because lines may still need a category or be skipped on purpose.
7. **Import ready lines** (primary, `Ctrl`/`Cmd`+`Enter`): saves every ready line
   (section 7). Lines that aren't ready yet (New without a category) stay in the table
   for further work, so a long statement can be imported in portions. When nothing is
   ready, the button is disabled with "Give at least one line a category."
8. Rows can be opened (`Enter`) to see all the line's fields from the file, read-only.

### 6. Matching

Matching runs in the core when the file is read, against the target account's splits.

1. **Same bank reference:** a candidate whose bank reference equals the `bank_ref` of an
   existing split in the target account is **Already imported**. No score is shown. If
   two lines of the same file have the same reference, the second is **Skipped** with
   "Same bank reference as the line of {date}"; the user may include it.
2. **Candidates for a match:** existing splits in the target account that
   - have exactly the candidate's amount,
   - have a post date within **7 days** before or after the candidate's date (constant),
   - belong to a transaction that isn't voided, and
   - carry no `bank_ref` yet (for CSV lines, a `bank_ref` starting with `csv:` doesn't
     count if the file doesn't bring that reference itself and the split lies within the first
     and last date of the file's readable lines; FEAT-IMPORT-CSV 6.4).
3. **Criteria and score.** Each candidate split is compared on these criteria:

   | Criterion   | Matches when                                                                                                                            | Detail shown                                                                                     |
   | ----------- | --------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
   | Amount      | always (required by rule 2)                                                                                                             | "Same amount: −42.50"                                                                            |
   | Date        | same post date                                                                                                                          | "2 days apart: 03 Nov 2026 in the file, 05 Nov 2026 in KuduCash"                                 |
   | Description | both texts share a word of at least 3 letters, ignoring case, accents, digits and punctuation (NFR-I18N 8.3), or one contains the other | "'REWE SAGT DANKE 4711' in the file, 'REWE Markt' in KuduCash", with the shared word highlighted |
   | Number      | both have a number and they are equal                                                                                                   | "No number in the file" / "1043 in the file, 1044 in KuduCash"                                   |

   A criterion that one side can't provide (no number in the file or in KuduCash) is **not
   available**: it's listed in the details but doesn't count. The **score** is "{matching}
   of {available}", e.g. "3 of 4" or "2 of 3".

4. **Proposed match:** the candidate split with the highest score; on a tie the one with
   the closer date, then the earlier one in canonical order. Scores are compared by the
   share of matching criteria, then by the number of matching criteria: "2 of 2" is higher
   than "3 of 4", and "3 of 3" higher than "2 of 2". Every split that passes rule
   2 is proposed, whatever its score; the score tells the user how much to trust it.
5. **One to one:** an existing split is proposed for at most one line. Lines are assigned
   in order of their best score (highest first), then date difference, then file order;
   a line whose best split is taken gets its next best, or none.
6. **The Match column** shows the score as a badge ("3 of 4") with an accessible label
   ("3 of 4 criteria match"). Hovering it, or focusing it and pressing `Space`, opens an
   `KPopover` with:
   - the existing transaction: date, description, category and amount;
   - each criterion with a "matches" / "doesn't match" / "not available" icon and text,
     and the detail of rule 3;
   - **Other possible matches ({n})**, listing the other candidate splits with their
     scores, each selectable.
7. **Choices for a match** (in the row and in the popover):
   - **Keep mine** (default): the existing transaction stays as it is. Its split in the
     target account gets the line's bank reference and becomes `Cleared` (if it was
     `NotReconciled`).
   - **Use the bank's:** the existing transaction takes the line's date, description,
     number and notes (the payment text and the lines of section 4, rules 7 and 8), if
     the line has any. Fields the file doesn't provide stay as they are, and so do the
     memos of its splits. Its other
     splits, including the categories, stay unchanged, because the amount is identical.
     The split also gets the bank reference and `Cleared` as for Keep mine.
   - **Not a match:** the line becomes New and needs a category.
8. **Reconciled splits** can be matched, but only **Keep mine** is offered for them, and
   their reconcile state stays `Reconciled`.
9. **Transfers between own accounts** fall out of the same rules. Example: the Checking
   statement imports "Transfer to savings" −500.00 with category Savings; later the
   Savings statement has +500.00 two days later; it matches that transaction's Savings
   split ("3 of 3" or "2 of 3"), and **Keep mine** sets its bank reference without adding
   a second transaction.

### 7. Saving

1. **Import ready lines** runs one command, `import_bank_file`, that in one atomic write:
   - creates, for every ready New line, a transaction in the account's currency with the
     line's date, description, number and notes (section 4, rules 4, 7 and 8), and two
     splits: the target account's split (amount of the line, `Cleared`, its bank
     reference) and the category split with the opposite amount, both with an empty
     memo;
   - applies every match choice of section 6.7;
   - stores the statement's account identifier as the target account's `statement_ref`
     (section 1.5), replacing an earlier one.
2. New transactions get UUIDv7 ids and `entered_at` = the time of the import. Every
   transaction passes the domain validation of any save.
3. **History:** one `Command` entry with command `import_bank_file`, origin
   `Import(ofx)` or `Import(camt053)`, summary "Imported {n} transactions into
   {account}, matched {m}" (catalog text), and the changed and created entities.
   **Undo** reverts the whole import in one step: created transactions are removed, and
   matched transactions get back their earlier fields, reconcile state and empty bank
   reference (DOM-HISTORY-AC9).
4. If the book changed since the file was read in a way that affects a ready line (a
   matched transaction was edited or deleted, or a split now has the same bank
   reference), the import is refused with "Checking changed while you were reviewing.
   KuduCash checked the statement again." and the table is matched again, keeping every
   category the user set; categories that are still suggestions are suggested again
   (FEAT-IMPORT-RULES 4.8).

### 8. Result

1. After saving: "Import finished: 180 transactions added, 25 matched." (P3, no
   celebration), with **Undo** (as an `KToast` action, as elsewhere), **Show in
   register** and, if lines are left, **Continue reviewing (12 left)**.
2. When no lines are left, **Show in register** is primary and opens the target
   account's register with the new transactions visible (the latest date).

### 9. Safety and the source file

1. The file is opened read-only and never changed. In web mode the upload follows ADR
   0012 and is deleted when the review ends, is discarded, or the session ends.
2. **Untrusted input (NFR-SECURITY):** XML and SGML readers refuse DTDs and entity
   declarations, never fetch anything, and limit nesting depth. No file content
   (names, payment texts, amounts, IBANs) is logged; logs carry counts, phases and error
   codes only.

### 10. Data model and domain amendments

Applied with the acceptance of this spec; pre-MVP, the schema is edited in place without
a migration.

1. **DOM-TRANSACTION rule 2:** a split gains `bank_ref`: optional text, 1–255 characters,
   the bank's reference for the statement line it came from or was matched with. It has
   no effect on balances. Editing a transaction keeps it; duplicating a transaction
   (FEAT-REGISTER `transaction.duplicate`) and QuickFill don't copy it.
2. **DOM-DATA-MODEL 2.6 `split`:** nullable column `bank_ref` TEXT, and an index on
   (`account_id`, `bank_ref`) where `bank_ref` is not null. No unique constraint (section
   6.1 lets the user include a repeated reference).
3. **DOM-ACCOUNT rule 1 and DOM-DATA-MODEL `account`:** an account gains
   `statement_ref`: optional text, up to 64 characters, the account identifier last seen
   in an imported statement. It's shown, editable and clearable in the account's edit
   dialog in expert mode as "Statement account number" (FEAT-ACCOUNTS).
4. **Glossary:** _Import candidate_: a statement line being reviewed before import
   (`ImportCandidate`, UI: "line"); _Bank reference_: the bank's id of a statement line,
   kept on the split (`bank_ref`, UI expert: "Bank reference"); _Match_: an existing
   transaction proposed as the same as an import candidate (`ImportMatch`, UI: "Match").
5. **FEAT-REGISTER 12.1, FEAT-OVERVIEW 5.1:** "Import…" and the "or import a bank
   statement" text appear once this spec is implemented.
6. **FEAT-IMPORT-GNUCASH:** GnuCash's online id of a split becomes that split's
   `bank_ref` (section 6.2 gains the field; see resolved questions), and section 10.1 no
   longer lists online ids as not imported; GnuCash's other import matching data stays
   not imported. FEAT-IMPORT-GNUCASH moves back to `accepted` until this is built.

### 11. Commands

| Id                                                        | Label                                    | Shortcut                    | Context                                                    |
| --------------------------------------------------------- | ---------------------------------------- | --------------------------- | ---------------------------------------------------------- |
| `account.importStatement`                                 | Import statement…                        | —                           | Eligible account selected or register open; palette always |
| `import.setCategory`                                      | Set category…                            | `K`                         | Review, New lines selected                                 |
| `import.skip` / `import.include`                          | Skip / Include                           | `Delete` / `Shift`+`Delete` | Review, lines selected                                     |
| `import.keepMine` / `import.useBank` / `import.notAMatch` | Keep mine / Use the bank's / Not a match | `1` / `2` / `3`             | Review, Match line selected                                |
| `import.acceptSuggestion`                                 | Accept suggestion                        | `A`                         | Review, lines with a suggested category selected           |
| `import.commit`                                           | Import ready lines                       | `Ctrl`/`Cmd`+`Enter`        | Review, at least one line ready                            |

## Acceptance criteria

- **FEAT-IMPORT-BANK-AC1**: Given the Checking register (bank, EUR), when **Import
  statement…** is chosen, then the import view opens for Checking with **Choose file…**
  on desktop and an upload field in web mode. Given a Groceries category or a
  `investment` account selected, then the command is unavailable with the explanation of
  section 1.3.
- **FEAT-IMPORT-BANK-AC2**: Given an OFX 1.x file (SGML, `CHARSET:1252`), an OFX 2.x file,
  a QFX file and CAMT.053 files of versions 001.02, 001.08 and 001.13 describing the same
  12 lines, when each is read, then the 12 candidates have identical dates, amounts,
  descriptions and payment texts, and the bank references come from `FITID` or `AcctSvcrRef`.
- **FEAT-IMPORT-BANK-AC3**: Given a PDF, an `.kuducash` book, a CAMT.052 file and a CSV file
  (before FEAT-IMPORT-CSV), then each gets "KuduCash can't read this file…"; a truncated
  CAMT.053 file gets "This statement couldn't be read…", and nothing is shown or saved.
- **FEAT-IMPORT-BANK-AC4**: Given OFX lines `TRNAMT -42.50` and `+1200.00` in Checking,
  and `-19.99` and `+300.00` in a credit card account, then the candidates are −42.50
  (money out), +1,200.00 (money in), −19.99 (the card owes more) and +300.00 (a payment
  to the card). Given CAMT entries 42.50 `DBIT` and 1200.00 `CRDT`, then −42.50 and
  +1,200.00.
- **FEAT-IMPORT-BANK-AC5**: Given `DTPOSTED` `20261103230000[-5:EST]`, then the date is
  2026-11-03 on machines set to UTC, Europe/Berlin and Pacific/Auckland. Given a CAMT
  entry with `BookgDt/Dt` 2026-11-03 and `ValDt` 2026-11-04, then the date is
  2026-11-03; without `BookgDt`, 2026-11-04.
- **FEAT-IMPORT-BANK-AC6**: Given a CAMT debit with creditor "REWE Markt GmbH" and
  `Ustrd` "REWE SAGT DANKE" / "4711", then the description is "REWE Markt GmbH" and the
  payment text "REWE SAGT DANKE 4711". Given an OFX line without `NAME` but with `MEMO`
  "Card fee", then the description is "Card fee".
- **FEAT-IMPORT-BANK-AC7**: Given a CAMT entry of −89.40 with three `TxDtls`, then it is
  one candidate of −89.40 with description "3 payments", and after import the
  transaction's notes list the three counterparties and payment texts.
- **FEAT-IMPORT-BANK-AC8**: Given a line `42.505` EUR and a line dated 1899-12-31, then
  both show as Problem with their reason and aren't imported, while the other lines
  import. Given a zero amount and two CAMT entries with `Sts` `PDNG`, then they aren't
  shown, and the summary counts them.
- **FEAT-IMPORT-BANK-AC9**: Given a USD statement and the EUR account Checking, then the
  currency message of section 2.4 appears and no review is shown.
- **FEAT-IMPORT-BANK-AC10**: Given an OFX file with two statements, then the user picks
  one from a list with account identifier, currency, date range and line count, and only
  its lines are reviewed.
- **FEAT-IMPORT-BANK-AC11**: Given a statement for IBAN DE89370400440532013000 imported
  into Checking, when another file for that IBAN is chosen from the Savings register,
  then "This statement is for Checking." with **Use Checking** and **Keep Savings** is
  shown.
- **FEAT-IMPORT-BANK-AC12**: Given a statement of 5 lines, none matching, then all 5 are
  New with an empty category, **Import ready lines** is disabled with "Give at least one
  line a category.", and after giving 3 of them Groceries via multi-select and **Set
  category…**, the summary reads "Ready to import: 3".
- **FEAT-IMPORT-BANK-AC13**: Given 3 of 5 lines ready, when **Import ready lines** is
  pressed, then 3 transactions exist in Checking (each with splits Checking and
  Groceries, the Checking split `Cleared` with the line's bank reference), the 2 other
  lines remain in the table, and the result offers **Continue reviewing (2 left)**.
- **FEAT-IMPORT-BANK-AC14**: Given a statement imported fully, when the same file is
  chosen again, then every line is Already imported and nothing is ready. Given a second
  statement overlapping it by 10 days, then the overlapping lines are Already imported
  and only the later ones are New.
- **FEAT-IMPORT-BANK-AC15**: Given an existing Checking transaction 2026-11-05 "REWE
  Markt" −42.50 (number 1043) and a line 2026-11-03 "REWE SAGT DANKE 4711" −42.50
  (number 1043), then the line is a Match with "3 of 4", and the details show Amount
  matches, Date "2 days apart: 03 Nov 2026 in the file, 05 Nov 2026 in KuduCash" doesn't
  match, Description matches with "REWE" highlighted, Number matches. Without the
  numbers, the score is "2 of 3" and Number is "not available".
- **FEAT-IMPORT-BANK-AC16**: Given an existing transaction −42.50 dated 8 days before the
  line, or −42.51 on the same date, or voided, or whose split already has a bank
  reference, then the line is New, not a Match.
- **FEAT-IMPORT-BANK-AC17**: Given two existing −9.99 transactions on 2026-11-01 and
  2026-11-04 and one line −9.99 on 2026-11-03, then the 2026-11-04 transaction is
  proposed (closer date), and the popover lists the other under "Other possible matches
  (1)", selectable. Given two lines −9.99 on 2026-11-01 and 2026-11-04 and those two
  transactions, then each line gets the transaction of its own date.
- **FEAT-IMPORT-BANK-AC18**: Given a Match with **Keep mine**, when imported, then the
  existing transaction's date, description and splits are unchanged, its Checking split
  is `Cleared` with the line's bank reference, and no transaction was added.
- ~~**FEAT-IMPORT-BANK-AC19**: Given an existing transaction 2026-11-05 "REWE Markt" split
  into Groceries 30.00 and Household 12.50, matched by a line 2026-11-03 "REWE Markt
  GmbH" memo "REWE SAGT DANKE 4711", when **Use the bank's** is imported, then its date
  is 2026-11-03, its description "REWE Markt GmbH", its Checking memo "REWE SAGT DANKE
  4711", and Groceries 30.00 and Household 12.50 are unchanged.~~ (retired: the payment text goes into the notes, FEAT-REGISTER resolved
  question 21; replaced by AC32)
- **FEAT-IMPORT-BANK-AC20**: Given a match whose existing split is `Reconciled`, then
  only **Keep mine** and **Not a match** are offered, and after import the split is
  still `Reconciled` with the bank reference set.
- **FEAT-IMPORT-BANK-AC21**: Given a Match set to **Not a match**, then the line is New
  with an empty category, and after giving it a category and importing, a new
  transaction exists next to the earlier one.
- **FEAT-IMPORT-BANK-AC22**: Given "Transfer to savings" −500.00 imported into Checking
  with category Savings, when a Savings statement with +500.00 two days later is
  imported with **Keep mine**, then Savings has one transaction for it, whose Savings
  split carries the Savings line's bank reference.
- **FEAT-IMPORT-BANK-AC23**: Given an import of 180 new and 25 matched lines, then the
  history has one entry "Imported 180 transactions into Checking, matched 25" with origin
  `Import(ofx)`, and one **Undo** removes the 180 transactions and restores the 25
  matched ones exactly (fields, reconcile states, no bank reference).
- **FEAT-IMPORT-BANK-AC24**: Given a review with a Match, when the matched transaction is
  deleted in another window before **Import ready lines**, then the import is refused
  with "Checking changed while you were reviewing…", the line becomes New, and the
  categories set on other lines are kept.
- **FEAT-IMPORT-BANK-AC25**: Given a CAMT file with closing balance 1,234.56 on
  2026-11-30, then the summary shows it next to Checking's balance on 2026-11-30 as if
  the ready lines were imported, and the second figure updates when a line is skipped.
- **FEAT-IMPORT-BANK-AC26**: Given a review with categories set, when the user navigates
  away, then "Discard this import?…" asks first; **Keep working** stays, **Discard**
  leaves and nothing is saved. In web mode, after **Discard** or the session ending, the
  uploaded file no longer exists on the server.
- **FEAT-IMPORT-BANK-AC27**: Given the file's same `FITID` on two lines, then the second
  is Skipped with "Same bank reference as the line of {date}", and **Include** makes it
  New.
- **FEAT-IMPORT-BANK-AC28**: Given an XML statement with a `<!DOCTYPE>` and an entity
  declaration, then it is refused as unreadable and nothing is fetched. Given a file of
  65 MiB, then "This file is too large to import." Given any import, the captured logs
  contain none of the fixture's names, payment texts, amounts or IBANs.
- **FEAT-IMPORT-BANK-AC29**: Given a statement of 10,000 lines and the NFR-PERFORMANCE
  reference book, then the review shows within seconds with progress and Cancel, the
  table scrolls smoothly (virtualised), and importing all lines takes seconds, not
  minutes (NFR-PERFORMANCE 2.2).
- **FEAT-IMPORT-BANK-AC30**: Given the review, then every action (choosing a file,
  setting categories, multi-select, opening the match details and choosing another
  match, skip, include, import, undo) works with the keyboard only; statuses and match
  results are conveyed by text, not colour alone; and no plain-mode forbidden term
  appears (UX-PRINCIPLES).
- **FEAT-IMPORT-BANK-AC31**: Given a transaction with a bank reference, when it is
  duplicated in the register or used for QuickFill, then the new transaction's split has
  no bank reference. Given it is edited, then the reference is kept.
- **FEAT-IMPORT-BANK-AC32**: Given an existing transaction 2026-11-05 "REWE Markt" split
  into Groceries 30.00 and Household 12.50, whose Checking split has the memo "card", matched
  by a line 2026-11-03 "REWE Markt GmbH" with payment text "REWE SAGT DANKE 4711", when
  **Use the bank's** is imported, then its date is 2026-11-03, its description "REWE Markt
  GmbH", its notes "REWE SAGT DANKE 4711", its Checking memo still "card", and Groceries
  30.00 and Household 12.50 are unchanged.
- **FEAT-IMPORT-BANK-AC33**: Given a New line "REWE Markt GmbH" −42.50 with payment text
  "REWE SAGT DANKE 4711" and category Groceries, when it is imported, then the
  transaction's notes are "REWE SAGT DANKE 4711" and both splits have an empty memo. Given
  a CAMT batch entry with `AddtlNtryInf` "Collective debit" and three `TxDtls`, then its
  notes start with "Collective debit", followed by one line per `TxDtls`.
- **FEAT-IMPORT-BANK-AC34**: Given a New line "REWE Markt GmbH" with payment text "REWE
  SAGT DANKE 4711", when the review table shows it, then its Description cell shows
  "REWE Markt GmbH" with "REWE SAGT DANKE 4711" below it. Given a line whose payment
  text is "Collective debit" followed by a second line, then the cell shows "Collective
  debit…" and the full text in its tooltip. Given a line without payment text, then the
  cell shows only the description. The Category field and the target account dialog
  list accounts as tree options (FEAT-REGISTER-AC46).
- **FEAT-IMPORT-BANK-AC35**: Given an open book showing Overview, when the sidebar's
  **Import** is clicked or `G` then `I` is pressed, then the target account dialog
  opens, and choosing Checking opens the import view for Checking. Given the Checking
  register, then the import view opens for Checking directly. Given the Groceries
  register, then the target account dialog opens, and **Import** in the sidebar is
  enabled.

## UX notes

- Copy (English source): "Import statement", "Choose file…", statuses "New", "Match",
  "Already imported", "Skipped", "Problem"; "Keep mine", "Use the bank's", "Not a
  match"; "{matching} of {available}" and "{matching} of {available} criteria match";
  "Other possible matches ({n})"; "Set category…"; "Import ready lines"; "Give at least
  one line a category."; "Ready to import: {n}"; "The statement says {balance} on
  {date}. After this import, {account} will be {balance} on that date."; "Import
  finished: {n} transactions added, {m} matched."; "Continue reviewing ({n} left)";
  "Discard this import? The categories you chose will be lost."
- **Plain mode:** "Category" and "Money in / Money out", "Cleared" only as the register
  already uses it. **Expert mode** adds a Number column, the bank reference in the line
  details, and "Transfer" as the column label.
- **Match badge:** an `KBadge` with the number, neutral tone; no traffic-light colours,
  since a low score isn't an error. The popover is reachable by keyboard and closes with
  `Esc`, returning focus to the badge.
- **Empty states:** a statement with no lines: "This statement has no transactions." A
  statement whose lines are all Already imported: "Everything in this statement is
  already in Checking." with **Choose another file**.
- **Errors:** not a statement, unreadable, too large, wrong currency, book changed,
  disconnected (web; the review stays, Import is disabled until the connection is back).
  Each says what to do next (P8).
- **Large data:** virtualised table, filter counts visible without scrolling, progress
  for reading, matching and saving beyond 2 s.

## Out of scope

- CSV files and column mappings (FEAT-IMPORT-CSV), including GnuCash CSV import presets.
- Suggesting or learning categories (FEAT-IMPORT-RULES, which amends sections 5 and 7).
- Splitting a line across several categories during review (split it in the register
  afterwards).
- Categories in another currency than the target account.
- Online banking (HBCI/FinTS, OFX Direct Connect, PSD2 APIs).
- QIF, MT940, CAMT.052 and CAMT.054, and ZIP archives of several CAMT files.
- OFX investment statements and security transactions.
- Pre-filling or finishing a reconciliation from the statement (FEAT-RECONCILE).
- Saving a review in progress in the book.
- Importing into several accounts in one go.

## Open questions

None.

## Resolved questions

- **Match date window.** (Proposal: ±7 days, a constant, not a preference. Card
  payments are often booked 1–3 days after the purchase; a week also covers weekends
  and holidays.)
  _Proposal accepted_
- **Description similarity.** Section 6.3 uses "shares a word of at least 3 letters or
  one contains the other" so the rule is exact and testable. (Proposal: as written;
  a fuzzier measure can come with FEAT-IMPORT-RULES.)
  _Proposal accepted_
- **Every candidate split is proposed, whatever its score** (section 6.4); GnuCash uses a
  threshold. With amount and date window already required, a weak match is still worth
  showing, and the score tells the user how sure it is. (Proposal: no threshold.)
  _Proposal accepted_
- **Imported and matched splits become `Cleared`** (sections 6.7, 7.1), as in GnuCash,
  because the bank has confirmed them. (Proposal: as written.)
  _Proposal accepted_
- **CAMT batch entries** become one candidate (section 4.7), matching what the account
  statement shows. (Proposal: as written; splitting a batch into its payments can come
  later.)
  _Proposal accepted_
- **Date for CAMT:** booking date, falling back to value date (section 4.2). (Proposal:
  as written; the booking date is what the bank's statement lists.)
  _Proposal accepted_
- **Partial import** (section 5.7): importing the ready lines and keeping the rest in
  review, as separate undo steps. (Proposal: as written; a long first statement
  shouldn't have to be categorised in one sitting.)
  _Proposal accepted_
- **Review state not saved in the book** (section 2.5). Leaving asks before discarding;
  the bank references make starting again cheap. (Proposal: as written.)
  _Proposal accepted_
- **Eligible accounts** are the reconcilable ones (section 1.3). (Proposal: as written.)
  _Proposal accepted_ — refined by the next entry.
- **Eligible accounts are a kind list, not the reconcilable accounts.** FEAT-RECONCILE 1.1
  also allows `investment`, `receivable`, `payable` and `other` accounts in a currency,
  which AC1 refuses. (Proposal: drop the reference to FEAT-RECONCILE from section 1.3.)
  _Proposal accepted_
- **`statement_ref` stored in plain text in the book.** Account numbers are financial
  data, but the book is encrypted by default (ADR 0010) and the identifier is needed to
  propose the account. (Proposal: as written.)
  _Proposal accepted_
- **Limits** of 64 MiB and 100,000 lines (section 3.4). Bank statements are small; a
  year of daily use is a few hundred lines. (Proposal: as written.)
  _Proposal accepted_
- **Use the bank's on a reconciled split** isn't offered (section 6.8), because
  overwriting reconciled data would change a finished reconciliation. (Proposal: as
  written.)
  _Proposal accepted_
- **Carry GnuCash's online ids over.** GnuCash stores the OFX `FITID` of an imported
  line as the split's `online_id` (in older books, on the transaction). FEAT-IMPORT-GNUCASH
  currently skips it (section 10.1). Without it, the first statement imported after
  switching from GnuCash can only be matched by score, so lines already imported in
  GnuCash show as Match instead of Already imported. (Proposal: amend
  FEAT-IMPORT-GNUCASH as in section 10.6: a split's `online_id`, or else its
  transaction's when the transaction has exactly one split in an eligible account,
  becomes that split's `bank_ref`, shortened to 255 characters as an adjustment; an
  AC is added there: "Given a split with `online_id` `20261103-0042`, when imported,
  then its `bank_ref` is `20261103-0042`, and importing an OFX file with that `FITID`
  into the account shows the line as Already imported.")
  _Proposal accepted_
- **How are scores compared?** "2 of 2" and "3 of 4" can be compared by ratio or by the
  number of matching criteria. (Proposal: by ratio, then by the number of matching
  criteria, then the tie-breaks of 6.4; stated in 6.4.)
  _Proposal accepted_
- **OFX amounts with a decimal comma.** OFX 1.x allows `,` as the decimal separator, and
  some European banks use it. (Proposal: in OFX files only, accept exactly one `,` as the
  decimal separator when the amount has no `.`; anything with both, or with thousands
  separators, stays unreadable; stated in 4.1.)
  _Proposal accepted_
- Is the bank's transaction id stored? (Decision: yes, as `bank_ref` on the split when
  the file has one, for exact duplicate detection; otherwise matching falls back to a
  score over amount, date, description and number.)
  _Decided_
- How are new lines categorised without a rule engine? (Decision: every new line starts
  with an empty category and the user fills it in; FEAT-IMPORT-RULES will pre-fill the
  same column later.)
  _Decided_
- What happens when a line matches a transaction entered by hand? (Decision: the user
  chooses per match between keeping their version, which only gains the bank reference,
  and taking the bank's version of the fields the file provides.)
  _Decided_
- How is the match score shown? (Decision: as the number of matching criteria, with the
  details of each criterion, including how the values differ, on hover or focus.)
  _Decided_
- Are GnuCash CSV import presets imported? (Decision: no; recreating a mapping in KuduCash
  is little effort and doesn't justify the complexity.)
  _Decided_
- One spec or several? (Decision: CSV import and its column mapping are a separate spec,
  FEAT-IMPORT-CSV, that plugs into this flow.)
  _Decided_
- Where does the payment text go? (Decision: into the first line of the transaction's
  notes, not the target split's memo, because the register shows the notes below the
  description and memos only in the expanded row; FEAT-REGISTER resolved questions 19
  and 21. Section 4 rules 4, 7 and 8, section 6.7, section 7.1, AC2 and AC6 amended; AC19
  retired for AC32; AC33 added.)
  _Decided_
- Is the payment text shown in the review? (Decision: yes, below the description as the
  register shows notes, because the payment text often says what a payment was for
  when the counterparty doesn't. Section 5 item 1 amended; AC34 added. The Category
  field and the target account dialog use tree options, FEAT-REGISTER resolved question
  25.)
  _Decided_
- How does the sidebar's Import main area (UX-APP-SHELL 3.2.3) relate to this import?
  (Decision: it runs a global **Import a statement…** command, section 1.6: the open
  eligible account, otherwise the target account dialog. AC35 added.)
  _Decided_
