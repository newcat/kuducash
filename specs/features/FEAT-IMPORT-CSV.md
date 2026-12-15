---
id: FEAT-IMPORT-CSV
title: "Import CSV statements: column layout per account"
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
    FEAT-IMPORT-BANK,
  ]
---

## Summary

Many banks offer their statements only as CSV, and every bank lays out its CSV
differently. When the user chooses a CSV file in the statement import of
FEAT-IMPORT-BANK, KuduCash shows a **Columns** step: a live preview of the file where the
user says which column holds the date, the amount, the description and so on, and how
dates and numbers are written. KuduCash guesses the file settings (encoding, separator,
lines to skip, date and number format) so that usually only the columns need assigning.
The **layout** is saved with the account, and the next CSV file from the same bank goes
straight to the review. From there on, everything works as in FEAT-IMPORT-BANK: review,
matching, categories, import and undo.

## Context & motivation

CSV has no standard for bank statements. German banks write `;`-separated files in
Windows-1252 with a preamble of account details, dates as `03.11.2026` and amounts as
`-1.234,56`; others use UTF-8, commas, ISO dates, or separate "money in" and "money out"
columns. Some mark the direction in an extra column (`S`/`H`, `DR`/`CR`).

GnuCash's CSV importer handles this with an assistant of several pages and named presets
that aren't tied to an account. KuduCash puts all settings on one screen with a live
preview, ties the saved layout to the account it was used for, and reuses it
automatically. GnuCash presets are not imported (FEAT-IMPORT-BANK, resolved questions).

CSV files carry no bank reference, so re-importing an overlapping file would rely on
score matching alone. KuduCash derives a reference from the row's content instead
(section 6), so overlapping CSV files behave like OFX and CAMT files.

## User stories

- As a user whose bank only offers CSV, I want to import it like any other statement.
- As a user, I want to tell KuduCash once how my bank's CSV is laid out, and not again.
- As a user, I want to see right away whether KuduCash reads my file correctly, before I
  review any line.
- As a user who downloads overlapping CSV exports, I want lines imported before to be
  skipped.

## Behaviour

### 1. Place in the import flow

1. In the statement import (FEAT-IMPORT-BANK section 2), a chosen file that isn't an
   OFX, QFX or CAMT.053 statement and is readable as text (section 2.1) is treated as
   CSV. This replaces the "can't read this file" message of FEAT-IMPORT-BANK 3.2 for
   such files; binary files keep it.
2. If the target account has a **saved layout** that fits the file (section 5.2), the
   review opens directly, with "Read with the saved layout for Checking." and **Change
   columns…**, which opens the Columns step.
3. Otherwise the **Columns** step (section 3) opens, pre-filled with the saved layout if
   there is one (with "This file looks different from the last one for Checking."), or
   else with the guesses of section 4.
4. **Continue** in the Columns step reads every row with the layout, then the review of
   FEAT-IMPORT-BANK section 5 follows, with matching per FEAT-IMPORT-BANK section 6.
   **Back** from the review returns to the Columns step, keeping the categories set so
   far for lines that are still read the same way.
5. FEAT-IMPORT-BANK's rules about one statement per import and currency apply: a CSV file
   is one statement in the target account's currency (section 2.6).

### 2. File settings

1. **Encoding:** UTF-8 (with or without BOM), UTF-16 LE/BE (with BOM), Windows-1252,
   ISO-8859-1 and ISO-8859-15. A file is readable as text if it decodes without error in
   one of them and contains no NUL characters outside UTF-16.
2. **Separator:** comma, semicolon, tab or `|`.
3. **Quotes:** fields may be enclosed in double quotes; `""` inside quotes is one quote,
   and quoted fields may contain the separator and line breaks (RFC 4180). Line endings
   CRLF, LF and CR are accepted.
4. **Lines to skip at the top** (0–50) and **at the bottom** (0–50): for a bank's
   preamble (account number, period) and closing lines (totals). Empty lines are ignored
   everywhere and don't count.
5. **First row is a header:** the first row after the skipped lines names the columns. It
   isn't imported, and its texts are shown as column names in the preview.
6. **Currency:** none to choose. Amounts are in the target account's currency. If a
   column is assigned the role Currency (section 3.2), a row whose value isn't the
   account's ISO code (ignoring case and surrounding spaces) is a problem: "This line is
   in USD, but Checking is in EUR."

### 3. Columns step

1. One screen with the file settings on top and a **preview** below: the first 50 data
   rows as a table, with the column names (from the header, otherwise "Column 1",
   "Column 2", …). Each column has a role picker in its header. Below the preview, the
   **result** of the first 50 rows as they would appear in the review: date, description,
   amount (money in / money out), payment text. Every change updates both at once.
2. **Roles:**

   | Role           | Required                               | Several columns                          | Meaning                                                     |
   | -------------- | -------------------------------------- | ---------------------------------------- | ----------------------------------------------------------- |
   | Date           | yes                                    | no                                       | Post date (section 3.4)                                     |
   | Amount         | one of the three amount forms (rule 3) | no                                       | Signed amount                                               |
   | Money in       |                                        | no                                       | Amount received                                             |
   | Money out      |                                        | no                                       | Amount paid                                                 |
   | Direction      |                                        | no                                       | Marks a row as money in or money out (rule 3)               |
   | Description    | no                                     | yes, joined with a space in column order | Description of FEAT-IMPORT-BANK 4.3                         |
   | Payment text   | no                                     | yes, joined with a space in column order | Payment text of FEAT-IMPORT-BANK 4.4                        |
   | Number         | no                                     | no                                       | Number                                                      |
   | Bank reference | no                                     | no                                       | The bank's id of the row, if the file has one (section 6.1) |
   | Balance        | no                                     | no                                       | Account balance after the row (section 7)                   |
   | Currency       | no                                     | no                                       | Section 2.6                                                 |
   | Ignore         | —                                      | yes                                      | Default for every column                                    |

3. **Amount forms**, exactly one of:
   - **Amount**: one signed column. **Reverse signs** (checkbox, default off) is for banks
     that show money out as positive, e.g. card statements listing purchases as `19.99`.
   - **Money in + Money out**: two columns, each holding an unsigned amount or nothing.
     A row with both filled with non-zero amounts, or neither, is a problem. Signs in
     these columns are ignored (`-42.50` in Money out is money out).
   - **Amount + Direction**: an unsigned amount and a column whose values mean money in
     or money out. The user types the value that means **money in** (e.g. `H`, `CR`,
     `Haben`) and the one that means **money out** (e.g. `S`, `DR`, `Soll`), compared
     ignoring case and surrounding spaces. Any other value makes the row a problem.

   The amount sign then follows FEAT-IMPORT-BANK 4.1: money in is positive.

4. **Date format:** one of `YYYY-MM-DD`, `DD.MM.YYYY`, `DD/MM/YYYY`, `MM/DD/YYYY`,
   `DD-MM-YYYY`, `YYYYMMDD`, `DD.MM.YY`, `DD/MM/YY`, `MM/DD/YY`. Day and month may have one
   or two digits. A time after the date (`03.11.2026 14:05`) is ignored. A two-digit year
   _yy_ is 20*yy*, unless that is more than one year after today, then 19*yy* (in 2026:
   `27` → 2027, `28` → 1928).
5. **Number format:** decimal separator `.` or `,`. Accepted around the digits: the
   other one of `.` and `,`, spaces, no-break spaces and `'` as thousands separators; a
   leading `+`, `-` or `−` (U+2212); a trailing `-` (`42,50-`); parentheses for negative
   (`(42.50)`); and a currency symbol or the account's ISO code before or after. Anything
   else is a problem. More decimals than the currency allows is a problem
   (FEAT-IMPORT-BANK 4.1).
6. **Problems in the preview:** a cell that can't be read with the current settings is
   marked in the result rows, with the reason in text ("'31.02.2026' isn't a valid date
   in the format DD.MM.YYYY"). A line above the preview counts them: "3 of 214 lines
   can't be read with these settings." The user may continue anyway; those lines become
   Problem lines in the review (FEAT-IMPORT-BANK 4.8).
7. **Continue** is enabled once the Date role and a complete amount form are assigned.
   Otherwise it says what's missing: "Choose the column with the date." / "Choose the
   column with the amount, or the columns for money in and money out."
8. A row with fewer columns than the header (or the first row, without header) is a
   problem; extra columns beyond it are ignored.

### 4. Guessing the file settings

When no saved layout applies, KuduCash fills in guesses, computed in the core from the
file. The user can change every one.

1. **Encoding:** from a BOM; otherwise UTF-8 if the file is valid UTF-8; otherwise
   Windows-1252.
2. **Separator:** the one of section 2.2 that splits the most lines into the same number
   (at least two) of fields, quotes respected.
3. **Lines to skip at the top:** the lines before the first run of at least 5
   consecutive lines with that same number of fields. **Header:** on, if the first row
   of that run has no cell readable as a date or an amount while the rows below it do.
4. **Date format:** among the formats of section 3.4, those under which every non-empty
   cell of some column reads as a date. If several remain (`03/11/2026` fits both
   `DD/MM/YYYY` and `MM/DD/YYYY`), the one matching the user's date format setting
   (NFR-I18N), otherwise the first in the list of 3.4, and the picker shows "Check the
   date format: several fit this file."
5. **Decimal separator:** the one under which the most cells of the file's numeric
   columns read as amounts with at most two decimals; on a tie, the one of the user's
   number format (NFR-I18N).
6. **Roles are not guessed**: every column starts as Ignore. Header texts differ by bank
   and language, and a wrong guess is worse than a quick choice.

### 5. Saved layouts

1. **Continue** in the Columns step doesn't save anything. The layout is saved with the
   import: the `import_bank_file` command (FEAT-IMPORT-BANK 7.1) also stores the layout
   used as the target account's **CSV layout**, replacing an earlier one. Undoing the
   import restores the earlier layout.
2. **A saved layout fits** a file when, with the saved file settings, the file splits into
   the saved number of columns, and, if the layout has a header, the header texts equal
   the saved ones (ignoring case and surrounding spaces). A layout without a header fits
   when every row has the saved number of columns.
3. A layout contains the file settings of section 2, the roles of section 3.2 with the
   column positions and (with a header) the header texts, the amount form with Reverse
   signs or the direction values, the date format and the decimal separator.
4. **Expert mode:** the account's edit dialog (FEAT-ACCOUNTS) shows "CSV layout: saved"
   with **Forget layout**, which removes it (undoable).

### 6. Bank reference for CSV lines

1. If a column has the role **Bank reference**, its non-empty values are the lines' bank
   references, as in FEAT-IMPORT-BANK 4.6.
2. Otherwise each line gets a **derived reference**: `csv:` followed by the first 32 hex
   digits of the SHA-256 of its date (ISO), amount (canonical decimal), description,
   payment text, number and balance (each as read, joined with U+001F), then `#` and the
   line's **occurrence**: 1 for the first line in the file with these same values on that
   date, 2 for the second, and so on. Example: two identical coffee purchases of −3.20
   on the same day become `csv:…#1` and `csv:…#2`.
3. With derived references, re-importing the same file, or a file that overlaps it by
   whole days, shows the overlapping lines as **Already imported** (FEAT-IMPORT-BANK
   6.1).
4. If the bank later changes a line's text, its derived reference changes too. The line
   is then matched by score against the earlier one (FEAT-IMPORT-BANK 6.2 requires a
   candidate split without `bank_ref`, so FEAT-IMPORT-BANK 6.2 is amended: a split whose
   `bank_ref` starts with `csv:` remains a match candidate for CSV lines, provided its
   reference is not one of this file's own lines' references and its post date lies
   between the first and last date of the file's readable lines).

### 7. Statement balance

1. If a column has the role **Balance**, the balance of the line with the latest date
   (the last such line in file order on a tie) is the statement's closing balance on
   that date (FEAT-IMPORT-BANK 4.10), read with the same number format, in the account's
   sign convention (money in raises it). With **Reverse signs**, the balance is reversed
   too.

### 8. Limits, safety and logs

1. The limits, upload handling and logging rules of FEAT-IMPORT-BANK sections 3.4 and 9
   apply. Additionally, at most **500 columns** and **64 KiB per field**; beyond that,
   "This file is too large to import."
2. The import's history origin is `Import(csv)`.

### 9. Data model amendments

Applied with the acceptance of this spec; pre-MVP, the schema is edited in place
without a migration.

1. **DOM-ACCOUNT rule 1 and DOM-DATA-MODEL `account`:** an account gains `csv_layout`:
   an optional JSON document (section 5.3), versioned with a `version` field starting
   at 1.
2. **FEAT-IMPORT-BANK 3.2 and 6.2:** amended as in sections 1.1 and 6.4.
3. **Glossary:** _CSV layout_: how a bank's CSV file is read, saved per account
   (`CsvLayout`, UI: "CSV layout").

## Acceptance criteria

- **FEAT-IMPORT-CSV-AC1**: Given the Checking import and a CSV file, when it is chosen
  and Checking has no saved layout, then the Columns step opens with the preview; given a
  PNG file, then FEAT-IMPORT-BANK's "can't read this file" message appears.
- **FEAT-IMPORT-CSV-AC2**: Given a Windows-1252 file with `;` separators, 4 preamble
  lines, a header `Buchungstag;Empfänger;Verwendungszweck;Betrag;Saldo` and rows like
  `03.11.2026;REWE Markt GmbH;REWE SAGT DANKE 4711;-42,50;1.234,56`, then the guesses
  are Windows-1252, semicolon, 4 lines to skip, header on, `DD.MM.YYYY` and decimal
  comma, and "Empfänger" shows with its umlaut.
- **FEAT-IMPORT-CSV-AC3**: Given that file with roles Date, Description, Payment text, Amount
  and Balance, then the result rows show 2026-11-03, "REWE Markt GmbH", payment text "REWE SAGT
  DANKE 4711", money out 42.50, and after Continue the review's summary shows the
  statement balance 1,234.56 on the latest date.
- **FEAT-IMPORT-CSV-AC4**: Given a UTF-8 file with a BOM, commas, a quoted description
  `"Smith, John ""JJ"""` and a field with a line break inside quotes, then the
  description reads `Smith, John "JJ"` and the row count is right.
- **FEAT-IMPORT-CSV-AC5**: Given columns Money in and Money out with rows `;12,00` →
  money out 12.00, `100,00;` → money in 100.00, `5,00;5,00` and `;` → problems, then the
  preview shows these results and "2 of 4 lines can't be read with these settings."
- **FEAT-IMPORT-CSV-AC6**: Given Amount + Direction with money in `H` and money out
  `S`, then `42,50;S` is money out 42.50, `42,50;h` money in 42.50, and `42,50;X` a
  problem.
- **FEAT-IMPORT-CSV-AC7**: Given a card statement with purchases as `19.99` and Reverse
  signs on, then the purchase is −19.99 (money out of the card account's view per
  FEAT-IMPORT-BANK 4.1) and a balance column is reversed too.
- **FEAT-IMPORT-CSV-AC8**: Given amounts `1.234,56`, `1 234,56`, `1'234,56`, `−42,50`,
  `42,50-`, `(42,50)`, `42,50 €` and `EUR 42,50` with decimal comma in EUR, then they
  read as 1234.56, 1234.56, 1234.56, −42.50, −42.50, −42.50, 42.50 and 42.50; `42,505`
  and `4x2` are problems.
- **FEAT-IMPORT-CSV-AC9**: Given dates `3.11.2026`, `03.11.26` and `03.11.2026 14:05` in
  `DD.MM.YYYY`/`DD.MM.YY`, then each is 2026-11-03. Given today 2026-12-10, then `27` is
  2027 and `28` is 1928. Given `31.02.2026`, then the line is a problem with "'31.02.2026'
  isn't a valid date in the format DD.MM.YYYY".
- **FEAT-IMPORT-CSV-AC10**: Given a file whose dates are all `03/11/2026`-like with days
  ≤ 12 and a user date format of `DD.MM.YYYY`, then `DD/MM/YYYY` is guessed and "Check
  the date format: several fit this file." is shown. Given one date `25/11/2026` in the
  file, then `DD/MM/YYYY` is guessed without the hint.
- **FEAT-IMPORT-CSV-AC11**: Given no columns assigned, then Continue is disabled with
  "Choose the column with the date."; with Date assigned, "Choose the column with the
  amount, or the columns for money in and money out."
- **FEAT-IMPORT-CSV-AC12**: Given a Currency column with `EUR` and `usd` rows in the EUR
  account Checking, then the `usd` row is a problem with "This line is in USD, but
  Checking is in EUR."
- **FEAT-IMPORT-CSV-AC13**: Given a CSV import into Checking that is completed, when a
  second file from the same bank (same header, other rows) is chosen for Checking, then
  the review opens directly with "Read with the saved layout for Checking.", and
  **Change columns…** opens the Columns step with that layout.
- **FEAT-IMPORT-CSV-AC14**: Given a saved layout and a file whose header has an extra
  column, then the Columns step opens pre-filled with "This file looks different from
  the last one for Checking."
- **FEAT-IMPORT-CSV-AC15**: Given the Columns step completed and the review then
  discarded, then Checking has no saved layout. Given an import completed and then
  undone, then Checking's earlier layout (or none) is back.
- **FEAT-IMPORT-CSV-AC16**: Given a CSV file without a bank reference column imported
  fully, when the same file is chosen again, then every line is Already imported. Given
  a second file overlapping it by 5 whole days, then the overlapping lines are Already
  imported and the others New.
- **FEAT-IMPORT-CSV-AC17**: Given two identical rows (2026-11-03, "Café", −3.20) in one
  file, then their references end in `#1` and `#2`, both are imported, and re-importing
  the file shows both as Already imported.
- **FEAT-IMPORT-CSV-AC18**: Given a line imported from CSV whose text the bank changed in
  the next export, then that line is a Match with the earlier transaction (not New), and
  **Keep mine** gives the split the new derived reference.
- **FEAT-IMPORT-CSV-AC19**: Given a file with 501 columns or a field of 65 KiB, then
  "This file is too large to import." Given any CSV import, the captured logs contain
  none of the file's names, payment texts or amounts, and the history origin is
  `Import(csv)`.
- **FEAT-IMPORT-CSV-AC20**: Given a 10,000-line CSV file, then the preview appears
  within 1 s and changes to the settings update it without a noticeable delay, and the
  review follows within seconds (NFR-PERFORMANCE 2.2).
- **FEAT-IMPORT-CSV-AC21**: Given the Columns step, then every setting and role picker
  can be reached and changed with the keyboard only, problem cells are conveyed in text
  (not colour alone), and no plain-mode forbidden term appears (UX-PRINCIPLES).
- **FEAT-IMPORT-CSV-AC22**: Given expert mode and Checking with a saved layout, when
  **Forget layout** is chosen, then the next CSV file opens the Columns step with
  guesses; undo brings the layout back.

## UX notes

- Copy (English source): "Columns", "Encoding", "Separator" (Comma, Semicolon, Tab,
  Vertical bar), "Lines to skip at the top", "Lines to skip at the bottom", "First row is
  a header", "Date format", "Decimal separator", "Reverse signs", "Value for money in",
  "Value for money out", roles as in section 3.2; "Read with the saved layout for
  {account}."; "Change columns…"; "This file looks different from the last one for
  {account}."; "{n} of {total} lines can't be read with these settings."; "Check the
  date format: several fit this file."
- **Layout:** settings in a compact row above the preview; the preview scrolls
  horizontally with sticky role pickers; the result rows are aligned below. At 1024 px
  width the settings wrap onto two lines.
- **Plain mode:** "Money in" / "Money out"; no "debit" or "credit". The Direction role is
  described as "Shows whether money came in or went out".
- **Empty file / only a header:** "This file has no lines to import."
- **Large data:** the preview reads only the first 50 data rows (plus the whole file for
  the guesses and the problem count, computed in the core with progress beyond 2 s).

## Out of scope

- Importing GnuCash CSV import presets.
- Named layouts shared between accounts, or several layouts per account.
- Guessing column roles from header names.
- One CSV file with lines for several accounts, or several currencies converted.
- Splits from several CSV rows forming one transaction (GnuCash's "multi-split" mode).
- Fixed-width text files, Excel files (`.xls`, `.xlsx`) and ODS.
- Exporting CSV (FEAT-EXPORT).

## Open questions

None.

## Resolved questions

- **Derived references** (section 6.2) make overlapping CSV imports behave like OFX.
  The cost: a bank that changes texts between exports defeats it (handled by score
  matching, section 6.4), and two identical lines on a day split across two exports
  could be numbered differently. (Proposal: as written; exports are by whole days.)
  _Proposal accepted_
- **Roles aren't guessed** (section 4.6). (Proposal: as written; FEAT-IMPORT-RULES or a
  later spec may add header keywords.)
  _Proposal accepted_
- **One layout per account, saved with the import** (section 5.1), so a layout that was
  never used for a successful import isn't kept, and undo restores the earlier one.
  (Proposal: as written.)
  _Proposal accepted_
- **Two-digit years** (section 3.4): 20*yy* unless more than a year ahead. (Proposal: as
  written.)
  _Proposal accepted_
- **Continue with problem lines** (section 3.6): allowed; they show as Problem in the
  review. (Proposal: as written, so one malformed total line doesn't block the file.)
  _Proposal accepted_
- **Amended FEAT-IMPORT-BANK 6.2** (section 6.4): splits with a derived `csv:` reference
  stay match candidates for CSV lines, but only if the file doesn't bring that reference
  itself (then the line is Already imported, not a match) and the split lies within the
  first and last date of the file's readable lines (so an older export's lines are not
  proposed for a newer file). (Proposal: as written, with these two limits.)
  _Proposal accepted_
- Are GnuCash's CSV presets imported? (Decision: no, see FEAT-IMPORT-BANK.)
  _Decided_
- Is the column layout saved, and where? (Decision: per account, reused for the next
  file from the same bank.)
  _Decided_
- What does the former Memo role fill? (Decision: it is renamed **Payment text** and
  fills the payment text of FEAT-IMPORT-BANK 4.4, which goes into the transaction's notes;
  FEAT-REGISTER resolved question 21. Derived references keep their values, because they
  hash the column's text as read. Section 3.1, the roles table of 3.2, 6.2 and AC3 amended.)
  _Decided_
