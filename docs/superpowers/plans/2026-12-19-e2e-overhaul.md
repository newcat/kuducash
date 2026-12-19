# E2E Overhaul Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the 17 flaky end-to-end spec files with one happy-path journey through
the real browser and server, plus browser-only checks against the design-system gallery,
following the test pyramid.

**Architecture:**

- **Journey** (`e2e/tests/journey.spec.ts`): one test that creates its own book on a
  freshly started server. It enters a transaction, imports a statement (with a match),
  reconciles, undoes, checks History, reloads, locks and unlocks. On every screen it runs
  axe, the clipping check and the Tab walk. For the whole run it records outside requests
  and CSP violations, and at the end it scans the server log.
- **Gallery** (`e2e/tests/gallery.spec.ts`): the existing component checks, plus a new
  **Shell** section (sidebar account tree, command palette, sidebar drawer). The existing
  loops over `[data-section]` therefore also cover the shell parts for axe, focus, zoom
  and German clipping. Forced colours are checked through computed styles instead of
  screenshots.
- **No shared state:** global setup wipes `.books`, and the servers are never reused. The
  single journey can't hit the unlock rate limit: it makes 2 counted attempts, and the
  limit is 5.

**Tech Stack:** Playwright, `@axe-core/playwright`, Vue 3 (gallery section), the existing
`kuducash-server`. **No new dependency.**

**Spec:** the decisions taken in the conversation of 2026-12-19 (listed below), together with
`AGENTS.md` §4.2. Criteria touched: UX-PRINCIPLES AC2, AC4, AC7, AC9, AC10, AC17;
UX-DESIGN-SYSTEM AC5, AC6, AC9, AC10, AC11, AC15, AC16, §12; NFR-I18N-AC16; NFR-SECURITY
AC16, AC18.

### Decisions (taken 2026-12-19)

1. Only **one e2e journey**: the happy path through the most important features. It
   proves the UI–server interaction. Everything else lives at the lower layers.
2. Browser-only checks (axe, focus, motion, zoom, clipping, tabular numerals, density)
   run **against the gallery**, plus axe, clipping and the Tab walk **on each journey
   screen**.
3. **German clipping: gallery only.**
4. **Palette, drawer and account tree are added to the gallery.**
5. **The audit:** every criterion that an e2e test named has a unit, component or
   integration test, except the ones this plan moves to the gallery or the journey. So the
   old app tests can be deleted without losing a criterion.
6. Screenshot comparison is dropped (font rendering differs between machines). Forced
   colours are checked with computed styles.

## Global Constraints

- No test may depend on the real clock. The journey types every date it uses and asserts
  no text derived from "today".
- No fixed waits (`waitForTimeout`). Wait for a condition instead: an element, `fonts.ready`,
  or no running finite animations.
- `retries: 0` in every project. A flaky test must not exist (memory `no-flaky-tests`).
- The servers are always started by global setup. If a port is already answering, setup
  fails with a clear message, and never reuses the server.
- The journey runs in English (`en-US`, Playwright's Desktop Chrome default) at 1280×800.
- Every Markdown file changed is formatted with `pnpm -C ui exec prettier --write`.
- Commit messages start with the spec ID where one applies. They end with the attribution
  lines of the session.

## Review Focus

1. **Port already in use** (a dev server left running): setup must fail at once with the
   port and the server's name, not hang or reuse the server. Task 3, step 1 asserts this
   through `startServers`.
2. **Infinite animations** (the pending spinner): the "animations settled" wait must
   ignore animations with `iterations: Infinity`, or every screen with a spinner times
   out. Task 3, step 3 defines the filter.
3. **A journey that fails halfway** leaves the server running and `.books` filled. The
   next run must still start clean: global setup deletes `.books` as a whole, and teardown
   kills the process groups. Task 3, step 1.
4. **Gallery Shell section without a book:** the tree and the palette need a client, a
   Pinia store and a router. The section must render from the mock client alone and
   must not throw `no Platform provided`. Task 2, step 3.
5. **The statement match depends on the register entry:** if the REWE entry's date or
   amount drifts, line 1 is no longer proposed as a match and "Ready to import" changes.
   The journey asserts "Ready to import: 1" right after the upload, so this fails at the
   right step. Task 3, step 4.

---

### Task 1: Spec and rule changes

**Files:**

- Modify: `AGENTS.md` §4.2 (end-to-end row and the bullets under "End-to-end tests are
  slow and run seldom")
- Modify: `specs/ux/UX-PRINCIPLES.md` (AC2, AC7)
- Modify: `specs/nfr/NFR-I18N.md` (AC16)
- Modify: `specs/ux/UX-DESIGN-SYSTEM.md` (§12 items 1 and 3)
- Modify: `README.md`, `docs/architecture.md` only if their e2e line says more than
  "end-to-end tests" (it doesn't today; leave them as they are)

- [ ] **Step 1: Edit AGENTS.md §4.2.** In the End-to-end row, replace the "What it covers"
      text with: _"One happy-path journey through the real browser and server
      (`e2e/tests/journey.spec.ts`), and browser-only checks of the design-system gallery
      (`e2e/tests/gallery.spec.ts`): axe, focus, motion, zoom, clipping, density. Nothing
      else."_ Replace the bullet "A new end-to-end test needs a reason …`tour`…" with:
      _"Don't add end-to-end tests. Extend the journey only for a new interaction between
      UI and server that no lower layer can show, and add browser-only checks to the
      gallery. A new e2e spec file needs a human's agreement."_ Keep the other bullets, and
      change "only the affected spec files" to "the gallery or the journey".
- [ ] **Step 2: Edit the criteria in place** (same IDs, as AGENTS.md §3.2 requires):
  - UX-PRINCIPLES-AC2: "Given any view" → "Given the component gallery (including its
    shell section) and each screen of the end-to-end journey".
  - UX-PRINCIPLES-AC7: "Given any view in light and dark themes" → "Given the component
    gallery in light and dark themes, and each screen of the end-to-end journey".
  - NFR-I18N-AC16: "when each view of the component gallery and the app shell is
    rendered" → "when each section of the component gallery is rendered, including its
    shell section (account tree, command palette, sidebar drawer)"; drop "visual" from
    "(Playwright visual check)".
  - UX-DESIGN-SYSTEM §12 item 1: append "A shell section shows the account tree, the
    command palette and the sidebar drawer with sample data." Item 3: "Component tests,
    accessibility checks (axe) and visual regression tests" → "Accessibility, focus,
    motion, zoom and layout checks".
- [ ] **Step 3: Format and check.** Run
      `pnpm -C ui exec prettier --write ../AGENTS.md ../specs/ux/UX-PRINCIPLES.md ../specs/nfr/NFR-I18N.md ../specs/ux/UX-DESIGN-SYSTEM.md`,
      then the same with `--check`. Expected: no changes reported.
- [ ] **Step 4: Commit.**
      `git commit -m "AGENTS, UX-PRINCIPLES, NFR-I18N, UX-DESIGN-SYSTEM: one e2e journey plus gallery checks (AC2, AC7, AC16)"`

### Task 2: Gallery shell section and its checks

**Files:**

- Create: `ui/src/shell/SidebarDrawer.vue` (the drawer moved out of `OpenLayout.vue`)
- Modify: `ui/src/shell/OpenLayout.vue:84-98` (uses `SidebarDrawer`)
- Create: `ui/src/design-system/gallery/sections/Shell.vue`
- Modify: `ui/src/design-system/gallery/GalleryView.vue` (adds the section)
- Modify: `e2e/tests/gallery.spec.ts`
- Delete: `e2e/tests/gallery.spec.ts-snapshots/`
- Test: `ui/src/shell/OpenLayout` tests that cover the drawer today (`shell.test.ts` /
  `sidebar.test.ts`, whichever opens it) must still pass unchanged

**Interfaces:**

- Produces: `SidebarDrawer.vue` with props `{ book: BookInfoDto }` and
  `v-model:open: boolean`. It renders the `DialogRoot` … `Sidebar` block that
  `OpenLayout.vue` has today, with the same classes, focus rule (UX-APP-SHELL 10.3) and
  `@navigate` → close.
- Produces: gallery section `data-section="Shell"`, containing:
  - `AccountTree` with `book-id="book-1"`;
  - a button **"Open palette"** that opens `CommandPalette` (`:view="null"`);
  - a button **"Open drawer"** that opens `SidebarDrawer`.

  The section gets its data from
  `provide(clientKey, createMockClient(openBookHandlers()))` (`@/test/book`, which
  imports only types and `@/api/errors`). It uses `BOOK` from the same file as the
  drawer's book.

- [ ] **Step 1: Write the failing gallery tests** in `e2e/tests/gallery.spec.ts`:
  - `UX-PRINCIPLES-AC9: reduced motion in the shell section: palette and drawer fade ≤ 100 ms only`:
    emulate `reducedMotion: "reduce"`, open the gallery, click "Open palette", and run
    the same `check` as the AC11 test (move that check into a function
    `motionCheck(page, what)` at the top of the file, used by both tests). Then press
    Escape, click "Open drawer" and run the check again.
  - `UX-PRINCIPLES-AC4: account tree balances are right-aligned with tabular numerals`:
    the same assertions as the KTable test, scoped to
    `[data-section="Shell"] [role=treeitem] [data-amount]`, with a count > 0.
  - `UX-DESIGN-SYSTEM-AC5: compact makes controls and tree rows 28 px, keeping focus and scroll`:
    viewport 1280×500, open the gallery. The "Theme" combobox and the first Shell
    `treeitem` are 36 px high. Scroll the gallery's scroll container 80 px down, focus
    the "Density" combobox and choose Compact by keyboard (ArrowDown, Enter). Then
    `html[data-density=compact]`, both heights are 28, the Density combobox is focused
    and `scrollTop` is unchanged.
  - Replace the AC15 screenshot with computed styles. Under
    `page.emulateMedia({ forcedColors: "active" })`, every
    `[data-section] :is(button, input, [role=combobox], [role=checkbox], [role=radio], [role=switch])`
    that is visible has a `border-style` other than `none` or an `outline-style` other
    than `none`. The focused element (Tab once in each of Fields, Selection and Data) has
    `outline-width` ≥ 2 px. Each `[aria-selected=true]` or `[aria-checked=true]` element
    has a `background-color` different from its section's. Delete the snapshots folder.
- [ ] **Step 2: Run them to verify they fail.**
      `just e2e --project=gallery` (this builds the UI and the gallery first). Expected:
      the three new tests fail (no Shell section, no "Open palette"); AC15 passes or fails
      on real findings only.
- [ ] **Step 3: Implement `SidebarDrawer.vue`, switch `OpenLayout.vue` to it, and add
      `Shell.vue`.** The section must mount without the app shell. Set the shell store to
      a state in which `CommandPalette` opens, through the store's public actions; don't
      write its private refs. If a component needs `platformKey`, it is provided app-wide
      in `main.ts`, so check that the gallery route gets it before adding a provide. Run
      `pnpm -C ui exec vitest related --run src/shell/OpenLayout.vue src/shell/SidebarDrawer.vue`.
      Expected: PASS.
- [ ] **Step 4: Run the gallery project again.** `just e2e --project=gallery`. Expected:
      all pass. The existing axe, focus-ring (AC10), zoom (AC16) and German (NFR-I18N-AC16)
      tests now include the Shell section. Fix any real findings they report in the
      component, not in the test.
- [ ] **Step 5: Targeted checks.** `pnpm -C ui exec eslint` and `prettier --check` on the
      changed `.vue`/`.ts` files and on `../e2e/tests/gallery.spec.ts`;
      `pnpm -C ui typecheck`; `pnpm -C ui check:styles`.
- [ ] **Step 6: Commit.**
      `git commit -m "UX-DESIGN-SYSTEM, UX-PRINCIPLES: gallery shell section; density, tree and forced-colour checks without screenshots (AC4, AC5, AC9, AC15)"`

### Task 3: The journey, its setup, and the old suite removed

**Files:**

- Modify: `e2e/playwright.config.ts`, `e2e/global-setup.ts`, `e2e/helpers/servers.ts`
- Create: `e2e/helpers/screen.ts`, `e2e/tests/journey.spec.ts`
- Delete: `e2e/tests/{a11y,accounts,book-create,history,i18n-layout,import-bank,import-csv,import-gnucash,prefs,privacy,protection,reconcile,register,session,unlock,zz-log-scan}.spec.ts`,
  `e2e/helpers/{views,unlock,ids}.ts`, `crates/kuducash-devtools/src/e2e_book.rs`,
  `crates/kuducash-devtools/src/bin/make-e2e-book.rs` (and `pub mod e2e_book;` in its
  `lib.rs`). Nothing else uses them, but grep again before deleting.
- Modify: `ui/src/test/book.ts:37`: the comment "The e2e book's accounts (make-e2e-book)"
  becomes "The sample book's accounts".
- Modify: `justfile` e2e recipe comment (example args `tests/journey.spec.ts`,
  `--project=gallery`).

**Interfaces:**

- Produces: `checkScreen(page: Page, name: string): Promise<string[]>` in
  `helpers/screen.ts`.
  - It first waits for `document.fonts.ready` and for
    `document.getAnimations().every(a => a.playState !== "running" || a.effect?.getComputedTiming().iterations === Infinity)`
    (via `page.waitForFunction`).
  - It then returns problems prefixed `axe:`, `layout:` and `tab:`. They come from
    `axeViolations(page)`, `layoutProblems(page)`, and from `tabWalk(page)`: `missed`,
    `thinRing`, and whether backward differs from forward (as in the old a11y AC2 test).
- Consumes: `axeViolations` (`helpers/axe.ts`), `layoutProblems`, `tabWalk`
  (`helpers/checks.ts`), `collectCspViolations` (`helpers/csp.ts`), `startServers`.

- [ ] **Step 1: Setup without shared state.**
  - `servers.ts`: when a spec's URL already answers, throw
    `${name}: ${url} is already in use; stop that server first`, always (remove the reuse
    branch and the `CI` check).
  - `global-setup.ts`: `rmSync(books, { recursive: true, force: true })` then
    `mkdirSync(books)`; drop the `make-e2e-book` loop.
  - `playwright.config.ts`:
    - `retries: 0`;
    - projects `gallery` (unchanged) and `journey` (`testMatch: /journey\.spec\.ts/`,
      `baseURL: "http://127.0.0.1:7343"`, `viewport: { width: 1280, height: 800 }`);
    - remove the `app` project.

  Verify by starting a throwaway listener on 7343
  (`python3 -m http.server 7343 --bind 127.0.0.1` in the background), then
  `just e2e --project=journey`. Expected: setup fails at once with
  "kuducash-server: http://127.0.0.1:7343/ is already in use". Stop the listener by its
  PID.

- [ ] **Step 2: Delete the old app tests, helpers and `make-e2e-book`** as listed under
      Files. Then run `cargo clippy -p kuducash-devtools --all-targets -- -D warnings` and
      `pnpm -C e2e exec tsc --noEmit`. Expected: both clean.
- [ ] **Step 3: Write `helpers/screen.ts`** with `checkScreen` as in Interfaces.
- [ ] **Step 4: Write the journey** `e2e/tests/journey.spec.ts`. It is one test named
      `"Journey: create a book, enter, import, reconcile, undo, reload, lock and unlock (UX-PRINCIPLES-AC2, AC7, AC17; UX-DESIGN-SYSTEM-AC6; NFR-SECURITY-AC16, AC18)"`,
      with `test.setTimeout(300_000)`.
  - **Before the first `goto`:** start recording outside requests and Inter font
    responses (as in the old `privacy.spec.ts`), call `collectCspViolations(page)`, and
    create `problems: Record<string, string[]>`. After each screen marked ✓ below,
    `problems[name] = await checkScreen(page, name)`, dropping empty lists.
  - **Constants:** `PASSPHRASE = "harbor lantern pebble orchid"`,
    `BOOK = "Journey book"`, the statement fixture
    `tests/fixtures/import/statements/twelve/camt053-08.xml`.
  - **Steps and assertions**, keyboard-first where the old journeys were. Copy the
    locators from the deleted specs, whose labels are verified:
    1. `/start` → "Create a book" → step 1 ✓"setup", name `BOOK` → step 2, passphrase
       twice → "Create book" → "Save your recovery key" (timeout 30 s) ✓"recovery key".
       Read the key with `KEY_PATTERN` from the dialog for the log scan, tick, Continue.
       Step 3: "Balance today" (first) `1,250.00` → Continue. Step 4: Finish. Expect URL
       `/overview`, "Your book is ready." ✓"overview".
    2. Open Checking from the tree. "Add transaction". In the "New transaction" group:
       date digits `11022026` (the `typeDate` helper from the deleted
       `reconcile.spec.ts`, moved into the journey file), Description `REWE Markt`,
       Category `Groceries`, Amount `42.50`, Enter. The row "REWE Markt" is visible
       ✓"register".
    3. Palette (Mod+K) "Import statement" → set the fixture on "Statement file" → grid
       "Statement lines" (30 s).
       - Expect "Ready to import: 1" (line 1, REWE 42.50 on 2 Nov, is proposed as a
         match for the entry above) ✓"import review".
       - Focus the grid, ArrowDown to line 2 (Acme Corp, +1,200.00), press `k`, type
         `Salary`, Enter on the option, "Set category". Expect "Ready to import: 2".
       - Mod+Enter. Expect the toast "Import finished: 1 transaction added, 1 matched."
         (check the singular form in `en.json`).
       - "Show in register" → in "Discard this import?" choose Discard (10 lines are
         left undecided). Expect heading "Checking".
    4. "More actions" → "Reconcile…" → dialog "Reconcile Checking": date `11302026`,
       "Balance on statement" `1157.50`, Continue. This is −42.50 + 1,200.00; the
       opening balance is dated today, after 30 Nov, so it isn't listed.
       ✓"reconcile". Focus the grid; Space, ArrowDown, Space. The summary reads
       "Balanced". Escape, then Mod+Enter. Expect the exact toast "Reconciled Checking to
       Nov 30, 2026." and "Reconciliation in progress" hidden. Click the toast's Undo;
       "Reconciliation in progress" is visible.
    5. Palette "History". Grid row 2 (row 1 is the day's divider) names the undone
       reconciliation; take the exact copy from `en.json` `history`. ✓"history"
    6. Back to Checking (tree), `page.reload()`. Heading "Checking" and "Reconciliation
       in progress" are still visible.
    7. Focus `main`, Mod+Shift+L. Expect `/unlock` ✓"unlock". Passphrase
       `not the passphrase` + Enter. Expect "That passphrase doesn't unlock this book."
       (30 s). This is the error NFR-SECURITY-AC18 asks for. Then `PASSPHRASE` + Enter.
       Expect heading "Checking" (30 s). Rows "REWE Markt" and "Acme Corp" are visible.
  - **At the end:**
    - `expect(problems).toEqual({})`, `expect(foreign).toEqual([])`, and the Inter
      assertions of the old `privacy.spec.ts`;
    - `expect(violations()).toEqual([])`;
    - read `e2e/.logs/kuducash-server.log` and assert it contains none of: `PASSPHRASE`,
      `not the passphrase`, the recovery key read in step 1, `BOOK`, `Checking`,
      `REWE Markt`, `Acme Corp`, `1250.00`, `1,250`, `42.50`, `1157.50`,
      `DE89370400440532013000`. Also assert no match for
      `/[0-9A-Z]{4}(?:-[0-9A-Z]{4}){13}/` and for the session-id regex of the old
      `zz-log-scan.spec.ts`.
- [ ] **Step 5: Run it once.** `just e2e --project=journey`. Expected: 1 passed. When a
      screen check reports a real accessibility or layout problem, fix it in the UI, with
      a component test where the rule can be shown in jsdom, and list it in the commit
      message.
- [ ] **Step 6: Targeted checks.** `pnpm -C ui exec prettier --check` on the changed e2e
      files (paths `../e2e/...`), `pnpm -C e2e exec tsc --noEmit`,
      `cargo fmt --all -- --check`.
- [ ] **Step 7: Commit.**
      `git commit -m "E2E: one happy-path journey on a fresh server replaces the app suite (UX-PRINCIPLES-AC2, AC7, AC17; NFR-SECURITY-AC16, AC18)"`

### Task 4: Prove stability, then the full gates

**Files:**

- Modify: memory `e2e-paused-pending-overhaul.md` (delete it and its `MEMORY.md` line)
  and `e2e-tests-run-seldom.md` (now: the gallery and the journey; run both at branch
  end).

- [ ] **Step 1: Repeat.** `just e2e --repeat-each=5`. Expected: all 5 runs of each test
      pass, with 0 retries. Any failure is a bug to fix (find the timing dependence), not
      to rerun.
- [ ] **Step 2: Repeat under load.** Run the same command again while
      `cargo build -p kuducash-server --release` runs in the background (CPU
      contention, as on a busy WSL). Expected: all pass. Stop the build by its PID if
      it's still running.
- [ ] **Step 3: Full gates.** `just check` and `just perf`. Expected: pass.
- [ ] **Step 4: Update the two memory notes** as listed under Files.
- [ ] **Step 5: Commit** any fixes from steps 1–3 with their spec IDs. The description lists the
      criteria moved to the gallery (UX-PRINCIPLES-AC4, AC9, AC10; UX-DESIGN-SYSTEM-AC5;
      NFR-I18N-AC16) and to the journey (UX-PRINCIPLES-AC2, AC7, AC17;
      UX-DESIGN-SYSTEM-AC6; NFR-SECURITY-AC16, AC18). It also lists the deleted tests
      with their lower-layer coverage (the audit of 2026-12-19).
