---
id: FEAT-REPORTS-BASIC
title: "Basic reports: net worth, income and spending, where the money goes, spending over time"
status: accepted
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-ACCOUNT,
    DOM-TRANSACTION,
    DOM-PRICE,
    DOM-BOOK,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
    NFR-PERFORMANCE,
    FEAT-ACCOUNTS,
    FEAT-SEARCH,
    FEAT-PRICES,
  ]
---

## Summary

The Reports area offers four fixed, chart-first reports: **Net worth**, **Income and
spending**, **Where the money goes** and **Spending over time**. Each is one chart with
one period control and a **table view** of the same numbers. Clicking a bar opens the
matching transactions in Search. The set is deliberately small and opinionated: no
report builder, no account selection, no saved reports. A full report system
(FEAT-REPORTS-CUSTOM) can replace it later.

## Context & motivation

GnuCash has many reports: table reports (Balance Sheet, Profit & Loss, Account Summary,
Transaction Report) and charts (income and expense pie and bar charts, net worth line
and bar charts). Each comes with a large options dialog. For most personal users, the
benefit lies in a few charts that answer recurring questions: "am I getting richer?",
"did I save this month?", "what do I spend most on?", "what's growing?". ocash
answers these four questions with no options beyond the period. Every chart has a table
view, which also serves as a basic balance sheet and income statement.

## User stories

- As a user, I want to see my net worth month by month, so that I know whether I'm
  getting richer.
- As a user, I want to compare income and spending per month, so that I can see whether
  I saved money.
- As a user, I want to see which categories I spend most on in a period, and drill into
  a category's sub-categories.
- As a user, I want to see how my spending per category develops over the months.
- As a user, I want to click a bar and see the transactions behind it.
- As a screen-reader or keyboard user, I want the same numbers as a table.

## Behaviour

### 1. The Reports area

1. **Reports** in the sidebar (UX-APP-SHELL 3.2) and `G` then `R` open the report viewed
   last in this book on this device, or **Net worth** the first time.
2. **Routes:** `/reports/net-worth`, `/reports/income-and-spending`,
   `/reports/where-the-money-goes`, `/reports/spending-over-time`. The period
   (section 2) is a query parameter. `/reports` redirects to the report viewed last.
3. **View header:** the title "Reports". Below it, an `OTabs` with the four reports,
   in the order above. Switching tabs changes the route and keeps the period, when the
   new report offers it.
4. **Below the tabs:** the period control (section 2), the **Chart / Table** toggle
   (section 8), and the report's content.
5. All reports are in the **book's default currency** (DOM-BOOK). The default currency
   is named once below the period control: "All amounts in EUR".

### 2. Periods and buckets

1. **Period choices:** Last 12 months (default), This year, Last year, Last 3 years,
   All time, and Custom (from month to month). If the book's `fiscal_year_start` isn't
   `01-01`, This fiscal year and Last fiscal year are added (FEAT-REGISTER 9.1).
2. **Months:** a period always consists of whole calendar months. Last 12 months on
   9 Dec 2026 is Jan 2026 to Dec 2026. The current month is counted **up to today** and
   marked "so far" in labels and in the table. Transactions dated after today are never
   included. Fiscal periods start on the 1st of the fiscal start month.
3. **Buckets:** the time-based reports (Net worth, Income and spending, Spending over
   time) use one bucket per month for periods of up to 36 months, and one bucket per
   year (calendar or fiscal, matching the period) for longer periods. A partial first
   or last year is marked "so far" or with its months ("Mar–Dec 2006").
4. **All time** starts with the month of the book's oldest transaction.
5. The period is remembered per book on this device.

### 3. Rules shared by all reports

1. **The core computes everything** (CLAUDE.md §5.4): sums, conversions, shares,
   "Other" groups and incomplete markers. Each report is one query (NFR-PERFORMANCE
   3.2).
2. **Accounts included:** all accounts, hidden ones included (hidden accounts still hold
   money, DOM-ACCOUNT rule 12). Voided transactions count as zero (DOM-TRANSACTION
   rule 13).
3. **Income and spending** are the splits in Income and in Expense categories. Spending
   is the Expense splits' amounts with their stored sign. Income is the Income splits'
   amounts negated (DOM-ACCOUNT rule 17). So a refund booked to Groceries lowers
   Groceries' spending. Transfers between Asset and Liability accounts, and Equity
   splits (starting balances), count as neither.
4. **Conversion** (DOM-PRICE): reports favour accuracy over speed.
   - **Balances** (Net worth) are valued at the bucket's **last day** (today for the
     current one), with the book's price policy. Amounts are grouped by commodity,
     converted once per bucket and group, then added (DOM-PRICE rule 13).
   - **Flows** (income and spending) are converted **at each transaction's post date**,
     so that a currency that moves a lot within a month (crypto, for example) is valued
     at the rate of the day it was spent or received (resolved question 4). For each
     split in a category:
     1. in the default currency: its amount, unconverted;
     2. otherwise, if the transaction currency is the default currency: its `value`
        (the rate actually used in that transaction, DOM-TRANSACTION);
     3. otherwise: its amount, converted with `price_at(commodity, default currency,
post date, book policy)`.
        Splits of the same commodity on the same post date that need rule 3 are grouped
        and converted once (DOM-PRICE rule 13), then everything is added.
5. **Incomplete values:** a bucket or bar whose aggregate is incomplete (DOM-PRICE rule 13) shows the known part, and the chart marks it with the `triangle-alert` icon
   above the bar or point. A `warning` `OInlineMessage` above the chart summarises:
   "Some values are incomplete because prices are missing: VWCE (Jan–Mar 2026). Add a
   price." The link opens Update prices with that row focused (FEAT-PRICES 1.2). A
   missing value is never drawn as zero. A `Stale` value shows the icon only in the
   tooltip and the table, with the price date.
6. **Signs:** values follow DOM-ACCOUNT rule 17 in plain mode. Debts are negative, and
   spent and received are positive. Expert mode uses the same values, and the tables
   label the classes (Assets, Liabilities, Income, Expenses).

### 4. Net worth

1. **Question:** "Am I getting richer?"
2. **Chart:** a line chart with one point per bucket (the balance at its last day) and
   three series:
   - **Net worth** (the sum of all Asset and Liability balances): the emphasised series,
     2 px line in `--o-color-chart-1`, labelled at its end.
   - **What you own** (Asset balances) and **What you owe** (Liability balances,
     negative): thinner lines in `text-muted` tones, labelled at their ends.
     One y-axis in the default currency, with zero always visible.
3. **Headline** above the chart: today's net worth, and its change over the period,
   "+€8,420.10 since Jan 2026", from the core.
4. **Interaction:** hovering or focusing a point shows a tooltip with the bucket, the
   three values, and incomplete or stale markers. Clicking a point does nothing; there
   is no drill-down.
5. **Table:** one row per bucket (newest first), columns What you own, What you owe,
   Net worth. Then a second section, **Balance sheet on {last day}**: the account tree
   (Asset and Liability groups, plain names per UX-APP-SHELL 3.1) with each account's
   total balance on the period's last day, converted, and group totals. This is the
   basic balance sheet.

### 5. Income and spending

1. **Question:** "Did I save money?"
2. **Chart:** a column chart with two bars per bucket, **Income** (`--o-color-chart-3`)
   and **Spending** (`--o-color-chart-2`), side by side, with a legend. Labels show
   values only on hover, focus and in the table, not on every bar.
3. **Headline:** for the period, "Income €38,400.00 · Spending €31,250.40 · Saved
   €7,149.60". If spending exceeds income, the last part reads "Spent €1,020.00 more
   than you earned", with no red (UX-PRINCIPLES P3).
4. **Tooltip:** the bucket, income, spending, and the difference ("Saved €620.10" or
   "Spent €80.00 more").
5. **Click:** a bar opens Search (FEAT-SEARCH) for that bucket's dates, with no text
   and no account filter. Its "Spent · Received" total then equals the bar, because both
   convert at each transaction's post date (3.4, FEAT-SEARCH 5.3).
6. **Table:** one row per bucket (newest first), columns Income, Spending, Difference,
   with a total row. Then a second section, **Income statement for {period}**: the
   Income and Expense category trees with each category's total for the period,
   including sub-categories, and group totals. This is the basic income statement.

### 6. Where the money goes

1. **Question:** "What do I spend most on?"
2. **Switch:** **Spending** (default) / **Income**, an `ORadioGroup` styled as a segmented
   control next to the period.
3. **Chart:** ranked horizontal bars, one per **top-level category** (total including
   sub-categories), largest first, one hue (`--o-color-chart-1`). Each bar is labelled
   directly with the category name on the left and its amount and share on the right
   ("Groceries €4,120.80 · 13 %"). Shares are rounded to whole percent by the core and
   may not add up to 100 (resolved question 6). Shares are of the level's net total.
4. **Limit:** at most 10 bars. Further categories are folded into a last bar, "Other
   ({count} categories)", in `text-muted` tone.
5. **Negative or zero totals:** a category whose total in the period is zero or
   negative (more refunds than spending) gets no bar. The table lists it.
6. **Drill-down:** clicking a bar of a category with sub-categories shows that
   category's sub-categories the same way. A breadcrumb above the chart, "All
   categories › Food", leads back. Splits booked directly on the parent show as a bar
   "Food (directly)". Clicking a bar of a category without sub-categories (or the
   "directly" bar) opens Search for that category and the period, without sub-accounts.
   The drill-down category is part of the route (`category=<account_id>`).
7. **Table:** the categories of the current level (with every sub-category as an
   indented, expandable row), amounts and shares, including categories with zero or
   negative totals and the categories folded into Other.

### 7. Spending over time

1. **Question:** "Which spending is growing?"
2. **Chart:** stacked columns, one per bucket, with one segment per top-level Expense
   category. The **7 categories with the largest spending over the whole period** get
   `--o-color-chart-1` … `--o-color-chart-7` in that order. All others are folded into
   **Other** (`--o-color-chart-8`). A category keeps its colour for as long as the
   period stays the same (colour follows the category, not its rank in a month).
   Segments are separated by a 2 px surface gap (UX-DESIGN-SYSTEM 3.4).
3. **Legend:** above the chart, in the stacking order, with the category names.
4. **Negative months:** a category whose spending in a bucket is negative contributes
   zero to that column's stack, and the tooltip and table show its real value with a
   note "more refunds than spending".
5. **Tooltip:** the bucket, every category's amount in it (largest first), and the
   column total.
6. **Click:** a segment opens Search for that category (with sub-accounts) and that
   bucket. The Other segment opens Search for the bucket without an account filter.
7. **Table:** a grid of categories (rows, the same order as the legend, then the
   categories in Other) by buckets (columns), with row and column totals. It scrolls
   horizontally with the first column fixed.

### 8. Chart and table

1. **Chart / Table** is a toggle (`ORadioGroup`, segmented) above the content. The
   choice is remembered per device for all reports. Both views show the same numbers
   from the same query.
2. **Charts** are drawn as SVG by ocash's own components (resolved question 3). They
   follow UX-DESIGN-SYSTEM 3.4 and the design tokens: thin marks, recessive grid and
   axes, no animation beyond 200 ms and none with reduced motion (UX-PRINCIPLES P3),
   values formatted per NFR-I18N.
3. **Accessibility** (UX-PRINCIPLES P10):
   - each chart has an accessible name ("Net worth, Jan 2026 to Dec 2026") and a
     one-sentence summary for screen readers (the headline);
   - the chart is one tab stop. Arrow keys move between points or bars, and each
     announces its tooltip text. `Enter` does what a click does;
   - series are named by direct labels or a legend, never by colour alone. In
     forced-colours mode, series use patterns;
   - the table view is a real `table` with headers.
4. **Sizes:** charts fill the main area's width, with a height of 320 px (comfortable)
   or 260 px (compact). At narrow widths (UX-PRINCIPLES window sizes), month labels
   thin out (every second or third), and nothing overlaps.

### 9. States

1. **No transactions in the book:** each report shows `OEmptyState` "Reports appear
   once you have transactions." with **Add transaction**. Net worth with only starting
   balances is not empty: it shows them.
2. **No transactions in the period:** "Nothing in this period." with **Show all
   time** as the action.
3. **Loading:** `OSkeleton` in the chart's shape. Beyond 300 ms, `OPending` (P6).
   Changing the period keeps the old chart dimmed until the new data arrives.
4. **Errors:** an `OInlineMessage` with **Try again**, keeping the period.
5. **Large data:** a report may take longer than other views, because it favours
   accuracy (3.4). Reports are long operations (NFR-PERFORMANCE 2.2): a pending
   indicator after 300 ms, progress after 2 s where measurable, and navigation is never
   blocked. All time over 20 years has 20 yearly buckets (2.3).

### 10. Core and API additions

One query per report, each exposed through both transports:

1. `report_net_worth(period)`: buckets with own, owe, net, statuses and missing
   commodities; and the balance-sheet tree for the last day.
2. `report_income_and_spending(period)`: buckets with income, spending, difference;
   period totals; and the income-statement trees.
3. `report_where_the_money_goes(period, side, category?)`: the bars (at most 10 plus
   Other), shares, and the full table rows of that level.
4. `report_spending_over_time(period)`: the 7 categories plus Other with their colours'
   order, the grid of amounts, and totals.

Every response carries the incomplete and stale information of 3.5. Decimal values are
strings (ADR 0005).

## Acceptance criteria

- **FEAT-REPORTS-BASIC-AC1**: Given a book with default currency EUR, Checking €3,000.00
  and a credit card at −€500.00 on 30 Nov 2026, and Checking €3,200.00 and credit card
  −€300.00 on 9 Dec 2026, when Net worth opens on 9 Dec 2026, then the Nov point shows
  own €3,000.00, owe −€500.00, net €2,500.00, the Dec point (marked "so far") shows
  €3,200.00, −€300.00 and €2,900.00, and the headline shows €2,900.00.
- **FEAT-REPORTS-BASIC-AC2**: Given 10.0000 VWCE held since Jan 2026 and VWCE prices only
  from Apr 2026 on, then Net worth's Jan–Mar points show the known part with the warning
  icon, the message names "VWCE (Jan–Mar 2026)" with Add a price (opening
  `/prices?focus=<VWCE id>`), and no point is drawn as if VWCE were zero without the
  marker.
- **FEAT-REPORTS-BASIC-AC3**: Given a USD account with USD 1,000.00 throughout, a
  USD→EUR rate of 0.90 on 31 Oct and 0.92 on 30 Nov, then Net worth values it at
  €900.00 for Oct and €920.00 for Nov.
- **FEAT-REPORTS-BASIC-AC4**: Given in Nov 2026 salary €3,000.00 (Income), groceries
  €400.00, rent €950.00 and a refund of €20.00 booked to Groceries, and a transfer of
  €500.00 from Checking to Savings, then Income and spending shows for Nov income
  €3,000.00, spending €1,330.00, and the tooltip "Saved €1,670.00". The transfer counts
  in neither.
- **FEAT-REPORTS-BASIC-AC5**: Given AC4, when the Nov spending bar is clicked, then
  Search opens for 1–30 Nov 2026 without text or account filter, and its summary shows
  "Spent €1,330.00 · Received €3,000.00".
- **FEAT-REPORTS-BASIC-AC6**: Given a period where spending exceeds income by €1,020.00,
  then the headline says "Spent €1,020.00 more than you earned", and no element uses
  the `danger` colour.
- **FEAT-REPORTS-BASIC-AC7**: Given 14 top-level Expense categories with spending in the
  period, when Where the money goes opens, then it shows 10 bars largest first, then
  "Other (4 categories)" with their sum, each bar labelled with name, amount and share,
  and the table lists all 14.
- **FEAT-REPORTS-BASIC-AC8**: Given Food with sub-categories Groceries €300.00 and
  Restaurants €150.00 and €50.00 booked on Food directly, when the Food bar (€500.00) is
  clicked, then the chart shows Groceries, Restaurants and "Food (directly)", the
  breadcrumb reads "All categories › Food", and the route contains the category. When
  the Groceries bar is clicked, then Search opens with Groceries and the period.
- **FEAT-REPORTS-BASIC-AC9**: Given a category with refunds exceeding spending in the
  period (−€30.00), then it has no bar in Where the money goes, it appears in the table
  with −€30.00, and in Spending over time it adds nothing to the stack, while the
  tooltip shows −€30.00 with "more refunds than spending".
- **FEAT-REPORTS-BASIC-AC10**: Given 9 top-level Expense categories over the last 12
  months, then Spending over time colours the 7 with the largest 12-month spending
  with chart colours 1–7 in that order, folds the other 2 into Other (colour 8), and
  a category keeps the same colour in every month, including months where it ranks
  differently.
- **FEAT-REPORTS-BASIC-AC11**: Given period All time on a book whose transactions span
  2006–2026, then the time-based reports show yearly buckets, with 2026 marked "so
  far". Given Last 3 years, then they show 36 monthly buckets.
- **FEAT-REPORTS-BASIC-AC12**: Given a transaction dated after today, then no report
  includes it.
- **FEAT-REPORTS-BASIC-AC13**: Given each report, when Table is chosen, then the same
  numbers appear in a table with headers, Net worth adds the balance sheet on the
  period's last day, and Income and spending adds the income statement for the period.
  The choice persists when switching reports.
- **FEAT-REPORTS-BASIC-AC14**: Given a chart with focus, then arrow keys move between
  points or bars, each announcing its values, Enter opens Search where a click would,
  and the chart has an accessible name and summary. Given forced-colours mode, then
  series are distinguished by pattern.
- **FEAT-REPORTS-BASIC-AC15**: Given an empty book, then every report shows "Reports
  appear once you have transactions." with Add transaction. Given a period with no
  transactions, then "Nothing in this period." with Show all time.
- ~~**FEAT-REPORTS-BASIC-AC16**: reports within 2 s~~ (retired: reports favour accuracy
  over speed and have no time budget, resolved question 4)
- **FEAT-REPORTS-BASIC-AC17**: Given `fiscal_year_start` `04-01`, then This fiscal year
  and Last fiscal year are offered, and on 9 Dec 2026 This fiscal year covers Apr–Dec
  2026 (Dec marked "so far").
- **FEAT-REPORTS-BASIC-AC18**: Given a report opened from the sidebar, then the last
  report and period viewed in this book are restored, and `/reports` redirects to
  that report. Given plain mode, then no report shows a forbidden term
  (UX-PRINCIPLES-AC5), and the series are named What you own, What you owe, Net worth,
  Income, Spending.
- **FEAT-REPORTS-BASIC-AC19**: Given a book with default currency EUR, a category
  "Crypto fees" in BTC, and fees of 0.00100000 BTC on 3 Nov 2026 (BTC→EUR 60,000) and
  0.00100000 BTC on 28 Nov 2026 (BTC→EUR 80,000), in transactions whose currency is BTC,
  then Nov spending for it is €140.00 (60.00 + 80.00), not a month-end conversion
  (€160.00). Given a USD category split in a transaction with currency EUR, then its
  EUR `value` is used, not a price lookup.

## UX notes

### Commands

| Id                          | Label (plain)                 | Shortcut | Context |
| --------------------------- | ----------------------------- | -------- | ------- |
| `reports.netWorth`          | Show net worth                | —        | Global  |
| `reports.incomeAndSpending` | Show income and spending      | —        | Global  |
| `reports.whereTheMoneyGoes` | Show where the money goes     | —        | Global  |
| `reports.spendingOverTime`  | Show spending over time       | —        | Global  |
| `reports.toggleTable`       | Show as table / Show as chart | —        | Reports |

`G` then `R` (UX-APP-SHELL 7.2) opens the Reports area. No new shortcuts.

### Copy (plain mode, English source)

"Reports", "Net worth", "Income and spending", "Where the money goes", "Spending over
time", "What you own", "What you owe", "Income", "Spending", "Saved {amount}", "Spent
{amount} more than you earned", "{amount} since {month}", "so far", "All amounts in
{currency}", "Chart", "Table", "All categories", "{category} (directly)", "Other
({count} categories)", "more refunds than spending", "Balance sheet on {date}", "Income
statement for {period}", "Some values are incomplete because prices are missing:
{list}. Add a price.", "Reports appear once you have transactions.", "Nothing in this
period.", "Show all time", "Last 12 months", "This year", "Last year", "Last 3 years",
"All time", "This fiscal year", "Last fiscal year", "Custom"

### Illustrative layout (Where the money goes, comfortable, plain)

```
Reports
[ Net worth | Income and spending | Where the money goes | Spending over time ]
Period: Last 12 months ▾    (•) Spending ( ) Income              [Chart|Table]
All amounts in EUR
All categories
 Housing        ████████████████████████████████  €11,400.00 · 36 %
 Groceries      ███████████                       €4,120.80 · 13 %
 Transport      ████████                          €2,980.00 · 10 %
 …
 Other (4 categories) ██                          €610.20 · 2 %
```

## Out of scope

- Choosing accounts or categories to include, custom groupings, and saved reports
  (FEAT-REPORTS-CUSTOM).
- Pie and donut charts (resolved question 1).
- Budgets compared to actual spending (FEAT-BUDGETS).
- Investment performance, gains and cost basis (FEAT-INVESTMENTS).
- Exporting and printing reports (FEAT-EXPORT).
- Reporting in a currency other than the book's default currency.
- Weekly or quarterly buckets.

## Open questions

None.

## Resolved questions

1. **Form of the reports.** Tables, or charts? A pie chart for spending by category?
   (Proposal: a small fixed set of charts, each with a table view, and ranked bars
   instead of a pie, because bars on one baseline compare categories more exactly and
   work for colour-blind readers.)
   _Proposal accepted. Reports are mostly charts; minimal and opinionated, to be
   replaced later by a full report system._
2. **Hidden accounts.** Hidden accounts are included everywhere (3.2). (Proposal: yes.
   Hiding is about the sidebar, and a hidden account with money in it still belongs to
   your net worth.)
   _Proposal accepted_
3. **No chart library.** The four chart forms (line, grouped columns, ranked bars,
   stacked columns) are drawn as SVG by ocash's own Vue components, without a chart
   library (8.2). (Proposal: yes. The forms are few and fixed, a library would be a
   significant dependency needing an ADR, and FEAT-REPORTS-CUSTOM can revisit this.)
   _Proposal accepted_
4. **Converting flows.** Income and spending in a foreign currency are converted at the
   bucket's last day (3.4), not at each transaction's date. (Proposal: accept.
   Most categories are in the default currency. Converting per transaction would cost
   a price lookup for each split.)
   _Rejected: some currencies (crypto) move a lot within a month, and reports are
   about accuracy, not speed. Flows are converted at each transaction's post date
   (3.4), and reports have no time budget (AC16 retired; NFR-PERFORMANCE amended)._
5. **36-month limit for monthly buckets.** Monthly up to 36 months, yearly beyond (2.3)?
   (Proposal: yes. More than 36 columns become too thin to read and click.)
   _Proposal accepted_
6. **Whole percentages.** Shares in Where the money goes are rounded to whole percent,
   `HalfEven`, by the core, and may not add up to 100 (6.3). (Proposal: yes, with "<1 %"
   for non-zero shares below 0.5 %.)
   _Proposal accepted_
7. **Net worth click.** Clicking a Net worth point does nothing (4.4). (Proposal: yes.
   A balance has no single set of transactions to show. The table view gives the
   balance sheet.)
   _Proposal accepted_
8. **Fiscal period start.** Where does a fiscal year start when `fiscal_year_start` has a day, such as `04-06`? (Proposal: periods are whole months. Fiscal periods and fiscal year buckets start on the 1st of the fiscal start month, and the day is ignored, so `04-06` means April.)
   _Proposal accepted_
9. **Yearly buckets are calendar years.** Which year buckets do periods longer than 36 months use? (Proposal: calendar years. All time and Custom are not fiscal periods, so their year buckets are calendar years. Fiscal year buckets never occur, because fiscal periods are 12 months and get monthly buckets.)
   _Proposal accepted_
10. **Custom period limits.** What happens with a reversed range or a future month? (Proposal: `from` after `to` is refused with `report.period_reversed`. A `to` after the current month is clamped to the current month. A `from` after the current month is refused with `report.period_future`. The month pickers don't offer future months, so neither error is seen in normal use.)
    _Proposal accepted_
11. **Net worth sums.** How are own and owe combined when a commodity is held on both sides? (Proposal: own and owe are each valued per commodity at the bucket's last day (DOM-PRICE rule 13). Net is own plus owe, with known parts added, the status `max`, and unconverted lists joined, so the table always adds up. A commodity held on both sides is converted once per side.)
    _Proposal accepted_
12. **Net worth change in the headline.** Which two days does the change compare? (Proposal: net worth at the period's last day minus net worth on the day before the period's first day. "Since Jan 2026" means since the start of January 2026. The change is incomplete if either side is.)
    _Proposal accepted_
13. **Shares of the net total.** What do the shares in Where the money goes divide by, and what happens with negative totals? (Proposal: shares are of the level's net total, the sum of every category's total at that level, negatives included. A category with a negative total gets a negative share. If the level's net total is zero or negative, no row has a share (`None`, shown as "—"). "<1 %" applies to non-zero shares whose absolute value rounds to 0. "Other" folds only categories with a positive total; zero and negative ones get no bar (6.5) and are listed in the table, not in Other. "Other" appears whenever at least one positive category is beyond the 10th.)
    _Proposal accepted_
14. **Empty states.** What counts as "nothing in this period"? (Proposal: a period has no transaction, voided ones included, dated within its first to last day. For Net worth it means no transaction dated on or before the period's last day, since balances carried into the period are shown. An empty book (9.1) is a book without any transaction.)
    _Proposal accepted_
