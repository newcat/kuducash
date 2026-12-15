---
id: NFR-PERFORMANCE
title: Performance — reference book, budgets, design rules and hot-path tests
status: accepted
depends_on: [UX-PRINCIPLES, DOM-DATA-MODEL, FEAT-REGISTER, UX-APP-SHELL]
---

## Summary

How fast KuduCash needs to be, measured against a realistic **reference book** for personal
and small-business use. It sets a few generous budgets, a handful of design rules that
keep KuduCash fast without special effort, and **five hot-path tests**. It deliberately
does not optimise for enterprise-scale books. A view that takes up to a second to load
is acceptable. Correctness and simplicity come first (CLAUDE.md §1).

## Context & motivation

KuduCash is for individuals, households and small businesses. Even a meticulous user who
records everything for 20 years ends up with well under 100,000 transactions. Earlier
specs carried provisional, stricter numbers (300 ms views, books of 500,000
transactions, 10,000 accounts) "until NFR-PERFORMANCE defines exact budgets". This spec
replaces them with targets that fit the audience. It also limits performance testing to
the paths users hit constantly.

## User stories

- As a user, I want typing, ticking and navigating to feel instant.
- As a user with many years of data, I want my registers and totals to open in about a
  second, not get slower every year until they're unusable.
- As a developer, I want a few clear budgets and a small test set, not a performance
  project.

## Behaviour

### 1. Reference book and reference machine

1. **Reference book** (generated synthetically, never real data):

   | Property                | Value                                                                |
   | ----------------------- | -------------------------------------------------------------------- |
   | Time span               | 20 years                                                             |
   | Transactions            | 100,000 (about 420 a month)                                          |
   | Splits                  | about 230,000 (most transactions have 2 splits, about 10 % have 3–6) |
   | Accounts and categories | 300                                                                  |
   | Largest account         | 40,000 transactions (the main bank account)                          |
   | Currencies / securities | 4 / 15                                                               |
   | Prices                  | 10,000                                                               |
   | History entries         | 150,000                                                              |

2. A **generator** (`just gen-reference-book`) builds it deterministically from a fixed
   seed, encrypted or not. It isn't committed, because of its size. Tests generate it on
   demand and cache it locally.
3. **Reference machine:** a mid-range laptop about five years old (4 CPU cores, 8 GB RAM,
   SSD). In web mode, the budgets apply with the server on that machine over loopback.
   On slower self-hosting hardware (a NAS or Raspberry Pi class device), up to twice the
   budgets is acceptable.
4. **Larger books** (e.g. 1,000,000 transactions) must keep working correctly, but no
   budget applies to them and they aren't tested.

### 2. Budgets

Measured with the reference book open (warm), on the reference machine:

| What                                                                                                                                                           | Budget                      |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------- |
| Visible feedback to input (typing, ticking, selecting, palette keystrokes)                                                                                     | ≤ 100 ms (UX-PRINCIPLES P6) |
| Saving a transaction (command, history entry, durable commit, updated row)                                                                                     | ≤ 300 ms                    |
| Undo or redo of an ordinary command                                                                                                                            | ≤ 300 ms                    |
| Opening a view with its first data (register page, reconcile view, tree balances, overview's Needs attention and Recently added (FEAT-OVERVIEW 5.4), settings) | ≤ 1 s                       |
| "Go to date…" or jumping to a transaction in the largest register                                                                                              | ≤ 1 s                       |
| First search results across the book                                                                                                                           | ≤ 1 s                       |
| Opening a book, excluding key derivation                                                                                                                       | ≤ 2 s                       |
| Desktop app start to start screen                                                                                                                              | ≤ 2 s                       |

1. **Key derivation** when unlocking (about 0.5–1.5 s with SQLCipher's parameters,
   ADR 0010) is a deliberate security cost and isn't budgeted.
2. **Long operations** (imports, migrations, full integrity checks, bulk undo, protection
   changes, reports (FEAT-REPORTS-BASIC 9.5)) have no time budget. They follow UX-PRINCIPLES P6: a pending indicator after
   300 ms, progress after 2 s, cancellation where possible, and navigation is never
   blocked. As a guide, importing 10,000 bank rows or checking the reference book should
   take seconds, not minutes.
3. **Memory:** the desktop app with the reference book open should stay below about
   500 MB. This is a guideline and isn't tested.

### 3. Design rules

These rules make the budgets easy to meet. Code reviews check them, and no dedicated
tests are needed.

1. **No unbounded lists over the API.** Every query that returns a list is paginated, with
   at most 500 items per page. Registers, search results, history and price lists load
   pages on demand.
2. **Aggregates come from the core in one call per view region** (e.g. all sidebar
   balances in one query, UX-APP-SHELL 3.1), never one call per row.
3. **Long lists are virtualised** (`KTable`, UX-DESIGN-SYSTEM). Only visible rows are
   rendered and formatted (NFR-I18N).
4. **Search and palette input is debounced** by about 100 ms before querying the core,
   while matching over already-loaded data (e.g. account names in the palette) happens
   immediately.
5. **Use the derived data of DOM-DATA-MODEL 3** (ordering columns, balance checkpoints) for
   registers and balances. Don't add further caches unless a budget is actually missed.
6. **Measure before optimising.** A performance change needs a measurement that shows the
   problem, and it may never weaken correctness (exact decimals, invariants, durability).

### 4. Hot-path tests

Exactly these five tests exist. They run against the reference book via `just perf`, not
in `just check`. `just perf` runs once at the end of each feature branch (AGENTS.md §4.3),
and CI runs it nightly and on release branches. CI
hardware is noisy, so a test fails only above **twice** its budget. Results are printed,
so trends are visible.

| #   | Hot path                                                                                                             | Measured at                | Budget     |
| --- | -------------------------------------------------------------------------------------------------------------------- | -------------------------- | ---------- |
| P1  | Open the largest register at the newest transactions, then "Go to date" 15 years back, with correct running balances | API level (core + storage) | ≤ 1 s each |
| P2  | Save a new two-split transaction in the largest account (including the history entry and durable commit)             | API level                  | ≤ 300 ms   |
| P3  | Compute all sidebar balances (accounts as of today, categories this month, converted group totals)                   | API level                  | ≤ 1 s      |
| P4  | Open the reference book (unencrypted, so key derivation is excluded), from open to the first query answered          | API level                  | ≤ 2 s      |
| P5  | Palette matching of a 3-character query over 300 account names                                                       | UI unit level (Vitest)     | ≤ 100 ms   |

Everything else, such as rendering speed, scrolling smoothness and report timing, is
verified by using the app, not by automated tests.

#### 4.1 No timing in the normal test suite

`just check` contains no performance checks, and no test in it passes or fails by how fast
the machine is:

1. **Timings and budgets are measured only by the hot-path tests above**, in `just perf`.
2. **No test waits a fixed time** for something to happen, such as a sleep to outlast a
   debounce, a poll or an animation. Delays are under the test's control: debounces go
   through one shared helper that tests flush, longer delays use fake timers, and anything
   else is a wait for the observable state.
3. **A time limit on a test or a wait only guards against a hang.** It is far above the
   test's normal duration, and set once for the suite, not per test.
4. **Scale checks run in `just perf` too.** The checks at 100,000 rows (how many rows a
   list renders and which pages it fetches: UX-DESIGN-SYSTEM-AC18, FEAT-REGISTER-AC26)
   count rather than time, but they're heavy, so they run beside the hot-path tests and
   not in `just check`.
5. **A test that fails intermittently is fixed or removed** before other work continues. It
   is never rerun until it passes.

### 5. Changes to accepted specs

These provisional numbers were replaced when this spec was accepted:

| Spec                      | Current                                                        | New                                                                               |
| ------------------------- | -------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| CLAUDE.md §5.5            | "a book of 20 years and 500,000 transactions"                  | "the reference book of NFR-PERFORMANCE (20 years, 100,000 transactions)"          |
| FEAT-REGISTER 11.2        | 100,000 / 500,000 transactions, 300 ms                         | the reference book, ≤ 1 s for opening and "Go to date…" (NFR-PERFORMANCE budgets) |
| FEAT-REGISTER-AC26        | 100,000 transactions, 300 ms                                   | the largest account of the reference book, ≤ 1 s (covered by hot-path test P1)    |
| FEAT-RECONCILE-AC15       | 5,000 unreconciled, opens within 300 ms, summary within 300 ms | 5,000 unreconciled, opens within 1 s, tick box immediately, summary within 300 ms |
| UX-APP-SHELL 6.5 and AC10 | "even with 10,000 accounts"                                    | "with the reference book's accounts" (covered by P5)                              |
| NFR-I18N 8.2              | "over 500,000 transactions" (example)                          | "over 100,000 transactions"                                                       |

UX-DESIGN-SYSTEM-AC18 (an `KTable` with 100,000 rows renders a bounded number of rows)
stays as it is. It checks virtualisation, not timing.

## Acceptance criteria

- **NFR-PERFORMANCE-AC1**: Given `just gen-reference-book` run twice with the default seed,
  then both books have identical content (apart from the encryption salt), and match the
  profile in section 1.1 (counts within ±1 %).
- **NFR-PERFORMANCE-AC2**: Given the reference book, when `just perf` runs, then tests P1–P5
  run and print their timings. Each passes when it's at most twice its budget.
- **NFR-PERFORMANCE-AC3**: Given every list-returning query in `kuducash-api`, then each takes a
  page size, and the server and desktop transports cap it at 500 items (contract test).
- **NFR-PERFORMANCE-AC4**: Given `just check`, then it doesn't run the hot-path tests or
  generate the reference book.
- **NFR-PERFORMANCE-AC5**: Given the accepted specs listed in section 5, then their
  provisional numbers are replaced as listed.
- **NFR-PERFORMANCE-AC6**: Given the test code of `just check` (test files and their shared
  helpers), then none of it waits a fixed time (a timer with a non-zero delay) or gives a
  test its own time limit (section 4.1).

## UX notes

n/a. The user-facing rules for waiting (pending indicators, progress, cancellation) are in
UX-PRINCIPLES P6.

## Out of scope

- Enterprise-scale books and multi-user load.
- Benchmarks of rendering, scrolling and reports. These are checked by use, not by tests.
- Startup time on slow self-hosting hardware beyond the 2× allowance.
- Memory and file-size budgets beyond the guideline in 2.3.

## Open questions

None.

## Resolved questions

1. **Reference book size.** 100,000 transactions over 20 years, with the largest account at
   40,000 (section 1.1)? (Proposal: yes. That's already more than a very thorough
   personal user produces.)
   _Proposal accepted_
2. **Budgets.** 100 ms feedback, 300 ms saves, 1 s views, 2 s opening and reports (section
   2)? (Proposal: yes.)
   _Proposal accepted_
3. **Test scope.** Only the five hot-path tests, run by `just perf` and nightly CI with a 2×
   tolerance (section 4)? (Proposal: yes.)
   _Proposal accepted_
4. **Amendments.** Replace the provisional numbers in the accepted specs as listed in
   section 5? (Proposal: yes.)
   _Proposal accepted_
5. **Timing in the normal suite.** May tests in `just check` measure time or wait a fixed
   time? (Added 2026-12-08 at the maintainer's request, after flaky tests in M7b.)
   _Decided: no (section 4.1, AC6)._
