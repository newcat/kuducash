# AGENTS.md

Instructions for AI coding agents (and a reference for humans) working on **KuduCash**, a
spec-driven evolution of GnuCash. Read [`README.md`](README.md) first for the vision.

This file is binding. When it conflicts with your defaults, this file wins. When a spec
conflicts with this file, stop and ask a human.

---

## 0. Foundational decisions

These decisions are fixed. Each is backed by an accepted ADR in `docs/adr/`. Don't work
around them, and don't reopen them in passing. Changing one requires a new ADR that a
human accepts, and then an update to this section and the README.

| Area          | Decision                                                                                                                                                                                                                                                                                    | ADR                                                                                        |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| Platforms     | Desktop app (Windows, macOS, Linux) **and** self-hosted web server, one codebase and one UI. Mobile is a possible later extension.                                                                                                                                                          | [0001](docs/adr/0001-target-platforms.md)                                                  |
| Core          | **Rust** (stable, edition 2024): domain, application, storage, server                                                                                                                                                                                                                       | [0002](docs/adr/0002-tech-stack.md)                                                        |
| Desktop shell | **Tauri 2**                                                                                                                                                                                                                                                                                 | [0002](docs/adr/0002-tech-stack.md)                                                        |
| Web server    | **axum** binary `kuducash-server`                                                                                                                                                                                                                                                           | [0002](docs/adr/0002-tech-stack.md)                                                        |
| UI            | **Vue 3 + TypeScript (strict)**, Vite, pnpm                                                                                                                                                                                                                                                 | [0002](docs/adr/0002-tech-stack.md)                                                        |
| Architecture  | Layers `ui → transport → app → domain ← storage`; **one API contract** (`kuducash-api`) exposed over Tauri IPC and `POST /api/v1/<name>`; UI uses the `KuduCashClient` interface only; TS types are generated from Rust                                                                     | [0003](docs/adr/0003-architecture-and-api.md)                                              |
| Storage       | **One SQLite file per book** (`.kuducash`), rusqlite with bundled SQLCipher, WAL, versioned forward-only migrations, single writer                                                                                                                                                          | [0004](docs/adr/0004-storage-sqlite.md), [0010](docs/adr/0010-encryption-at-rest.md)       |
| Encryption    | **SQLCipher 4 encryption at rest**, optional and **on by default**; optional recovery key (the raw DB key; can be shown again after re-entering the passphrase, ADR 0011); desktop may remember the key in the OS keychain (opt-in per book); keys only in memory (`zeroize`), never logged | [0010](docs/adr/0010-encryption-at-rest.md)                                                |
| Money         | **`rust_decimal`** with per-commodity smallest unit; `Money = amount + commodity`; decimals are **strings** in JSON and storage; no floats, and no JS `number` for money                                                                                                                    | [0005](docs/adr/0005-money-representation.md)                                              |
| UI components | **Reka UI** headless primitives + our own design system (CSS-variable tokens, `K*` components); TanStack Table/Virtual/Query, Pinia, vue-i18n, Vue Router                                                                                                                                   | [0006](docs/adr/0006-ui-components-design-system.md)                                       |
| Web mode      | **Single-user** server, **encrypted books only**; **login = unlocking the book** (no stored password or hash); key held in memory for the session only; binds to localhost by default, TLS via reverse proxy                                                                                | [0007](docs/adr/0007-web-mode-single-user.md), [0010](docs/adr/0010-encryption-at-rest.md) |
| License       | **GNU AGPL-3.0-or-later**                                                                                                                                                                                                                                                                   | [0008](docs/adr/0008-license.md)                                                           |
| Tooling       | `justfile` entry point (`just check` is the quality gate); clippy, rustfmt, proptest, insta, cargo-deny; ESLint, Prettier, vue-tsc, Vitest, Playwright + axe                                                                                                                                | [0009](docs/adr/0009-tooling-and-quality-gates.md)                                         |

See [`docs/architecture.md`](docs/architecture.md) for the repository layout and
dependency rules between crates.

## 1. Core principles

1. **Specs are the source of truth.** You implement what accepted specs say, no more,
   no less. You do not invent requirements.
2. **Correctness over features.** This is accounting software. A missing feature is an
   inconvenience; a wrong balance is a disaster.
3. **Traceability.** Every change links to a spec ID. Every acceptance criterion links
   to tests. Anyone should be able to answer "why does this code exist?" and "what
   proves this requirement holds?"
4. **Small, focused changes.** One spec, or one clearly scoped slice of one, per change.
5. **Ask rather than guess.** If a spec is ambiguous, incomplete or contradictory, do
   not fill the gap with assumptions in code. Raise it (see §6).

## 2. Where things live

| Path                   | Purpose                                                                                                 |
| ---------------------- | ------------------------------------------------------------------------------------------------------- |
| `specs/_template.md`   | Template for every new spec                                                                             |
| `specs/glossary.md`    | Canonical domain terms. Use these names in code.                                                        |
| `specs/domain/`        | Accounting model, invariants, data rules                                                                |
| `specs/features/`      | User-facing features and their behaviour                                                                |
| `specs/ux/`            | UX principles, interaction patterns, design system                                                      |
| `specs/nfr/`           | Non-functional requirements (security, performance, a11y, i18n)                                         |
| `specs/index.md`       | List of all specs with status, in dependency order                                                      |
| `docs/adr/`            | Architecture decision records (numbered, immutable once accepted)                                       |
| `docs/architecture.md` | Repository layout, module boundaries, dependency rules                                                  |
| `crates/`              | Rust libraries: `kuducash-domain`, `kuducash-app`, `kuducash-storage-sqlite`, `kuducash-api`, importers |
| `apps/desktop/`        | Tauri desktop shell                                                                                     |
| `apps/server/`         | axum web server (`kuducash-server`)                                                                     |
| `ui/`                  | Vue + TypeScript UI, shared by desktop and web                                                          |
| `e2e/`                 | Playwright end-to-end tests                                                                             |
| `tests/fixtures/`      | Shared synthetic sample books and import files                                                          |
| `justfile`             | The single entry point for building, testing and checking                                               |

If a path doesn't exist yet and your task needs it, create it in line with this table.

## 3. Specs

### 3.1 Spec lifecycle

Each spec has a `status` in its front matter:

| Status        | Meaning                                          | Agents may…                                 |
| ------------- | ------------------------------------------------ | ------------------------------------------- |
| `draft`       | Being written, not agreed                        | Edit and propose changes; **not implement** |
| `review`      | Ready for human review                           | Comment, point out gaps; **not implement**  |
| `accepted`    | Agreed, ready to build                           | Implement                                   |
| `implemented` | All acceptance criteria covered by passing tests | Maintain, fix bugs                          |
| `deprecated`  | Superseded (front matter names the successor)    | Remove code when the spec says so           |

Only a human moves a spec to `accepted`. An agent may move a spec to `implemented`
when every acceptance criterion has passing tests, and must say so in the change
description.

### 3.2 Spec format

Every spec is a Markdown file built from `specs/_template.md`:

```markdown
---
id: FEAT-RECONCILE # stable, unique, never reused
title: Reconcile an account against a statement
status: draft
depends_on: [DOM-ACCOUNT, DOM-TRANSACTION]
---

## Summary

One paragraph: what this is and why the user cares.

## Context & motivation

Problem being solved; how GnuCash does it and what we improve.

## User stories

- As a <user>, I want <goal>, so that <benefit>.

## Behaviour

Precise description of rules, states and flows. Use the glossary's terms.

## Acceptance criteria

- **FEAT-RECONCILE-AC1**: Given …, when …, then …
- **FEAT-RECONCILE-AC2**: …

## UX notes

Layout, interactions, keyboard shortcuts, empty/error/loading states, copy text.

## Out of scope

What this spec deliberately does not cover.

## Open questions

Unresolved items. A spec with open questions that affect behaviour cannot be accepted.

## Resolved questions

Answered questions with their decision; moved here from Open questions during review.
```

ID prefixes: `DOM-` (domain model), `FEAT-` (feature), `UX-` (UX rule or pattern),
`NFR-` (non-functional: performance, security, accessibility). Acceptance criteria are
`<SPEC-ID>-AC<n>`. IDs are never renumbered or reused; retired criteria are struck
through, not deleted.

### 3.3 Writing good specs

- Write criteria as **Given / When / Then**, observable from the outside (UI, API,
  stored data), not as implementation instructions.
- Cover the unhappy paths: invalid input, empty states, conflicts, very large data,
  cancellation, undo.
- Give concrete examples with real numbers, especially for anything involving money,
  rounding, currencies or dates.
- Keep specs technology-neutral unless an ADR already fixes the technology.
- Link, don't duplicate. Reference `DOM-` specs instead of restating invariants.
- Format every Markdown file you create or change with Prettier before committing
  (`pnpm -C ui exec prettier --write <files>`, §4.3).

## 4. Implementation workflow

For every task:

1. **Read** the target spec, everything in its `depends_on`, relevant ADRs,
   `docs/architecture.md` and `specs/glossary.md`.
2. **Check status.** Only implement `accepted` (or bug-fix `implemented`) specs.
3. **Plan.** Map each acceptance criterion to the code and tests you will write. If any
   criterion can't be mapped cleanly, stop and raise it.
4. **Test first.** Write failing tests for the acceptance criteria, then make them pass.
   Use unit, component or integration tests for this (§4.2), never end-to-end tests.
5. **Implement** the smallest change that satisfies the spec. No speculative features,
   no "while I'm here" refactors outside the spec's scope.
6. **Verify** the files you created or changed with the targeted checks of §4.3: format,
   lint and test only those files (and the tests that exercise them). They must pass.
   Don't run `just check`, `just perf` or `just e2e` per task; they run once at the end
   of a feature branch (§4.3). Never claim something works without having run it.
7. **Describe the change**: spec IDs implemented, criteria covered (with test names),
   deviations or open questions, and anything a reviewer should look at closely.

### 4.1 Traceability in tests

Every test that verifies an acceptance criterion names it, e.g. in the test name or an
annotation/tag the test framework supports:

```
test "FEAT-RECONCILE-AC2: difference is zero when cleared splits match statement"
```

A criterion without a test is not done. A test without a criterion is fine for
internal units, but behaviour-level tests should trace to a spec. A criterion may be
covered at any layer of §4.2.

### 4.2 The test pyramid

Many fast tests at the bottom, few slow ones at the top. Put each test at the **lowest
layer that can fail** for the behaviour it checks.

| Layer       | What it covers                                                                                                                                                                                                                           | Where                                                   | Runs in      |
| ----------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------- | ------------ |
| Unit        | Pure logic: domain rules, parsing, formatting, matching, stores                                                                                                                                                                          | `#[test]` in the crate; `*.test.ts` without mounting    | `just check` |
| Component   | One Vue component (or a view, a dialog with its host): rendering, props, events, keyboard, ARIA                                                                                                                                          | `*.test.ts` with `mountComponent` (§4.4)                | `just check` |
| Integration | Several parts together: a crate against real SQLite, the API through its transports, the whole UI shell against a mock `KuduCashClient` (`mountShell`, §4.4)                                                                             | `crates/*/tests`, `apps/*/tests`, `ui/src/**/*.test.ts` | `just check` |
| End-to-end  | One happy-path journey through the real browser and server (`e2e/tests/journey.spec.ts`), and browser-only checks of the design-system gallery (`e2e/tests/gallery.spec.ts`): axe, focus, motion, zoom, clipping, density. Nothing else. | `e2e/tests` (Playwright)                                | `just e2e`   |

**End-to-end tests are slow and run seldom.**

- Don't run them while working, and never for test-first work (red, then green). They
  only confirm behaviour at the end.
- When you change an end-to-end test, or behaviour one of them covers, run **only the
  gallery or the journey**, once, when the change is otherwise done:
  `just e2e --project=gallery` or `just e2e --project=journey`.
- Run the full `just e2e` once at the end of a feature branch, before a release, and in
  a full review of a branch (§4.3). CI runs it too.
- Don't add end-to-end tests. Extend the journey only for a new interaction between UI
  and server that no lower layer can show, and add browser-only checks to the gallery. A
  new e2e spec file needs a human's agreement.

### 4.3 Targeted checks while working, full gates at the end

`just check` takes several minutes, and `just perf` and `just e2e` longer. While working,
check **only the files you created or modified**, plus the tests that exercise them
(file paths after `pnpm -C ui exec` are relative to `ui/`):

| Changed                                                                    | Run                                                                                                                                                                                                                                           |
| -------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rust files                                                                 | `cargo fmt --all -- --check` (or `rustfmt --edition 2024 --check <files>`); `cargo clippy -p <crate> --all-targets -- -D warnings` and `cargo test -p <crate> [<filter>]` for each touched crate                                              |
| UI `.ts` / `.vue` files                                                    | `pnpm -C ui exec eslint <files>`; `pnpm -C ui exec prettier --check <files>`; `pnpm -C ui exec vitest related --run <files>` (the tests that import them); `pnpm -C ui typecheck` once before committing, as vue-tsc can't check single files |
| Markdown files anywhere (specs, ADRs, docs, plans, `README.md`, this file) | `pnpm -C ui exec prettier --write <files>` (paths relative to `ui/`, e.g. `../specs/features/FEAT-X.md`), then `--check`. Required for every Markdown file you create or change                                                               |
| Other UI files (JSON, CSS)                                                 | `pnpm -C ui exec prettier --check <files>`                                                                                                                                                                                                    |
| Message catalogs or user-visible text                                      | `pnpm -C ui check:i18n`                                                                                                                                                                                                                       |
| Styles                                                                     | `pnpm -C ui check:styles`                                                                                                                                                                                                                     |
| API DTOs                                                                   | `just gen`, then `just gen-check`                                                                                                                                                                                                             |
| Dependencies                                                               | `cargo deny check`                                                                                                                                                                                                                            |
| An end-to-end test, or behaviour one covers                                | only that spec, once, when the change is otherwise done (§4.2)                                                                                                                                                                                |

The full gates run **once, at the end of a feature branch's implementation**, to confirm
everything still builds and passes together:

- `just check`, `just perf` and the full `just e2e` run before a feature branch is merged
  or presented as finished, before a release, and in a full review of a branch. CI runs
  them too.
- Don't run them after each task, each commit, or while doing test-first work. A commit
  in the middle of a branch needs its targeted checks green, not the full gates.
- If a full gate fails at the end, fix the cause, rerun the targeted checks of what you
  changed, and then rerun that gate once.

### 4.4 UI tests

The UI suite has well over a thousand tests, and every millisecond per test counts. A UI
test checks **one thing at the layer it lives in**, and reaches the state it needs by the
shortest way, not by clicking through the app.

- **Rules go in pure functions.** A rule a component decides (what a form offers, when a
  field shows, what a choice turns into) belongs in a `.ts` module next to the component
  (e.g. `account-form.ts`), unit-tested case by case without mounting. The component test
  then checks only that the component follows the rule, once.
- **Mount the component, not the app.** `mountComponent` (`src/test/mount.ts`) gives a
  component, view or dialog host what the shell would: stores, a router at a path (real
  routes, no views loaded), the query client, a mock client, i18n, the platform and the
  format context. `mountShell` (`src/test/shell.ts`) is only for the shell's own behaviour:
  boot, navigation chrome, global commands and journeys across views.
- **Import fixtures and helpers from `src/test/book.ts` and `src/test/dom.ts`.**
  `src/test/shell.ts` imports the whole app, so a test that imports from it loads every
  view, even without mounting the shell.
- **Don't drive a child component to set up a state.** A child that is tested on its own
  (`KCombobox`, `KSelect`, `KDateInput`, …) is not tested again by clicking through it to
  reach a value. Start from props or the store, or emit the child's own event (e.g.
  `update:modelValue`). Never write a component's private refs: they aren't its contract.
  Opening a list mounts every option (lists up to 200 options aren't virtualised), which
  costs milliseconds per option in jsdom.
- **Keep a few journeys.** Each feature keeps its acceptance criteria's main flows as
  click-through tests (type, pick, press Enter, as a user would). Everything else is
  tested lower down.
- **Assert on what the test is about.** Scope queries and checks to the component under
  test (`within(dialog())`, the open list), not `document.body`: other parts have their
  own tests.
- **`settle()` waits until the UI is quiet**, however many rounds that takes; call it once
  after an action, not in loops.
- **Never depend on the real clock.** A test with "today", "5 minutes ago" or a date
  default sets it with `setClock(new Date(…, 12, 0))` (`src/test/dom.ts`) and calls
  `vi.useRealTimers()` after it. Don't fake `Date` yourself: `setClock` keeps `Date.now`
  moving forward on every read, without which Vue drops events at random.
- **A test without a DOM runs in Node.** A file that mounts nothing and touches no DOM API
  starts with `// @vitest-environment node`; it then skips creating a jsdom (~0.4 s).
- **Know where the time goes.** The first test of each file also pays for loading its
  modules (half a second or more); later tests should take tens of milliseconds, not
  hundreds. A slow test is a sign it mounts or clicks through more than it checks: time
  its steps (`performance.now()`) before guessing.

## 5. Engineering rules

### 5.1 Accounting correctness (non-negotiable)

- **No floating point for money.** Use exact decimal or integer-minor-unit types with
  an explicit commodity/currency. Mixing currencies without an explicit exchange rate is
  a type error or a runtime error, never a silent conversion.
- **Every transaction balances.** The sum of splits per currency is zero. This is
  enforced in the domain core, not only in the UI.
- **Rounding is explicit.** Every rounding operation names its rule and precision, as
  defined in the domain specs.
- **No silent data loss.** Edits and deletions are recorded so they can be undone and
  audited. Writes are atomic; a crash never leaves a half-written transaction.
- **Dates are dates.** Posting dates are calendar dates without time zones;
  timestamps are stored in UTC. Never mix them.
- **Invariants are tested with property-based tests** where the toolchain allows it
  (e.g. "any sequence of valid operations keeps the book balanced").

### 5.2 Architecture

- **Layered, with dependencies pointing inward:**
  `ui → transport (Tauri / axum) → kuducash-app → kuducash-domain ← kuducash-storage-sqlite`.
  `kuducash-domain` has no dependency on UI, storage, network or the clock (inject them).
- **One way to change data.** All mutations go through application-layer commands, which
  makes undo, audit, validation and scripting uniform.
- **One API contract.** New capabilities are added to `kuducash-api` and exposed through
  **both** transports. Transports contain no logic. Never add a Tauri-only or HTTP-only
  endpoint unless a spec requires it.
- **Generated types only.** Never hand-write TypeScript types that mirror Rust DTOs; run
  `just gen` and commit the result.
- **Both delivery modes, always.** A feature is done when it works on desktop and in
  web mode. Desktop-only capabilities go behind the UI's `Platform` interface with a
  web fallback.
- **Storage** is transactional, schema-versioned, and every schema change ships with a
  forward migration and a test that migrates a fixture from the previous version.
- **Importers and exporters** are adapters behind interfaces, each tested against real
  sample files in `tests/fixtures/`.
- Follow the module boundaries in `docs/architecture.md`. Changing a boundary requires
  an ADR.

### 5.3 Code quality

- Use glossary terms for names. If the spec says "split", the code says `Split`, not
  `Entry` or `Line`.
- Strong typing; make illegal states unrepresentable where practical.
- Readable over clever. Small functions, clear names, comments that explain _why_.
- No new dependency without justification in the change description; a significant
  dependency (framework, database, UI toolkit) requires an ADR.
- Handle errors explicitly. User-facing errors are actionable and in plain language;
  internal details go to logs.
- Never log or expose financial data or credentials beyond what is needed for debugging,
  and never send user data over the network unless a spec requires it.
- **Passphrases, keys and recovery keys** never appear in logs, errors, URLs, crash
  reports or API responses. Keep them in `zeroize`/`secrecy` types (ADR 0010).

### 5.4 UX implementation

- Follow `specs/ux/` and the design system; do not invent new patterns or components
  ad hoc. Propose them as a `UX-` spec instead.
- Vue conventions: Composition API with `<script setup lang="ts">`, single-file
  components, typed props and emits. Server state via TanStack Query over
  `KuduCashClient`; Pinia only for real cross-component UI state. Style with design tokens
  (CSS custom properties), never hard-coded colours or spacing.
- **The UI does no accounting.** Balances, totals, validation and rounding come from the
  Rust core. Decimal values from the API are strings; never convert them to `number`.
  Live previews while typing use a decimal library, and the server's result is
  authoritative.
- Every view handles its **empty, loading, error and large-data** states.
- Every action reachable by mouse is reachable by keyboard. Respect accessibility
  requirements (labels, focus order, contrast, screen-reader text).
- All user-visible text is localisable; numbers, currencies and dates use the user's
  locale.
- Destructive actions are undoable or confirmed; prefer undo.
- Plain language by default; accounting terminology where the user has opted in or the
  spec says so.

### 5.5 Performance

Targets live in NFR-PERFORMANCE. As a baseline, the app must stay responsive with the
reference book of NFR-PERFORMANCE (20 years, 100,000 transactions). Don't load whole books into memory without need;
paginate or stream large lists.

## 6. When the spec isn't enough

If you find ambiguity, a contradiction, a missing edge case, or a criterion that seems
wrong:

1. **Do not guess in code.**
2. Add the question under **Open questions** in the spec (or propose a spec edit) and
   describe it in your change description.
3. If the gap blocks the task, stop and report. If it doesn't, implement the
   unambiguous parts and clearly list what is left.

The same applies if a spec would require breaking a rule in §5. Report the conflict;
don't resolve it yourself.

## 7. Architecture Decision Records

- Location: `docs/adr/NNNN-short-title.md`, numbered sequentially.
- Sections: Context, Decision, Alternatives considered, Consequences, Status
  (`proposed` / `accepted` / `superseded by NNNN`).
- Accepted ADRs are not edited except to mark them superseded; write a new ADR instead.
- Agents may draft ADRs (`proposed`); humans accept them.

The foundational ADRs 0001–0011 are summarised in §0. When an ADR that changes a
foundational decision is accepted, update §0 and the README's Technology section in the
same change.

## 8. Changes, commits and reviews

- One logical change per commit; message starts with the spec ID where applicable:
  `FEAT-RECONCILE: compute statement difference (AC1, AC2)`.
- Spec edits and code changes may share a change only when the code implements exactly
  that spec edit.
- Keep the repository green: never commit failing tests or skipped tests without a
  linked reason.
- Don't commit secrets, personal financial data or real bank exports. Test fixtures use
  synthetic data.

## 9. Definition of done

A task is done when all of these hold:

- [ ] The spec is `accepted` (or the task is a bug fix against an `implemented` spec).
- [ ] Every acceptance criterion in scope has at least one passing test that names it.
- [ ] The targeted checks of §4.3 pass for every file you created or changed. Affected
      end-to-end specs pass if you changed them or the behaviour they cover. At the end
      of a feature branch, `just check`, `just perf` and the full `just e2e` pass
      (§4.3).
- [ ] API changes are exposed via both transports, and generated TS types are
      regenerated and committed.
- [ ] The feature works in both desktop and web mode.
- [ ] Domain invariants still hold (property tests pass).
- [ ] UX states (empty, loading, error, large data) and keyboard access are handled for
      any UI change.
- [ ] User-visible text is localisable.
- [ ] Docs, glossary and ADRs are updated if the change affects them.
- [ ] The change description lists spec IDs, covered criteria, and open questions.
