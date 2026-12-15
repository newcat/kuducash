---
id: FEAT-SEARCH
title: Find and filter transactions
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-ACCOUNT,
    DOM-TRANSACTION,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
    NFR-PERFORMANCE,
    NFR-SECURITY,
    FEAT-REGISTER,
    FEAT-HISTORY,
  ]
---

## Summary

Search finds transactions across the whole book. The user types a few words or an
amount, narrows the results by period, account or category, amount range and status,
sorts them, and jumps to a transaction in its register. With **Close matches** on, a
word typed with a typo still finds what it was meant to. A total above the results
answers "how much did I spend at REWE this year?". Search is reached with `/`, and
its first results also appear in the command palette.

## Context & motivation

GnuCash's Find dialog builds criteria row by row ("Description" "contains" "…", add
criterion, choose "all" or "any") and opens the results as a separate register. It's
powerful but slow for the everyday case, "where's that transaction?". KuduCash makes the
everyday case one field and `Enter`. The criteria that matter (period, account, amount,
status) are filters next to it, and the answer to "how much?" is a total over the
results.

Changing many transactions at once (recategorising, bulk delete) is a different job and
not part of this spec (resolved question 1).

## User stories

- As a user, I want to type "ikea" and find the IKEA purchase from spring, whichever
  account it was in.
- As a user, I want to find a transaction by its amount, e.g. "210".
- As a user, I want to see how much I spent at REWE this year.
- As a user, I want to sort results by amount, to find my biggest expenses.
- As a keyboard user, I want to search from anywhere with `/` or the palette, and open a
  result with `Enter`.

## Behaviour

### 1. Where search is reached

1. **`/`** (single key, UX-APP-SHELL 7.2) and the palette command `search.open` open the
   search view with focus in the text field. The search of this session is kept
   (section 2.3), with its text selected so typing replaces it.
2. **The palette** (UX-APP-SHELL 6.3) shows a **Transactions** group with the first 5
   results (section 7).
3. **The register** keeps its own filter bar for one account (FEAT-REGISTER section 9).
   Its overflow menu adds **Search all accounts**, which opens search with the
   register's text and period, and no account filter.

### 2. Route and state

1. **Route:** `/search`. The period, the account filter (an account id), the status,
   the sort order and Close matches (3.8) are query parameters, so Back and reload
   restore them.
2. The **text** and the **amount range** are never put in the route, because a route
   never contains descriptions or amounts (UX-APP-SHELL 4.1).
3. The text and the amount range are kept in memory for the session of this window or
   tab, so Back and `/` restore them. A reload in web mode clears them. They are never
   written to browser storage (NFR-SECURITY).

### 3. Criteria

1. **Text** (`KTextInput` of type search, label "Search transactions"): the words
   typed, separated by spaces. A transaction matches if **every word** matches at
   least one of:
   - its description, number, notes, or the memo of any split;
   - the name of any account or category it touches (the account's own name, not its
     path);
   - an amount, if the word parses as a decimal in the user's locale (NFR-I18N): the
     absolute value of any split value, or of any split amount, or of the transaction's
     total in one account, equals it exactly. "42.5" and "42.50" both match 42.50. "42"
     doesn't match 42.50.
     Matching is case- and accent-insensitive with the same normalisation as the palette
     (NFR-I18N 8.3), and a word matches anywhere inside a field ("arkt" finds "REWE
     Markt").
     **Quoted phrases:** text in double quotes is one term. `"rewe 42"` matches a
     transaction whose description, number, notes or memo, or account name contains "rewe 42" as
     written (with the same case and accent rules), and doesn't match amounts. Words and
     phrases combine: `"rewe markt" 42.50` needs both. A quote without its closing quote
     runs to the end of the text. Empty quotes (`""`) are ignored. Typographic quotes
     (`„…“`, `“…”`, `«…»`) count as double quotes.
2. **Period:** All (default), This month, Last month, This year, Last year, the fiscal
   year variants, and Custom range, with the same meaning as the register's
   (FEAT-REGISTER 9.1). It filters by post date.
3. **Account or category** (`KCombobox` with all accounts and categories, hidden ones
   included and marked): keeps transactions with at least one split in it. **Include
   sub-accounts** (on by default for accounts with children) also keeps splits in its
   descendants.
4. **Amount** (from and to, `KAmountInput` without a commodity affix): keeps
   transactions whose amount (section 4.3) lies within the range, inclusive, compared
   as an absolute value. Either end may be empty. "From" can't exceed "to" (inline
   error, P8).
5. **Status:** All, Not cleared, Cleared, Reconciled, as in the register. It is
   available only when an account (not a category) is chosen. It applies to that
   account's splits, with the "lowest state" rule of FEAT-REGISTER resolved question 10
   for several splits.
6. Criteria combine with AND. **Clear filters** resets all of them except the text.
7. **No criteria at all:** the view lists every transaction in the book, newest first.
   This makes it an all-transactions list (resolved question 4).
8. **Close matches** (`KCheckbox` next to the text field, off by default): when on, a
   word of the text also matches a word in a description, number, notes or memo, or account name
   (3.1) that differs from it by a typo.
   - Both are normalised as in 3.1, and the field is split into words at spaces and
     punctuation.
   - **Distance** counts inserted, deleted and replaced characters and swapped
     neighbouring characters (optimal string alignment distance). A word of 4–7
     characters matches at distance 1, a word of 8 or more at distance 2. "reew" finds
     "REWE", "stadwerk" finds "Stadtwerke", "riwa" doesn't find "REWE".
   - Words shorter than 4 characters, words containing a digit, words that parse as an
     amount, and quoted phrases match exactly, as in 3.1.
   - A transaction matches if every word matches it exactly or closely. Close matches
     are listed, sorted and counted like exact ones, and the total (section 5) includes
     them.
   - **Clear filters** doesn't change it, as it belongs to the text.

### 4. Results

1. **The list** is an `KTable`, one row per transaction, virtualised and loaded in pages
   (NFR-PERFORMANCE 3.1). A count above it: "214 transactions". Upcoming transactions
   (FEAT-REGISTER 2.4) and voided transactions (with the "Voided" badge and the struck
   amount, FEAT-REGISTER 2.5) are included and shown as in the register.
2. **Columns without an account filter:**
   - **Date** (`KDate`).
   - **Description**, with the number before it if there is one. Beneath it in
     `text-muted`, the transaction's notes as in the register (FEAT-REGISTER 3.1: the
     first line, ending in "…" when more follows, with the full text in a tooltip and in
     the cell's accessible text). When the match was in a memo or in a later line of the
     notes, and nothing else shown explains it, the first such memo or line follows
     beneath the notes.
   - **From** and **To:** the accounts or categories the money came from and went to.
     A transaction with more than one on a side shows "Several (3)" with the full list
     in a tooltip and in screen-reader text. Expert mode shows full paths and labels
     the columns **Credit** and **Debit**.
   - **Amount:** the transaction's amount (4.3), without a sign, with its currency
     marker per NFR-I18N 3.2.
3. **The amount of a transaction** is the sum of its positive split values, in the
   transaction currency. For "REWE Markt", Checking → Groceries 42.50 EUR, it is 42.50
   EUR. For a transfer of 1,000.00 USD bought for 920.00 EUR with transaction currency
   EUR, it is 920.00 EUR. Voided transactions use their original amounts
   (DOM-TRANSACTION rule 13). The core computes it.
4. **Columns with an account filter:** like that account's register (FEAT-REGISTER
   section 3, plain signs of section 4): Date, Description, the other side
   (Category or Account), the status icon, and that account's signed amount. There's
   no running balance (resolved question 5).
5. **Highlighting:** the matched text in Description and in the notes or memo is in semibold,
   inside a `<mark>` element so screen readers can announce it. No colour is added
   (UX-PRINCIPLES P3). For a close match (3.8), the whole word that matched is marked.
6. **Sorting:** clicking a column header (or `Enter` on a focused header) sorts by Date
   (default, newest first), Description (the UI language's collation, NFR-I18N 8.2),
   or Amount. Repeating reverses the order. Ties keep canonical order (DOM-TRANSACTION
   rule 19). The sort is done in the core over all results, not only the loaded pages.
7. **Opening a result:** `Enter` or a double click opens the transaction in a register,
   selected (`/accounts/<account_id>/transactions/<transaction_id>`):
   - with an account filter: that account's register (or, with sub-accounts included,
     the register of the account whose split matched first);
   - without: the register of the first Asset or Liability account the transaction
     touches, in split order; if it touches none, the first split's account.
     Back returns to the results with criteria, scroll position and selection restored
     (UX-APP-SHELL 4.2).
8. **Row actions** (action menu and context menu): **Open in register** (`Enter`),
   **Go to other account…** (a submenu of the accounts the transaction touches), and
   **Show history** (FEAT-HISTORY 1.2). Results can't be edited in place.

### 5. The total

1. A **summary strip** above the results shows a total over **all** results (not only
   the loaded pages, and close matches included, 3.8), computed by the core.
2. **With an account or category filter:** "Total: {amount}", the sum of that
   account's split amounts (with sub-accounts if included, converted into the chosen
   account's commodity: for an Asset or Liability account per DOM-PRICE aggregates as
   of today; for a category at each transaction's post date, as in 5.3), with the sign
   rules of
   its register (FEAT-REGISTER section 4). For "rewe" this year in Groceries:
   "Total: €412.80 spent".
3. **Without an account filter:** "Spent {amount} · Received {amount}", the sums of the
   matching transactions' split amounts in Expense categories and in Income categories,
   each converted into the book's default currency at each transaction's post date,
   with the rules of FEAT-REPORTS-BASIC 3.4, so the total equals the reports' figures
   for the same transactions. Transfers between the user's own accounts count in neither. For "rewe" this
   year: "Spent €412.80 · Received €0.00". Both are shown even when one is zero.
4. Splits of voided transactions count as zero (DOM-TRANSACTION rule 13).
5. An **incomplete** aggregate (DOM-PRICE rule 13) shows the known part with the
   `triangle-alert` icon, and its tooltip lists what couldn't be converted, with "Add a
   price" (FEAT-PRICES 1.2). A `Stale` part shows the icon with the price date.
   Amounts in a commodity without a rate that net to zero across dates still make the
   total incomplete and are listed with their net (e.g. "USD 0.00"), because the rates
   of different dates differ.
6. The total may arrive after the first results. Until then the strip shows `KSkeleton`
   placeholders. It is never computed by the UI (CLAUDE.md §5.4).

### 6. States

1. **Empty book** (no transactions): "No transactions yet." with **Add transaction**
   (`transaction.new`).
2. **No matches:** "No transactions match "{text}"." (or "…match these filters." without
   text), with **Clear filters** when filters are set, and the hint "Try fewer words or
   a longer period." With text and Close matches off, the hint adds "Turn on Close
   matches to allow for typos." The total isn't shown.
3. **Loading:** `KSkeleton` rows while the first page loads. Typing is debounced by
   about 100 ms (NFR-PERFORMANCE 3.4). Results of an older query never replace those of
   a newer one.
4. **Errors:** a failed query shows an `KInlineMessage` with **Try again**, and keeps
   the criteria.
5. **Large data:** the first results appear within 1 s with the reference book,
   whatever the criteria (NFR-PERFORMANCE 2). The total appears within 2 s. Beyond
   300 ms, the pending indicators of UX-PRINCIPLES P6 show.
6. **Disconnected** (web mode, UX-APP-SHELL 11.2): the view keeps the results shown and
   disables new queries until the connection is back.

### 7. In the palette

1. In the palette's **Transactions** group, each result shows the description, the date,
   the amount (4.3) and, in `text-muted`, From → To. At most 5 results, newest first,
   with the same text matching as section 3.1, without close matches, and no other
   criteria.
2. The last item of the group is **Search all transactions for "{query}"**, which opens
   the search view with that text.
3. Choosing a result opens it as in 4.7 and closes the palette.
4. With the `#` prefix, the palette shows only this group. Without a prefix, the group
   follows Commands and Go to (UX-APP-SHELL 6.4) and appears only once the query has at
   least 2 characters.
5. Palette queries are debounced (NFR-PERFORMANCE 3.4), and the group shows within 1 s
   with the reference book. Results that arrive after the query has changed are
   dropped.

### 8. Core and API additions

1. **Search page:** criteria (text, close matches, period, account with or without
   sub-accounts, amount range, status, sort, UI language for collation), returning one page of
   result rows (date, number, description, notes, matched memo or note line, from and to accounts, amount,
   status, voided, upcoming) and the total count. At most 500 rows per page.
2. **Search total:** the same criteria, returning the aggregate of section 5.
3. **Indexing:** the 1 s budget over 100,000 transactions needs a text index over
   descriptions, numbers, notes and memos. It is a trigram index, so that one index serves
   part-of-word matching (3.1), close matches (3.8) and the similarity of
   FEAT-IMPORT-RULES 2. Before the MVP release it is added to the schema directly,
   without a migration or a new book format version (DOM-DATA-MODEL 3, as amended by
   FEAT-IMPORT-RULES 8.2).
4. The register's filter (FEAT-REGISTER 9.1) uses the same text matching as 3.1
   (resolved question 3), without close matches.

## Acceptance criteria

- **FEAT-SEARCH-AC1**: Given transactions "IKEA Möbel" (Checking → Furniture, 210.00 EUR,
  2026-04-12) and "Ikea food" (Credit card → Eating out, 8.50 EUR, 2026-06-01), when `/`
  is pressed outside a text field and "ikea" is typed, then both are listed, newest
  first, with From, To and amount, and "2 transactions" is shown. Typing "möbel" or
  "mobel" finds only the first.
- **FEAT-SEARCH-AC2**: Given AC1, when "ikea 210" is searched, then only "IKEA Möbel" is
  listed. When "210.00", "210" or "210,00" (Formats `de-DE`) is searched, then "IKEA
  Möbel" is listed. When "21" is searched, then neither is listed by amount.
- **FEAT-SEARCH-AC3**: Given a transaction whose split note is "birthday present" and
  whose description is "Amazon", when "birthday" is searched, then it is listed with the
  note shown beneath the description and the match marked.
- **FEAT-SEARCH-AC4**: Given REWE transactions this year (Checking → Groceries, 42.50 +
  60.00 + 310.30 EUR), when
  "rewe" with Period "This year" is searched, then the summary shows "Spent €412.80 ·
  Received €0.00". When the account filter Groceries is added, then it shows "Total:
  €412.80 spent", and rows show Groceries' signed amounts.
- **FEAT-SEARCH-AC5**: Given a transfer Checking → Savings of 500.00 EUR matching the
  text, then it is listed but counts in neither Spent nor Received.
- **FEAT-SEARCH-AC6**: Given matching expenses of 100.00 EUR and 50.00 USD with a USD→EUR
  rate of 0.90, then Spent is €145.00. Given no USD rate, then Spent shows €100.00 with
  the warning icon, and its tooltip lists USD 50.00 with "Add a price".
- **FEAT-SEARCH-AC7**: Given the account filter Food with Include sub-accounts on, then
  transactions in Food › Groceries and Food › Restaurants are listed. When it is turned
  off, then only transactions with a split in Food itself are listed.
- **FEAT-SEARCH-AC8**: Given an amount range from 100 to 250, then "IKEA Möbel" (210.00)
  is listed and "Ikea food" (8.50) isn't. Given from 300 and to 250, then an inline
  error is shown and the results don't change.
- **FEAT-SEARCH-AC9**: Given the account filter Checking and Status Cleared, then only
  transactions whose Checking split is Cleared are listed. Given a category filter, then
  Status isn't offered.
- **FEAT-SEARCH-AC10**: Given results, when the Amount header is activated, then rows are
  sorted by amount, largest first after a second activation, over all results (a row from
  beyond the first page can appear first). When Description is activated with UI
  language German, then "Ärztehaus" sorts with "A".
- **FEAT-SEARCH-AC11**: Given a result "REWE Markt" (Checking → Groceries) and no account
  filter, when Enter is pressed on it, then Checking's register opens with it selected.
  Given a transaction between Groceries and Equity only, then the first split's account
  opens. When Back is pressed, then the search view shows the same criteria, text,
  scroll position and selected row.
- **FEAT-SEARCH-AC12**: Given a search with text "rewe" and Period "This year", then the
  route contains the period but not "rewe". After a reload in web mode, the period is
  kept and the text is empty.
- **FEAT-SEARCH-AC13**: Given no criteria, then all transactions are listed newest
  first. Given an empty book, then "No transactions yet." and Add transaction are
  shown. Given text that matches nothing, then "No transactions match "xyz"." is shown
  and no total.
- **FEAT-SEARCH-AC14**: Given the palette with "#ikea", then only the Transactions group
  is shown, with both AC1 transactions and "Search all transactions for "ikea"". When
  that item is chosen, then the search view opens with the text "ikea". Given "ikea"
  without a prefix, then the group appears after Commands and Go to.
- **FEAT-SEARCH-AC15**: Given the reference book, then a one-word search, a search with
  an amount, and a sort by description each show their first rows within 1 s, the total
  appears within 2 s, and no response contains more than 500 rows.
- **FEAT-SEARCH-AC16**: Given typing "r", "re", "rew" quickly, when the response for "re"
  arrives after the one for "rew", then the results for "rew" stay.
- **FEAT-SEARCH-AC17**: Given a voided and an upcoming transaction that match, then both
  are listed, the voided one with the badge and its struck amount, the upcoming one in
  `text-muted`, and the voided one adds nothing to the total.
- **FEAT-SEARCH-AC18**: Given the register of Checking with text "rewe", when Search all
  accounts is chosen, then the search view opens with "rewe" and the register's period,
  without an account filter.
- **FEAT-SEARCH-AC19**: Given the register's filter text "rewe 42.50", then the register
  shows only REWE rows of 42.50 (the word rule of 3.1 applies to the register too).
  Given the filter text `"rewe 42"`, then only rows containing that phrase are shown.
- **FEAT-SEARCH-AC20**: Given the search view, then it can be used with the keyboard
  alone (text, filters, headers, rows, Enter, row menu), the result count is announced
  politely when it changes, and the palette lists `search.open` and the row commands
  (UX-PRINCIPLES-AC1, AC2). Given plain mode, then no forbidden term appears
  (UX-PRINCIPLES-AC5), and the From and To columns are labelled From and To.
- **FEAT-SEARCH-AC21**: Given transactions "REWE 42 Berlin" (12.00 EUR) and "REWE Markt"
  (42.00 EUR), when `rewe 42` is searched, then both are listed. When `"rewe 42"` is
  searched, then only "REWE 42 Berlin" is listed. When `"rewe 42` (no closing quote) or
  `„rewe 42“` is searched, then the result is the same as for `"rewe 42"`. When
  `"rewe markt" 42` is searched, then only "REWE Markt" is listed.
- **FEAT-SEARCH-AC22**: Given transactions "REWE Markt" (Checking → Groceries, 42.50 EUR)
  and "IKEA Möbel" (210.00 EUR), when "reew" is searched with Close matches off, then
  nothing is listed and the hint includes "Turn on Close matches to allow for typos.".
  When Close matches is turned on, then "REWE Markt" is listed with "REWE" marked, and
  the route contains the setting. When "möbbel" is searched, then "IKEA Möbel" is listed.
- **FEAT-SEARCH-AC23**: Given transactions "Stadtwerke Strom" and "REWE Markt" and Close
  matches on, then "stadwerk" (8 characters, distance 2) finds "Stadtwerke Strom",
  "rewa" (distance 1) finds "REWE Markt", and "riwa" (4 characters, distance 2) and "rwe"
  (3 characters) find nothing.
- **FEAT-SEARCH-AC24**: Given AC22 with Close matches on, then "reew" with Period "This
  year" shows "Spent €42.50 · Received €0.00", and `"reew markt"`, "42.51" and "21O" (with
  a letter O) find nothing.
- **FEAT-SEARCH-AC25**: Given Close matches on in the search view, then the palette's
  Transactions group for "#reew" and the register's filter text "reew" find nothing.
- **FEAT-SEARCH-AC26**: Given a transaction "REWE Markt" whose notes are "Weekly shop" and
  "Receipt in drawer" on two lines and whose Groceries memo is "milk", when "rewe" is
  searched, then "Weekly shop…" is shown beneath the description, with the full notes in
  a tooltip and in the cell's accessible text. When "shop" is searched, then "shop" is
  marked in that line and nothing else is shown beneath it. When "milk" or "drawer" is
  searched, then the memo "milk" or the line "Receipt in drawer" is shown beneath the
  notes line, its match marked.

## UX notes

### Commands

| Id                       | Label (plain)        | Shortcut     | Context                                         |
| ------------------------ | -------------------- | ------------ | ----------------------------------------------- |
| `search.open`            | Search transactions  | `/` (global) | Global                                          |
| `search.clearFilters`    | Clear filters        | —            | Search, filter active                           |
| `search.closeMatches`    | Close matches        | —            | Search view (toggles 3.8)                       |
| `search.focusText`       | Search               | `F`          | Search view (same key as the register's filter) |
| `searchResult.open`      | Open in register     | `Enter`      | Result selected                                 |
| `searchResult.goToOther` | Go to other account… | `J`          | Result selected                                 |
| `searchResult.history`   | Show history         | —            | Result selected                                 |
| `register.searchAll`     | Search all accounts  | —            | Register                                        |

`/` is already listed in UX-APP-SHELL 7.2. `F`, `J` and `Enter` match the register's
shortcuts (FEAT-REGISTER UX notes) and aren't browser-reserved.

### Copy (plain mode, English source)

"Search", "Search transactions", "{count} transaction | {count} transactions", "From",
"To", "Several ({count})", "Amount", "Amount from", "to", "Include sub-accounts",
"Total: {amount}", "Spent {amount} · Received {amount}", "Open in register", "Go to
other account…", "Search all accounts", "Search all transactions for "{query}"", "No
transactions yet.", "No transactions match "{text}".", "No transactions match these
filters.", "Try fewer words or a longer period.", "The lower amount can't be larger than
the upper amount.", "Close matches", "Turn on Close matches to allow for typos."

### Illustrative layout (comfortable, plain, no account filter)

```
Search
[⌕ rewe                                    ]
Period: This year ▾   Account or category: Any ▾   Amount: [    ] to [    ]
Spent €412.80 · Received €0.00                                 3 transactions
──────────────────────────────────────────────────────────────────────────────
 Date ▾       Description           From          To              Amount
 28.11.2026   [REWE] Markt          Checking      Groceries       €42.50
 14.07.2026   [REWE] City           Credit card   Groceries       €60.00
 02.03.2026   [REWE] Markt          Checking      Several (2)    €310.30
```

## Out of scope

- Changing many transactions at once: recategorising, marking, deleting (resolved
  question 1). A later spec may add it.
- Saved searches, and searching by custom fields or tags (which don't exist yet).
- A query language (`amount:>100`, `OR`, negation). Quoted phrases are the only syntax
  (3.1).
- Searching accounts, prices or history. The palette's Go to finds accounts
  (UX-APP-SHELL 6.3), and FEAT-HISTORY has its own filters.
- Exporting results (FEAT-EXPORT).
- ~~Fuzzy matching and typo tolerance.~~ (Close matches, section 3.8.)
- Typo tolerance in the palette and the register's filter.

## Open questions

None.

## Resolved questions

1. **What search is for.** Finding one transaction and going to it, or also working on
   sets of transactions (totals, changing many at once)? (Proposal: finding, plus a
   total over the results.)
   _Proposal accepted. Changing many transactions at once is out of scope._
2. **What the total adds up.** With an account filter, the total is that account's sum,
   as in its register. Without one, it is "Spent · Received" over Expense and Income
   categories, converted into the book's default currency as of today (section 5).
   (Proposal: yes. It answers "how much at REWE" without asking which account, and
   transfers between own accounts correctly count as neither. The alternative, a total
   per currency of the transaction amounts, would add income and spending together.)
   _Proposal accepted_
3. **Words, not phrases, also in the register.** The register's filter today matches the
   whole text as one phrase ("rewe 42" finds nothing). Should search match each word
   separately (3.1), and the register's filter do the same? (Proposal: yes for both, so
   the two filters behave the same. This amends FEAT-REGISTER 9.1 and covers it with
   AC19.)
   _Proposal accepted, with quoted phrases: text in double quotes matches as one
   phrase (3.1, AC21), in search and in the register's filter._
4. **No criteria lists everything.** Should an empty search list all transactions, newest
   first, instead of a prompt (3.7)? (Proposal: yes. It gives experts an all-transactions
   list for free, and the list is paged anyway.)
   _Proposal accepted_
5. **No running balance.** With an account filter the results look like a register, but
   without a running balance (4.4). (Proposal: yes. Results can be sorted and filtered,
   where a running balance would mislead. The register is one `Enter` away.)
   _Proposal accepted_
6. **Which register `Enter` opens** without an account filter: the first Asset or
   Liability account in split order, otherwise the first split's account (4.7)?
   (Proposal: yes. It usually opens the bank or card account, where the user
   recognises the transaction.)
   _Proposal accepted_
7. **Text kept out of the route.** UX-APP-SHELL 4.1 forbids descriptions in routes, so
   a reload loses the search text (2.2). (Proposal: accept this. Keeping the text in
   browser storage would put financial data on disk in web mode.)
   _Proposal accepted_
8. **Fuzzy search.** Should search tolerate typos? (Decision: yes, as **Close matches**
   (3.8), a switch that is off by default, and the total covers all listed results,
   close matches included. The trigram index of 8.3 is shared with FEAT-IMPORT-RULES.
   The distance rule and its limits (1 for 4–7 characters, 2 from 8, exact for
   shorter words, digits, amounts and phrases) were proposed and accepted with it.)
   _Decided_
9. **Notes and memos.** Section 3.1 says "the note of any split", written before the
   Notes/Memo rename. (Proposal: 3.1 reads "its description, number, notes, or the memo
   of any split"; 3.8 and 4.2 likewise say "notes or memo"; DOM-DATA-MODEL 3 rule 5
   indexes "description, number, notes and memos".)
   _Proposal accepted_
10. **Sortable table headers.** Section 4.6 is the first sortable table. (Proposal:
    UX-DESIGN-SYSTEM's `KTable` entry gains "Opt-in sortable columns (FEAT-SEARCH 4.6):
    the header is a button with `aria-sort`, activated by click or `Enter`; repeating
    reverses.")
    _Proposal accepted_
