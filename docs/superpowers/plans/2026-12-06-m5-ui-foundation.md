# M5 UI Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the Vue UI that desktop and web share: the `OcashClient` over both transports, the design tokens and `O*` components with their gallery, localisation (catalogs, checks, exact formatting and parsing), and the app shell with sidebar, account tree, command palette, keyboard model and settings, so that M6 and M7 only add feature views.

**Architecture:**
- **One UI package** `ui/` (Vue 3, TypeScript strict, Vite, pnpm), built to `ui/dist`. The desktop shell embeds `ui/dist` (Tauri `frontendDist`) and the server serves it (`ui_folder`). The placeholder page of M4 goes away.
- **The UI talks only to `OcashClient`** (`ui/src/api/`): one typed method `call(name, request)` over the generated `Operations` map, with an HTTP implementation (`POST /api/v1/<name>`, CSRF header) and a Tauri implementation (`invoke('api', …)`). Desktop-only capabilities sit behind `Platform` (`ui/src/platform/`). These two folders are the only places that may import `@tauri-apps/api`.
- **Server state** goes through TanStack Query over `OcashClient`. **UI state** that crosses components (shell state, preferences, drafts, connection, toasts) lives in a few Pinia stores.
- **The design system** (`ui/src/design-system/`) is tokens as CSS custom properties plus thin `O*` wrappers over Reka UI primitives. A dev-only gallery at `/_design` shows every token and component; it is compiled out of production builds.
- **Localisation** (`ui/src/i18n/`): vue-i18n catalogs (en, de) checked by a script in `just check`, plus a formatting and parsing library that works on decimal strings and never on JS `number`.
- **The shell** (`ui/src/shell/`, `ui/src/commands/`) owns shell states, routes, layout, the account tree, the command registry, shortcuts and the palette. Feature views (`ui/src/features/`) register their routes and commands into it.
- **Three small API additions** in `ocash-api`, because the sidebar needs data the API doesn't expose yet: `book_overview`, `list_accounts`, `list_commodities`. Both transports get them through the existing dispatcher, with no transport code.

**Tech Stack:**
- Rust: the existing crates. No new Rust dependency.
- UI (each named by ADR 0002, 0006 or 0009, or by UX-DESIGN-SYSTEM):
  - `vue` 3.5, `vue-router` 4, `pinia` 3, `vue-i18n` 11 (Composition API, JIT message compilation, which needs no `eval`);
  - `reka-ui` 2, `@tanstack/vue-query` 5, `@tanstack/vue-table` 8, `@tanstack/vue-virtual` 3;
  - `lucide-vue-next` (icons, UX-DESIGN-SYSTEM 10), `@fontsource-variable/inter` (bundled Inter WOFF2 under the OFL, UX-DESIGN-SYSTEM 4.1);
  - `decimal.js` (exact arithmetic for amount fields, NFR-I18N 4.8; MIT; precision is configurable and it has `ROUND_HALF_EVEN`);
  - `@tauri-apps/api` 2 (only in `api/` and `platform/`).
- UI dev tools (ADR 0009): `vite` 7, `@vitejs/plugin-vue`, `typescript` 5.9, `vue-tsc`, `vitest`, `@vue/test-utils`, `jsdom`, `eslint` 9 with `eslint-plugin-vue` and `typescript-eslint`, `prettier`, `postcss` (used by the style check), `@playwright/test`, `@axe-core/playwright`.
- Use the newest release of each major above as of the day of Task 1, and commit the lockfile. The change description lists the dependencies with this justification (CLAUDE.md §5.3).

**Spec:**
- Main specs:
  - `specs/ux/UX-PRINCIPLES.md`
  - `specs/ux/UX-DESIGN-SYSTEM.md`
  - `specs/ux/UX-APP-SHELL.md`
  - `specs/nfr/NFR-I18N.md`
  - `specs/nfr/NFR-PERFORMANCE.md` §4 P5
  - `docs/adr/0003-architecture-and-api.md`, `0006-ui-components-design-system.md`, `0009-tooling-and-quality-gates.md`
- Criteria taken over from M4: NFR-SECURITY AC7 (the warning toast), AC8 (desktop inactivity lock), AC16 (Playwright CSP check), AC17 (lint).

### Acceptance criteria in M5

| Spec | Done in M5 | Partly (finished later) |
|------|-----------|--------------------------|
| UX-PRINCIPLES | AC1, AC2, AC4, AC5, AC6, AC7, AC8, AC9, AC10, AC12, AC13, AC16, AC17 | AC3: the Undo toast and undo command here; destructive actions arrive in M6/M7. AC11: start screen and tree here; every feature view adds its own. AC14: drafts storage here; the transaction draft is M7. |
| UX-DESIGN-SYSTEM | AC1–AC18 | — |
| UX-APP-SHELL | AC1, AC3, AC4, AC5, AC6, AC8, AC9, AC10, AC11, AC12, AC13, AC14, AC15, AC16, AC17, AC18, AC19, AC20, AC21, AC22, AC25 | AC7: reload and the redirect to unlock here; the unlock form that continues to the view is M6. AC24: the confirmation on lock and on desktop window close here; the idle-lock message on the unlock screen is M6. AC2 and AC23 need opening books: M6. |
| NFR-I18N | AC1–AC14, AC16, AC17 | AC15: the UI order here; the core order comes with the first core-side name sort (decision 3). AC12: browser languages here; desktop OS settings through the webview's languages (decision 8). |
| NFR-PERFORMANCE | P5 (in `just perf`), AC4 for the UI tests | AC2: P5 joins P1–P4 in `just perf`. |
| NFR-SECURITY | AC7 (client warning), AC8 ("Lock after inactivity"), AC16, AC17 | — |

No spec moves to `implemented` in M5. UX-PRINCIPLES, UX-APP-SHELL and NFR-I18N still have criteria that need feature views. UX-DESIGN-SYSTEM may move to `implemented` once every one of its criteria has a passing test; Task 17 checks this and says so in the change description.

### Decisions this plan makes (raise any you disagree with at review)

1. **`OcashClient` has one generic method**, `call<K extends OperationName>(name: K, request: Operations[K]['request'], options?: CallOptions): Promise<Operations[K]['response']>`. It doesn't have one method per operation.
   - The `Operations` map is already generated, so each call is fully typed and a new operation needs no UI plumbing.
   - Task 17 updates the request-flow example in `docs/architecture.md` from `client.createTransaction(dto)` to `client.call('create_transaction', dto)`.
2. **New book operations** (Task 2):
   - `book_overview: EmptyRequest => BookOverviewDto { book: BookInfoDto, settings: BookSettingsDto }`
   - `list_accounts [list]: PageRequest => AccountPageDto { total, offset, rows: Vec<AccountDto> }`
   - `list_commodities [list]: PageRequest => CommodityPageDto { total, offset, rows: Vec<CommodityDto> }`

   Rows are ordered by id, so pages are stable. `BookStore` gains `fn encrypted(&self) -> bool`: "Lock book" is offered only for encrypted books (UX-APP-SHELL 7.2), and `call_book` is generic over `BookStore`. M4 decision 12 deferred list queries "to the features that need them". The shell is that feature.
3. **The account tree is sorted in the UI** with `Intl.Collator(language, { numeric: true })` (NFR-I18N 8.1).
   - No core query sorts by name yet. The ICU4X collator (accepted in NFR-I18N resolved question 5) arrives with the first one: FEAT-REGISTER's sort by description, in M7.
   - NFR-I18N-AC15 is partly done until then.
4. **The core's message keys are exported** to `ui/src/api/generated/message-keys.json` by `just gen` and checked by `just gen-check`. The export is `{ "errors": [...], "history": [...], "strength": [...] }`, sorted.
   - Rust can't enumerate the codes of payload-carrying error enums. So `gen-ts` scans the workspace sources for:
     - `ApiError::new("…")` literals;
     - match arms `=> "a.b"` whose literal matches `^[a-z_]+(\.[a-z_]+)+$`;
     - the `pub const …: &str = "history.…"` keys of `crates/ocash-app/src/summary.rs`.
   - Prefix `history.` goes to `history`, `strength.` to `strength`, everything else to `errors`.
   - A guard test pins known members. Cost if the scan misses a code: the UI shows the generic error message for it, with the code under "Details".
5. **Catalogs are nested JSON**: `ui/src/i18n/locales/en.json` and `de.json`. Translator notes go in `ui/src/i18n/notes.json`, keyed by flat dotted key. Placeholders are named (`{name}`). Plurals use vue-i18n's pipe syntax. vue-i18n has no ICU `select`, so a select is written as separate keys (as NFR-I18N 7.3 already does for plain and expert).
6. **The plain-mode lint** (UX-PRINCIPLES-AC5) checks every key except those whose last segment is `expert`. Error messages count as plain-mode text.
7. **App preferences live in `localStorage`** under `ocash.prefs.v1`, in both modes. On desktop the webview's storage is "this device" (UX-APP-SHELL 12.1).
   - Recent books (desktop) are M6, with `open_book`.
   - Per-book UI state (tree expansion, last route) goes under `ocash.book.<book_id>.v1`.
   - Neither key ever holds key material or financial data (NFR-SECURITY AC20).
8. **The language and Formats defaults come from `navigator.languages` in both modes.** On desktop the webview reports the OS UI language.
   - A separate OS region setting (for example English UI with German formats) isn't read in M5.
   - Cost if wrong: such a desktop user starts with the language's own formats and changes Formats once in Preferences.
9. **Exact formatting uses `Intl.NumberFormat` with string input.** Intl.NumberFormat v3 formats a decimal string exactly, with up to 100 fraction digits. Every digit is kept and nothing becomes a `number`. NFR-I18N-AC2 proves this with 28 digits. Arithmetic in amount fields uses `decimal.js` with precision 40, then checks 28 significant digits and rounds HalfEven at the commodity's scale.
10. **Screen-reader currency names come from CLDR** via `Intl.NumberFormat(..., { currencyDisplay: 'name' })`, which gives the plural form (NFR-I18N 6.4).
    - For JPY, CLDR gives "1,000 Japanese yen", not the "1,000 yen" of NFR-I18N-AC10.
    - The test asserts the CLDR output, and Task 5 adds this as an open question to NFR-I18N (CLAUDE.md §6), asking whether to keep CLDR or add catalog overrides.
11. **The de-CH grouping separator:** the platform's CLDR data gives `'` (U+0027). NFR-I18N-AC4 types `’` (U+2019). The parser accepts both wherever the locale's group separator is either of them.
12. **Shell states come from the server.**
    - At startup the shell calls `book_overview` with `background: true`. Success gives the Open state.
    - `session.missing` and `session.unknown` give Start.
    - Any other `session.*` code gives Unlock, keeping the route as `next`.
    - `app.book_closed` and storage failures give Fatal.
    - The Unlock and Migration screens are minimal placeholders here: a view header and a link back to Start. M6 replaces them (FEAT-UNLOCK, FEAT-BOOK-CREATE).
    - The e2e tests unlock through the API.
13. **Placeholder views.**
    - Overview and the account view show only their view header, plus "not found" for unknown accounts. Their content belongs to FEAT-OVERVIEW and FEAT-REGISTER.
    - Settings shows only the Preferences section. The Book section is M6, with the book settings flow.
14. **Commands owned by later specs are not registered in M5:** New transaction (`N`), Search (`/`), Import, and Check book. The registry, the collision test and the reserved-list test already cover their shortcuts as data: `N` and `/` are listed in `RESERVED_FOR_LATER`, so no M5 command can take them.
15. **Desktop window integration** goes through Tauri's core window API in `platform/desktop.ts`, not through new contract operations. The capability gains:
    - `core:window:allow-set-title` (UX-APP-SHELL 9);
    - `core:window:allow-destroy` and `core:event:allow-listen` (close confirmation, UX-APP-SHELL 4.7);
    - `core:webview:allow-set-webview-zoom` (Zoom shortcuts, 7.2).

    That is all it gains (NFR-SECURITY 6.4). A desktop test pins the capability file.
16. **Not in M5:**
    - the macOS menu bar (UX-APP-SHELL 8.1, no criterion; it needs the registry exported to Rust, so it comes in M6 with "Open a book…");
    - "Lock when the computer sleeps" (NFR-SECURITY 3.3, no criterion; OS events);
    - recent books and the native file dialog (M6);
    - the Transactions group of the palette (FEAT-SEARCH).
17. **The gallery build.** `vite build --mode gallery` writes `ui/dist-gallery` with `/_design`. The production build (`vite build`) checks `import.meta.env.VITE_GALLERY === 'true'` at compile time, so the route and its chunk are tree-shaken. `pnpm check:bundle` greps `ui/dist` to prove it (UX-DESIGN-SYSTEM-AC17).
18. **`just check` gains the UI gate.** In order: `pnpm install --frozen-lockfile`, lint, typecheck, unit tests, the i18n check, the style check, the production build, and the bundle check, all before the Cargo steps. The desktop crate embeds `ui/dist` at compile time, so the build must come first.
    - `just e2e` builds both UI variants and runs Playwright. It isn't part of `just check`.
    - `just perf` adds `pnpm -C ui test:perf` (P5).

## Global Constraints

- **Layers** (`docs/architecture.md`): only `ui/src/api/` and `ui/src/platform/` import `@tauri-apps/api`. Components call `useClient()`, never `fetch`. An ESLint `no-restricted-imports` rule enforces both.
- **Money and decimals:**
  - Every amount, value, price and quantity in the UI is a `DecimalText` string.
  - No `Number(...)`, `parseFloat`, `parseInt`, unary `+` or arithmetic on them. Formatting and parsing go through `ui/src/i18n/format/` and `ui/src/i18n/parse/` only.
  - ESLint bans `parseFloat` and `Number(` in `ui/src` except in files under `ui/src/i18n/parse/`, which may convert segment digits of dates only.
- **No dangerous HTML** (NFR-SECURITY AC17): ESLint errors on `v-html` (`vue/no-v-html`), `innerHTML`/`outerHTML` assignment, `eval`, `new Function` and `document.write`.
- **Copy:**
  - Every user-visible string comes from the catalogs through `t(...)`, `$t(...)` or the typed `msg('…')` helper (for keys stored in data such as commands and error maps). Never build sentences by concatenation.
  - Copy follows UX-PRINCIPLES "Voice and tone": sentence case, no exclamation marks. Where a spec gives copy, use it verbatim (it is quoted in the tasks).
- **Styles:**
  - Component and feature styles use semantic `--o-*` tokens only, with literal values limited to `0`, `1px` and `100%` (UX-DESIGN-SYSTEM 2.4).
  - Use logical properties (`margin-inline-start`, `inset-inline-end`, …), never `left`/`right` (NFR-I18N 7.8).
  - Sizes are in `rem` in token files.
- **Vue:** `<script setup lang="ts">`, typed `defineProps`/`defineEmits`, Composition API, no Options API, no `any` (ESLint `@typescript-eslint/no-explicit-any: error`).
- **Routes never contain** amounts, descriptions, names, passphrases or other financial data. Account and transaction routes use ids.
- **No network** other than the app's own origin (web) or the IPC (desktop) (UX-PRINCIPLES P11). No fonts, icons or scripts from CDNs.
- **CSP:** the built UI must run under the existing policies (`ocash_api::security::CONTENT_SECURITY_POLICY` and the Tauri CSP): no inline `<script>` or `<style>` in `index.html`, and no `eval`. The theme boot script is the file `ui/public/boot.js`.
- **Traceability:** test names start with the criterion id, for example `it('UX-DESIGN-SYSTEM-AC7: money in renders +€1,250.00', …)`. Internal unit tests need no id.
- **Commits:** one per task (or per step group the task names), message starting with the main spec id. Each ends with:
  ```
  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
  Claude-Session: https://claude.ai/code/session_01856puMxTaghaXa53jXeXXe
  ```
- **Gate:** `just check` passes at the end of every task. `just e2e` passes at the end of every task that adds e2e tests.

## Review Focus

1. **Locale edge input in amount fields:**
   - `de-DE` with a pasted en-US value `1,234.50`: the other separator appears once and is followed by 3 digits, so it is grouping. With the `.` it then parses as `1234.50`. Expect `"1234.50"`, not an error and not `1.23`.
   - Non-breaking and narrow no-break spaces from copied CLDR output (`1 234,50 €` in `fr-FR`) must parse.
   - Task 5 pins both.
2. **Decimal strings leaking into `number`:**
   - TanStack Table sorting or `OAmount` props typed loosely could coerce `"1250.00"` to a number.
   - A type test (`expectTypeOf`) on `OAmount`, `OAmountInput` and `OTable` column meta pins `string`.
   - The ESLint bans cover the rest (Tasks 1, 9).
3. **Shortcuts while composing text (IME) and in Reka-controlled widgets:**
   - A `keydown` with `isComposing` or `key === 'Process'` must never run a command.
   - A letter typed in an `OCombobox` or `OSelect` typeahead must not trigger `G` sequences.
   - Task 12 pins both.
4. **Session expiry mid-use in web mode:**
   - A `session.idle` from any query while a view is open must move the shell to Unlock with `next` set, and must not show a raw error or loop on retries.
   - TanStack Query must not retry `session.*` or 4xx errors.
   - Task 15 pins both.
5. **Theme flash and storage corruption:**
   - A corrupted or old `ocash.prefs.v1` value (invalid JSON, unknown theme) must fall back to defaults in both `boot.js` and the prefs store, without throwing before first paint.
   - Task 14 pins it.

---

## File structure

```
pnpm-workspace.yaml            # packages: ui, e2e
package.json                   # private root; packageManager pnpm@12.14.0
ui/
  package.json  vite.config.ts  vitest.config.ts  tsconfig.json  eslint.config.js  .prettierrc.json
  index.html  .env.gallery  public/boot.js
  scripts/check-i18n.mjs  scripts/check-styles.mjs  scripts/check-bundle.mjs
  src/main.ts  src/App.vue  src/env.d.ts
  src/api/          client.ts http.ts tauri.ts mock.ts index.ts queries.ts errors.ts
  src/platform/     platform.ts web.ts desktop.ts fake.ts index.ts
  src/design-system/tokens/     primitives.css light.css dark.css density.css motion.css base.css index.css
  src/design-system/components/ O*.vue, toast.ts, pending.ts
  src/design-system/gallery/    GalleryView.vue, sections/*.vue
  src/i18n/         index.ts locale.ts context.ts msg.ts locales/en.json locales/de.json notes.json terms/en.json terms/de.json
  src/i18n/format/  number.ts money.ts date.ts speech.ts commodity.ts
  src/i18n/parse/   amount.ts date.ts separators.ts
  src/stores/       prefs.ts shell.ts drafts.ts connection.ts
  src/shell/        router.ts AppShell.vue StartScreen.vue UnlockPlaceholder.vue MigrationPlaceholder.vue FatalScreen.vue
                    Sidebar.vue SidebarResize.vue AccountTree.vue tree.ts ViewHeader.vue NotFoundView.vue
                    Banners.vue announce.ts title.ts focus.ts idle.ts session.ts
  src/commands/     registry.ts shortcuts.ts keyboard.ts global.ts ShortcutHelp.vue
  src/commands/palette/ match.ts CommandPalette.vue recent.ts
  src/features/overview/OverviewView.vue
  src/features/accounts/AccountView.vue
  src/features/settings/SettingsView.vue
e2e/
  package.json  playwright.config.ts  global-setup.ts  ocash-e2e.toml
  helpers/unlock.ts helpers/axe.ts helpers/csp.ts
  tests/*.spec.ts
crates/ocash-api/src/dto/catalog.rs        # PageRequest, AccountPageDto, CommodityPageDto, BookOverviewDto
crates/ocash-api/src/message_keys.rs       # the source scan of decision 4
crates/ocash-app/src/queries/catalog.rs    # accounts_page, commodities_page, overview
crates/ocash-devtools/src/bin/make-e2e-book.rs
```

---

### Task 1: UI workspace and quality gates

**Files:**
- Create: `pnpm-workspace.yaml`, `package.json`, the `ui/` config files listed above, `ui/index.html`, `ui/src/main.ts`, `ui/src/App.vue`, `ui/src/env.d.ts`, `ui/src/lint-fixtures/forbidden.ts` (test input only, excluded from the build), `ui/src/smoke.test.ts`
- Modify: `justfile`, `.gitignore` (`ui/dist/`, `ui/dist-gallery/`, `e2e/.books/`, `e2e/test-results/`, `e2e/playwright-report/`), `.github/workflows/ci.yml`, `apps/desktop/tauri.conf.json` (`"frontendDist": "../../ui/dist"`)
- Delete: `apps/desktop/placeholder/`

**Interfaces:**
- Produces:
  - `ui/package.json` scripts: `dev`, `build` (`vue-tsc --noEmit && vite build`), `build:gallery` (`vite build --mode gallery --outDir dist-gallery`), `preview:gallery` (`vite preview --outDir dist-gallery --port 4174 --strictPort`), `lint` (`eslint . && prettier --check .`), `typecheck` (`vue-tsc --noEmit`), `test` (`vitest run`), `test:perf` (`vitest run --config vitest.perf.config.ts`), `check:i18n`, `check:styles`, `check:bundle`.
  - Vite alias `@` → `ui/src`.
  - Vite dev proxy `/api` → `http://127.0.0.1:7342` with `headers: { origin: 'http://127.0.0.1:7342' }`, so the server's CSRF origin check passes in dev.
  - `just` recipes: `ui-install`, `ui-check`, `e2e`, `dev-ui`.

- [ ] **Step 1: Write the lint fixture and its test**

`ui/src/lint-fixtures/forbidden.ts` holds one line per banned construct, each with a trailing `// expect: <rule-id>` comment:
- `el.innerHTML = s`
- `eval(s)`
- `new Function(s)`
- `document.write(s)`
- `parseFloat(a)`
- `Number(a)`
- `import { invoke } from '@tauri-apps/api/core'`

`ui/src/lint-fixtures/Forbidden.vue` has a `v-html`.

`ui/src/lint.test.ts` runs ESLint's Node API on both files and asserts:

```ts
it('NFR-SECURITY-AC17: the lint rejects v-html, innerHTML, eval and new Function', async () => {
  const results = await new ESLint({ cwd: uiRoot, ignore: false }).lintFiles(['src/lint-fixtures/*'])
  const ruleIds = results.flatMap((r) => r.messages.map((m) => m.ruleId))
  expect(ruleIds).toEqual(expect.arrayContaining([
    'vue/no-v-html', 'no-restricted-properties', 'no-eval', 'no-new-func',
    'no-restricted-globals', 'no-restricted-imports',
  ]))
  expect(results.every((r) => r.errorCount >= 1)).toBe(true)
})
```

The normal `eslint .` run ignores `src/lint-fixtures/` (`ignores` in `eslint.config.js`). The test lints them explicitly.

- [ ] **Step 2: Run it to see it fail**

Run: `pnpm -C ui install && pnpm -C ui test src/lint.test.ts`
Expected: FAIL. ESLint isn't configured, so the rule ids are missing.

- [ ] **Step 3: Write the configs**

`eslint.config.js`:
- presets: `eslint-plugin-vue` flat `recommended` and `typescript-eslint` `strictTypeChecked`;
- `vue/no-v-html: error`, `no-eval: error`, `no-implied-eval: error`, `no-new-func: error`;
- `no-restricted-properties`: `innerHTML`, `outerHTML`, `insertAdjacentHTML` and `document.write`;
- `no-restricted-globals: ['error', 'parseFloat', 'parseInt']`, plus a `no-restricted-syntax` selector `CallExpression[callee.name='Number']`. Both are off for `src/i18n/parse/**`.
- `no-restricted-imports` for `@tauri-apps/api*`, off for `src/api/**` and `src/platform/**`.

`tsconfig.json`: `strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `verbatimModuleSyntax`.

`index.html`:
- `<html lang="en">`, `<title>ocash</title>`;
- `<script src="/boot.js"></script>` in `<head>`, before the module script (Task 14 fills `boot.js`; here it is an empty file);
- `<div id="app">`;
- no inline script or style.

`main.ts` mounts `App.vue`, which renders nothing yet.

- [ ] **Step 4: Wire the gate**

`justfile`:
- `ui-install: pnpm install --frozen-lockfile`
- `ui-check: ui-install` and then, in order: `pnpm -C ui lint`, `pnpm -C ui typecheck`, `pnpm -C ui test`, `pnpm -C ui check:i18n`, `pnpm -C ui check:styles`, `pnpm -C ui build`, `pnpm -C ui check:bundle`
- `check` runs `just ui-check` first, then the existing steps.

Until Tasks 4 and 6 replace them, `check:i18n`, `check:styles` and `check:bundle` are scripts that exit 0.

CI:
- the `check` job adds `pnpm/action-setup` (version 12.14.0) and `actions/setup-node` (24);
- the `test` matrix job adds the same and runs `pnpm install --frozen-lockfile && pnpm -C ui build` before `cargo test`, because the desktop crate embeds `ui/dist`.

- [ ] **Step 5: Run the gate**

Run: `just check`
Expected: PASS. The lint test passes, `ui/dist/index.html` exists, and `cargo clippy` compiles `ocash-desktop` against `ui/dist`.

- [ ] **Step 6: Commit**

```bash
git add -A pnpm-workspace.yaml package.json pnpm-lock.yaml ui justfile .gitignore .github apps/desktop
git commit -m "ADR 0009, NFR-SECURITY: Vue UI workspace with lint, typecheck, tests and build in just check (AC17)"
```

---

### Task 2: API additions for the shell

**Files:**
- Create: `crates/ocash-app/src/queries/catalog.rs`, `crates/ocash-api/src/dto/catalog.rs`, `crates/ocash-api/src/message_keys.rs`, `crates/ocash-api/tests/catalog.rs`, `crates/ocash-api/tests/message_keys.rs`
- Modify:
  - `crates/ocash-app/src/ports.rs` (`BookStore::encrypted`), its implementation in `ocash-storage-sqlite`, and the test doubles in `ocash-app` tests;
  - `crates/ocash-app/src/queries/mod.rs`;
  - `crates/ocash-api/src/operations.rs`, `dispatch.rs`, `dto/mod.rs`, `typescript.rs`, `src/bin/gen-ts.rs`, `tests/generated.rs`;
  - `ui/src/api/generated/*` (regenerated).

**Interfaces:**
- Produces (Rust):
  - `pub struct Page<T> { pub total: u64, pub offset: u64, pub rows: Vec<T> }` in `ocash_app::queries::catalog`
  - `BookSession::accounts_page(&self, offset: u64, limit: u64) -> Result<Page<Account>, AppError>` (ordered by `AccountId`)
  - `BookSession::commodities_page(&self, offset: u64, limit: u64) -> Result<Page<Commodity>, AppError>` (ordered by `CommodityId`)
  - `BookSession::overview(&self) -> Result<BookOverview, AppError>`, where `BookOverview { book_id: BookId, name: BookName, format_version: u32, encrypted: bool, settings: BookSettings }`
  - `trait BookStore { fn encrypted(&self) -> bool; … }`
  - DTOs `PageRequest { offset: u64, limit: u64 }` (`deny_unknown_fields`), `AccountPageDto`, `CommodityPageDto`, `BookOverviewDto { book: BookInfoDto, settings: BookSettingsDto }`
  - Operations, in the `book` group: `book_overview: EmptyRequest => BookOverviewDto`, `list_accounts [list]: PageRequest => AccountPageDto`, `list_commodities [list]: PageRequest => CommodityPageDto`
  - `ocash_api::message_keys::scan(workspace_root: &Path) -> MessageKeys { errors, history, strength: BTreeSet<String> }` and `MessageKeys::to_json(&self) -> String` (pretty, sorted, trailing newline)
- Produces (TS): `Operations['book_overview' | 'list_accounts' | 'list_commodities']` and `ui/src/api/generated/message-keys.json`.

- [ ] **Step 1: Write the failing tests**

`crates/ocash-api/tests/catalog.rs`. Use the `common` fixture of the existing dispatch tests: a temporary book with accounts.

```rust
#[test]
fn list_accounts_pages_are_stable_and_complete() {
    // 3 pages of 2 over the fixture's accounts: no duplicates, union = all, total = count
}
#[test]
fn list_accounts_rejects_a_page_over_500() { /* limit 501 → code "api.bad_request", params field = "limit" */ }
#[test]
fn book_overview_reports_name_settings_and_encryption() {
    // unencrypted fixture → book.encrypted == false, settings.default_currency == the EUR id
}
#[test]
fn list_commodities_returns_currencies_and_securities() { /* EUR present with is_currency = true, scale 2 */ }
```

Extend the NFR-PERFORMANCE-AC3 contract test in `tests/contract.rs` so its expected list of list-operations includes `list_accounts` and `list_commodities`.

`crates/ocash-api/tests/message_keys.rs`:

```rust
#[test]
fn the_scan_finds_codes_of_every_layer() {
    let keys = ocash_api::message_keys::scan(&workspace_root());
    for code in ["api.bad_request", "session.idle", "storage.sqlite", "unlock.too_many_attempts",
                 "web.book_list_hidden", "app.book_closed"] {
        assert!(keys.errors.contains(code), "{code}");
    }
    assert!(keys.history.contains("history.delete_transaction"));
    assert!(keys.errors.iter().all(|c| !c.starts_with("history.") && !c.starts_with("strength.")));
    assert!(keys.errors.len() >= 100);
}
```

`tests/generated.rs` also compares `message-keys.json` with `scan(...).to_json()`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p ocash-api --test catalog --test message_keys`
Expected: FAIL to compile (`list_accounts`, `message_keys` unknown).

- [ ] **Step 3: Implement**

- **`accounts_page` and `commodities_page`:** read all rows through `StoreRead::accounts()` or `commodities()`, sort by id, then slice `offset..offset+limit`. Fine at the reference book's 300 accounts (NFR-PERFORMANCE 3.5: no new cache).
- **`overview`:** reads `book_meta()` and `settings()`, and uses `store.encrypted()`.
- **Storage `encrypted()`:** returns `self.raw_key().is_some()`.
- **`scan`:**
  - Walk `crates/*/src/**/*.rs` and `apps/*/src/**/*.rs`, skipping `tests/` directories.
  - Apply the three patterns of decision 4 line by line, with plain string matching. No new regex dependency: write a small literal extractor.
- **`gen-ts`:** also writes `message-keys.json` into `ui/src/api/generated/`.

- [ ] **Step 4: Regenerate and run**

Run: `just gen && cargo test -p ocash-api && cargo test -p ocash-app && cargo test -p ocash-storage-sqlite`
Expected: PASS. `git diff --stat ui/src/api/generated` shows `types.ts` and the new `message-keys.json`.

- [ ] **Step 5: Commit**

```bash
git commit -am "ADR 0003, UX-APP-SHELL: book_overview, list_accounts, list_commodities and the exported message keys"
```

---

### Task 3: `OcashClient` and `Platform`

**Files:**
- Create: `ui/src/api/client.ts`, `errors.ts`, `http.ts`, `tauri.ts`, `mock.ts`, `index.ts`, `queries.ts`; `ui/src/platform/platform.ts`, `web.ts`, `desktop.ts`, `fake.ts`, `index.ts`; tests `ui/src/api/http.test.ts`, `ui/src/api/tauri.test.ts`, `ui/src/api/queries.test.ts`

**Interfaces:**
- Produces:

```ts
// client.ts
export type OperationName = keyof Operations
export type Request<K extends OperationName> = Operations[K]['request']
export type Response<K extends OperationName> = Operations[K]['response']
export interface CallOptions { background?: boolean; signal?: AbortSignal }
export interface OcashClient {
  readonly mode: 'desktop' | 'web'
  call<K extends OperationName>(name: K, request: Request<K>, options?: CallOptions): Promise<Response<K>>
}
// errors.ts
export class OcashError extends Error {
  readonly code: string; readonly params: Readonly<Record<string, string>>; readonly details: readonly ApiError[]
  static network(): OcashError            // code 'client.network'
  static from(e: unknown): OcashError     // ApiError-shaped values keep their fields; anything else → 'client.unexpected'
  get isSession(): boolean                // code starts with 'session.'
}
// http.ts
export function createHttpClient(fetchImpl?: typeof fetch, onConnection?: (up: boolean) => void): OcashClient
// tauri.ts
export function createTauriClient(invokeImpl?: (cmd: string, args: Record<string, unknown>) => Promise<unknown>): OcashClient
// mock.ts — for tests and the gallery
export function createMockClient(handlers: Partial<{ [K in OperationName]: (r: Request<K>) => Response<K> | Promise<Response<K>> }>): OcashClient
// index.ts
export function isDesktop(): boolean          // '__TAURI_INTERNALS__' in window
export const clientKey: InjectionKey<OcashClient>
export function useClient(): OcashClient
// queries.ts
export const queryKeys: { overview: readonly ['overview']; accounts: readonly ['accounts']; commodities: readonly ['commodities']; sidebar: (today: string, period: CategoryPeriodDto, sign: SignModeDto) => readonly unknown[]; peekUndo: readonly ['peek_undo']; peekRedo: readonly ['peek_redo'] }
export function createQueryClient(): QueryClient   // retry: (n, e) => !(e instanceof OcashError && (e.isSession || e.code.startsWith('api.'))) && n < 2
export function useBookOverview(): UseQueryReturnType<BookOverviewDto, OcashError>
export function useAllAccounts(): UseQueryReturnType<AccountDto[], OcashError>      // pages of 500 until total
export function useAllCommodities(): UseQueryReturnType<CommodityDto[], OcashError>
export function useSidebarBalances(period: Ref<CategoryPeriodDto>, sign: Ref<SignModeDto>): UseQueryReturnType<SidebarBalancesDto, OcashError>
// platform.ts
export interface Platform {
  readonly mode: 'desktop' | 'web'
  readonly isMac: boolean
  preferredLocales(): readonly string[]
  setWindowTitle(title: string): void                         // web: document.title
  onCloseRequested(handler: () => Promise<boolean>): () => void  // web: no-op (beforeunload is not used)
  zoom(step: 'in' | 'out' | 'reset'): void                    // web: no-op (browser zoom)
}
export const platformKey: InjectionKey<Platform>; export function usePlatform(): Platform
// fake.ts
export function createFakePlatform(over?: Partial<Platform>): Platform & { titles: string[]; zoomSteps: string[] }
```

- [ ] **Step 1: Write the failing tests**

`http.test.ts`, with a stub `fetch` that records calls:

```ts
it('posts JSON to /api/v1/<name> with the CSRF header', async () => {
  await client.call('session_status', {})
  expect(calls[0]).toMatchObject({ url: '/api/v1/session_status', method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-Ocash-Request': '1' }, credentials: 'same-origin', body: '{}' })
})
it('marks background calls', async () => { /* options.background → header 'X-Ocash-Background': '1' */ })
it('turns an error body into OcashError with code and params', async () => {
  // 429 with {code:'unlock.too_many_attempts', params:{retry_after_seconds:'30'}} → rejects with that code and param
})
it('reports a network failure as client.network and tells the connection listener', async () => {
  // fetch rejects TypeError → OcashError code 'client.network'; onConnection(false); next success → onConnection(true)
})
it('never calls another origin', async () => { /* every recorded URL starts with '/api/v1/' */ })
```

`tauri.test.ts`:
- `call('book_overview', {})` invokes `('api', { name: 'book_overview', request: {} })`;
- a rejected ApiError value becomes an `OcashError` with the same code.

`queries.test.ts`:
- `useAllAccounts` fetches pages `{offset:0,limit:500}`, `{offset:500,limit:500}` against a mock client with `total: 700`, and returns 700 rows;
- the retry policy doesn't retry `session.idle` and does retry `client.network`.

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/api`
Expected: FAIL (modules missing).

- [ ] **Step 3: Implement** the signatures above.
  - **HTTP:** a 2xx response returns parsed JSON. A non-2xx response parses the body as `ApiError`; an unparsable body becomes `OcashError('client.unexpected')`.
  - **Tauri:** `invoke` from `@tauri-apps/api/core`.
  - **`desktop.ts`:**
    - window title through `getCurrentWindow().setTitle`;
    - close through `getCurrentWindow().onCloseRequested` (call `event.preventDefault()`, await the handler, then `destroy()` on `true`);
    - zoom through `getCurrentWebview().setZoom` over the steps `[0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2]`.
  - **`main.ts`** provides `clientKey`, `platformKey` and the `QueryClient`.

- [ ] **Step 4: Run them**

Run: `pnpm -C ui test src/api && pnpm -C ui typecheck`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "ADR 0003: OcashClient over HTTP and Tauri, Platform interface and query setup"
```

---

### Task 4: Catalogs, locale resolution, catalog check, error presentation

**Files:**
- Create: `ui/src/i18n/index.ts`, `locale.ts`, `msg.ts`, `locales/en.json`, `locales/de.json`, `notes.json`, `terms/en.json`, `terms/de.json`, `ui/src/api/present.ts`, `ui/scripts/check-i18n.mjs`, `ui/src/stores/prefs.ts` (the preferences core, used from here on; Task 14 adds its DOM effects and the Settings view), tests `ui/src/i18n/locale.test.ts`, `ui/src/stores/prefs.test.ts`, `ui/src/api/present.test.ts`, `ui/scripts/check-i18n.test.ts`, fixture catalogs in `ui/scripts/fixtures/i18n/`
- Modify: `specs/glossary.md` (add "Language" and "Formats", NFR-I18N resolved question 6, if not present yet)

**Interfaces:**
- Produces:

```ts
// locale.ts
export type UiLanguage = 'en' | 'de'
export const SHIPPED: readonly UiLanguage[]
export function resolveLanguage(pref: UiLanguage | 'system', preferred: readonly string[]): UiLanguage
export function resolveFormats(pref: string | 'system', preferred: readonly string[]): string   // BCP 47; 'en-US' fallback
// index.ts
export function createOcashI18n(language: UiLanguage): I18n   // legacy: false, fallbackLocale: 'en', missingWarn only in DEV
export function setLanguage(i18n: I18n, language: UiLanguage): void   // also sets document.documentElement.lang
// msg.ts
export type MessageKey = FlatKeys<typeof en>    // union of every flat dotted key in en.json
export function msg<K extends MessageKey>(key: K): K
// present.ts
export interface PresentedError { message: string; details: string }  // details = code + params, for the "Details" disclosure
export function presentError(e: OcashError, t: (key: string, params?: Record<string, string>) => string, te: (key: string) => boolean): PresentedError
// stores/prefs.ts (core)
export interface Prefs {
  theme: 'system' | 'light' | 'dark'; density: 'comfortable' | 'compact'; expert: boolean
  language: UiLanguage | 'system'; formats: string | 'system'; dateFormat: 'region' | 'iso'; firstDay: 'region' | 'monday' | 'sunday'
  singleKeyShortcuts: boolean; showHidden: boolean; sidebarWidth: number          // 200–400, default 260
  lockAfterMinutes: 0 | 5 | 15 | 30 | 60                                           // desktop, NFR-SECURITY 3.3; 0 = Never
}
export const DEFAULT_PREFS: Prefs   // system, comfortable, false, system, system, region, region, true, false, 260, 0
export function loadPrefs(raw: string | null): Prefs   // invalid JSON or values → defaults per field
export const usePrefsStore: StoreDefinition<'prefs', { prefs: Prefs }, { language: UiLanguage; formats: string }, { set<K extends keyof Prefs>(k: K, v: Prefs[K]): void }>
// set() writes `ocash.prefs.v1`; language and formats resolve through resolveLanguage/resolveFormats with usePlatform().preferredLocales()
```

- Catalog layout:
  - `error.<code>`: one message per code in `message-keys.json` `errors`, plus `error.client.network`, `error.client.unexpected` and `error.unknown`;
  - `history.<…>`: every `history` key, with the parameters listed in `summary.rs`;
  - `strength.<…>`: every `strength` key;
  - shell and component keys as the later tasks add them.
- `terms/<lang>.json`: `{ "forbidden": [...], "labels": { "<glossary term>": { "plain": "…", "expert": "…" } } }`. The forbidden lists are exactly those of NFR-I18N 7.6: en `debit, credit, split, ledger, journal, equity, placeholder, commodity`; de `Soll, Haben, Buchungszeile, Hauptbuch, Journal, Eigenkapital, Platzhalter, Commodity, Ware`.
- `check-i18n.mjs [--root <dir>]` checks:
  - (a) every key used in `ui/src/**/*.{ts,vue}` through `t('…')`, `$t('…')`, `te('…')`, `msg('…')` or `i18n-t keypath="…"` exists in `en`;
  - (b) every `en` key exists in `de`;
  - (c) every `de` key exists in `en`;
  - (d) the `{placeholder}` sets match per key, across every plural branch;
  - (e) every `message-keys.json` entry has `error.`/`history.`/`strength.` coverage in `en`;
  - (f) no non-`.expert` message contains a forbidden term of its language, matched as a case-insensitive whole word.

  It prints `i18n: <rule>: <key>` per failure and exits 1. Rule (b) also lists the missing keys.
- **Copy rules for error messages** (UX-PRINCIPLES P8, AC12): what happened, then what you can do; no code, no stack. Examples:
  - `error.session.idle`: "This book locked because it wasn't used for a while. Unlock it to continue."
  - `error.client.network`: "ocash can't reach its server. Check that it's running, then try again."
  - `error.unknown`: "Something went wrong. Try again; if it keeps happening, the details below help to report it."

- [ ] **Step 1: Write the failing tests**

`locale.test.ts`:

```ts
it('NFR-I18N-AC12: de-AT system → German UI and de-AT formats', () => {
  expect(resolveLanguage('system', ['de-AT'])).toBe('de'); expect(resolveFormats('system', ['de-AT'])).toBe('de-AT')
})
it('NFR-I18N-AC12: fr-FR system → English UI', () => { expect(resolveLanguage('system', ['fr-FR'])).toBe('en') })
it('NFR-I18N-AC12: browser [fr-FR, de-DE] → German UI, fr-FR formats', () => {
  expect(resolveLanguage('system', ['fr-FR', 'de-DE'])).toBe('de'); expect(resolveFormats('system', ['fr-FR', 'de-DE'])).toBe('fr-FR')
})
it('NFR-I18N-AC17: setLanguage changes the lang attribute from en to de', () => { /* … */ })
```

`prefs.test.ts`:

```ts
it('UX-PRINCIPLES-AC6: a fresh install has plain mode, comfortable density and the OS theme', () => {
  expect(loadPrefs(null)).toMatchObject({ expert: false, density: 'comfortable', theme: 'system' })
})
it('Review focus 5: corrupted prefs fall back per field', () => {
  expect(loadPrefs('{not json')).toEqual(DEFAULT_PREFS); expect(loadPrefs('{"theme":"neon","density":"compact"}')).toMatchObject({ theme: 'system', density: 'compact' })
})
it('set() persists to ocash.prefs.v1', () => { /* … */ })
```

`check-i18n.test.ts` runs the script with `--root` on fixture trees and asserts on the exit code and output:
- `NFR-I18N-AC13: a key used in code but missing in en fails and names the key`. The fixture's `src/a.ts` has `t('shell.missing')` and the output contains `shell.missing`.
- `NFR-I18N-AC13: a German placeholder mismatch fails and names the key`. en `"x": "{count} items"`, de `"x": "{anzahl} Einträge"`.
- `UX-PRINCIPLES-AC5: a plain-mode message with a forbidden term fails`. en `"a.b": "Add a split"` fails; `"a.b.expert": "Add a split"` passes; the same in de with `Buchungszeile`.
- `NFR-I18N-AC14: an error code without an English message fails`. `message-keys.json` has `errors: ["x.y"]` and en has no `error.x.y`.
- `the real catalogs pass`: run without `--root`, expect exit 0.

`present.test.ts`:
- `UX-PRINCIPLES-AC12: an error message has no code and offers a next step`. For every code in `message-keys.json` `errors`:
  - the `en` message doesn't contain the code;
  - it doesn't match `/\b[a-z_]+\.[a-z_]+\b/`, `/at \S+:\d+/` or `/SQLITE|panic/i`;
  - `details` contains the code.
- An unknown code gives `error.unknown` with the code in `details`.

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/i18n src/api/present.test.ts scripts`
Expected: FAIL.

- [ ] **Step 3: Implement** and write every `error.*`, `history.*` and `strength.*` message in en and de.
  - `history.*` messages read as past-tense summaries used after "Undo: " (for example `history.delete_transaction`: "Deleted transaction '{description}'"), matching UX-APP-SHELL-AC11.
  - `notes.json` documents each placeholder of the `history.*` keys.
  - `package.json` script: `check:i18n` = `node scripts/check-i18n.mjs`.

- [ ] **Step 4: Run them**

Run: `pnpm -C ui test src/i18n src/api scripts && pnpm -C ui check:i18n`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "NFR-I18N, UX-PRINCIPLES: catalogs, locale resolution, preferences core, catalog check and error messages (AC5, AC6, AC12, AC13, AC14, AC17; I18N AC12 web)"
```

---

### Task 5: Formatting and parsing

**Files:**
- Create: `ui/src/i18n/context.ts`, `format/number.ts`, `format/money.ts`, `format/commodity.ts`, `format/date.ts`, `format/speech.ts`, `parse/separators.ts`, `parse/amount.ts`, `parse/date.ts`, and their `*.test.ts`
- Modify: `specs/nfr/NFR-I18N.md` (Open questions: the JPY name of decision 10, worded as a question with the proposal "keep CLDR names; amend the AC10 example to '1,000 Japanese yen'"), `ui/src/i18n/locales/*.json` (`amount.*`, `parse.*` keys)

**Interfaces:**
- Produces:

```ts
// context.ts
export interface FormatContext {
  language: UiLanguage; formats: string; dateFormat: 'region' | 'iso'; firstDay: 'region' | 'monday' | 'sunday'
  defaultCurrency: string | null   // ISO code of the book's default currency
}
export const formatKey: InjectionKey<Ref<FormatContext>>
export function useFormat(): Ref<FormatContext>   // injected; without a provider: en/en-US/region/region, defaultCurrency null
export function formatContextFrom(prefs: Prefs, language: UiLanguage, formats: string, defaultCurrency: string | null): FormatContext
// commodity.ts
export type CommodityView = { kind: 'currency'; code: string; scale: number } | { kind: 'security'; symbol: string; namespace: string; scale: number }
export function commodityView(c: CommodityDto): CommodityView
// number.ts
export function formatDecimal(value: DecimalText, locale: string, scale: number): string   // exact, U+2212 minus
// money.ts
export type SignStyle = 'auto' | 'always' | 'never'
export function formatMoney(value: DecimalText, commodity: CommodityView, ctx: FormatContext, opts?: { sign?: SignStyle; expert?: boolean }): string
// date.ts
export type DateStyle = 'short' | 'medium' | 'long'
export function formatDate(date: DateText, ctx: FormatContext, style: DateStyle): string
export function formatTimestamp(ts: TimestampText, ctx: FormatContext): string   // device time zone
// speech.ts
export function amountSpeech(value: DecimalText, commodity: CommodityView, ctx: FormatContext, t: Translate, opts?: { sign?: SignStyle }): string
// separators.ts
export interface Separators { decimal: string; group: string; groupAlt: readonly string[]; primary: number; secondary: number; digits: readonly string[] }
export function separatorsFor(locale: string): Separators   // cached per locale
// amount.ts
export type AmountParse =
  | { ok: true; value: DecimalText; rounded: boolean; expression: boolean }
  | { ok: false; error: 'invalid' | 'too_many_decimals' | 'division_by_zero' | 'too_large' }
export function parseAmount(text: string, locale: string, commodity: CommodityView, markers?: readonly string[]): AmountParse
// date.ts (parse)
export type DateParse = { ok: true; value: DateText } | { ok: false; error: 'invalid' | 'out_of_range' }
export function expandYear(twoDigit: number, currentYear: number): number
export function parseDateText(text: string, locale: string, iso: boolean, currentYear: number): DateParse
```

- **Rules the signatures don't settle:**
  - **Currency marker (NFR-I18N 3.2):**
    - the book's default currency → `currencyDisplay: 'narrowSymbol'`;
    - other currencies → `'code'`;
    - securities → `formatDecimal(...) + U+00A0 + symbol`, or `namespace:symbol` with `expert`.
  - **Sign:**
    - `'always'` puts `+` on positives and U+2212 on negatives, with no sign on zero;
    - `'auto'` signs only negatives;
    - `'never'` uses the absolute value.
    - Minus handling uses `formatToParts`: the `minusSign` part becomes U+2212 when CLDR gives `-` (U+002D) (NFR-I18N 2.3).
  - **Dates:** format `Date.UTC(y, m-1, d)` with `timeZone: 'UTC'`, so a post date never shifts.
    - Short: `{ year: 'numeric', month: '2-digit', day: '2-digit' }`.
    - Medium: `{ year: 'numeric', month: 'short', day: 'numeric' }`.
    - Long: `{ weekday: 'long', year: 'numeric', month: 'long', day: 'numeric' }`.
    - The ISO override gives `YYYY-MM-DD`, and for long `YYYY-MM-DD (<weekday in language>)`.
    - Timestamps: the medium date plus `{ hour: '2-digit', minute: '2-digit' }`, in the default time zone.
  - **Speech (NFR-I18N 6):**
    - Currencies with scale 1 or 2: `amount.speech.minor`, `"{sign}{major} {unit} {minor}"`. Use `amount.speech.whole` when the minor part is zero.
    - Scale 0 or 3: `amount.speech.whole` with the full number.
    - Securities: `amount.speech.security` = en `"{sign}{number} shares of {symbol}"`, de `"{sign}{number} Anteile {symbol}"`.
    - `unit` is the `currency` part of `Intl.NumberFormat(language, { style: 'currency', currency, currencyDisplay: 'name', maximumFractionDigits: 0 }).formatToParts(major)`, where `major` is the integer-part string.
    - The sign words come from `amount.sign.minus` ("minus " / "minus ") and `amount.sign.plus` ("plus " / "plus ").
    - Numbers are formatted in the UI language.
  - **`parseAmount`** follows NFR-I18N 4.1–4.10 in order: strip, sign, markers, separators, grouping, digits, then the decimals check. With an operator present, tokenize, parse each operand by the same rules, and evaluate with `decimal.js` (`precision: 40`, `rounding: ROUND_HALF_EVEN`).

- [ ] **Step 1: Write the failing tests**, with the spec's exact values:

```ts
const eur = { kind: 'currency', code: 'EUR', scale: 2 } as const, usd = { ...eur, code: 'USD' }, jpy = { kind: 'currency', code: 'JPY', scale: 0 } as const
const ctx = (formats: string, language: UiLanguage = 'en'): FormatContext => ({ language, formats, dateFormat: 'region', firstDay: 'region', defaultCurrency: 'EUR' })
it('NFR-I18N-AC1: en-US', () => {
  expect(formatMoney('1234567.89', eur, ctx('en-US'))).toBe('€1,234,567.89')
  expect(formatMoney('-42.50', eur, ctx('en-US'))).toBe('−€42.50')
  expect(formatMoney('1250.00', usd, ctx('en-US'))).toBe('USD 1,250.00')
  expect(formatMoney('1000', jpy, ctx('en-US'))).toBe('JPY 1,000')
})
it('NFR-I18N-AC1: de-DE', () => { /* '1.234.567,89 €', '−42,50 €', '1.250,00 USD', '1.000 JPY' */ })
it('NFR-I18N-AC2: 28 significant digits stay exact', () => {
  expect(formatDecimal('1234567890123456789012345.678', 'en-US', 3)).toBe('1,234,567,890,123,456,789,012,345.678')
})
it('formats at the commodity scale without trimming', () => { /* BTC security scale 8: '0.00100000 BTC'; hi-IN '€12,34,567.89' */ })
it('NFR-I18N-AC3: de-DE parsing', () => {
  const p = (s: string) => parseAmount(s, 'de-DE', eur)
  expect(['1234,5', '1.234,5', '12.5', '1.234', '+12,50 €', '−7,00'].map((s) => (p(s) as { value: string }).value))
    .toEqual(['1234.50', '1234.50', '12.50', '1234.00', '12.50', '-7.00'])
})
it('NFR-I18N-AC4: en-US, hi-IN, de-CH parsing', () => {
  // en-US: '1,234.5'→'1234.50', '12,5'→'12.50', '1,234'→'1234.00', '€1,234.50'→'1234.50'
  // hi-IN: '12,34,567.89'→'1234567.89'; de-CH: '1’234.50'→'1234.50' and "1'234.50"→'1234.50'
})
it('NFR-I18N-AC5: invalid de-DE input is rejected', () => {
  for (const s of ['12.34,5', '12,345', '1,2,3', '(5,00)', '5-']) expect(parseAmount(s, 'de-DE', eur).ok).toBe(false)
  expect(parseAmount('12,345', 'de-DE', eur)).toEqual({ ok: false, error: 'too_many_decimals' })
})
it('NFR-I18N-AC6: arithmetic', () => {
  expect(parseAmount('100/3', 'en-US', eur)).toEqual({ ok: true, value: '33.33', rounded: true, expression: true })
  expect(parseAmount('12,50+3,20', 'de-DE', eur)).toEqual({ ok: true, value: '15.70', rounded: false, expression: true })
  expect(parseAmount('5/0', 'en-US', eur)).toEqual({ ok: false, error: 'division_by_zero' })
})
it('Review focus 1: copied foreign formats', () => {
  expect(parseAmount('1,234.50', 'de-DE', eur)).toEqual({ ok: true, value: '1234.50', rounded: false, expression: false })
  expect(parseAmount('1 234,50 €', 'fr-FR', eur)).toMatchObject({ ok: true, value: '1234.50' })
})
it('NFR-I18N-AC7: post date in three time zones', () => {
  for (const tz of ['Pacific/Honolulu', 'UTC', 'Pacific/Kiritimati']) {
    process.env.TZ = tz
    expect(formatDate('2026-11-28', ctx('en-US'), 'short')).toBe('11/28/2026')
    expect(formatDate('2026-11-28', ctx('de-DE'), 'short')).toBe('28.11.2026')
    expect(formatDate('2026-11-28', { ...ctx('de-DE'), dateFormat: 'iso' }, 'short')).toBe('2026-11-28')
  }
})
it('NFR-I18N-AC8: timestamp in Europe/Berlin', () => {
  process.env.TZ = 'Europe/Berlin'; expect(formatTimestamp('2026-11-28T13:05:00Z', ctx('de-DE', 'de'))).toBe('28. Nov. 2026, 14:05')
})
it('NFR-I18N-AC9: two-digit years and impossible dates', () => {
  expect(expandYear(47, 2026)).toBe(1947); expect(expandYear(46, 2026)).toBe(2046); expect(expandYear(26, 2026)).toBe(2026)
  expect(parseDateText('31.02.2026', 'de-DE', false, 2026).ok).toBe(false)
  expect(parseDateText('2026-11-28', 'de-DE', false, 2026)).toEqual({ ok: true, value: '2026-11-28' })
})
it('NFR-I18N-AC10: speech', () => {
  // en: '-42.50' EUR → 'minus 42 euros 50'; '1250.00' always-sign → 'plus 1,250 euros'
  // de: 'minus 42 Euro 50', 'plus 1.250 Euro'; en JPY '1000' → '1,000 Japanese yen' (decision 10)
})
```

Each test restores `process.env.TZ` in `afterEach`.

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/i18n/format src/i18n/parse`
Expected: FAIL.

- [ ] **Step 3: Implement** the signatures and rules above. Formatters are cached per `(locale, options)` key in a `Map` (NFR-I18N UX notes: created once per locale).

- [ ] **Step 4: Run them**

Run: `pnpm -C ui test src/i18n && pnpm -C ui lint`
Expected: PASS. The lint confirms no `parseFloat` or `Number(` outside `src/i18n/parse/`.

- [ ] **Step 5: Commit**

```bash
git commit -am "NFR-I18N: exact number, money and date formatting, amount and date parsing, spoken amounts (AC1-AC10)"
```

---

### Task 6: Tokens, themes, density, fonts, style check

**Files:**
- Create: `ui/src/design-system/tokens/*.css`, `ui/src/design-system/tokens/tokens.test.ts`, `ui/scripts/check-styles.mjs`, `ui/scripts/check-styles.test.ts` with fixtures in `ui/scripts/fixtures/styles/`, `ui/src/design-system/tokens/names.ts` (the list of semantic token names, exported for tests and the gallery)
- Modify: `ui/src/main.ts` (import `tokens/index.css` and `@fontsource-variable/inter`)

**Interfaces:**
- Produces:
  - **The semantic token names** of UX-DESIGN-SYSTEM:
    - §3.1 (all 25 colours) and the eight `--o-color-chart-N`;
    - §4: `--o-font-sans`, `--o-font-mono`, `--o-font-numeric`, `--o-text-xs` … `--o-text-display` (each a `font-size` token plus a `-lh` line-height token), `--o-weight-regular`, `--o-weight-semibold`, `--o-measure`;
    - §5: `--o-space-0` … `--o-space-9`, the four radii, the two shadows, the five layers, `--o-icon-sm`, `--o-icon-md`;
    - §6: the six density tokens;
    - §7: the four motion tokens;
    - §8: `--o-focus-ring-width` (2 px), `--o-focus-ring-offset` (2 px) and `--o-focus-ring-offset-inset` (−2 px).

    `names.ts` exports `SEMANTIC_TOKENS: readonly string[]` and `CONTRAST_PAIRS: readonly { fg: string; bg: string; min: 4.5 | 3 }[]`, covering exactly the pairs of §3.2 rules 1–4.
  - **Primitive tokens** live in `primitives.css` (`--o-gray-50…950`, `--o-teal-*`, `--o-red-*`, `--o-amber-*`, `--o-green-*`, and the chart hues). Their values must reproduce exactly the hex values of the §3.1 and §3.4 tables when the semantic tokens reference them.
  - **Selectors:**
    - `light.css`: `:root, [data-theme='light']`;
    - `dark.css`: `[data-theme='dark']`;
    - `density.css`: `:root, [data-density='comfortable']` and `[data-density='compact']`;
    - `motion.css`: the motion tokens, plus `@media (prefers-reduced-motion: reduce)` setting `--o-duration-base` and `--o-duration-slow` to `0ms`;
    - `base.css`: `html { font-family: var(--o-font-sans) }`, `:focus-visible` defaults, and forced-colours fallbacks (§3.5).
- **The style check** `check-styles.mjs [--root]` parses every `<style>` block in `src/design-system/components/**/*.vue` and `src/features/**/*.vue`, plus `src/shell/**/*.vue` and `src/commands/**/*.vue`, with `postcss`. It flags:
  - any hex, `rgb(`, `rgba(`, `hsl(`, `hwb(`, `oklch(` or a named colour (a list of the CSS named colours, plus `white` and `black`);
  - any length or time with a unit (`px`, `rem`, `em`, `ms`, `s`, `%`, `vh`, `vw`, `ch`) other than `0`, `1px` and `100%`;
  - `var(--o-<primitive>` for names from `primitives.css`.

  Values inside `var(...)` fallbacks count too. Each failure prints `styles: <file>:<line>: <reason>`.

- [ ] **Step 1: Write the failing tests**

`tokens.test.ts` parses the CSS files with `postcss`, resolves `var()` chains to final values per selector, and checks:

```ts
it('UX-DESIGN-SYSTEM-AC1: every semantic token is defined in every theme × density', () => {
  for (const theme of ['light', 'dark']) for (const density of ['comfortable', 'compact'])
    for (const name of SEMANTIC_TOKENS) expect(resolve(name, { theme, density }), `${name} ${theme} ${density}`).toBeDefined()
})
it('UX-DESIGN-SYSTEM-AC1: the colour values are the spec values', () => {
  // the §3.1 table as a literal map { token: [light, dark] } in the test, compared case-insensitively
})
it('UX-DESIGN-SYSTEM-AC2: every contrast pair meets its threshold', () => {
  for (const theme of ['light', 'dark']) for (const { fg, bg, min } of CONTRAST_PAIRS)
    expect(contrast(resolve(fg, { theme }), resolve(bg, { theme })), `${fg} on ${bg} ${theme}`).toBeGreaterThanOrEqual(min)
})
it('UX-DESIGN-SYSTEM-AC5: density changes control and row height 36 → 28 px', () => {
  // resolve('--o-control-height') comfortable '2.25rem', compact '1.75rem'; same for '--o-row-height'
})
it('reduced motion zeroes base and slow durations only', () => { /* parse the @media block */ })
```

`contrast()` is the WCAG 2.x relative luminance formula, in the test helper `ui/src/design-system/tokens/contrast.ts`. That helper is the one place floating-point maths is allowed, because colour isn't money. The scrim is excluded (it has alpha).

`check-styles.test.ts`:
- `UX-DESIGN-SYSTEM-AC3: literal colours, lengths and primitive tokens are rejected`. The fixture component has `color: #fff`, `padding: 4px`, `transition: opacity 150ms`, `color: var(--o-gray-100)` and `margin: 0`. Expect four failures and none for `margin: 0`.
- `the real sources pass`.

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/design-system/tokens scripts/check-styles.test.ts`
Expected: FAIL.

- [ ] **Step 3: Write the token files** with the spec's values.
  - Sizes in rem at 16 px: `--o-text-md: 0.875rem` with `--o-text-md-lh: 1.25rem`, `--o-space-3: 0.5rem`, and so on.
  - Shadows (§5.3) are composed from the primitive greys at alpha. Dark shadows are weaker, as §5.3 says.
  - Set `check:styles` to `node scripts/check-styles.mjs`.

- [ ] **Step 4: Run them**

Run: `pnpm -C ui test src/design-system && pnpm -C ui check:styles && pnpm -C ui build`
Expected: PASS. `ui/dist/assets/` contains an `inter-*.woff2`.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-DESIGN-SYSTEM: tokens, themes, density, motion, bundled Inter and the style check (AC1, AC2, AC3)"
```

---

### Task 7: Base components, part 1 (actions, fields, feedback)

**Files:**
- Create in `ui/src/design-system/components/`: `OButton.vue`, `OIconButton.vue`, `OTooltip.vue`, `OLink.vue`, `OKbd.vue`, `OBadge.vue`, `OField.vue`, `OTextInput.vue`, `OFieldError.vue`, `OInlineMessage.vue`, `OEmptyState.vue`, `OPending.vue`, `OSkeleton.vue`, `OIcon.vue`, `pending.ts`, `index.ts`, and one `*.test.ts` per component group (`actions.test.ts`, `fields.test.ts`, `feedback.test.ts`, `pending.test.ts`), plus `types.test-d.ts`
- Modify: catalogs (`ds.*` keys: `ds.pending.cancel` "Cancel", `ds.message.details` "Details", `ds.kbd.*`)

**Interfaces:**
- Produces (props; emits only where listed):
  - `OButton { variant?: 'primary' | 'secondary' | 'ghost' | 'danger'; pending?: boolean; disabled?: boolean; type?: 'button' | 'submit' }`. It shows a spinner while `pending` and keeps its width (`min-inline-size` frozen at the pending start).
  - `OIconButton { label: string; icon: Component; shortcut?: string }`. `label` is required, so omitting it is a type error. The tooltip shows label and shortcut.
  - `OTooltip { text: string; shortcut?: string }`. Reka `TooltipRoot` with `delayDuration: 500`. It opens on focus immediately: wrap the provider with `disableHoverableContent` and open on `focus` through the trigger.
  - `OLink { to?: RouteLocationRaw; href?: string }`.
  - `OKbd { shortcut: string }`. It renders `Mod` as `⌘` on macOS and `Ctrl` elsewhere, through `usePlatform().isMac`. Shortcut strings use the format of Task 12, for example `Mod+Shift+L` or `G O`.
  - `OBadge { tone?: 'neutral' | 'info' | 'success' | 'warning' | 'danger' }`. Default slot only.
  - `OField { label: string; hint?: string; error?: string; id?: string }`. It provides `{ id, describedBy, invalid }` to its control by injection. `OTextInput` reads it and sets `aria-describedby` and `aria-invalid`.
  - `OTextInput { modelValue: string; type?: 'text' | 'search'; placeholder?: string }`.
  - `OFieldError`: text with the `circle-alert` icon, inside an `aria-live="polite"` container.
  - `OInlineMessage { tone: 'info' | 'success' | 'warning' | 'danger'; details?: string; dismissible?: boolean }`, with an `action` slot. The fixed icons per tone are those of §10.3. `details` renders a `<details>` with the `ds.message.details` summary.
  - `OEmptyState { title: string; text: string }`, with an `actions` slot. It requires at least one action: a dev-mode warning when the slot is empty.
  - `OPending { progress?: number | null; cancellable?: boolean }`, emits `cancel`. The spinner becomes a static indicator under reduced motion.
  - `OSkeleton { rows: number }`.
  - `OIcon { icon: Component; size?: 'sm' | 'md'; label?: string }`. It sets `aria-hidden` without a `label`.
  - `pending.ts`: `usePending<T>(run: (signal: AbortSignal) => Promise<T>, opts?: { cancellable?: boolean }): { state: Ref<'idle' | 'running' | 'pending' | 'progress'>; progress: Ref<number | null>; start(): Promise<T>; cancel(): void }`. State moves to `pending` after 300 ms and to `progress` after 2000 ms (UX-PRINCIPLES P6).

- [ ] **Step 1: Write the failing tests**

```ts
it('UX-DESIGN-SYSTEM-AC12: OIconButton has its label as accessible name and shows label + shortcut on focus', async () => {
  const w = mount(OIconButton, { props: { label: 'Toggle sidebar', icon: PanelLeft, shortcut: 'Mod+\\' }, attachTo: document.body, global })
  expect(w.get('button').attributes('aria-label')).toBe('Toggle sidebar')
  await w.get('button').trigger('focus'); await flushPromises()
  expect(document.body.textContent).toContain('Toggle sidebar'); expect(document.body.querySelector('kbd')?.textContent).toContain('Ctrl')
})
it('UX-PRINCIPLES-AC8: every tone of OInlineMessage, OBadge and OFieldError carries an icon or text', () => { /* each tone: an svg with data-icon or non-empty text */ })
it('UX-PRINCIPLES-AC13: pending after 300 ms, progress after 2 s, cancellable', async () => {
  vi.useFakeTimers(); const p = usePending((s) => new Promise((_, rej) => s.addEventListener('abort', () => rej(new Error('aborted')))), { cancellable: true })
  void p.start().catch(() => {}); await vi.advanceTimersByTimeAsync(299); expect(p.state.value).toBe('running')
  await vi.advanceTimersByTimeAsync(1); expect(p.state.value).toBe('pending')
  await vi.advanceTimersByTimeAsync(1700); expect(p.state.value).toBe('progress'); p.cancel(); await flushPromises(); expect(p.state.value).toBe('idle')
})
it('OField links label, hint and error to its control', () => { /* label[for]=input.id; aria-describedby contains hint and error ids; aria-invalid='true' with error */ })
it('OButton keeps its width while pending', () => { /* style min-inline-size is set once pending starts */ })
```

`types.test-d.ts` (run by `vitest --typecheck` through the `test` script's `typecheck.include`):

```ts
// @ts-expect-error label is required
h(OIconButton, { icon: PanelLeft })
```

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/design-system/components`
Expected: FAIL.

- [ ] **Step 3: Implement** the components with scoped styles that use only semantic tokens.

- [ ] **Step 4: Run them**

Run: `pnpm -C ui test src/design-system && pnpm -C ui check:styles && pnpm -C ui check:i18n`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-DESIGN-SYSTEM: buttons, tooltip, fields, messages, empty state, pending and skeleton (AC12; UX-PRINCIPLES AC8, AC13)"
```

---

### Task 8: Base components, part 2 (selection and overlays)

**Files:**
- Create in `ui/src/design-system/components/`: `OSelect.vue`, `OCombobox.vue`, `OCheckbox.vue`, `ORadioGroup.vue`, `OSwitch.vue`, `OTabs.vue`, `OMenu.vue`, `OContextMenu.vue`, `OPopover.vue`, `ODialog.vue`, `OConfirmDialog.vue`, `OToastHost.vue`, `toast.ts`, tests `selection.test.ts`, `overlays.test.ts`, `toast.test.ts`
- Create: `ui/scripts/check-confirm-usage.mjs`, run from `check:styles` (both are source checks)

**Interfaces:**
- Produces:
  - `OSelect<T extends string> { modelValue: T; options: readonly { value: T; label: string }[]; label: string }`
  - `OCombobox<T extends string> { modelValue: T | null; options: readonly ComboOption<T>[]; label: string; placeholder?: string; filter?: (q: string, o: ComboOption<T>) => boolean }`, where `ComboOption<T> = { value: T; label: string; group?: string; depth?: number; hint?: string; disabled?: boolean }`. It is virtualised with `@tanstack/vue-virtual` when `options.length > 200`.
  - `OCheckbox { modelValue: boolean | 'indeterminate'; label: string }`
  - `ORadioGroup<T extends string> { modelValue: T; options: readonly { value: T; label: string; description?: string }[]; label: string }`
  - `OSwitch { modelValue: boolean; label: string; description?: string }`
  - `OTabs<T extends string> { modelValue: T; tabs: readonly { value: T; label: string }[] }` with `activationMode="manual"`
  - `OMenu { items: readonly MenuItem[]; label: string }` and `OContextMenu { items: readonly MenuItem[] }`, where `MenuItem = { id: string; label: string; shortcut?: string; disabled?: boolean; danger?: boolean; run: () => void } | { separator: true }`. `OContextMenu` opens on right-click, `Shift+F10` and the `ContextMenu` key on its trigger.
  - `OPopover { label: string }`, with `trigger` and default slots.
  - `ODialog { open: boolean; title: string; description?: string }`, emits `update:open`.
  - `OConfirmDialog { open: boolean; title: string; consequence: string; confirmLabel: string }`, emits `confirm` and `cancel`. Cancel gets initial focus through Reka `AlertDialogCancel`, plus `@open-auto-focus` focusing it. Confirm is `OButton variant="danger"`. The cancel label is `ds.confirm.cancel` "Cancel".
  - `toast.ts`:
    - `useToast(): { show(t: ToastInput): string; dismiss(id: string): void; toasts: Readonly<Ref<readonly ToastState[]>> }`
    - `ToastInput = { text: string; tone?: 'info' | 'success' | 'warning' | 'danger'; action?: { label: string; run: () => void | Promise<void> }; durationMs?: number }`
    - The default duration is 5000 ms, and at least 8000 ms with an action (UX-DESIGN-SYSTEM §11). At most 3 visible: the oldest goes first.
    - `OToastHost` renders the Reka `ToastProvider` and `ToastViewport` with `hotkey: ['F8']`, `label` from `ds.toast.region` "Notifications", and `swipeDirection="right"`.
  - `check-confirm-usage.mjs` fails when any file other than those listed in `ALLOWED_CONFIRM_USERS` (initially `src/shell/DiscardDraftsDialog.vue`, from Task 15) imports `OConfirmDialog`. M6 adds its irreversible operations to the list (UX-DESIGN-SYSTEM-AC13 code search).

- [ ] **Step 1: Write the failing tests**

```ts
it('UX-DESIGN-SYSTEM-AC13: OConfirmDialog focuses cancel, labels confirm with the action, Esc cancels', async () => {
  const w = mount(OConfirmDialog, { props: { open: true, title: 'Discard drafts?', consequence: 'They can’t be restored.', confirmLabel: 'Discard' }, attachTo: document.body, global })
  await flushPromises()
  expect(document.activeElement?.textContent).toBe('Cancel')
  expect([...document.querySelectorAll('button')].map((b) => b.textContent)).toContain('Discard')
  await userEvent.keyboard('{Escape}'); expect(w.emitted('cancel')).toHaveLength(1)
})
it('UX-DESIGN-SYSTEM-AC13: only allowed files use OConfirmDialog', () => { /* run check-confirm-usage on a fixture with an extra importer → exit 1 */ })
it('UX-DESIGN-SYSTEM-AC14: an Undo toast is polite, lasts ≥ 8 s, pauses on hover and focus, and runs its action', async () => {
  vi.useFakeTimers(); const run = vi.fn(); const { show } = useToast(); show({ text: 'Deleted transaction', action: { label: 'Undo', run } })
  // mount OToastHost; the viewport region (role 'region') contains an element with aria-live='polite' or role='status'
  await vi.advanceTimersByTimeAsync(7999); expect(screen.queryByText('Deleted transaction')).not.toBeNull()
  await userEvent.hover(screen.getByText('Deleted transaction')); await vi.advanceTimersByTimeAsync(20000); expect(screen.queryByText('Deleted transaction')).not.toBeNull()
  await userEvent.click(screen.getByText('Undo')); expect(run).toHaveBeenCalledOnce()
})
it('at most three toasts are visible', () => { /* show 4 → the first is gone */ })
it('OCombobox virtualises above 200 options', () => { /* 1000 options open → rendered option count < 100 */ })
it('OTabs uses manual activation', () => { /* ArrowRight moves focus without changing modelValue; Enter changes it */ })
it('OContextMenu opens with Shift+F10', () => { /* trigger focused, Shift+F10 → menu role visible */ })
```

`screen` and `userEvent` come from `@testing-library/vue` and `@testing-library/user-event`. Both are dev dependencies added in this task: they drive Reka's keyboard behaviour realistically in jsdom.

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/design-system/components`
Expected: FAIL.

- [ ] **Step 3: Implement.** Wrap the Reka primitives and add styling and typing only (§11). Popovers, menus and dialogs animate opacity with `--o-duration-fast` plus a transform with `--o-duration-base`. The tokens remove the transform under reduced motion.

- [ ] **Step 4: Run them**

Run: `pnpm -C ui test src/design-system && pnpm -C ui check:styles`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-DESIGN-SYSTEM: selection controls, menus, popover, dialogs and toasts (AC13, AC14)"
```

---

### Task 9: Base components, part 3 (amounts, dates, table)

**Files:**
- Create in `ui/src/design-system/components/`: `OAmount.vue`, `ODate.vue`, `OAmountInput.vue`, `ODateInput.vue`, `OTable.vue`, `table.ts`, tests `amount.test.ts`, `date.test.ts`, `table.test.ts`, `amount.test-d.ts`
- Modify: catalogs (`parse.error.invalid` with `{example}`, `parse.error.too_many_decimals` with `{unit}` and `{count}`, `parse.error.division_by_zero`, `parse.error.too_large`, `parse.preview` "= {value}", `parse.preview_rounded` "= {value} (rounded)", `date.error.invalid`, `date.error.out_of_range`)

**Interfaces:**
- Consumes: Task 5 (`formatMoney`, `amountSpeech`, `parseAmount`, `formatDate`, `parseDateText`, `expandYear`, `useFormat`); Task 7 (`OField` injection).
- Produces:
  - `OAmount { value: DecimalText; commodity: CommodityView; role?: 'flow' | 'balance' | 'headline' | 'expert' }`.
    - `flow` → sign `always`, with the `positive` tint when the value is > 0.
    - `balance` → sign `auto`.
    - `headline` → `auto`, never tinted.
    - `expert` → `never`.
    - It renders `<span class="o-amount" data-amount>` with the visible text in `aria-hidden="true"` and a visually hidden span with `amountSpeech(...)`. It is right-aligned and tabular.
    - Positivity is decided on the string: not starting with `-` and not all zeros.
  - `ODate { value: DateText; style?: DateStyle }`, with the long style as accessible text.
  - `OAmountInput { modelValue: DecimalText | null; commodity: CommodityView; label?: string }`, emits `update:modelValue` with `DecimalText | null`.
    - While typing it shows the live preview for expressions.
    - On blur:
      - a valid input emits the canonical value and shows `formatMoney(value, …, { sign: 'auto' })` without the marker; the affix shows the symbol or code;
      - an invalid input keeps the text, shows the `OFieldError` message and emits nothing.
    - Paste goes through the same parser.
    - The error example comes from `formatDecimal('1234.50', formats, 2)`.
  - `ODateInput { modelValue: DateText | null; label: string }`. Reka `DateFieldRoot` with `locale` from Formats (or `en-CA` for ISO order), plus `PopoverRoot` with `CalendarRoot`, opened by `Alt+ArrowDown`.
    - On blur of the year segment, a value below 100 becomes `expandYear(value, currentYear)`.
    - Paste is parsed with `parseDateText`.
    - An impossible or out-of-range date shows an inline error.
    - The model is a `DateText` built from `CalendarDate.toString()`.
  - `OTable<Row> { rows: readonly Row[]; columns: readonly OColumn<Row>[]; rowKey: (r: Row) => string; label: string; selected?: string | null; rowHeight?: number }`, emits `activate(row)` and `select(key)`, where `OColumn<Row> = { id: string; header: string; cell: (r: Row) => string | VNode; numeric?: boolean; width?: string }`.
    - ARIA `role="grid"`, with header cells `role="columnheader"` on `surface-sunken`, sticky.
    - Virtualised with `useVirtualizer` (overscan 8).
    - A roving active cell: arrow keys, Home and End (row start and end), Mod+Home and Mod+End (first and last row), Page Up and Page Down (by viewport rows).
    - Numeric columns are right-aligned and tabular.

- [ ] **Step 1: Write the failing tests**

```ts
it('UX-DESIGN-SYSTEM-AC7: money in, money out and zero', () => {
  // ctx en-US, defaultCurrency EUR, language en
  const a = render(OAmount, { props: { value: '1250.00', commodity: eur, role: 'flow' } })
  expect(visible(a)).toBe('+€1,250.00'); expect(a.classes()).toContain('o-amount--positive'); expect(spoken(a)).toBe('plus 1,250 euros')
  const b = render(OAmount, { props: { value: '-42.50', commodity: eur, role: 'flow' } })
  expect(visible(b)).toBe('−€42.50'); expect(b.classes()).not.toContain('o-amount--positive'); expect(spoken(b)).toBe('minus 42 euros 50')
  expect(visible(render(OAmount, { props: { value: '0.00', commodity: eur, role: 'flow' } }))).toBe('€0.00')
})
it('UX-DESIGN-SYSTEM-AC8: OAmountInput emits a string, never a number', async () => {
  const w = mount(OAmountInput, { props: { modelValue: null, commodity: eur }, global })
  await w.get('input').setValue('1234.5'); await w.get('input').trigger('blur')
  const emitted = w.emitted('update:modelValue')!.at(-1)![0]; expect(typeof emitted).toBe('string'); expect(emitted).toBe('1234.50')
  expect(w.emitted('update:modelValue')!.every(([v]) => typeof v !== 'number')).toBe(true)
})
it('NFR-I18N-AC5: invalid input keeps the text and emits nothing', async () => { /* de-DE '12.34,5' → input value unchanged, error text shown, no emit */ })
it('NFR-I18N-AC6: the preview shows the rounded result while typing', async () => { /* '100/3' → '= 33.33 (rounded)' visible; blur → '33.33' */ })
it('NFR-I18N-AC9: ODateInput expands 47 to 1947 and rejects 31.02.2026', async () => { /* de-DE; type 47 into year segment, blur → model year 1947 */ })
it('UX-DESIGN-SYSTEM-AC18: 100,000 rows render a bounded number of row elements; keys move the active cell', async () => {
  // jsdom: stub element sizes (clientHeight 400, getBoundingClientRect) so the virtualizer measures; rowHeight 36
  // rendered [role=row] count ≤ ceil(400/36) + 2*8 + 1 (header); End, Mod+End, PageDown, Home move aria-activedescendant / focused cell as expected
})
it('UX-PRINCIPLES-AC4: numeric columns are right-aligned and tabular', () => { /* numeric cells have class 'o-cell--numeric'; the style check asserts that class sets text-align:end and font-variant-numeric via --o-font-numeric */ })
```

`amount.test-d.ts`:

```ts
// @ts-expect-error value is a DecimalText string, never a number
h(OAmount, { value: 12.5, commodity: eur })
expectTypeOf<OAmountInputEmits['update:modelValue']>().parameter(0).toEqualTypeOf<string | null>()
```

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/design-system/components/amount.test.ts src/design-system/components/date.test.ts src/design-system/components/table.test.ts`
Expected: FAIL.

- [ ] **Step 3: Implement.** Components read `useFormat()`. Tests and the gallery provide `formatKey` with a fixed context. Task 11's `AppShell` provides it from the prefs store and the book overview, and Task 14 checks live updates.

- [ ] **Step 4: Run them**

Run: `pnpm -C ui test && pnpm -C ui typecheck && pnpm -C ui check:styles`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-DESIGN-SYSTEM: OAmount, ODate, OAmountInput, ODateInput and the virtualised OTable (AC7, AC8, AC18; NFR-I18N AC5, AC6, AC9)"
```

---

### Task 10: Gallery and the Playwright harness

**Files:**
- Create: `ui/.env.gallery` (`VITE_GALLERY=true`), `ui/src/design-system/gallery/GalleryView.vue`, `sections/Tokens.vue`, `sections/Actions.vue`, `sections/Fields.vue`, `sections/Selection.vue`, `sections/Overlays.vue`, `sections/Feedback.vue`, `sections/Data.vue`, `ui/scripts/check-bundle.mjs`
- Create: `e2e/package.json` (`@playwright/test`, `@axe-core/playwright`), `e2e/playwright.config.ts`, `e2e/helpers/axe.ts`, `e2e/tests/gallery.spec.ts`
- Modify: `ui/src/shell/router.ts` (created here minimally: `createOcashRouter()` with the gallery route under the compile-time flag; Task 11 adds the rest), `justfile` (`e2e`)

**Interfaces:**
- Produces:
  - **The gallery route:** `/_design`, added only `if (import.meta.env.VITE_GALLERY === 'true')`, with a dynamic `import('@/design-system/gallery/GalleryView.vue')`.
    - The gallery root has `data-gallery-root`.
    - Controls switch `data-theme` (light/dark) and `data-density`. These are plain `OSelect`s that write the root attributes.
    - Every component appears in each state of §12.1 (default, hover via a `data-force-state` class, focus, disabled, error, pending, empty).
    - Each component sits in a `<section data-component="OButton">` with an `h2`.
    - It uses `createMockClient` and a fixed `FormatContext`.
  - **`check-bundle.mjs`** fails when any file in `ui/dist` contains `data-gallery-root` or a file name containing `Gallery`.
  - **Playwright** projects:
    - `gallery`: `baseURL` `http://127.0.0.1:4174`, `webServer` `pnpm -C ../ui preview:gallery`;
    - `app`: added in Task 11.
  - `just e2e`: `pnpm -C ui build && pnpm -C ui build:gallery && pnpm -C e2e exec playwright install --with-deps chromium && pnpm -C e2e exec playwright test`.
  - `helpers/axe.ts`: `expectNoAxeViolations(page: Page, include?: string)`, which runs `AxeBuilder` with tags `wcag2a, wcag2aa, wcag21a, wcag21aa, wcag22aa`.

- [ ] **Step 1: Write the failing tests** in `e2e/tests/gallery.spec.ts`:

```ts
for (const theme of ['light', 'dark']) for (const density of ['comfortable', 'compact'])
  test(`UX-DESIGN-SYSTEM-AC9: no axe violations (${theme}, ${density})`, async ({ page }) => {
    await openGallery(page, { theme, density }); await expectNoAxeViolations(page)
  })
test('UX-DESIGN-SYSTEM-AC10: every focusable gallery element shows a ≥ 2 px focus ring with ≥ 3:1 contrast', async ({ page }) => {
  // for both themes: Tab through all focusables; for each, read getComputedStyle outline-width (≥ 2px) and outline-color,
  // compute contrast against the element's nearest opaque background (≥ 3); also with page.emulateMedia({ forcedColors: 'active' }) outline-style !== 'none'
})
test('UX-DESIGN-SYSTEM-AC11: reduced motion leaves only short opacity fades and a still pending indicator', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' }); await openGallery(page)
  // open a dialog, a menu, a popover, show a toast; for each animated element, getAnimations(): every animation's
  // effect keyframes touch only 'opacity' and duration ≤ 100; the OPending indicator has no running animation
})
test('UX-DESIGN-SYSTEM-AC15: forced colours keep borders, outlines, focus and selection visible', async ({ page }) => {
  await page.emulateMedia({ forcedColors: 'active' }); await openGallery(page)
  for (const name of ['Fields', 'Selection', 'Data']) await expect(page.locator(`[data-section="${name}"]`)).toHaveScreenshot(`forced-${name}.png`)
})
test('UX-DESIGN-SYSTEM-AC16: 1024×640 at 200 % zoom has no clipped or overlapping controls', async ({ page }) => {
  await page.setViewportSize({ width: 512, height: 320 }) // CSS px at 200 %: the layout viewport a 1024×640 window has at 2× zoom
  await openGallery(page)
  // for every [data-component] section: no descendant control has scrollWidth > clientWidth (clipped) unless it is a scroll container;
  // no two interactive elements' bounding boxes intersect
})
```

Visual snapshots are committed under `e2e/tests/gallery.spec.ts-snapshots/` (Linux Chromium). Tasks that change these components update them with `--update-snapshots` and review them.

`check-bundle.mjs` runs in `just check` after the build, so AC17 is checked there. The Playwright side adds:

```ts
test('UX-DESIGN-SYSTEM-AC17: the production server build has no /_design', async ({ request }) => { /* project app: GET /_design returns index.html whose app shows the not-found view, verified in Task 11 */ })
```

That test goes into `e2e/tests/shell.spec.ts` in Task 11. Here, `pnpm -C ui check:bundle` is the gate.

- [ ] **Step 2: Run them to see them fail**

Run: `just e2e`
Expected: FAIL (no gallery route).

- [ ] **Step 3: Implement** the gallery, the bundle check and the Playwright config. Fix every violation the tests find in the components; never relax a test.

- [ ] **Step 4: Run them**

Run: `just check && just e2e`
Expected: PASS. The first run writes the forced-colours snapshots: inspect them, then re-run to pass.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-DESIGN-SYSTEM: component gallery, axe, focus, reduced-motion, forced-colours and zoom checks (AC9, AC10, AC11, AC15, AC16, AC17)"
```

---

### Task 11: App shell: states, routes, layout, sidebar and account tree

**Files:**
- Create:
  - in `ui/src/stores/`: `shell.ts`;
  - in `ui/src/shell/`: `AppShell.vue`, `StartScreen.vue`, `UnlockPlaceholder.vue`, `MigrationPlaceholder.vue`, `FatalScreen.vue`, `Sidebar.vue`, `SidebarResize.vue`, `AccountTree.vue`, `tree.ts`, `ViewHeader.vue`, `NotFoundView.vue`, `announce.ts`, `title.ts`, `focus.ts`, and tests `tree.test.ts`, `shell.test.ts`, `router.test.ts`, `title.test.ts`;
  - `ui/src/features/overview/OverviewView.vue`, `ui/src/features/accounts/AccountView.vue`;
  - `crates/ocash-devtools/src/bin/make-e2e-book.rs`;
  - `e2e/global-setup.ts`, `e2e/ocash-e2e.toml`, `e2e/helpers/unlock.ts`, `e2e/tests/shell.spec.ts`.
- Modify: `ui/src/shell/router.ts`, `ui/src/App.vue`, catalogs (`shell.*`), `e2e/playwright.config.ts` (project `app`)

**Interfaces:**
- Consumes: Task 2 operations, Task 3 queries, Tasks 7–9 components.
- Produces:

```ts
// stores/shell.ts
export type ShellState =
  | { kind: 'start' } | { kind: 'unlock'; next: string | null; reason: string | null }
  | { kind: 'migration' } | { kind: 'open'; book: BookInfoDto } | { kind: 'fatal'; error: OcashError }
export const useShellStore: StoreDefinition<'shell', { state: ShellState; sidebarCollapsed: boolean; sidebarWidth: number; drawerOpen: boolean }, {}, {
  boot(): Promise<void>              // decision 12
  sessionLost(e: OcashError): void   // session.* → unlock with next = current route (or start for missing/unknown)
  opened(book: BookInfoDto): void
  toggleSidebar(): void              // collapses on wide, toggles drawer on narrow (< 1024 px)
}>
// tree.ts
export type TreeGroup = 'accounts' | 'categories' | 'other' | 'asset' | 'liability' | 'equity' | 'income' | 'expense'
export interface TreeNode { id: string; name: string; path: string; depth: number; group: TreeGroup; placeholder: boolean; hidden: boolean; childIds: string[] }
export function buildTree(accounts: readonly AccountDto[], opts: { expert: boolean; showHidden: boolean; language: UiLanguage }): { groups: { group: TreeGroup; roots: TreeNode[] }[]; byId: Map<string, TreeNode> }
export function flattenVisible(groups: ReturnType<typeof buildTree>['groups'], expanded: ReadonlySet<string>): TreeNode[]
// title.ts
export function documentTitle(state: ShellState, viewTitle: string | null): string
export function windowTitle(state: ShellState): string
// announce.ts
export function announce(text: string): void        // polite live region in AppShell
// focus.ts
export function focusViewHeading(): void            // focuses the main h1 (tabindex -1)
export function rememberFocus(routeKey: string): void; export function restoreFocus(routeKey: string): boolean
```

- **Routes** (`router.ts`, `createOcashRouter(history?: RouterHistory)`):
  - `/` → redirect to `/overview` when open, else `/start`;
  - `/start`;
  - `/unlock` (query `next`);
  - `/migration`;
  - `/overview`;
  - `/accounts/:accountId`;
  - `/accounts/:accountId/transactions/:transactionId` (same view as the account, in M5);
  - `/settings/:section?`;
  - `/:pathMatch(.*)*` → `NotFoundView`.

  Each route has `meta: { titleKey: MessageKey; state: 'open' | 'start' | 'unlock' | 'migration' }`. A guard redirects routes of the wrong state:
  - an open route while not open → `/unlock?next=<path>` when the state is unlock, or `/start`;
  - a start route while open → `/overview`.

  `scrollBehavior` returns `savedPosition` when present and `{ top: 0 }` otherwise. `scrollBehavior` applies to `window`; the main area is the scrolling element (`main` with `overflow: auto`), so `AppShell` saves and restores `main.scrollTop` per history entry key itself.
- **Layout** (UX-APP-SHELL 3):
  - the skip link `shell.skip_to_main` "Skip to main content", first in tab order;
  - the sidebar `nav` (`aria-label` `shell.sidebar`), top to bottom:
    - the book menu (`OMenu`; M5 items: Settings, Lock book when encrypted, Close book on desktop, the latter two through the Task 12 registry);
    - the search field (`OTextInput type=search` read-only look; focus or click opens the palette, Task 13; it shows `OKbd` `Mod+K`);
    - the main areas (Overview; Reports and Import are listed per the spec but render as unavailable items with the tooltip `shell.area_coming` "Not available yet", because their specs aren't written; see the note below);
    - the tree;
    - Settings, pinned;
  - `main`;
  - the toast host in the main area.
- **Main areas note:** UX-APP-SHELL 3.2.3 fixes "Overview, Reports, Import". AC3 asserts they are shown. M5 shows all three. Reports and Import are disabled entries until their milestones, which is honest about unavailability (P8) and keeps AC3 true.
- **Account tree:**
  - groups per UX-APP-SHELL 3.1.2: plain mode uses `accounts` (asset + liability), `categories` (income + expense), and `other` (equity of kind `other`, only when present); `opening_balance` kind is excluded;
  - expert mode uses the five class groups;
  - siblings are sorted with `Intl.Collator(language, { numeric: true, sensitivity: 'base' })`;
  - rows show `OAmount role="balance"` from `useSidebarBalances` (period `this_month`, sign `plain` or `expert` by mode), matched by account id. `not_shown` shows no amount. `aggregate` shows the known total (the incomplete marker is FEAT-ACCOUNTS, M6);
  - group (placeholder) rows are semibold;
  - WAI-ARIA tree: `role="tree"`, rows `role="treeitem"` with `aria-level`, `aria-expanded` and `aria-selected`, roving `tabindex`; ↑/↓ move, → expands or moves to the first child, ← collapses or moves to the parent, Home and End jump, a printable letter jumps to the next visible node starting with it (collation-insensitive), and Enter navigates to `/accounts/:id`;
  - virtualised (`useVirtualizer`, row height `--o-row-height` measured once);
  - expansion state is stored under `ocash.book.<book_id>.v1` `.expanded`;
  - "Show hidden accounts" is an `OSwitch` at the end of the tree, a per-device preference;
  - the empty tree shows `OEmptyState` with title `shell.tree.empty_title` "No accounts yet." and an "Add account" action that is disabled with the "Not available yet" tooltip until FEAT-ACCOUNTS (M6).
- **Start screen** (UX-APP-SHELL 2):
  - the `ocash` name, then the book list, then the actions;
  - desktop: recent books (empty in M5, so the empty state), "Create a book", "Open a book…", "Import from GnuCash…";
  - web: `list_books` results by file name, with `unencrypted` and `not_an_ocash_book` entries listed as unavailable with `shell.start.unencrypted` ("This book isn't encrypted. Web mode opens only encrypted books; protect it in the desktop app first."), then "Create a book" and "Import from GnuCash…";
  - the empty state text verbatim: "No books yet. Create one to get started, or import your GnuCash book.", with **Create a book** primary;
  - actions route to `/start/create`, `/start/open` and `/start/import`, which M6 adds. In M5 they navigate to the not-found view inside the start layout. The list is a `role="listbox"` with arrow keys, and Enter on a web entry routes to `/unlock?file=<name>`.
- **Format context:** `AppShell` provides `formatKey` as `computed(() => formatContextFrom(prefs, language, formats, <code of settings.default_currency in the commodities>))`.
- **View header** (`ViewHeader.vue`) has props `{ title: string; parentPath?: string }` and slots `primary` and `menu`. It renders the `h1` with `tabindex="-1"`.
- **Titles:** `document.title` follows `documentTitle` in both modes. On desktop, `usePlatform().setWindowTitle(windowTitle(state))`.
- **The e2e book:** `make-e2e-book <path> --passphrase <p>` deterministically creates the encrypted book "Household" (default currency EUR) with these accounts:
  - Assets: Checking (bank), Savings (bank), Cash (cash), "Ärzte" (bank), "Auto" (bank), "Bank 10" (bank), "Bank 2" (bank);
  - Liabilities: Credit card (credit_card);
  - Income: Salary (category);
  - Expenses: Food (placeholder) with child Groceries (category);
  - hidden "Old savings" (bank);
  - "Adjustments" (equity, kind `other`);
  - the opening balance account;
  - three transactions, so that balances are non-zero.

  `global-setup.ts` runs `cargo run -q -p ocash-devtools --bin make-e2e-book -- e2e/.books/Household.ocash --passphrase e2e-passphrase-1`. The project `app` uses `webServer` `cargo run -q -p ocash-server -- --config e2e/ocash-e2e.toml` (listen `127.0.0.1:7343`, `books_folder = ".books"`, `ui_folder = "../ui/dist"`, paths relative to the config file as the M4 config defines; check `apps/server/src/config.rs` and use absolute paths from `global-setup` through `OCASH_*` env vars if relative paths aren't resolved against the config).
- **`helpers/unlock.ts`:** `unlock(page, file = 'Household.ocash')` does `page.goto('/')`, then `page.evaluate` of a `fetch('/api/v1/unlock', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Ocash-Request': '1' }, body: JSON.stringify({ file_name, key: { kind: 'passphrase', passphrase } }) })`, then `page.goto('/overview')`.

- [ ] **Step 1: Write the failing tests**

`tree.test.ts`:

```ts
it('UX-APP-SHELL-AC3: plain mode has Accounts and Categories, no equity; expert mode has five class groups', () => { /* … */ })
it('UX-APP-SHELL-AC25: Other appears after Categories only when an equity account of kind other exists', () => { /* … */ })
it('UX-APP-SHELL-AC4: hidden accounts only with showHidden', () => { /* … */ })
it('NFR-I18N-AC15: German collation orders Ärzte, Auto, Bank 2, Bank 10', () => {
  expect(names(buildTree(accts(['Bank 10', 'Auto', 'Bank 2', 'Ärzte']), { expert: false, showHidden: false, language: 'de' }))).toEqual(['Ärzte', 'Auto', 'Bank 2', 'Bank 10'])
})
it('opening balance accounts never appear in plain mode', () => { /* … */ })
```

`shell.test.ts` (mount `AppShell` with a mock client and fake platform):
- `UX-APP-SHELL-AC5: arrow keys, Home, End, letter and Enter in the tree`: focus the first item; ↓ moves; → expands Food; ← collapses; End goes to the last item; typing `c` jumps to Cash, then Checking on a second `c`; Enter routes to `/accounts/<id>`.
- `UX-APP-SHELL-AC1: desktop start screen shows the actions and the empty state`: with the fake platform `mode: 'desktop'`, the three actions are present, the empty-state text is verbatim, and Create is the primary button.
- `web start screen lists books and marks unencrypted ones as unavailable`.
- `UX-APP-SHELL-AC17: after navigation focus is on h1 and the title is announced`.
- `UX-APP-SHELL-AC8: a deleted account route shows not found with a link to Overview`: route `/accounts/<unknown id>`, the text `shell.not_found.title`, and a link to `/overview`.
- `shell state follows book_overview`: success leads to open, `session.missing` to start, `session.idle` to unlock with `next`, and `app.book_closed` to fatal.

`router.test.ts`:
- `UX-APP-SHELL-AC6: back restores scroll position and focus`: with memory history, navigate overview → account → transaction, with `main.scrollTop = 300` and focus on a button on Overview; `router.back()` twice brings back scrollTop 300 and the same button focused; `router.forward()` shows the account.

`title.test.ts`:
- `UX-APP-SHELL-AC19: desktop "Household — ocash", web "Checking · Household — ocash", unlock "ocash"`.

`e2e/tests/shell.spec.ts` (project `app`):

```ts
test('UX-APP-SHELL-AC3: plain sidebar in the real app', async ({ page }) => { await unlock(page); /* groups Accounts, Categories, Other; main areas Overview, Reports, Import; Settings */ })
test('UX-APP-SHELL-AC18: at 768 px the sidebar is a drawer; Esc closes it and returns focus to its toggle', async ({ page }) => { /* … */ })
test('UX-APP-SHELL-AC7: reload keeps the view', async ({ page }) => { await unlock(page); /* goto /accounts/<checking id>; reload; h1 Checking */ })
test('UX-APP-SHELL-AC7: without a session a deep link goes to unlock with next', async ({ page }) => { /* new context; goto /accounts/<id> → URL /unlock?next=%2Faccounts%2F<id> */ })
test('UX-DESIGN-SYSTEM-AC17: /_design is not served by the production build', async ({ page }) => { /* unlocked; goto /_design → not-found view */ })
test('NFR-I18N-AC15: the sidebar orders Ärzte, Auto, Bank 2, Bank 10 in German', async ({ page }) => { /* set language de via prefs localStorage before load */ })
```

The account ids for e2e are fixed by `make-e2e-book` (UUIDs from `Uuid::from_u128(n)`). `e2e/helpers/ids.ts` lists them.

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/shell && just e2e`
Expected: FAIL.

- [ ] **Step 3: Implement** the shell, views, placeholders, devtools bin and e2e wiring.

- [ ] **Step 4: Run them**

Run: `just check && just e2e`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-APP-SHELL: shell states, routes, layout, start screen, sidebar and account tree (AC1, AC3, AC4, AC5, AC6, AC7 part, AC8, AC17, AC18, AC19, AC25; NFR-I18N AC15 UI)"
```

---

### Task 12: Command registry and keyboard model

**Files:**
- Create: `ui/src/commands/registry.ts`, `shortcuts.ts`, `keyboard.ts`, `global.ts`, `ShortcutHelp.vue`, `undo.ts`, tests `shortcuts.test.ts`, `keyboard.test.ts`, `registry.test.ts`, `undo.test.ts`, `e2e/tests/keyboard.spec.ts`
- Modify: `AppShell.vue` (install the keyboard handler, the help dialog and F6 regions), `Sidebar.vue` (the book menu reads the registry), catalogs (`command.*`)

**Interfaces:**
- Produces:

```ts
// shortcuts.ts — format: 'Mod+Shift+L', 'Ctrl+Y', 'Alt+ArrowLeft', 'F6', 'Shift+F6', '?', '/', 'N', 'G O' (sequence)
export interface Chord { mod: boolean; ctrl: boolean; alt: boolean; shift: boolean; meta: boolean; key: string }
export type Shortcut = readonly Chord[]   // length 1, or 2 for a sequence
export function parseShortcut(s: string): Shortcut
export function matches(chord: Chord, e: KeyboardEvent, isMac: boolean): boolean
export function isSingleKey(s: Shortcut): boolean        // no Mod/Ctrl/Alt/Meta in any chord (Shift alone allowed: '?')
export function formatShortcut(s: Shortcut, isMac: boolean): string[]   // per key, for OKbd
export const RESERVED_WEB: readonly string[]             // UX-APP-SHELL 7.4, every row, digits expanded 1–9
export const RESERVED_FOR_LATER: readonly string[]       // ['N', '/']
// registry.ts
export type CommandContext = 'global' | 'open' | `view:${string}`
export interface Command {
  id: string; label: MessageKey; labelParams?: () => Record<string, string>; synonyms?: readonly MessageKey[]
  shortcut?: string | { mac?: string; other?: string; desktopOnly?: boolean }; extraShortcuts?: readonly string[]
  icon?: Component; context: CommandContext; group?: 'global' | 'view' | 'book'
  available: () => boolean; run: () => void | Promise<void>
}
export function defineCommand(c: Command): Command
export const useCommandRegistry: StoreDefinition<'commands', …, { register(cs: readonly Command[]): () => void; inContext(view: string | null): Command[]; byId(id: string): Command | undefined; shortcutFor(c: Command, platform: Platform): Shortcut | null }>
// keyboard.ts
export function installKeyboard(opts: { registry; platform: Platform; prefs; currentView: () => string | null }): () => void
// undo.ts
export function useUndoRedo(): { undoLabel: ComputedRef<string>; redoLabel: ComputedRef<string>; canUndo: ComputedRef<boolean>; canRedo: ComputedRef<boolean>; undo(): Promise<void>; redo(): Promise<void> }
export function showUndoToast(text: string): void   // toast with action Undo → useUndoRedo().undo()
```

- **Global commands** (`global.ts`, ids, catalog labels and shortcuts per UX-APP-SHELL 7.2):

  | id | label (en) | shortcut |
  |----|-----------|----------|
  | `palette.open` | "Open command palette" | `Mod+K` |
  | `history.undo` | "Undo" / "Undo: {summary}" | `Mod+Z` |
  | `history.redo` | "Redo" / "Redo: {summary}" | `Mod+Shift+Z`, extra `Ctrl+Y` (not macOS) |
  | `go.account` | "Go to account or category…" | `G A` |
  | `go.overview` | "Go to Overview" | `G O` |
  | `go.reports` | "Go to Reports" (unavailable in M5) | `G R` |
  | `go.import` | "Go to Import" (unavailable in M5) | `G I` |
  | `sidebar.toggle` | "Toggle sidebar" | `Mod+\` |
  | `region.next` / `region.previous` | "Move focus to next region" / "…previous region" | `F6` / `Shift+F6` |
  | `toast.focus` | "Focus the newest notification" | `F8` (handled by the Reka viewport; registered for the help and palette only, with `run` focusing the viewport) |
  | `help.shortcuts` | "Keyboard shortcuts" | `?`, extra `Mod+/` |
  | `settings.open` | "Settings" | `Mod+,` |
  | `book.lock` | "Lock book" (available when `book.encrypted`) | `Mod+Shift+L` |
  | `nav.back` / `nav.forward` | "Back" / "Forward" | desktop only: `Alt+ArrowLeft`/`Alt+ArrowRight`, mac `Mod+[`/`Mod+]` |
  | `book.close` | "Close book" | desktop only, `Mod+W` |
  | `zoom.in` / `zoom.out` / `zoom.reset` | "Zoom in" / "Zoom out" / "Reset zoom" | desktop only: `Mod+=` / `Mod+-` / `Mod+0` |

  Undo and redo labels use `peek_undo`/`peek_redo` (query keys from Task 3, refetched after every committed command and on window focus). `labelParams` gives `summary` = `t('history.' + key-without-prefix, params)`. The command is available only when the peek returns a value (UX-APP-SHELL 5.4). `book.lock` calls `lock` (web) or `lock_book` (desktop) through the drafts check of Task 15; until then it calls the operation directly and moves the shell to Unlock (web) or Start (desktop).
- **Keyboard rules** (UX-APP-SHELL 7.1), implemented in `installKeyboard` on `window` `keydown` in the capture phase:
  1. Ignore `e.isComposing` and `e.key === 'Process'`.
  2. Editable target means `input`, `textarea`, `select`, `[contenteditable]`, `[role=combobox]`, `[role=textbox]`, `[role=spinbutton]`, or inside `[role=listbox]` or `[role=menu]`. With an editable target, only `Mod+K` and `Esc` are handled at shell level. `Mod+Z` and the redo shortcuts are left to the field.
  3. Single-key shortcuts and sequences run only outside editable targets, and only when the preference `singleKeyShortcuts` is on.
  4. A sequence's second key must come within 1000 ms.
  5. In web mode, a key event matching `RESERVED_WEB` (except `Mod+K`) is never `preventDefault`ed and runs nothing.
  6. `preventDefault` is called only when a command runs.
  7. `F6` in web mode: when focus is in the last region (toasts if present, else main) and not `Shift`, don't handle it, so the browser moves to its chrome. Desktop wraps.
  8. Regions: `[data-region="sidebar"]`, `[data-region="main"]`, `[data-region="toasts"]` (only when toasts exist).
- **Shortcut help** (UX-APP-SHELL 7.3) is an `ODialog` titled `command.help.title` "Keyboard shortcuts", with a filter `OTextInput` and two lists, Global and Current view, built from `inContext` and `shortcutFor`. Single-key entries are marked `command.help.single_key_off` ("Off") when the preference is off.

- [ ] **Step 1: Write the failing tests**

`registry.test.ts`:

```ts
it('UX-APP-SHELL-AC13: no two commands in one context share a shortcut', () => {
  // for each platform (mac, other) × mode (desktop, web): group registered global + every view's commands by context; Set of normalised shortcuts per context has no duplicates
})
it('UX-APP-SHELL-AC13: no command binds a reserved browser shortcut except Mod+K', () => {
  // web mode, both platforms: every shortcut (incl. extras) of every command available in web mode ∉ RESERVED_WEB, except 'Mod+K'
})
it('no M5 command takes a shortcut reserved for later features', () => { /* N and / */ })
it('RESERVED_WEB covers every row of UX-APP-SHELL 7.4', () => { /* spot-check: 'Mod+T', 'Ctrl+Tab', 'Mod+9', 'Cmd+Alt+ArrowLeft', 'F5', 'Mod+Shift+Delete', 'Backspace', 'F12', 'Mod+E'; total length ≥ 60 */ })
```

`keyboard.test.ts`:

```ts
it('UX-APP-SHELL-AC15: N, /, ? and G O type into a field and run nothing', async () => { /* input focused; userEvent.keyboard('n/?go'); input value 'n/?go'; spies not called */ })
it('UX-APP-SHELL-AC15: outside fields the single keys run their commands', async () => { /* '?' opens help; 'g' then 'o' within 1 s routes to /overview */ })
it('UX-APP-SHELL-AC15: with single-key shortcuts off nothing runs, palette still lists the commands', async () => { /* … */ })
it('a sequence expires after 1 s', async () => { /* g, wait 1001 ms (fake timers), o → nothing */ })
it('UX-APP-SHELL-AC14 / UX-PRINCIPLES-AC16: reserved shortcuts in web mode are not prevented and run nothing', () => {
  for (const s of RESERVED_WEB.filter((x) => x !== 'Mod+K')) for (const isMac of [true, false]) {
    const e = keyEvent(s, isMac); window.dispatchEvent(e); expect(e.defaultPrevented, s).toBe(false)
  }
  expect(runSpy).not.toHaveBeenCalled()
})
it('Mod+K opens the palette even inside a text field', () => { /* … */ })
it('Review focus 3: IME composition and typeahead never run commands', () => { /* keydown with isComposing; letters inside [role=listbox] */ })
it('UX-APP-SHELL-AC16: F6 cycles sidebar → main → toasts; desktop wraps; web leaves the last press to the browser', () => { /* … */ })
```

`undo.test.ts`:

```ts
it('UX-APP-SHELL-AC11: undo label reads "Undo: Deleted transaction \'REWE Markt\'"', async () => {
  // mock peek_undo → { seq: 7, command: 'delete_transaction', summary: { key: 'history.delete_transaction', params: { description: 'REWE Markt', … } } }
  expect(undoLabel.value).toBe("Undo: Deleted transaction 'REWE Markt'"); expect(canUndo.value).toBe(true)
})
it('UX-APP-SHELL-AC11: with nothing to undo the command is unavailable', () => { /* peek_undo → null */ })
it('UX-PRINCIPLES-AC3 (infrastructure): the Undo toast action calls the undo operation', async () => { /* showUndoToast; click Undo → mock 'undo' called once; peek queries invalidated */ })
```

`e2e/tests/keyboard.spec.ts`:
- `UX-APP-SHELL-AC14: reserved shortcuts are left to the browser in the real app`: dispatch `Mod+L`, `Mod+R` (via `page.keyboard` with `beforeunload` guarded) and `Mod+F` in the shell and assert through an injected `keydown` listener in the bubble phase that `defaultPrevented` is `false`.
- `UX-APP-SHELL-AC16: F6 cycles regions`.

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/commands`
Expected: FAIL.

- [ ] **Step 3: Implement.** The book menu, `OMenu` items and `OContextMenu` items are built from registry commands through `toMenuItem(cmd)`, which reads label and shortcut from the registry (UX-APP-SHELL 5.2).

- [ ] **Step 4: Run them**

Run: `just check && just e2e`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-APP-SHELL: command registry, keyboard model, shortcut help and undo/redo with previews (AC11, AC13, AC14, AC15, AC16; UX-PRINCIPLES AC16, AC3 infrastructure)"
```

---

### Task 13: Command palette

**Files:**
- Create: `ui/src/commands/palette/match.ts`, `recent.ts`, `CommandPalette.vue`, tests `match.test.ts`, `palette.test.ts`, `ui/src/commands/palette/match.perf.ts`, `ui/vitest.perf.config.ts`
- Modify: `AppShell.vue`, `Sidebar.vue` (the search field opens the palette), `justfile` (`perf` adds `pnpm -C ui test:perf`), catalogs (`palette.*`)

**Interfaces:**
- Produces:

```ts
// match.ts
export function normalise(s: string): string     // NFD, strip combining marks, lowercase (NFR-I18N 8.3)
export interface Candidate { id: string; label: string; path?: string; synonyms?: readonly string[] }
export function score(query: string, c: Candidate): number   // 0 = no match; exact 1000 > prefix 800 > word-prefix 600 > initials 400 > substring 200; path matches −100
export function rank<C extends Candidate>(query: string, items: readonly C[], limit?: number): C[]
// recent.ts
export function useRecent(bookId: Ref<string | null>): { items: Ref<readonly string[]>; push(id: string): void }   // ≤ 5, under ocash.book.<id>.v1.recent
// CommandPalette.vue — ODialog + Reka Combobox (always open list), 640 px max (narrow: full width minus --o-space-5)
```

- **Behaviour** (UX-APP-SHELL 6):
  - **Empty query:** groups Recent (≤ 5), then "Commands in this view", then "Commands". The prefix hints `palette.hint.prefixes` read "Type > for commands, @ for accounts and categories, # for transactions".
  - **Typing:** Commands (available ones only) and Go to (accounts and categories by name and full path including hidden, marked `palette.hidden` "Hidden"; main areas; settings sections).
  - **Prefixes:** `>` narrows to commands, `@` to Go to accounts. `#` shows `palette.transactions_later` ("Searching transactions isn't available yet.") until FEAT-SEARCH.
  - **Rows:** each shows label, icon, path in `text-muted`, and `OKbd`.
  - **Empty result:** `palette.empty` = "No results for '{query}'. Try another word, or search all transactions." (UX-APP-SHELL UX notes, verbatim).
  - **Placeholder:** `palette.placeholder` = "Search or jump to…".
  - **Keys:** Enter runs or navigates and pushes the id to recent. Esc closes and returns focus (Reka). Tab is trapped. Account matching runs synchronously on each keystroke over loaded accounts (NFR-PERFORMANCE 3.4).

- [ ] **Step 1: Write the failing tests**

`match.test.ts`:

```ts
it('UX-APP-SHELL-AC10: "ccard" ranks Credit card first', () => {
  expect(rank('ccard', [{ id: 'a', label: 'Cash' }, { id: 'b', label: 'Credit card' }])[0]!.id).toBe('b')
})
it('matching is case- and accent-insensitive', () => { expect(score('arzte', { id: 'x', label: 'Ärzte' })).toBeGreaterThan(0) })
it('exact and prefix matches outrank substring matches', () => { /* … */ })
```

`palette.test.ts` (AppShell mounted, mock client with the e2e accounts):
- `UX-APP-SHELL-AC9: Mod+K opens Recent, view commands and global commands; Esc returns focus`.
- `UX-APP-SHELL-AC10: @cash lists only accounts and categories`.
- `UX-APP-SHELL-AC4: a hidden account is found by the palette and marked hidden`.
- `UX-PRINCIPLES-AC1: every command available in the view is listed with its shortcut`: for each view (overview, account, settings), open the palette with an empty query and compare the set of `(label, shortcut)` pairs in the Commands groups with `registry.inContext(view).filter(available)` mapped through the same label and `formatShortcut`.
- `UX-APP-SHELL-AC12: palette, book menu, context menus and shortcut help show the same label and shortcut per command`: collect `(id → label, shortcut)` from each surface, by rendering the book menu open and the help dialog open, and expect equality with the registry.
- `UX-APP-SHELL-AC11: the palette's Undo reads the preview`.

`match.perf.ts` (only in `vitest.perf.config.ts`, which includes `src/**/*.perf.ts`; the default config excludes them):

```ts
it('NFR-PERFORMANCE P5: a 3-character query over 300 account names ranks within 100 ms', () => {
  const names = syntheticAccountNames(300, 42)   // deterministic: 'Assets:Bank 1' … combining 30 words × depth ≤ 3
  rank('ban', names) // warm-up
  const t0 = performance.now(); for (const q of ['ban', 'gro', 'sal']) rank(q, names); const per = (performance.now() - t0) / 3
  console.log(`P5 palette match: ${per.toFixed(2)} ms`); expect(per).toBeLessThanOrEqual(200) // 2× budget (NFR-PERFORMANCE 4)
})
```

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/commands/palette && pnpm -C ui test:perf`
Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them**

Run: `just check && pnpm -C ui test:perf`
Expected: PASS. P5 prints its timing. `just check` doesn't run `match.perf.ts` (NFR-PERFORMANCE-AC4).

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-APP-SHELL, NFR-PERFORMANCE: command palette with ranking, prefixes, recent, and hot-path test P5 (AC4, AC9, AC10, AC11, AC12; UX-PRINCIPLES AC1)"
```

---

### Task 14: Preferences and the Settings view

**Files:**
- Create: `ui/public/boot.js`, `ui/src/features/settings/SettingsView.vue`, `ui/src/features/settings/commands.ts`, tests `prefs.test.ts`, `boot.test.ts`, `settings.test.ts`, `e2e/tests/prefs.spec.ts`
- Modify: `ui/src/stores/prefs.ts`, `ui/src/shell/AppShell.vue` (it provides `formatKey` from prefs, the book overview and the commodities), catalogs (`settings.*`), `main.ts` (prefs effects before mount)

**Interfaces:**
- Produces:

- Consumes: the prefs core of Task 4 (`Prefs`, `usePrefsStore`).
- Produces: the getter `effectiveTheme: 'light' | 'dark'` on `usePrefsStore`, and `installPrefsEffects(store): () => void` in `stores/prefs.ts`, called from `main.ts`.

- **The store's effects** (`installPrefsEffects`):
  - It applies `data-theme` and `data-density` on `<html>` immediately.
  - It listens to `matchMedia('(prefers-color-scheme: dark)')` changes while `theme === 'system'`.
  - It calls `setLanguage` on language changes.
  - It listens to the `storage` event, so other tabs follow.
- **Density switch** (UX-DESIGN-SYSTEM 6.1): record `document.activeElement` and `main.scrollTop` before applying, and restore both after `nextTick`.
- **`boot.js`:** a plain ES5-compatible IIFE that reads `localStorage['ocash.prefs.v1']` inside `try`, resolves the theme with `matchMedia`, and sets `data-theme` and `data-density` on `document.documentElement`. On any failure it sets `light`/`comfortable` defaults, or the OS dark theme when detectable (Review Focus 5).
- **The Settings view** (UX-APP-SHELL 12):
  - the route `/settings/preferences` (the default section);
  - a secondary list with only "Preferences" in M5 (decision 13);
  - fields, each applied immediately:
    - Theme (`ORadioGroup`: System, Light, Dark);
    - Density (`ORadioGroup`: Comfortable, Compact);
    - "Show accounting details" (`OSwitch`, expert mode);
    - Language (`OSelect`: System default, English, Deutsch);
    - Formats (`OCombobox` over `Intl.supportedValuesOf` is not available for locales, so use a curated list of CLDR locales from `Intl.DisplayNames` over a static list of about 60 common BCP 47 tags, plus "System default"), with the live example line `settings.formats.example` built from `formatMoney('1234.50', defaultCurrency or EUR)` · `formatDate(today, 'short')` · the long weekday;
    - Date format (Region default, ISO 8601 (2026-11-28));
    - First day of the week (Region default, Monday, Sunday);
    - Single-key shortcuts (`OSwitch`);
    - desktop only: "Lock after inactivity" (`OSelect`: Never, 5, 15, 30, 60 minutes) with the description from NFR-SECURITY 3.3: `settings.lock_after.description` "Applies to encrypted books. If the book's key is remembered on this device, unlocking again takes one click, so a lock mostly discards unfinished transactions."
- **Palette commands** (`commands.ts`, context `open`, no shortcuts): `prefs.density.compact` "Switch to compact density", `prefs.density.comfortable` "Switch to comfortable density", `prefs.theme.light` "Use light theme", `prefs.theme.dark` "Use dark theme", `prefs.theme.system` "Use system theme", `prefs.expert.on` "Show accounting details", `prefs.expert.off` "Hide accounting details". Each is available only when it would change something.

- [ ] **Step 1: Write the failing tests**

```ts
it('UX-DESIGN-SYSTEM-AC4: system theme follows the OS live', () => { /* mock matchMedia dark → data-theme dark; fire change to light → data-theme light, no reload */ })
it('UX-DESIGN-SYSTEM-AC5: switching density keeps focus and scroll position', async () => { /* … */ })
it('UX-APP-SHELL-AC22: density changes immediately without Save, and the palette has the command', async () => {
  // Settings view: click Compact → data-density compact; no button labelled Save exists; registry has prefs.density.comfortable available and prefs.density.compact unavailable
})
it('NFR-I18N-AC11: English UI with de-DE formats, then en-GB updates without reload', async () => { /* a mounted OAmount shows '1.234,50 €' then '€1,234.50'; no mock write op was called (book file unchanged) */ })
it('NFR-I18N-AC17: switching language to German sets lang="de"', () => { /* … */ })
```

`boot.test.ts` evaluates `public/boot.js` in jsdom with a stubbed `matchMedia` and `localStorage`:
- `UX-DESIGN-SYSTEM-AC4: dark OS + system preference → data-theme dark before the app mounts`;
- `invalid storage → defaults without throwing`.

`e2e/tests/prefs.spec.ts`:

```ts
test('UX-DESIGN-SYSTEM-AC4: dark on first paint, light after the OS switches', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' }); await unlock(page)
  // assert via an init script that records documentElement.dataset.theme at DOMContentLoaded === 'dark'
  await page.emulateMedia({ colorScheme: 'light' }); await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})
test('UX-DESIGN-SYSTEM-AC5: compact makes controls and rows 28 px', async ({ page }) => { /* measure a sidebar tree row and a button: 36 → 28 */ })
```

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/stores src/features/settings && just e2e`
Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them**

Run: `just check && just e2e`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-APP-SHELL, UX-DESIGN-SYSTEM, NFR-I18N: preferences, theme boot, settings view and preference commands (AC22; DS AC4, AC5; I18N AC11)"
```

---

### Task 15: Sessions, drafts, connection and locking

**Files:**
- Create: `ui/src/stores/drafts.ts`, `ui/src/stores/connection.ts`, `ui/src/shell/session.ts`, `ui/src/shell/idle.ts`, `ui/src/shell/Banners.vue`, `ui/src/shell/DiscardDraftsDialog.vue`, tests `drafts.test.ts`, `connection.test.ts`, `session.test.ts`, `idle.test.ts`, `e2e/tests/session.spec.ts`
- Create (desktop): `apps/desktop/tests/capabilities.rs`
- Modify: `apps/desktop/capabilities/default.json` (decision 15), `AccountTree.vue` (Draft badge), `global.ts` (`book.lock` through the drafts check), `api/http.ts` wiring to `connection`, catalogs (`session.*`, `drafts.*`, `banner.*`)

**Interfaces:**
- Produces:

```ts
// drafts.ts — session-only, in memory (never persisted: drafts may hold financial data)
export interface Draft { route: string; accountId: string | null; accountName: string | null; data: unknown }
export const useDraftsStore: StoreDefinition<'drafts', { byRoute: Record<string, Draft> }, { count: number; accountsWithDrafts: ReadonlySet<string> }, {
  put(d: Draft): void; get(route: string): Draft | undefined; discard(route: string): void; discardAll(): void
}>
// session.ts
export function confirmDiscardThen(action: () => Promise<void>): Promise<void>   // opens DiscardDraftsDialog when drafts exist
export function installSessionWatch(queryClient: QueryClient): () => void         // any OcashError with isSession from a query or mutation → shell.sessionLost(e)
// connection.ts
export const useConnectionStore: StoreDefinition<'connection', { online: boolean; since: number | null }, { readOnly: boolean }, { down(): void; up(): void; retryNow(): Promise<void> }>
// idle.ts
export function installWebIdleWarning(opts: { client: OcashClient; toast: ReturnType<typeof useToast> }): () => void
export function installDesktopIdleLock(opts: { minutes: Ref<number>; encrypted: Ref<boolean>; lock: () => Promise<void> }): () => void
```

- **Drafts** (UX-APP-SHELL 4.6, 4.7, 3.1.6):
  - Features call `put` and `get` keyed by route. The store is in memory only.
  - `AccountTree` shows `OBadge` `drafts.badge` "Draft" on rows in `accountsWithDrafts`.
  - `DiscardDraftsDialog` (the only allowed user of `OConfirmDialog` in M5):
    - title with one draft: "Discard your unfinished transaction in {account}?" (`drafts.confirm.one`);
    - with several: "Discard {count} unfinished transactions?" (`drafts.confirm.many`, plural);
    - consequence: `drafts.confirm.consequence` "Unfinished transactions aren't saved and can't be undone.";
    - confirm "Discard" and a second action "Go to draft", which cancels and routes to the first draft. "Go to draft" is the cancel button and gets initial focus.
- **Lock by command** (`book.lock`) goes through `confirmDiscardThen`, then calls `lock` (web) or `lock_book` (desktop), then `discardAll()` and moves the shell to Unlock (web, `reason: 'session.locked'`) or Start (desktop).
- **Desktop window close:** `platform.onCloseRequested(() => drafts.count === 0 ? true : confirmDiscard())` returns `true` on Discard and `false` on Go to draft.
- **Session watch:** the TanStack Query `QueryCache` and `MutationCache` `onError` call `shell.sessionLost` for session errors. Such errors are not retried (Task 3 policy) and show no toast. An idle-lock reason also sets `reason` for M6's message.
- **Connection** (UX-APP-SHELL 11.2, AC21):
  - The HTTP client's `onConnection(false)` calls `down()`.
  - While down, a `banner.connection_lost` `OInlineMessage` (tone warning) shows below the view header: "Connection to the ocash server was lost. Trying again…", with `OPending` and the action `banner.try_now` "Try now".
  - A probe `session_status` with `background: true` runs every 2 s while down. Success calls `up()` and the banner disappears.
  - `readOnly` is `!online`. Mutations go through `useOcashMutation`, a wrapper in `api/queries.ts` that rejects with `OcashError('client.offline')` without calling while read-only. Edit controls bind `:disabled="connection.readOnly"`.
  - Navigation keeps working on cached queries: `networkMode: 'always'`, cached data shown.
  - Detection: any fetch rejection calls `down()` immediately (within 2 s).
- **Web idle warning** (NFR-SECURITY 3.2, AC7):
  - Poll `session_status` (`background: true`) every 30 s, and once more 5 s before the expected warning time.
  - When `idle_seconds_left <= 60`, show the toast `session.idle_warning` "This book locks in 60 seconds." with the action `session.stay_unlocked` "Stay unlocked", which calls `session_touch`.
  - User input (`keydown`, `pointerdown`, `touchstart`) calls `session_touch`, throttled to at most once per 60 s.
  - Requests the UI makes for polling always set `background: true`.
- **Desktop inactivity lock** (NFR-SECURITY 3.3, AC8): with `lockAfterMinutes > 0` and an encrypted book, a timer reset by `keydown`/`pointerdown`/`touchstart` locks after that many minutes without input. Drafts are discarded without asking (UX-APP-SHELL 4.7), then the book locks through `lock_book` and the shell goes to Start with `reason: 'idle'`.

- [ ] **Step 1: Write the failing tests**

```ts
it('UX-APP-SHELL-AC20: an account with a draft shows a Draft badge until it is discarded', async () => { /* … */ })
it('UX-PRINCIPLES-AC14 (infrastructure): a draft put on a route is returned unchanged after navigating away and back', async () => { /* … */ })
it('UX-APP-SHELL-AC24: locking with a draft asks "Discard your unfinished transaction in Checking?"; Go to draft cancels and opens it; Discard locks', async () => { /* mock client: lock called only after Discard */ })
it('UX-APP-SHELL-AC24: closing the desktop window with a draft asks first', async () => { /* fake platform captures the handler; handler resolves false on Go to draft, true on Discard */ })
it('UX-APP-SHELL-AC21: a network failure shows the banner within 2 s, disables editing, and clears when the server answers', async () => {
  vi.useFakeTimers(); /* http client with failing fetch; a query fails → banner text visible; connection.readOnly true; a mutation via useOcashMutation rejects 'client.offline' without fetch
     switch fetch to succeed; advance 2000 ms → banner gone; readOnly false */
})
it('Review focus 4: session.idle from a query moves to unlock with next, without retry or toast', async () => { /* … */ })
it('NFR-SECURITY-AC7: the warning toast appears at 60 s left; Stay unlocked touches the session; activity touches at most once a minute', async () => { /* … */ })
it('NFR-SECURITY-AC8: desktop never locks by default; with 5 minutes it locks after 5 minutes without input', async () => { /* … */ })
```

`apps/desktop/tests/capabilities.rs`:

```rust
#[test]
fn the_capability_grants_only_the_api_and_the_window_calls_the_shell_needs() {
    let v: serde_json::Value = serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
    let mut perms: Vec<&str> = v["permissions"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
    perms.sort();
    assert_eq!(perms, ["allow-api", "core:event:allow-listen", "core:webview:allow-set-webview-zoom",
                       "core:window:allow-destroy", "core:window:allow-set-title"]);
}
```

`e2e/tests/session.spec.ts`:

```ts
test('UX-APP-SHELL-AC21: losing the server shows the banner and blocks editing; it recovers', async ({ page, context }) => {
  await unlock(page); await context.setOffline(true); await page.getByRole('link', { name: 'Overview' }).click()   // triggers a refetch
  await expect(page.getByText('Connection to the ocash server was lost. Trying again…')).toBeVisible({ timeout: 2000 })
  await context.setOffline(false); await expect(page.getByText('Connection to the ocash server was lost. Trying again…')).toBeHidden({ timeout: 5000 })
})
test('UX-APP-SHELL-AC24: Lock book with no drafts locks and shows unlock', async ({ page }) => { /* Mod+Shift+L → URL /unlock */ })
```

- [ ] **Step 2: Run them to see them fail**

Run: `pnpm -C ui test src/stores src/shell && cargo test -p ocash-desktop --test capabilities`
Expected: FAIL.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them**

Run: `just check && just e2e`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-APP-SHELL, NFR-SECURITY: drafts, discard confirmation, connection banner, session watch and inactivity locks (AC20, AC21, AC24 part; SEC AC7, AC8)"
```

---

### Task 16: Cross-cutting accessibility, privacy and CSP checks

**Files:**
- Create: `e2e/helpers/csp.ts`, `e2e/tests/a11y.spec.ts`, `e2e/tests/privacy.spec.ts`, `e2e/tests/i18n-layout.spec.ts`
- Modify: any component or shell file the checks find faulty

**Interfaces:**
- Consumes: the `app` and `gallery` projects, `unlock`, `expectNoAxeViolations`.
- Produces: `collectCspViolations(page: Page): () => string[]`, which subscribes through an init script to `securitypolicyviolation` events and console messages matching `/Content Security Policy/`.

**Views covered** ("every view" in M5): start (web), overview, account (Checking), settings/preferences, the open palette, the shortcut help, and the drawer at 768 px.

- [ ] **Step 1: Write the failing tests**

```ts
for (const theme of ['light', 'dark']) for (const view of SHELL_VIEWS)
  test(`UX-PRINCIPLES-AC7: no contrast or other axe violations in ${view.name} (${theme})`, async ({ page }) => { /* emulate colorScheme; open view; expectNoAxeViolations */ })
for (const view of SHELL_VIEWS)
  test(`UX-PRINCIPLES-AC2: ${view.name} is fully keyboard traversable with visible focus`, async ({ page }) => {
    // press Tab until focus returns to the start (cap 300); every element in the accessibility tree that is interactive
    // (button, link, input, [role=treeitem][tabindex=0], [role=tab]) was focused at least once or is inside a roving group whose
    // active member was focused; each focused element has outline-width ≥ 2px; Shift+Tab walks the same set in reverse
  })
test('UX-PRINCIPLES-AC4: amounts in the tree and OTable are right-aligned with tabular numerals', async ({ page }) => {
  // every [data-amount] in the sidebar: computed text-align 'end'|'right' (for its cell) and font-variant-numeric contains 'tabular-nums'; same in the gallery Data section
})
test('UX-PRINCIPLES-AC9: reduced motion in the shell: palette, menu, drawer animate opacity ≤ 100 ms only', async ({ page }) => { /* as Task 10, in the app */ })
test('UX-PRINCIPLES-AC10: 200 % zoom at 1024×640: every shell control remains reachable and nothing overlaps', async ({ page }) => { /* viewport 512×320; as Task 10 per view */ })
test('UX-PRINCIPLES-AC17 / UX-DESIGN-SYSTEM-AC6: no request leaves the origin; Inter comes from the bundle', async ({ page }) => {
  const foreign: string[] = []; page.on('request', (r) => { if (new URL(r.url()).origin !== 'http://127.0.0.1:7343') foreign.push(r.url()) })
  // visit every SHELL_VIEW; expect(foreign).toEqual([]); a response for /assets/inter-*.woff2 with status 200 was seen; document.fonts.check('14px Inter') === true
})
test('NFR-SECURITY-AC16: the built UI runs without CSP violations', async ({ page }) => {
  const violations = collectCspViolations(page); /* unlock; visit every SHELL_VIEW; open palette, help, a menu, a toast */ expect(violations()).toEqual([])
})
test('NFR-I18N-AC16: German UI at the minimum window size clips nothing in the shell and the gallery', async ({ page }) => {
  // set prefs language 'de' via localStorage init script; viewport 1024×640; for each SHELL_VIEW and every gallery section:
  // no text element has scrollWidth > clientWidth with overflow hidden, and no two interactive elements overlap
})
```

- [ ] **Step 2: Run them to see them fail**

Run: `just e2e`
Expected: some FAIL. Whatever they find is a real defect.

- [ ] **Step 3: Fix the defects** in the components and the shell. Never weaken an assertion. If a check can't pass because of a spec conflict, stop and raise it (CLAUDE.md §6).

- [ ] **Step 4: Run them**

Run: `just check && just e2e`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "UX-PRINCIPLES, NFR-SECURITY, NFR-I18N: keyboard, contrast, motion, zoom, network, CSP and German layout checks (AC2, AC4, AC7, AC9, AC10, AC17; DS AC6; SEC AC16; I18N AC16)"
```

---

### Task 17: Documentation and roadmap

**Files:**
- Modify:
  - `docs/architecture.md`:
    - the request flow uses `client.call('create_transaction', dto)` (decision 1);
    - the `ui` row names the ESLint enforcement;
    - add a "UI structure" paragraph covering `stores/`, `shell/` and `commands/`.
  - `docs/superpowers/plans/2026-12-05-roadmap.md`: the M5 row links this plan.
  - `ui/README.md` (new): scripts, the gallery (`pnpm -C ui dev` then `/_design` in dev, or `just e2e` builds it), adding catalog keys, the copy rules, `msg()`.
  - `README.md` "Development" section, if one exists: `just e2e`.
  - `specs/ux/UX-DESIGN-SYSTEM.md`: front matter `status: implemented`, only if every AC1–AC18 test exists and passes. List the test names in the change description.
- Test: none new. The docs are checked by review.

- [ ] **Step 1: Verify the criteria table**

Run: `grep -rhoE "(UX-PRINCIPLES|UX-DESIGN-SYSTEM|UX-APP-SHELL|NFR-I18N|NFR-SECURITY)-AC[0-9]+" ui/src ui/scripts e2e/tests apps/desktop/tests crates/ocash-api/tests | sort -u`
Expected: every criterion the "Done in M5" column lists appears.

- [ ] **Step 2: Write the docs**, then run `just check && just e2e`.
Expected: PASS.

- [ ] **Step 3: Commit**

```bash
git commit -am "ADR 0003, UX-DESIGN-SYSTEM: architecture and UI docs for M5; roadmap links the M5 plan"
```
