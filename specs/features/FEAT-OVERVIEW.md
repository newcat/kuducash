---
id: FEAT-OVERVIEW
title: "Overview: key figures, what needs attention, recent transactions"
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-PRICE,
    DOM-BOOK,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
    NFR-PERFORMANCE,
    FEAT-BOOK-CREATE,
    FEAT-ACCOUNTS,
    FEAT-REGISTER,
    FEAT-RECONCILE,
    FEAT-SEARCH,
    FEAT-PRICES,
    FEAT-REPORTS-BASIC,
  ]
---

## Summary

Overview is the view a book opens on. It answers "where do I stand?" in one glance,
with three **key figures**: net worth, the income and spending of the current month or
year, and its top spending categories. Below them, a **Needs attention** list appears only
when something needs the user, such as out-of-date prices, a reconciliation in progress,
or transactions coming up. Last come the **recent transactions**. Every element leads
to the place where the user can act: a report, Update prices, a register.

## Context & motivation

GnuCash opens on the account tree, which shows balances but no trend, no hint of what
needs doing, and nothing about the current month. KuduCash already shows balances in the
sidebar. So Overview shows what the sidebar can't: the trend, the current month, and
open tasks. It stays small and calm (UX-PRINCIPLES P3): no tips, no badges, and nothing
that isn't the result of the user's own data.

## User stories

- As a user, I want to see my net worth and whether it went up, as soon as I open my
  book.
- As a user, I want to see what I earned, spent and saved this month (or this year) so
  far.
- As a user, I want to know when my prices are out of date or a reconciliation is
  unfinished, without having to look for it.
- As a user, I want to see what's coming up in the next days.
- As a user, I want to find what I entered last, to check or continue.

## Behaviour

### 1. The view

1. **Route:** `/overview` (UX-APP-SHELL 4.1). Reached from the sidebar, `G` then `O`, and
   as the start view of a new book (FEAT-BOOK-CREATE, UX-APP-SHELL 4.4).
2. **View header:** the title "Overview". The primary action is **Add transaction**
   (1.3). There is no overflow menu.
3. **Add transaction** (and `N` on Overview) opens the register shown last in this
   session with a new entry. With none, the register of the first Asset account in
   sidebar order that is neither hidden nor a placeholder (resolved questions 4 and
   10). With no Asset account, the command reads **Add
   an account** and opens FEAT-ACCOUNTS' Add account dialog.
4. **Content, top to bottom:** key figures (section 2), Needs attention (section 3, only
   when it has items), recent transactions (section 4).
5. **Data** comes from the core, with the rules of FEAT-REPORTS-BASIC section 3:
   amounts in the book's default currency, hidden accounts included, voided
   transactions as zero, flows converted at each transaction's post date, incomplete
   values marked and never shown as complete. Future-dated transactions are excluded
   from the figures.
6. **Period of the key figures:** the app preference "Category totals" (FEAT-ACCOUNTS
   3.4) sets it, so the figures and the sidebar's category totals cover the same time.
   _This month_ means the 1st of the current month through today, _This year_ means
   1 January of the current year through today, both in the device's local date. With
   _None_, the key figures use _This month_ (resolved question 12). Below, "the period"
   means this period. Changing the preference updates the figures the next time
   Overview is shown.

### 2. Key figures

Three tiles in a row, each a bordered surface built from design tokens (`surface`, `border-subtle`),
with a title, a large value, and one line of context. At narrow widths they stack.
Each tile is a link to its report as a whole (one tab stop) and has an accessible name
that reads its content.

1. **Net worth**
   - Value: net worth today (Asset and Liability balances, FEAT-REPORTS-BASIC 4.2).
   - Context: the change since the day before the period began, "+€420.10 this month"
     (since the end of last month) or "+€900.10 this year" (since 31 December of last
     year), or "−…", with no colour other than the subtle positive tint for an increase
     (UX-PRINCIPLES P3).
   - A **sparkline** of the last 12 monthly points (FEAT-REPORTS-BASIC 4.2 with period
     Last 12 months), one line in `--k-color-chart-1`, without axes or labels,
     `aria-hidden` because the value and context carry the meaning.
   - Opens Net worth with period Last 12 months.
2. **This month** (or **This year**, after the period)
   - Value: "Saved €620.10" (income minus spending), or "Spent €80.00 more than you
     earned", with no red (FEAT-REPORTS-BASIC 5.3).
   - Context: "Income €3,000.00 · Spending €2,379.90".
   - Opens Income and spending with period Last 12 months.
3. **Top spending this month** (or **Top spending this year**)
   - Up to 3 top-level Expense categories with the largest spending in the period, each
     with a thin bar (one hue, `--k-color-chart-1`, lengths relative to the largest),
     its name and its amount. Categories with zero or negative spending aren't shown. A
     category counts by its known part, if that is positive, and the list follows Where
     the money goes' order. The warning icon follows the period's whole spending total, so
     a category whose only spending is in an unpriced currency marks the tile without
     being listed (resolved question 9).
   - **A single top-level category:** when the book has exactly one top-level Expense
     category (hidden and placeholder ones included) and it has sub-categories, as
     after importing a GnuCash book whose expenses all sit under "Aufwendungen"
     (FEAT-IMPORT-GNUCASH), the tile lists that category's sub-categories instead,
     exactly as Where the money goes drilled into it (FEAT-REPORTS-BASIC 6.6). This
     repeats while the level shown has exactly one category with sub-categories. Splits
     booked directly on that category count toward the total but aren't listed
     (resolved question 13).
   - With no spending in the period: "No spending this month yet." (or "No spending
     this year yet.").
   - Opens Where the money goes, Spending, with the custom period of the current month,
     or with period This year, drilled into the category whose sub-categories the tile
     lists, if any.
4. **Incomplete values:** a tile whose value is incomplete or stale shows the
   `triangle-alert` icon next to the value, with a tooltip like the reports'
   (FEAT-REPORTS-BASIC 3.5). The missing prices also appear in Needs attention (3.1).
5. **Loading:** each tile shows an `KSkeleton` until its value arrives. Tiles load
   independently of each other and of the rest of the view (resolved question 3).

### 3. Needs attention

A list under the heading "Needs attention", shown only when at least one item exists.
Each item is one line: an icon, a sentence, and one action. Items are ordered as below.
"Held" means a non-zero total quantity across all accounts today, hidden accounts
included, as Update prices counts it (FEAT-PRICES 3). The book's default currency is
never listed (resolved question 7).

1. **Missing prices:** for commodities held today that have no price at all: "No price
   for VWCE, so your net worth is incomplete." Action: **Add a price**, which opens
   Update prices with that row focused (FEAT-PRICES 1.2). Several commodities give one
   item: "No prices for VWCE and ACME…", listing up to 3 symbols as a localised list,
   then "and {count} more". Add a price focuses the first listed (resolved question 8).
2. **Out-of-date prices:** for held commodities whose price is `Stale` today (DOM-PRICE
   rule 11): "2 prices are out of date: VWCE (38 days), USD (5 days)." Action: **Update
   prices**. At most 3 names, each as "SYMBOL (n days)" joined with ", ", then " and
   {count} more" (resolved question 8).
3. **Reconciliations in progress:** one item per account with a `pending_statement`
   (FEAT-RECONCILE 2.1): "Reconciling Checking (statement of 30 Nov 2026) isn't
   finished." Action: **Continue**, which opens the reconcile view. One item per
   account, in sidebar order (resolved question 8).
4. **Coming up:** transactions dated in the next 7 days (tomorrow through today + 7):
   "3 transactions in the next 7 days", followed by up to 3 of them as sub-lines (date,
   description, amount per FEAT-SEARCH 4.3). Action: **Show all**, which opens Search
   with the custom period tomorrow through today + 7. Its count and sub-lines are the
   same set Search lists for those dates, voided transactions included with the Voided
   badge (resolved question 11).
5. Other features may add items here (for example FEAT-IMPORT-BANK), each with an icon,
   one sentence and one action, by listing them in their own spec.
6. Items use `KInlineMessage` styling only for missing prices (`warning`). The others are
   neutral (P3: nothing here is an error).

### 4. Recent transactions

1. Heading "Recently added", and a list of the **10 transactions entered last** (by
   `entered_at`, newest first), not by post date. That is what the user did most
   recently, including back-dated entries.
2. Each row shows the date, description, From → To, and the amount, as in Search's
   results (FEAT-SEARCH 4.2, 4.3), with the Voided badge where it applies. It's an
   `KTable` with grid keyboard navigation.
3. `Enter` or a click opens the transaction in its register, selected (FEAT-SEARCH 4.7
   rule for the account).
4. A link **Show all transactions** opens Search with no criteria (FEAT-SEARCH 3.7).
5. Transactions deleted since are simply not listed. The list updates when the view is
   shown again and after changes made in this window or tab.

### 5. Empty and other states

1. **New book without transactions:** the key figures and Recently added are replaced by
   `KEmptyState`: "Add your first transaction, or import a bank statement." with **Add
   transaction** (1.3). The "or import a bank statement" part and an **Import…** action
   appear only once FEAT-IMPORT-BANK is implemented (as in FEAT-REGISTER resolved
   question 7). Needs attention still shows if it has items.
2. **Only starting balances:** the Net worth tile shows them. This month (or This year)
   shows "Saved €0.00" with "Income €0.00 · Spending €0.00". Top spending shows "No
   spending this month yet." (or "… this year yet."). Recently added lists the starting-balance transactions.
3. **Errors:** a tile or section whose query fails shows a compact `KInlineMessage` with
   **Try again** in its place. The other parts stay usable.
4. **Large data:** Needs attention and Recently added appear within 1 s with the
   reference book (NFR-PERFORMANCE 2, "opening a view"). The key figures follow the
   accuracy rules of the reports and may take longer, with their skeletons and the
   pending indicator after 300 ms (resolved question 3).

### 6. Core and API additions

1. `overview_figures`, for a period (this month or this year, 1.6): net worth today, its
   change since the day before the period began, the 12 monthly sparkline points, the
   period's income, spending and difference, and its top 3 spending categories with
   amounts, each with incomplete and stale information.
   It may reuse the report queries.
2. `overview_attention`: missing and stale prices for held commodities, accounts with a
   pending statement, and the count and first 3 transactions of the next 7 days.
3. `recent_transactions(limit ≤ 50)`: the transactions entered last, as Search rows.

`book_overview` (book name and settings) stays as it is.

## Acceptance criteria

- **FEAT-OVERVIEW-AC1**: Given a book (default EUR) with net worth €2,480.00 at the end of
  Nov 2026 and €2,900.10 on 9 Dec 2026, when Overview opens on 9 Dec 2026, then the Net
  worth tile shows €2,900.10 and "+€420.10 this month", with a 12-point sparkline, and
  activating the tile opens Net worth with Last 12 months.
- **FEAT-OVERVIEW-AC2**: Given in Dec 2026 so far income €3,000.00 and spending
  €2,379.90, then the This month tile shows "Saved €620.10" and "Income €3,000.00 ·
  Spending €2,379.90". Given spending of €3,080.00, then it shows "Spent €80.00 more
  than you earned", with no `danger` colour.
- **FEAT-OVERVIEW-AC3**: Given Dec spending Housing €950.00, Groceries €412.80, Transport
  €120.00, Clothing €80.00, and a refund-only category at −€15.00, then Top spending
  shows Housing, Groceries and Transport in that order with bars relative to Housing,
  and activating it opens Where the money goes with Spending and Dec 2026.
- **FEAT-OVERVIEW-AC4**: Given 10.0000 VWCE held and no VWCE price, then the Net worth
  tile shows the warning icon, and Needs attention shows "No price for VWCE, so your
  net worth is incomplete." whose Add a price opens `/prices?focus=<VWCE id>`.
- **FEAT-OVERVIEW-AC5**: Given VWCE's last price 38 days old and USD's 5 days old (book
  thresholds 7 and 3 days), then Needs attention shows "2 prices are out of date: VWCE
  (38 days), USD (5 days)." with Update prices.
- **FEAT-OVERVIEW-AC6**: Given a reconciliation of Checking paused with statement date
  30 Nov 2026, then Needs attention shows it with Continue, which opens the reconcile
  view with the pending statement (FEAT-RECONCILE AC7).
- **FEAT-OVERVIEW-AC7**: Given 4 transactions dated in the next 7 days and 1 dated in 10
  days, then Coming up says "4 transactions in the next 7 days" with 3 sub-lines, and
  Show all opens Search for tomorrow through today + 7 listing the 4.
- **FEAT-OVERVIEW-AC8**: Given no missing or stale prices, no reconciliation in progress
  and nothing coming up, then the Needs attention heading and list aren't shown.
- **FEAT-OVERVIEW-AC9**: Given 12 transactions, the last one entered being dated in
  2025 (back-dated), then Recently added lists 10 rows with that one first. Enter on it
  opens its register with it selected. Show all transactions opens Search with no
  criteria.
- **FEAT-OVERVIEW-AC10**: Given a new book without transactions, then Overview shows the
  empty state "Add your first transaction, or import a bank statement." with Add
  transaction (without the import part until FEAT-IMPORT-BANK), and no key figures.
  Given a book with accounts but no Asset account, then the action reads Add an
  account.
- **FEAT-OVERVIEW-AC11**: Given Add transaction with a register shown earlier in this
  session, then that register opens with a new entry. Given none, then the first Asset
  account's register opens with a new entry.
- **FEAT-OVERVIEW-AC12**: Given the figures query fails, then the tiles show "Try again"
  and Needs attention and Recently added are still shown and usable.
- **FEAT-OVERVIEW-AC13**: Given the reference book, then Needs attention and Recently
  added appear within 1 s, and the tiles show skeletons until their values arrive.
- **FEAT-OVERVIEW-AC14**: Given Overview, then it can be used with the keyboard alone
  (tiles, item actions, recent rows), every tile has an accessible name reading its
  content, the sparkline is hidden from screen readers, and in plain mode no forbidden
  term appears (UX-PRINCIPLES-AC5).
- **FEAT-OVERVIEW-AC15**: Given a USD expense of USD 100.00 on 2 Dec (USD→EUR 0.90) and
  USD 100.00 on 8 Dec (0.95), then This month's spending includes €185.00, the same as
  Income and spending for Dec (FEAT-REPORTS-BASIC 3.4).
- **FEAT-OVERVIEW-AC16**: Given the "Category totals" preference This year, net worth
  €2,000.00 at the end of 2025 and €2,900.10 on 9 Dec 2026, and in 2026 so far income
  €36,000.00 and spending €30,500.00 with Housing the largest category, when Overview
  opens on 9 Dec 2026, then the Net worth tile shows "+€900.10 this year" with the same
  12-point sparkline as in AC1, the second tile is titled "This year" and shows "Saved
  €5,500.00" with "Income €36,000.00 · Spending €30,500.00", and the third tile is titled
  "Top spending this year", lists Housing first, and opens Where the money goes with
  Spending and This year.
- **FEAT-OVERVIEW-AC17**: Given the "Category totals" preference None, then the key
  figures are those of This month, as in AC1 to AC3.
- **FEAT-OVERVIEW-AC18**: Given a book whose only top-level Expense category is
  "Aufwendungen", with sub-categories Wohnung €950.00, Lebensmittel €412.80, Auto
  €120.00 and Kleidung €80.00 in Dec 2026, then Top spending shows Wohnung, Lebensmittel
  and Auto in that order, and activating it opens Where the money goes with Spending,
  Dec 2026 and drilled into Aufwendungen. Given a second top-level Expense category,
  then Top spending lists top-level categories as in AC3.

## UX notes

### Commands

| Id                | Label (plain)   | Shortcut                        | Context                   |
| ----------------- | --------------- | ------------------------------- | ------------------------- |
| `overview.open`   | Go to Overview  | `G` then `O` (UX-APP-SHELL 7.2) | Global                    |
| `transaction.new` | Add transaction | `N` (global)                    | Overview: the rule of 1.3 |

`N` on Overview follows 1.3, which refines FEAT-REGISTER resolved question 11 for this
view (resolved question 4).

### Copy (plain mode, English source)

"Overview", "Net worth", "{amount} this month", "{amount} this year", "This month", "This
year", "Saved {amount}", "Spent {amount} more than you earned", "Income {amount} ·
Spending {amount}", "Top spending this month", "Top spending this year", "No spending
this month yet.", "No spending this year yet.", "Needs attention", "No price for {symbol},
so your net worth is incomplete.", "No prices for {list}, so your net worth is
incomplete.", "{count} prices are out of date: {list}.", "and {count} more", "Add a
price", "Update prices", "Reconciling {account} (statement of {date}) isn't finished.",
"Continue", "{count} transactions in the next 7 days", "Show all", "Recently added",
"Show all transactions", "Add an account", "Add your first transaction, or import a bank
statement."

### Illustrative layout (comfortable, plain)

```
Overview                                                    [+ Add transaction]
┌─────────────────────┐ ┌──────────────────────┐ ┌─────────────────────────────┐
│ Net worth           │ │ This month           │ │ Top spending this month     │
│ €24,900.10      ╱‾╲╱│ │ Saved €620.10        │ │ Housing    ██████████ €950  │
│ +€420.10 this month │ │ Income €3,000.00 ·   │ │ Groceries  ████       €413  │
│                     │ │ Spending €2,379.90   │ │ Transport  █          €120  │
└─────────────────────┘ └──────────────────────┘ └─────────────────────────────┘
Needs attention
 ⚠ 2 prices are out of date: VWCE (38 days), USD (5 days).      Update prices
 ◷ Reconciling Checking (statement of 30 Nov 2026) isn't finished.    Continue
 → 3 transactions in the next 7 days                                  Show all
     10.12.2026  Netflix              €12.99
     11.12.2026  Gym                  €35.00
Recently added
 09.12.2026  REWE Markt        Checking → Groceries        €42.50
 …                                                Show all transactions
```

## Out of scope

- Quick entry of a transaction on Overview (FEAT-REGISTER out of scope; `N` and Add
  transaction open a register).
- Customising Overview (choosing or moving tiles).
- Budgets (FEAT-BUDGETS) and scheduled transactions (FEAT-SCHEDULED). They may add
  tiles or items later.
- Notifications outside the app.

## Open questions

None.

## Resolved questions

1. **What Overview is for.** Key figures, or what needs attention? (Proposal: both,
   minimally: three key figures, a Needs attention list shown only when needed, and the
   recent transactions.)
   _Proposal accepted_
2. **No overview-only figures.** All figures reuse the report definitions
   (FEAT-REPORTS-BASIC), including the accurate conversion of flows (1.4). (Proposal:
   yes, so a tile and its report always agree.)
   _Proposal accepted_
3. **Figures may come later than the rest.** The key figures follow the reports'
   accuracy rules and have no time budget, while Needs attention and Recently added keep
   the 1 s budget for opening a view (2.5, 5.4). (Proposal: yes. This amends
   NFR-PERFORMANCE 2's "overview" entry to cover only those two sections.)
   _Proposal accepted_
4. **Add transaction from Overview.** With no register shown in this session, `N`
   is unavailable (FEAT-REGISTER resolved question 11). On Overview, Add transaction
   and `N` should open the first Asset account's register instead (1.3). (Proposal:
   yes, on Overview only. Overview's primary action must always do something.)
   _Proposal accepted_
5. **Coming up window.** The next 7 days (3.4)? (Proposal: yes, a fixed window. It
   covers a week of standing orders without crowding the list.)
   _Proposal accepted_
6. **Recently added by entry time.** The 10 transactions entered last, rather than the
   10 latest by date (4.1)? (Proposal: yes. The register already shows the latest by
   date, and "what did I just do?" needs entry time.)
   _Proposal accepted_
7. **Held commodities.** Which commodities count as held for the missing-price warnings?
   (Proposal: a non-zero total quantity across all accounts today, hidden accounts
   included, as Update prices counts it (FEAT-PRICES 3). The book's default currency is
   never listed.)
   _Proposal accepted_
8. **Order and lists in Needs attention.** Missing and stale commodities follow Update
   prices' order (securities, then currencies, by symbol). Missing lists up to 3 symbols
   as a localised list, then "and {count} more"; stale lists up to 3 "SYMBOL (n days)"
   joined with ", ", then " and {count} more". Add a price with several missing
   commodities focuses the first listed. Reconciliations in progress follow sidebar
   order. (Proposal: yes, so the lists are predictable and match Update prices.)
   _Proposal accepted_
9. **Top spending and incomplete values.** The tile lists the first 3 top-level
   categories of Where the money goes (Spending, current month) whose known part is
   positive, in that report's order. The tile's warning icon follows the month's whole
   spending total, so a category whose only spending is in an unpriced currency marks
   the tile without being listed. (Proposal: yes, the same ranking as the report, and no
   silent omission of the total's incompleteness.)
   _Proposal accepted_
10. **Add transaction's fallback account.** The first Asset account in sidebar order that
    is neither hidden nor a placeholder. With none, the command reads Add an account.
    (Proposal: yes. A hidden or placeholder account is unlikely to be where the user
    wants to enter a transaction.)
    _Proposal accepted_
11. **Coming up matches Search.** Coming up lists what Search lists for the same dates:
    voided transactions are counted and shown with the Voided badge, so the count and
    Show all always agree (AC7). (Proposal: yes. A count that disagrees with its
    destination is a trust problem.)
    _Proposal accepted_
12. **Period of the key figures.** The figures follow the "Category totals" preference
    (FEAT-ACCOUNTS 3.4), so Overview and the sidebar's category totals cover the same
    time. With _None_, which only hides the sidebar's totals, Overview uses This month
    (1.6). The sparkline and the Net worth and Income and spending links keep Last 12
    months in every period.
    _Decided by the product owner on 2026-12-14_
13. **One top-level Expense category.** Books imported from GnuCash often keep all
    expenses under one category ("Aufwendungen", "Expenses"), so a top-level list would
    show only that category. The tile then lists its sub-categories, repeating while a
    single category with sub-categories remains (2.3). The rule depends on the account
    tree only, not on the period's spending, so the level doesn't change from month to
    month.
    _Decided by the product owner on 2026-12-14_
