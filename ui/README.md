# KuduCash UI

The Vue 3 + TypeScript app shared by the desktop shell and the web server (ADR 0002,
ADR 0003). Read [`docs/architecture.md`](../docs/architecture.md) for where it sits.

## Scripts

Run them with `pnpm -C ui <script>`, or through the `justfile` at the repository root.

| Script                              | What it does                                                                                                           |
| ----------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| `dev`                               | Vite dev server. The UI talks to `kuducash-server` through `/api/v1` (`just dev-ui`).                                  |
| `build`                             | Type check, then the production build in `dist/` (embedded by both shells).                                            |
| `build:gallery` / `preview:gallery` | The design-system gallery as its own build (`dist-gallery/`, port 4174).                                               |
| `lint`, `format`, `typecheck`       | ESLint (strict type-checked) and Prettier; `vue-tsc`.                                                                  |
| `test`                              | Vitest unit and component tests (jsdom). Part of `just check`.                                                         |
| `test:perf`                         | Hot-path tests (`*.perf.ts`, e.g. P5 palette matching). Only `just perf` runs them (NFR-PERFORMANCE-AC4).              |
| `check:i18n`                        | Catalog check: keys used in code exist, languages match, placeholders match, plain-mode copy uses no accounting terms. |
| `check:styles`                      | Only `--k-*` design tokens and logical properties in styles; `KConfirmDialog` only where allowed.                      |
| `check:bundle`                      | The production build contains no trace of the gallery (UX-DESIGN-SYSTEM-AC17).                                         |

`just check` runs all of the above except `test:perf`. `just e2e` builds the app and the
gallery and runs the Playwright tests in `e2e/` (axe, focus, zoom, layout, CSP, network,
real sessions). Both are slow: while working, lint and test only the files you changed
(`pnpm -C ui exec eslint <files>`, `pnpm -C ui exec vitest related --run <files>`), and
run `just check`, `just perf` and `just e2e` once at the end of a feature branch
(AGENTS.md §4.3). Most
behaviour is tested here with Vitest: pure logic as unit tests, single components with
Testing Library, and the whole shell against a mock client through `mountShell`
(`src/test/shell.ts`).

## Layout of `src/`

- `api/` — the `KuduCashClient` interface, its Tauri and HTTP implementations, the generated
  contract types (`api/generated/`, from `just gen`; never edit them) and the TanStack Query
  hooks. Every edit goes through `useKuduCashMutation`, which refuses while the server is
  unreachable.
- `platform/` — the `Platform` interface: window title, close confirmation, zoom, locales.
- `design-system/` — tokens (`tokens/`) and the `K*` components (UX-DESIGN-SYSTEM).
- `shell/` — the app shell (UX-APP-SHELL): states, routes, layout, sidebar and account tree,
  focus and titles, sessions, idle locking, banners.
- `commands/` — the command registry, global commands, keyboard model, shortcut help, undo
  and redo, and the command palette (`commands/palette/`).
- `stores/` — Pinia stores for real cross-component state: shell, preferences, drafts,
  connection, per-book device state.
- `features/` — one folder per feature area (`overview/`, `accounts/`, `settings/`, …).
  `book/` holds the start screen, opening books, the migration screen and the setup flow
  (`book/create/`). `unlock/` holds the unlock screen. `protection/` holds Settings →
  Book → Protection, its dialogs, the rewrite progress and the passphrase fields.
- `i18n/` — catalogs, formatting and parsing (NFR-I18N).

## The gallery

Every `K*` component in every state, both themes and both densities: run
`pnpm -C ui dev --mode gallery` and open `/_design`, or run `just e2e`, which builds and
checks it. The production build never contains it (`check:bundle`). Add a new component to the
gallery in the same change that adds the component (UX-DESIGN-SYSTEM §12).

## Adding user-visible text

1. Add the key to `src/i18n/locales/en.json` and every other shipped catalog (`de.json`),
   with the same placeholders. Plurals use vue-i18n's `|` branches in every language.
2. If translators need context, add a note under the same key in `src/i18n/notes.json`.
3. Use it as `t('area.key')`. A key stored in data (commands, error maps) is wrapped in
   `msg('area.key')`, so it is typed as a `MessageKey` and the catalog check finds it.
4. Plain-mode copy avoids accounting terms (the lists in `src/i18n/terms/`); a key ending in
   `.expert` holds the expert-mode wording. A literal `@` in a message is written `{'@'}`.

Copy follows UX-PRINCIPLES: plain language, sentence case, a next step in every error. Never
build sentences from fragments, and never show a decimal amount through `Number`: amounts
are strings (ADR 0005) formatted by `src/i18n/format`.
