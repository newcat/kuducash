# Basic Reports Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The Reports area (`/reports/<report>`): four fixed, chart-first reports (Net worth, Income and spending, Where the money goes, Spending over time), each with one period control, a table view of the same numbers, incomplete-price markers, and a click-through into Search.

**Architecture:**

- **Domain** (`ocash-domain/src/report/`), pure and clock-free:
  - `period.rs` – report periods, whole months, monthly or yearly buckets, "so far" (2).
  - `rank.rs` – largest-first ranking, folding into "Other", whole-percent shares (6.3, 6.4, 7.2).
- **Storage** (`ocash-storage-sqlite`): three read methods: category flows grouped by (account, post date, transaction currency), the oldest post date, and a transaction count in a date range.
- **Core** (`ocash-app/src/queries/report/`): one query per report (10). Shared loading in `mod.rs` (period, tree, price table, flows, missing-price ranges). Balances come from the existing checkpoint read `own_balances_as_of`, flows are converted with the existing `PriceTable::flow_total` (3.4), balances with `value_total`.
- **API:** `report_net_worth`, `report_income_and_spending`, `report_where_the_money_goes`, `report_spending_over_time` in `operations.rs`, so both transports get them through the existing dispatch; DTOs in `dto/report.rs`; `just gen`.
- **UI** (`ui/src/features/reports/`): the view, period and route handling, device state, commands, four SVG chart components on one shared keyboard/ARIA frame, and the tables.

**Tech Stack:** the existing crates and UI (Vue 3, TanStack Query, Reka UI, decimal.js, `@lucide/vue`). **No new dependency**: charts are our own SVG components (resolved question 3).

**Spec:**

- `specs/features/FEAT-REPORTS-BASIC.md`, all sections, AC1–AC19 (AC16 retired).
- Read together with:
  - `specs/domain/DOM-PRICE.md` rules 12, 13 (valuation, aggregates, incomplete);
  - `specs/domain/DOM-ACCOUNT.md` rules 12 (hidden), 17 (plain signs); `specs/domain/DOM-TRANSACTION.md` rule 13 (void);
  - `specs/domain/DOM-BOOK.md` settings (`default_currency`, `fiscal_year_start`, price policy);
  - `specs/features/FEAT-SEARCH.md` 2.1 (route), 5.3 (Spent · Received); `specs/features/FEAT-PRICES.md` 1.2 (`/prices?focus=`);
  - `specs/ux/UX-APP-SHELL.md` 3.1, 3.2, 4.1, 7.2; `specs/ux/UX-DESIGN-SYSTEM.md` 3.4, 3.5; `specs/ux/UX-PRINCIPLES.md` P3, P6, P10, AC5;
  - `specs/nfr/NFR-I18N.md` (number, currency, month formatting); `specs/nfr/NFR-PERFORMANCE.md` 2.2, 3.2.
- Earlier plans whose patterns this plan copies: search-and-import-rules (decision 18, `flow_total`; feature folder with `url.ts`, `queries.ts`, `present.ts`, `commands.ts`, `testing.ts`), M11 prices (`/prices?focus=`).

### Acceptance criteria in this plan

| Spec               | Criteria                           |
| ------------------ | ---------------------------------- |
| FEAT-REPORTS-BASIC | AC1–AC15, AC17–AC19 (AC16 retired) |

### Decisions this plan makes (raise any you disagree with at review)

Decisions 1–7 fill gaps in the spec. Task 1 writes them into the spec as resolved questions; **they need your acceptance before Task 2 starts.**

1. **Fiscal years in whole months.** `fiscal_year_start` may be any day (`04-06`), but report periods are whole months (2.2). Fiscal periods and fiscal year buckets start on the 1st of the fiscal start month; the day is ignored.
2. **Yearly buckets are calendar years.** Periods longer than 36 months are All time and Custom; neither is a fiscal period, so their year buckets are calendar years. Fiscal year buckets never occur (fiscal periods are 12 months, so monthly).
3. **Custom periods.** `from > to` is refused (`report.period_reversed`). `to` after the current month is clamped to the current month; `from` after the current month is refused (`report.period_future`). The UI's month pickers don't offer future months, so neither error is seen in normal use.
4. **Net worth sums.** Own and owe are each valued per commodity at the bucket's last day (DOM-PRICE rule 13), and **net = own + owe** (known parts added, statuses `max`, unconverted lists joined), so the table always adds up. A commodity held on both sides is converted once per side.
5. **Net worth change in the headline** = net worth at the period's last day − net worth on the day before the period's first day ("since Jan 2026" = since the start of Jan 2026). Incomplete if either side is.
6. **Shares** (6.3) are of the level's **net total** (the sum of every category's total at that level, negatives included). A category with a negative total gets a negative share in the table. If the level's net total is zero or negative, no row has a share (`None`, shown as "—"). `<1 %` applies to non-zero shares whose absolute value rounds to 0. "Other" folds categories with a **positive** total only; zero and negative ones get no bar (6.5) and are listed in the table, not inside Other. "Other" appears whenever at least one positive category is beyond the 10th ("Other (1 category)" uses the plural rules).
7. **Empty states.** "Nothing in this period" (9.2) means no transaction (voided included) dated within the period's first..last day. For Net worth it means no transaction dated on or before the period's last day (balances carried into the period are something to show). An empty book (9.1) is a book without any transaction.

Implementation decisions (no spec change):

8. **Flows are read pre-grouped.** Storage returns `FlowSum { account, date, currency, amount, value }` summed per (account, post date, transaction currency) over non-voided transactions and Income/Expense accounts. This is exact for `flow_total`: all splits in one group take the same branch of 3.4 (same account commodity, same transaction currency, same date), and branch 3 groups by (commodity, date) anyway. Sums are computed in Rust with exact decimals (amounts are `TEXT`), never in SQL.
9. **Category totals with sub-categories** are one `flow_total` over the items of the category and all its descendants (3.4 groups same-commodity same-date splits before converting), not a sum of the children's converted totals. A parent can then differ from the sum of its children by a rounding cent; the table shows each as computed.
10. **Incomplete info.** Every value is an `AggregateValuationDto` (status, known, unconverted, prices used with dates), so stale tooltips can name the price date. Each response also carries `missing: Vec<MissingPriceDto { commodity, code, ranges: [{ first_bucket, last_bucket }] }>`: per commodity, the maximal runs of consecutive buckets in which it was unconverted. The UI formats "VWCE (Jan–Mar 2026)".
11. **Ranking ties** (Where the money goes, Spending over time): by total descending, then by account name (`search_key`), then by id. Spending over time ranks by the **known** part of each category's whole-period spending.
12. **Bucket labels are formatted in the UI** from the bucket's `first`, `last`, `kind`, `so_far` and `whole` fields (months: "Nov 2026"; years: "2006", "Mar–Dec 2006", "2026 so far"). The core decides the dates and flags; the UI only formats dates (NFR-I18N).
13. **Chart geometry in the UI.** `charts/scale.ts` turns decimal strings into pixel positions with decimal.js and calls `toNumber()` only on the resulting coordinate (a pixel, not an amount). Nice axis ticks (1, 2, 2.5, 5 × 10ⁿ) are computed with decimal.js too. This is presentation, not accounting; `scale.ts` gets a file-level comment saying so.
14. **Search link** for a bar: `/search?period=custom&from=<bucket.first>&to=<bucket.last>` plus `account=<id>&sub=1|0` for a category. `sub=1` for Spending over time segments and for drill-down bars of categories with sub-categories never reach Search (they drill); `sub=0` for leaf and "directly" bars.
15. **Device state.** Per book (`BookDeviceState`): `lastReport` and `reportPeriod` (the period's route query). Per device (prefs store): `reportView: 'chart' | 'table'`.
16. **`today`** is sent by the UI in every request (the device's local date), as `search_total` and `sidebar_balances` do. Transactions after `today` are excluded by the period's last day, which is never after `today`.

## Global Constraints

- **The UI does no accounting** (AGENTS.md §5.4): sums, conversions, shares, Other groups, ranking, colour order, incomplete markers and headline numbers come from the core. The UI formats and draws.
- **Money:** `DecimalText` strings in DTOs and the UI; no `number` for amounts (decision 13 is the only `toNumber()` and it yields pixels). No float in the core.
- **Conversion rules** exactly as FEAT-REPORTS-BASIC 3.4: balances at the bucket's last day with the book's price policy, flows at each post date through `PriceTable::flow_total`. A missing value is never drawn or summed as zero.
- **Constants:** monthly buckets up to **36** months, yearly beyond; at most **10** bars then Other; **7** coloured categories then Other (`--o-color-chart-8`); shares whole percent `HalfEven`; chart height **320 px** comfortable / **260 px** compact; animation ≤ **200 ms**, none with `prefers-reduced-motion`; pending indicator after **300 ms** (`PENDING_AFTER_MS`).
- **Colours:** Net worth `--o-color-chart-1` (2 px), own/owe in `text-muted` tones; Income `--o-color-chart-3`, Spending `--o-color-chart-2`; ranked bars `--o-color-chart-1`, Other `text-muted`. No `danger` colour anywhere in reports (UX-PRINCIPLES P3, AC6).
- **Privacy:** amounts and account names never appear in logs or `Debug`; every new core struct holding them gets a redacting `Debug` (like `ScanRow`).
- **Copy:** every string is a catalog key in `en.json` and `de.json`, translator notes for placeholders in `notes.json`. English source = the spec's copy list verbatim plus the command labels of the UX notes table. German: "Berichte", "Vermögen" (Net worth), "Einnahmen und Ausgaben", "Wohin das Geld geht", "Ausgaben im Zeitverlauf", "Was Sie besitzen", "Was Sie schulden", "bisher" (so far). Run `pnpm -C ui check:i18n`.
- **Plain mode:** no forbidden term (`expectNoForbiddenTerm`, UX-PRINCIPLES-AC5) in any report, chart label or table. Expert mode labels the table groups Assets, Liabilities, Income, Expenses.
- **Tests:** test-first at the unit, component or integration layer, named after the criterion (`FEAT-REPORTS-BASIC-AC7: …`, `feat_reports_basic_ac7_…`). While working, only the targeted checks of AGENTS.md §4.3. `just check` and `just perf` once, in Task 17.
- **No end-to-end work.** The Playwright suite is paused: don't create, change or run e2e tests, and don't add the reports to `tour`. If a change stops `e2e/` or `crates/ocash-devtools/src/e2e_book.rs` from compiling, fix only the types and list it in the change description.
- **No schema change.** The new storage reads use existing tables and indexes.
- **Commits:** start with `FEAT-REPORTS-BASIC:` and end with the session's attribution lines.

## Review Focus

1. **A book whose only transactions are dated after today.** Expect every report to show the empty-book state or "Nothing in this period", never a chart of zeros, and All time to start at the current month. Pinned in Task 2 (`all_time_with_only_future_transactions_starts_this_month`) and Task 6 (`future_only_book_is_empty_in_period`).
2. **A category whose net spending in a month is exactly zero after a refund** (€20 spent, €20 refunded). Expect no bar in Where the money goes, a zero segment (nothing drawn) in Spending over time, and €0.00 in the tables, never "more refunds than spending". Pinned in Task 3 (`zero_total_gets_no_bar_and_no_share_note`) and Task 9 (`zero_month_is_not_marked_negative`).
3. **A price-less security across a period boundary**, where its missing buckets are not consecutive (Jan–Mar and Jun). Expect two ranges in the message ("VWCE (Jan–Mar 2026, Jun 2026)"), each bucket marked, none drawn as zero. Pinned in Task 5 (`missing_ranges_split_at_gaps`) and Task 12 (`missing_message_lists_every_range`).
4. **Accounts in a closed, hidden branch with a balance.** Expect them in Net worth and the balance sheet (rule 12), with the hidden branch's parent total including them. Pinned in Task 6 (`hidden_accounts_count_in_net_worth`).
5. **A period switch while the previous report is still loading.** Expect the older response never to replace the newer period's chart (each period is its own query key), and the old chart dimmed until the new one arrives. Pinned in Task 11 (`late_response_of_old_period_is_not_shown`).

---

### Task 1: Spec edits that need your acceptance

**Files:**

- Modify: `specs/features/FEAT-REPORTS-BASIC.md` (Resolved questions 8–14)

- [ ] **Step 1:** Add resolved questions 8–14, one per decision 1–7 above, each phrased as question, proposal and the decision "_Proposal accepted_" left for the human to confirm. Add to 2.2: "Fiscal periods start on the 1st of the fiscal start month." Add to 6.3: "Shares are of the level's net total."
- [ ] **Step 2:** `pnpm -C ui exec prettier --write ../specs/features/FEAT-REPORTS-BASIC.md`, then `--check`.
- [ ] **Step 3:** Stop and ask the human to accept the edits. Commit only after acceptance:

```bash
git add specs/features/FEAT-REPORTS-BASIC.md
git commit -m "FEAT-REPORTS-BASIC: resolve period, share and empty-state gaps"
```

---

### Task 2: Report periods and buckets (domain)

**Files:**

- Create: `crates/ocash-domain/src/report/mod.rs`, `crates/ocash-domain/src/report/period.rs`
- Modify: `crates/ocash-domain/src/lib.rs` (`pub mod report;`)

**Interfaces:**

- Produces:

```rust
pub struct YearMonth { year: i16, month: i8 }          // YearMonth::new(y, m) -> Result<_, PeriodError>; first_day(), last_day()
pub enum ReportPeriod { LastTwelveMonths, ThisYear, LastYear, LastThreeYears, AllTime,
                        ThisFiscalYear, LastFiscalYear, Custom { from: YearMonth, to: YearMonth } }
pub enum BucketKind { Month, Year }
pub struct Bucket { pub first: Date, pub last: Date, pub so_far: bool, pub whole: bool }
pub struct ResolvedPeriod { pub first: Date, pub last: Date, pub kind: BucketKind, pub buckets: Vec<Bucket> }
pub enum PeriodError { InvalidMonth, Reversed, Future, FiscalNotOffered }   // code(): "report.invalid_month", "report.period_reversed", "report.period_future", "report.fiscal_not_offered"
pub fn resolve_period(period: ReportPeriod, today: Date, fiscal: FiscalYearStart,
                      oldest: Option<Date>) -> Result<Option<ResolvedPeriod>, PeriodError>
```

`Ok(None)` only for `AllTime` with `oldest == None` (empty book). `so_far`: the bucket contains `today` (its `last` is `today`). `whole`: the bucket covers its whole month/year. `last` of the resolved period is `today` when the period includes the current month.

- [ ] **Step 1: Write the failing tests** in `period.rs` (`#[cfg(test)]`), with `today = 2026-12-09`:
  - `last_12_months_is_jan_to_dec_with_dec_so_far`: 12 month buckets, first `2026-01-01`, last bucket `2026-12-01..=2026-12-09`, `so_far`, not `whole`.
  - `feat_reports_basic_ac17_this_fiscal_year_from_april`: fiscal `04-01` → 9 buckets Apr–Dec 2026, Dec `so_far`; `LastFiscalYear` → Apr 2025–Mar 2026, 12 whole buckets.
  - `fiscal_day_is_ignored`: fiscal `04-06` → first `2026-04-01` (decision 1).
  - `fiscal_periods_refused_for_calendar_fiscal_year`: fiscal `01-01` + `ThisFiscalYear` → `FiscalNotOffered`.
  - `feat_reports_basic_ac11_last_3_years_is_36_months`: 36 month buckets, Jan 2024–Dec 2026.
  - `feat_reports_basic_ac11_all_time_2006_is_yearly`: oldest `2006-03-15` → 21 year buckets; first `2006-03-01..=2006-12-31` not `whole`, not `so_far`; last `2026-01-01..=2026-12-09` `so_far`.
  - `custom_37_months_is_yearly`, `custom_36_months_is_monthly`.
  - `custom_reversed_is_refused`, `custom_future_from_is_refused`, `custom_future_to_is_clamped` (to Mar 2027 → last `2026-12-09`).
  - `all_time_with_only_future_transactions_starts_this_month` (oldest `2027-02-01` → one bucket Dec 2026).
  - `empty_book_all_time_is_none`.
  - `this_year_and_last_year`: Jan–Dec 2026 (Dec so far); Jan–Dec 2025 all whole.
- [ ] **Step 2:** `cargo test -p ocash-domain report::period` → FAIL (module missing).
- [ ] **Step 3: Implement** `resolve_period`: resolve to (first month, last month), clamp the last to `today`'s month, count months, then build month buckets (≤ 36) or calendar-year buckets (decision 2) with the first and last cut to the period. Use `jiff::civil::Date` (`first_of_month`, `last_of_month`).
- [ ] **Step 4:** `cargo test -p ocash-domain report::period` → PASS. `cargo clippy -p ocash-domain --all-targets -- -D warnings`, `cargo fmt --all -- --check`.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: report periods and buckets (AC11, AC17)`.

---

### Task 3: Ranking, Other and shares (domain)

**Files:**

- Create: `crates/ocash-domain/src/report/rank.rs`

**Interfaces:**

- Produces:

```rust
pub struct Ranked<K> { pub shown: Vec<K>, pub folded: Vec<K> }
/// Largest positive first, ties by `tie` key ascending; `limit` shown, the remaining positives folded.
/// Zero and negative totals are in neither list (decision 6).
pub fn rank_positive<K: Clone, T: Ord>(items: &[(K, Decimal, T)], limit: usize) -> Ranked<K>
pub enum Share { Percent(Decimal), BelowOne { negative: bool } }   // whole percent, HalfEven
pub fn share(part: Decimal, net_total: Decimal) -> Option<Share>   // None when net_total <= 0
pub const BAR_LIMIT: usize = 10;
pub const COLOURED_CATEGORIES: usize = 7;
```

- [ ] **Step 1: Write the failing tests**:
  - `feat_reports_basic_ac7_ten_shown_four_folded`: 14 positive totals → `shown.len() == 10` largest first, `folded.len() == 4`.
  - `one_beyond_limit_is_still_folded` (11 → 10 + 1, decision 6).
  - `feat_reports_basic_ac9_negative_total_is_neither_shown_nor_folded` (−30.00).
  - `zero_total_gets_no_bar_and_no_share_note` (0.00 neither shown nor folded; `share(0, 100)` = `Percent(0)`).
  - `ties_break_by_tie_key`.
  - `share_rounds_half_even`: 125/1000 → 12; 135/1000 → 14; 4120.80/31250.40 → 13.
  - `tiny_share_is_below_one`: 0.4/100 → `BelowOne { negative: false }`; −0.4/100 → `BelowOne { negative: true }`.
  - `share_is_none_for_non_positive_total`.
  - proptest `ranking_partitions_the_positives`: `shown ∪ folded` = exactly the positive items, disjoint, `shown` sorted descending, every shown ≥ every folded.
- [ ] **Step 2:** `cargo test -p ocash-domain report::rank` → FAIL.
- [ ] **Step 3: Implement** with `round(.., Scale(0), RoundingRule::HalfEven)` on `part × 100 / net_total` (`rust_decimal` checked ops).
- [ ] **Step 4:** tests PASS; clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: ranking, Other and shares (AC7, AC9)`.

---

### Task 4: Storage reads for reports

**Files:**

- Modify: `crates/ocash-app/src/ports.rs` (struct + three `StoreRead` methods)
- Modify: `crates/ocash-storage-sqlite/src/sql/queries.rs`, `crates/ocash-storage-sqlite/src/store.rs`
- Create: `crates/ocash-storage-sqlite/src/repo/report.rs`
- Test: `crates/ocash-storage-sqlite/tests/report_reads.rs`

**Interfaces:**

- Produces (ports):

```rust
/// Category splits summed per (account, post date, transaction currency) (decision 8).
#[derive(Clone, PartialEq, Eq)]           // redacting Debug: account and date only
pub struct FlowSum { pub account: AccountId, pub date: Date, pub currency: CommodityId,
                     pub amount: Decimal, pub value: Decimal }
fn category_flows(&self, from: Date, to: Date) -> Result<Vec<FlowSum>, AppError>;   // inclusive, Income+Expense accounts, voided excluded, ordered (date, account, currency)
fn oldest_post_date(&self) -> Result<Option<Date>, AppError>;
fn transaction_count_between(&self, from: Option<Date>, to: Date) -> Result<u64, AppError>;  // voided included
```

- [ ] **Step 1: Write the failing tests** (real SQLite through the existing storage test helpers):
  - `category_flows_sum_per_account_date_currency`: two Groceries splits on 3 Nov in EUR (40.00, 12.50) → one `FlowSum` 52.50; a third on 4 Nov → a second row.
  - `category_flows_skip_voided`, `category_flows_skip_asset_and_equity`, `category_flows_respect_bounds` (a split on `to + 1` excluded).
  - `category_flows_keep_amount_and_value_apart`: USD category split in an EUR transaction → amount in USD, value in EUR.
  - `oldest_post_date_of_empty_book_is_none`.
  - `count_between_includes_voided`.
- [ ] **Step 2:** `cargo test -p ocash-storage-sqlite --test report_reads` → FAIL.
- [ ] **Step 3: Implement.** One SQL statement joining `split`, `txn`, `account` (class in `income`, `expense`, `void_reason IS NULL`, `post_date BETWEEN ?1 AND ?2`), ordered by `post_date, account_id, currency_id`; fold consecutive equal keys in Rust with `codec` decimal parsing and checked adds. `MIN(post_date)` and `COUNT(*)` for the other two.
- [ ] **Step 4:** tests PASS; `cargo clippy -p ocash-storage-sqlite -p ocash-app --all-targets -- -D warnings`; fmt. Any fake `StoreRead` impl in `ocash-app` tests gets the three methods.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: storage reads for reports`.

---

### Task 5: Shared report loading (core)

**Files:**

- Create: `crates/ocash-app/src/queries/report/mod.rs`
- Modify: `crates/ocash-app/src/queries/mod.rs`

**Interfaces:**

- Consumes: Task 2 `resolve_period`, Task 4 reads, `PriceTable::flow_total`, `FlowItem`.
- Produces:

```rust
pub struct MissingPrice { pub commodity: CommodityId, pub ranges: Vec<(usize, usize)> }  // inclusive bucket indices
pub enum ReportSide { Spending, Income }
pub(crate) struct ReportContext {          // built inside one store read
    pub period: ResolvedPeriod, pub tree: AccountTree, pub classes: HashMap<AccountId, AccountClass>,
    pub commodity_of: HashMap<AccountId, CommodityId>, pub table: PriceTable,
    pub default: CommodityId, pub policy: PricePolicy, pub empty_book: bool, pub empty_period: bool,
}
pub(crate) fn load(r: &dyn StoreRead, period: ReportPeriod, today: Date, balances: bool) -> Result<Option<ReportContext>, AppError>
/// flow_total of the flows in [from, to] of `accounts`, in the default currency, Income negated (3.3).
pub(crate) fn flow_value(ctx: &ReportContext, flows: &[FlowSum], accounts: &HashSet<AccountId>,
                         from: Date, to: Date, side: ReportSide) -> Result<AggregateValuation, AppError>
/// Maximal runs of consecutive bucket indices per unconverted commodity (decision 10).
pub(crate) fn missing_ranges(per_bucket: &[&AggregateValuation]) -> Vec<MissingPrice>
pub(crate) fn add(a: &AggregateValuation, b: &AggregateValuation) -> Result<AggregateValuation, AppError>  // decision 4
```

`load` returns `Ok(None)` for an empty book; `empty_period` follows decision 7 (`balances` selects the Net worth rule). `PeriodError` maps to `AppError::InvalidRequest { code }`.

- [ ] **Step 1: Write the failing unit tests** (in `mod.rs`, on hand-built `FlowSum`s and a small `PriceTable`):
  - `flow_value_negates_income`.
  - `feat_reports_basic_ac19_btc_fees_at_each_post_date`: 0.001 BTC on 3 Nov (60,000) + 0.001 BTC on 28 Nov (80,000), transaction currency BTC → €140.00.
  - `feat_reports_basic_ac19_eur_transaction_uses_value`: USD category split in an EUR transaction → its EUR value, no price used.
  - `missing_ranges_split_at_gaps`: VWCE missing in buckets 0,1,2,5 → `[(0,2),(5,5)]`.
  - `add_joins_unconverted_and_takes_worst_status`.
- [ ] **Step 2:** `cargo test -p ocash-app queries::report` → FAIL.
- [ ] **Step 3: Implement**, mapping each `FlowSum` to a `FlowItem` (amount in the account's commodity, value in the transaction currency, both negated for Income).
- [ ] **Step 4:** PASS; clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: shared report loading and flow conversion (AC19)`.

---

### Task 6: `report_net_worth` (core)

**Files:**

- Create: `crates/ocash-app/src/queries/report/net_worth.rs`
- Test: `crates/ocash-app/tests/reports.rs` (new; `common::Fixture`)

**Interfaces:**

- Produces:

```rust
pub struct NetWorthPoint { pub bucket: Bucket, pub own: AggregateValuation, pub owe: AggregateValuation, pub net: AggregateValuation }
pub struct BalanceRow { pub account: AccountId, pub depth: u8, pub value: AggregateValuation }  // tree order, Asset then Liability groups
pub struct NetWorthReport { pub period: ResolvedPeriod, pub points: Vec<NetWorthPoint>,
    pub today_net: AggregateValuation, pub change: AggregateValuation,
    pub balance_sheet: Vec<BalanceRow>, pub missing: Vec<MissingPrice>, pub empty_period: bool }
impl BookSession<S> { pub fn report_net_worth(&self, period: ReportPeriod, today: Date, sign: SignMode) -> Result<Option<NetWorthReport>, AppError> }
```

`None` = empty book. Per bucket: `own_balances_as_of(bucket.last)`, Asset and Liability own balances grouped by commodity, `value_total` at `bucket.last` per side (decision 4). `change` per decision 5 (`own_balances_as_of(first − 1 day)`). The balance sheet uses `total_balance` per account as the sidebar does and `value_total` at the period's last day. Signs per DOM-ACCOUNT rule 17 (`plain_display`; Liability stays negative).

- [ ] **Step 1: Write the failing integration tests**:
  - `feat_reports_basic_ac1_points_and_headline`: Checking €3,000.00 / card −€500.00 on 30 Nov; €3,200.00 / −€300.00 on 9 Dec; today 9 Dec → Nov `(3000.00, -500.00, 2500.00)`, Dec `so_far` `(3200.00, -300.00, 2900.00)`, `today_net` 2900.00.
  - `feat_reports_basic_ac2_missing_vwce_jan_to_mar`: 10.0000 VWCE since Jan, prices from Apr → Jan–Mar `net.status == Missing` with VWCE in `unconverted`, `missing == [VWCE (0..=2)]` relative to the period's buckets, Apr on `Converted`.
  - `feat_reports_basic_ac3_usd_at_month_end`: USD 1,000.00, rates 0.90 (31 Oct), 0.92 (30 Nov) → Oct 900.00, Nov 920.00.
  - `feat_reports_basic_ac12_future_transaction_excluded`: a +€100 deposit dated 15 Dec, today 9 Dec → Dec net unchanged.
  - `hidden_accounts_count_in_net_worth`.
  - `starting_balances_only_is_not_empty` (9.1).
  - `future_only_book_is_empty_in_period`.
  - `balance_sheet_has_group_totals_on_last_day`.
  - `change_since_period_start`.
- [ ] **Step 2:** `cargo test -p ocash-app --test reports net_worth` → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** PASS; clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: net worth query (AC1–AC3, AC12)`.

---

### Task 7: `report_income_and_spending` (core)

**Files:**

- Create: `crates/ocash-app/src/queries/report/income_spending.rs`
- Test: `crates/ocash-app/tests/reports.rs`

**Interfaces:**

- Produces:

```rust
pub struct FlowBucket { pub bucket: Bucket, pub income: AggregateValuation, pub spending: AggregateValuation, pub difference: AggregateValuation }
pub struct CategoryRow { pub account: AccountId, pub depth: u8, pub total: AggregateValuation }  // total incl. sub-categories (decision 9)
pub struct IncomeSpendingReport { pub period: ResolvedPeriod, pub buckets: Vec<FlowBucket>,
    pub income: AggregateValuation, pub spending: AggregateValuation, pub difference: AggregateValuation,
    pub income_statement: Vec<CategoryRow>,   // Income tree, then Expense tree, tree order
    pub missing: Vec<MissingPrice>, pub empty_period: bool }
pub fn report_income_and_spending(&self, period: ReportPeriod, today: Date) -> Result<Option<IncomeSpendingReport>, AppError>
```

`difference` = income − spending (positive = saved). The UI chooses "Saved" or "Spent … more" from its sign.

- [ ] **Step 1: Write the failing tests**:
  - `feat_reports_basic_ac4_nov_income_spending`: salary 3,000.00, groceries 400.00, rent 950.00, refund −20.00 on Groceries, transfer 500.00 Checking→Savings → Nov income 3000.00, spending 1330.00, difference 1670.00.
  - `feat_reports_basic_ac5_matches_search_total`: for the AC4 book, `search_total` with criteria `from 2026-11-01 to 2026-11-30`, no text and no account → `Flows { spent: 1330.00, received: 3000.00 }`, equal to the Nov bucket.
  - `feat_reports_basic_ac6_difference_negative`: income 1,000.00, spending 2,020.00 → difference −1020.00.
  - `equity_splits_count_in_neither`.
  - `voided_counts_as_zero`.
  - `income_statement_parent_includes_children`.
- [ ] **Step 2:** FAIL. **Step 3:** implement with Task 5's `flow_value` per bucket and per category. **Step 4:** PASS; clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: income and spending query (AC4–AC6)`.

---

### Task 8: `report_where_the_money_goes` (core)

**Files:**

- Create: `crates/ocash-app/src/queries/report/where_money_goes.rs`
- Test: `crates/ocash-app/tests/reports.rs`

**Interfaces:**

- Produces:

```rust
pub enum BarKind { Category { has_children: bool }, Directly, Other { count: u32 } }
pub struct Bar { pub kind: BarKind, pub account: Option<AccountId>, pub total: AggregateValuation, pub share: Option<Share> }
pub struct LevelRow { pub account: AccountId, pub depth: u8, pub directly: bool, pub total: AggregateValuation, pub share: Option<Share> }
pub struct WhereMoneyGoesReport { pub period: ResolvedPeriod, pub side: ReportSide, pub category: Option<AccountId>,
    pub path: Vec<AccountId>,                // breadcrumb from top-level to `category`
    pub bars: Vec<Bar>,                      // ≤ 10 + Other
    pub rows: Vec<LevelRow>,                 // every category of the level with all sub-categories (6.7)
    pub total: AggregateValuation, pub missing: Vec<MissingPrice>, pub empty_period: bool }
pub fn report_where_the_money_goes(&self, period: ReportPeriod, today: Date, side: ReportSide, category: Option<AccountId>) -> Result<Option<WhereMoneyGoesReport>, AppError>
```

The level's items: the children of `category` (or the top-level categories of the side's class), each total including descendants, plus a `Directly` item for splits on `category` itself when it is set and non-zero. Ranking by the known part (Task 3), shares of the level's net total (decision 6). A `category` of the wrong class or unknown → `AppError::InvalidRequest { code: "report.category" }`.

- [ ] **Step 1: Write the failing tests**:
  - `feat_reports_basic_ac7_ten_bars_and_other`: 14 top-level Expense categories → 10 `Category` bars largest first, then `Other { count: 4 }` with their sum; `rows.len() == 14`; each bar has a share.
  - `feat_reports_basic_ac8_food_drill_down`: Groceries 300.00, Restaurants 150.00, Food directly 50.00 → top level Food 500.00 with `has_children`; with `category = Food`: Groceries, Restaurants, `Directly` 50.00, `path == [Food]`.
  - `feat_reports_basic_ac9_negative_category_in_rows_only`: −30.00 → no bar, row with −30.00.
  - `income_side_negates`.
  - `wrong_class_category_is_refused`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: where the money goes query (AC7–AC9)`.

---

### Task 9: `report_spending_over_time` (core)

**Files:**

- Create: `crates/ocash-app/src/queries/report/spending_over_time.rs`
- Test: `crates/ocash-app/tests/reports.rs`

**Interfaces:**

- Produces:

```rust
pub struct SeriesRow { pub account: Option<AccountId>,     // None = Other
    pub colour: u8,                                           // 1..=8; 8 = Other
    pub cells: Vec<AggregateValuation>,                       // one per bucket, real value (may be negative)
    pub total: AggregateValuation }
pub struct SpendingOverTimeReport { pub period: ResolvedPeriod,
    pub series: Vec<SeriesRow>,              // ≤ 7 coloured in rank order, then Other if any
    pub folded: Vec<SeriesRow>,              // the categories inside Other, for the table (colour 8)
    pub column_totals: Vec<AggregateValuation>, pub total: AggregateValuation,
    pub missing: Vec<MissingPrice>, pub empty_period: bool }
pub fn report_spending_over_time(&self, period: ReportPeriod, today: Date) -> Result<Option<SpendingOverTimeReport>, AppError>
```

Ranking by whole-period known spending (decision 11); categories with zero or negative whole-period totals go to Other. The UI stacks `max(cell, 0)` per segment; column totals are the real sums.

- [ ] **Step 1: Write the failing tests**:
  - `feat_reports_basic_ac10_seven_coloured_two_in_other`: 9 categories over 12 months → series colours 1..=7 in descending 12-month order, Other colour 8 with `folded.len() == 2`; a category that ranks 1st in one month but 5th overall has colour 5 in every cell.
  - `feat_reports_basic_ac9_negative_month_keeps_real_value`: −30.00 in Nov → that cell is −30.00.
  - `zero_month_is_not_marked_negative`: 20.00 − 20.00 → cell 0.00.
  - `feat_reports_basic_ac11_all_time_yearly_cells`: 2006–2026 book → 21 cells per series.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: spending over time query (AC9–AC11)`.

---

### Task 10: API operations and DTOs (both transports)

**Files:**

- Create: `crates/ocash-api/src/dto/report.rs`; modify `dto/mod.rs`, `operations.rs`, `dispatch.rs`, `typescript.rs`, `message_keys.rs` (the four `report.*` error codes)
- Test: `crates/ocash-api/tests/report_ops.rs`, `apps/server/tests/reports.rs`, one case in `apps/desktop/tests/ipc.rs`
- Generated: `ui/src/api/generated/types.ts` (`just gen`)

**Interfaces:**

- Produces (TS names after `just gen`): `ReportPeriodDto` (tagged: `{ kind: 'last_12_months' | 'this_year' | 'last_year' | 'last_3_years' | 'all_time' | 'this_fiscal_year' | 'last_fiscal_year' } | { kind: 'custom', from: 'YYYY-MM', to: 'YYYY-MM' }`), `BucketDto { first, last: DateText, so_far, whole }`, `BucketKindDto`, `ResolvedPeriodDto`, `MissingPriceDto { commodity, code, ranges: { first_bucket, last_bucket }[] }`, `ShareDto` (`{ kind: 'percent', value: DecimalText } | { kind: 'below_one', negative: boolean }`), `NetWorthReportDto`, `IncomeSpendingReportDto`, `WhereMoneyGoesReportDto`, `SpendingOverTimeReportDto`, each report wrapped in its own tagged enum (`NetWorthResultDto = { kind: 'empty_book' } | { kind: 'ready', report: NetWorthReportDto }`, and likewise per report; no generics, which ts-rs exports poorly). Values are `AggregateValuationDto`. Requests: `{ period, today, sign? }`, plus `side`, `category` for Where the money goes.
- Operations: `report_net_worth`, `report_income_and_spending`, `report_where_the_money_goes`, `report_spending_over_time`, book scope.

- [ ] **Step 1: Write the failing tests**: `report_ops.rs` — each op answers through `dispatch` for the AC4 book; `custom` with `from > to` → error code `report.period_reversed`; an empty book → `{ kind: 'empty_book' }`; decimals serialise as strings. `apps/server/tests/reports.rs` — `POST /api/v1/report_net_worth` on an unlocked encrypted book returns 200 and `kind: 'ready'`. Desktop `ipc.rs` — `report_income_and_spending` over IPC.
- [ ] **Step 2:** `cargo test -p ocash-api --test report_ops` → FAIL.
- [ ] **Step 3: Implement** DTOs with `From` impls next to the existing `AggregateValuationDto`; register in `operations.rs`; `just gen`.
- [ ] **Step 4:** `cargo test -p ocash-api -p ocash-server -p ocash-desktop` (the touched test files), clippy for the three, fmt, `just gen-check`.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: report operations over both transports`.

---

### Task 11: Reports area: route, period, state, commands

**Files:**

- Create: `ui/src/features/reports/url.ts`, `url.test.ts`, `state.ts`, `state.test.ts`, `queries.ts`, `commands.ts`, `commands.test.ts`, `testing.ts`, `ReportsView.vue` (shell only: header, `OTabs`, period control, Chart/Table toggle, "All amounts in {currency}"), `PeriodControl.vue`
- Modify: `ui/src/shell/router.ts` (`/reports` redirect, `/reports/:report(net-worth|income-and-spending|where-the-money-goes|spending-over-time)`), `ui/src/shell/Sidebar.vue` (Reports becomes a `RouterLink`), `ui/src/commands/global.ts` (`go.reports` available, runs the last report), `ui/src/stores/book-storage.ts` (`lastReport`, `reportPeriod`), `ui/src/stores/prefs.ts` (`reportView`), `ui/src/i18n/locales/{en,de}.json`, `ui/src/i18n/notes.json`

**Interfaces:**

- Consumes: Task 10 DTOs.
- Produces:

```ts
export type ReportId =
  | "net-worth"
  | "income-and-spending"
  | "where-the-money-goes"
  | "spending-over-time";
export interface ReportUrl {
  period: ReportPeriodDto;
  side: "spending" | "income";
  category: string | null;
}
export function parseReportUrl(q: LocationQuery): ReportUrl; // unknown values fall back to Last 12 months / spending / null
export function reportQuery(
  u: ReportUrl,
  report: ReportId,
): Record<string, string>; // period=last_12_months|…|custom&from=YYYY-MM&to=YYYY-MM; side/category only for where-the-money-goes
export function periodChoices(fiscalStart: string): PeriodChoice[]; // fiscal entries only when ≠ '01-01'
export function lastReportRoute(bookId: string): string; // '/reports/<last>?<period>' or '/reports/net-worth'
export function rememberReport(
  bookId: string,
  report: ReportId,
  u: ReportUrl,
): void;
export function useReport<Op extends ReportOp>(
  name: Op,
  request: Ref<RequestOf<Op>>,
): UseQueryReturnType<ResponseOf<Op>, OcashError>; // keepPreviousData, key includes request and today
```

Commands `reports.netWorth`, `reports.incomeAndSpending`, `reports.whereTheMoneyGoes`, `reports.spendingOverTime` (global) and `reports.toggleTable` (context Reports; label "Show as table" / "Show as chart" by current view).

- [ ] **Step 1: Write the failing tests**:
  - `url.test.ts`: round-trip of every period; `custom` with bad months falls back; side and category only kept for where-the-money-goes.
  - `state.test.ts`: `FEAT-REPORTS-BASIC-AC18: sidebar restores last report and period`, `/reports redirects to the last report`, first time → Net worth.
  - `commands.test.ts`: the five commands exist with the spec's labels; `G R` runs `go.reports`; `reports.toggleTable` flips `prefs.reportView`.
  - A `mountShell` test: `FEAT-REPORTS-BASIC-AC13: chart/table choice persists when switching reports`; switching tabs keeps the period; `fiscal entries offered only with fiscal_year_start 04-01` (AC17 UI half); `late_response_of_old_period_is_not_shown` (deferred mock responses resolved out of order).
- [ ] **Step 2:** `pnpm -C ui exec vitest related --run src/features/reports/url.ts src/features/reports/state.ts src/features/reports/commands.ts` → FAIL.
- [ ] **Step 3: Implement.** `ReportsView` renders the active report component in a slot per tab; reports from Tasks 13–16 plug in.
- [ ] **Step 4:** eslint, prettier `--check`, vitest related on the touched files; `pnpm -C ui check:i18n`.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: reports area, routes and period (AC13, AC17, AC18)`.

---

### Task 12: Chart frame and scales

**Files:**

- Create: `ui/src/features/reports/charts/scale.ts`, `scale.test.ts`, `ChartFrame.vue`, `ChartFrame.test.ts`, `IncompleteMessage.vue`, `present.ts`, `present.test.ts`

**Interfaces:**

- Produces:

```ts
export function linearScale(
  values: DecimalText[],
  px: number,
): { y(v: DecimalText): number; ticks: DecimalText[] }; // zero always in the domain; nice ticks (decision 13)
export function bucketLabel(
  b: BucketDto,
  kind: BucketKindDto,
  f: Formats,
): string; // "Nov 2026", "Mar–Dec 2006", "2026 so far"
export function thinLabels(count: number, widthPx: number): number; // step 1, 2 or 3
export function missingMessage(
  m: MissingPriceDto[],
  buckets: BucketDto[],
  kind: BucketKindDto,
  f: Formats,
): string; // "VWCE (Jan–Mar 2026, Jun 2026)"
export function searchLink(
  b: BucketDto,
  account?: { id: string; sub: boolean },
): RouteLocationRaw; // decision 14
```

`ChartFrame` props: `name: string` (accessible name), `summary: string`, `items: { id: string; text: string; activatable: boolean }[]`, `height` from density. One tab stop (`role="group"`, `aria-roledescription="chart"`, `aria-describedby` → summary); ←/→ (and ↑/↓ for ranked bars) move the active item and `announce(text)`; `Enter` emits `activate(id)` when `activatable`; exposes `active` to the slot for drawing the focus mark and tooltip. Forced colours: the slot gets `patternId(index)` for `<pattern>` fills defined once in the frame. Transitions use `--o-duration` ≤ 200 ms and none under `prefers-reduced-motion`.

`IncompleteMessage`: `warning` `OInlineMessage` with the spec's copy and an **Add a price** link to `/prices?focus=<first missing commodity id>`.

- [ ] **Step 1: Write the failing tests**:
  - `scale.test.ts`: zero is in the domain for all-positive and all-negative data; ticks for `['0.00','8420.10']` are `0, 2000, 4000, 6000, 8000, 10000`; `y` maps `'0'` to the baseline.
  - `present.test.ts`: `bucketLabel` cases (month, whole year, partial first year, so far) in `en` and `de`; `missing_message_lists_every_range`; `thinLabels` gives 1 for 12 buckets at 900 px, 2 for 36 at 900 px, 3 for 36 at 480 px; `searchLink` builds `/search?period=custom&from=2026-11-01&to=2026-11-30`.
  - `ChartFrame.test.ts`: `FEAT-REPORTS-BASIC-AC14: arrow keys move and announce`, `Enter activates only activatable items`, `has accessible name and summary`, `one tab stop`, `forced-colours patterns defined`.
  - `IncompleteMessage`: `FEAT-REPORTS-BASIC-AC2: names VWCE (Jan–Mar 2026) and links to /prices?focus=<id>`.
- [ ] **Step 2:** vitest related → FAIL. **Step 3:** implement. **Step 4:** eslint, prettier, vitest related, `pnpm -C ui check:styles`.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: chart frame, scales and incomplete message (AC2, AC14)`.

---

### Task 13: Net worth view

**Files:**

- Create: `ui/src/features/reports/NetWorthReport.vue`, `NetWorthReport.test.ts`, `charts/LineChart.vue`, `ReportTable.vue` (the shared table: real `<table>` with `<th scope>`; tree rows indented with `aria-level`)

**Interfaces:**

- Consumes: `useReport`, `ChartFrame`, `linearScale`, `bucketLabel`, `IncompleteMessage`.
- `LineChart` props: `series: { name: string; values: (AggregateValuationDto)[]; emphasis: boolean; tone: string }[]`, `buckets`, `kind`. Draws the known part; `triangle-alert` above a point whose value is `missing`; stale only in tooltip and table with the price date; end labels; no click.

- [ ] **Step 1: Write the failing tests** (mock client):
  - `FEAT-REPORTS-BASIC-AC1: Nov and Dec points and headline €2,900.00` (tooltip texts for both points via arrow keys; Dec label contains "so far").
  - `FEAT-REPORTS-BASIC-AC2: Jan–Mar points carry the warning icon`.
  - `FEAT-REPORTS-BASIC-AC13: table shows buckets newest first and the balance sheet on the last day`.
  - `FEAT-REPORTS-BASIC-AC18: series named What you own, What you owe, Net worth, no forbidden term` (`expectNoForbiddenTerm` over the rendered text in plain mode).
  - `Enter on a point does nothing` (4.4).
  - `stale value shows the icon only in tooltip and table, with the price date` (3.5).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** eslint, prettier, vitest related, `check:i18n`, `check:styles`.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: net worth report (AC1, AC2, AC13, AC18)`.

---

### Task 14: Income and spending view

**Files:**

- Create: `ui/src/features/reports/IncomeSpendingReport.vue`, `IncomeSpendingReport.test.ts`, `charts/ColumnChart.vue` (grouped and, via `stacked` prop, stacked columns; Task 16 uses the stacked mode)

**Interfaces:**

- `ColumnChart` props: `buckets`, `kind`, `series: { name: string; colour: number; values: DecimalText[] /* already ≥ 0 for stacking */ }[]`, `stacked: boolean`, `itemText(bucketIndex, seriesIndex): string`, `activatable(bucketIndex, seriesIndex): boolean`; emits `activate`. Stacked segments separated by a 2 px `--o-color-surface` gap.

- [ ] **Step 1: Write the failing tests**:
  - `FEAT-REPORTS-BASIC-AC4: Nov bars and tooltip "Saved €1,670.00"`.
  - `FEAT-REPORTS-BASIC-AC5: clicking the Nov spending bar opens Search for 1–30 Nov without filters` (router push asserted; the totals equality is pinned in Task 7).
  - `FEAT-REPORTS-BASIC-AC6: headline "Spent €1,020.00 more than you earned" and no danger colour` (no element with a `danger` class or `--o-color-danger` style).
  - `FEAT-REPORTS-BASIC-AC13: table with total row and the income statement`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** checks as Task 13.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: income and spending report (AC4–AC6)`.

---

### Task 15: Where the money goes view

**Files:**

- Create: `ui/src/features/reports/WhereMoneyGoesReport.vue`, `WhereMoneyGoesReport.test.ts`, `charts/RankedBars.vue`

**Interfaces:**

- `RankedBars` props: `bars: { label: string; amount: AggregateValuationDto; share: ShareDto | null; muted: boolean; activatable: boolean }[]`; emits `activate(index)`. Labels: name left, "€4,120.80 · 13 %" right ("<1 %" for `below_one`).
- Spending/Income `ORadioGroup` (segmented) and breadcrumb ("All categories › Food") update the route (`side`, `category`). Clicking a bar with children sets `category`; a leaf or `Directly` bar opens Search (`sub=0`); Other does nothing.

- [ ] **Step 1: Write the failing tests**:
  - `FEAT-REPORTS-BASIC-AC7: ten bars, then "Other (4 categories)", table lists all 14`.
  - `FEAT-REPORTS-BASIC-AC8: Food drills down, breadcrumb, route has category; Groceries opens Search`.
  - `FEAT-REPORTS-BASIC-AC9: negative category only in the table with −€30.00`.
  - `income switch changes the route side`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** checks as Task 13.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: where the money goes report (AC7–AC9)`.

---

### Task 16: Spending over time view

**Files:**

- Create: `ui/src/features/reports/SpendingOverTimeReport.vue`, `SpendingOverTimeReport.test.ts`

**Interfaces:**

- Consumes: `ColumnChart` with `stacked: true`; colour from `SeriesRowDto.colour`; segment value `max(cell.known, 0)` computed with decimal.js for drawing only. Legend above, in stacking order. Tooltip: every category's amount, largest first, with "more refunds than spending" for negatives, and the column total. Segment click → Search with the category and `sub=1`; Other → Search for the bucket without account. Table: categories × buckets grid, legend order then the folded categories, row and column totals, first column sticky, horizontal scroll.

- [ ] **Step 1: Write the failing tests**:
  - `FEAT-REPORTS-BASIC-AC10: colours 1–7 follow the series, Other uses colour 8 in every column`.
  - `FEAT-REPORTS-BASIC-AC9: negative month adds nothing to the stack and the tooltip says "more refunds than spending"`.
  - `segment click opens Search with sub-accounts; Other without account`.
  - `FEAT-REPORTS-BASIC-AC11: 21 yearly columns, last labelled "2026 so far"`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** checks as Task 13.
- [ ] **Step 5: Commit** `FEAT-REPORTS-BASIC: spending over time report (AC9–AC11)`.

---

### Task 17: States, finishing and full gates

**Files:**

- Modify: `ui/src/features/reports/ReportsView.vue` (states), `ReportsView.test.ts`
- Modify: `specs/features/FEAT-REPORTS-BASIC.md` (`status: implemented`), `specs/index.md`, `docs/architecture.md` (one paragraph on `queries/report/` and `features/reports/`)

- [ ] **Step 1: Write the failing tests** in `ReportsView.test.ts`:
  - `FEAT-REPORTS-BASIC-AC15: empty book shows "Reports appear once you have transactions." with Add transaction` (every tab).
  - `FEAT-REPORTS-BASIC-AC15: empty period shows "Nothing in this period." and Show all time sets period=all_time`.
  - `loading shows a skeleton, then OPending after 300 ms` (fake timers, no real waiting).
  - `error shows Try again and keeps the period`.
  - `period change keeps the old chart dimmed`.
- [ ] **Step 2:** FAIL. **Step 3:** implement with `OEmptyState`, `OSkeleton`, `OPending`, `OInlineMessage`. **Step 4:** targeted checks; `pnpm -C ui typecheck`.
- [ ] **Step 5:** Coverage check: every AC1–AC15, AC17–AC19 has a named test (`grep -rn "AC<n>"` over `crates/` and `ui/src`); list them in the change description.
- [ ] **Step 6:** Spec status `implemented`, index row, architecture paragraph; prettier on the Markdown files.
- [ ] **Step 7: Full gates, once:** `just check`, then `just perf`. Expected: both pass. **No `just e2e`** (paused); say so in the change description.
- [ ] **Step 8: Commit** `FEAT-REPORTS-BASIC: report states; implemented (AC15)`.
