# Picker readability and payment text Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps
> use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the highlighted and chosen options in lists clearly visible. Make account
pickers name-first: a tree while browsing, the name plus its path while searching. Show
the payment text in the import review.

**Architecture:** UI-only change, with no API or Rust changes. `OCombobox` learns **tree
options**: `ComboOption` gains `path` and `heading`. A new pure helper,
`treeComboOptions`, turns the account tree into tree options with heading rows, and every
account picker uses it. The register's note preview becomes a small component that the
import review reuses.

**Tech Stack:** Vue 3 + TS strict, Reka UI (Combobox, Select, DropdownMenu, ContextMenu),
Vitest + Testing Library (jsdom).

**Spec:** `docs/superpowers/specs/2026-12-11-picker-readability-design.md`; UX-DESIGN-SYSTEM
§8.4, §11 (OCombobox, OSelect, OMenu, OContextMenu), AC21–AC23; FEAT-REGISTER §5.2 item 4,
AC46; FEAT-IMPORT-BANK §5 item 1, AC34.

## Global Constraints

- Work on a branch `picker-readability`, created from `main`.
- Highlighted option (§8.4): `background: var(--o-color-surface-selected)` plus
  `box-shadow: inset var(--o-space-1) 0 0 var(--o-color-accent)`, the same as
  `.o-table__row[aria-selected='true']` in `OTable.vue:445`. Under
  `@media (forced-colors: active)`: `forced-color-adjust: none; background: Highlight;
color: HighlightText`.
- Chosen option (`OSelect`, `OCombobox`): a `Check` icon (lucide) at the inline-start
  edge and `font-weight: var(--o-weight-semibold)`. Use Reka's `ComboboxItemIndicator` /
  `SelectItemIndicator`. Every item reserves the check's width, so labels don't shift.
- The path separator is `' › '` (the existing `TreeNode.path` format).
- Duplicate names in the closed field: `"<name> (<parent name>)"`, where the parent is
  the last segment of `path`. Only when another non-heading option has the same `label`.
- No hard-coded colours or spacing (`pnpm -C ui check:styles`). No new user-visible
  strings are expected; if one appears, add it to the catalogs and run
  `pnpm -C ui check:i18n`.
- Test names carry the criterion ID (AGENTS.md §4.1).
- Don't create, change or run e2e tests (e2e is paused). Targeted checks per task
  (AGENTS.md §4.3); `just check` and `just perf` once at the end (Task 6).
- Commit messages start with the spec IDs and end with the session's attribution lines.

## Review Focus

- **Heading with only hidden descendants:** browsing must not show a heading with nothing
  under it. Test in Task 3 (`a placeholder whose children are all hidden yields no
heading`).
- **The register's own account has children:** in the Checking register, a child account
  of Checking must stay listed, under a "Checking" heading that can't be chosen. Test in
  Task 3.
- **Retyping the chosen name:** with "Sonstiges (Wohnen)" shown, focusing and typing must
  filter normally. Text that equals the displayed value counts as no query, so reopening
  the list shows everything. Test in Task 2 (`opening with a tree value lists the whole
tree`).
- **Enter or Tab with text typed must never take a heading:** headings are excluded
  while searching, and `optionToTake` skips them anyway. Test in Task 2.
- **Large books (more than 200 options, virtualised):** the search rows' fixed two-line
  height must not overlap. Test in Task 2 asserts the class and estimate. A visual check
  happens in Task 6.

---

### Task 1: Highlighted and chosen options (UX-DESIGN-SYSTEM-AC21)

**Files:**

- Modify: `ui/src/design-system/components/OSelect.vue`, `OCombobox.vue`, `OMenu.vue`
  (styles of `.o-menu__item`, which `OContextMenu` shares)
- Test: `ui/src/design-system/components/selection.test.ts`

**Interfaces:**

- Produces: the class `o-option-check` on the check-mark element inside chosen
  `OSelect`/`OCombobox` items (tests and later tasks rely on it).

- [ ] **Step 1: Write failing tests** in `selection.test.ts`:
  - `UX-DESIGN-SYSTEM-AC21: OCombobox and OSelect mark only the chosen option with a check`.
    Render `OCombobox` with options Food/Groceries/Rent and `modelValue: 'groceries'`,
    open it, and expect exactly one `.o-option-check`, inside the option named
    "Groceries". Do the same for `OSelect` (open with a click on the trigger).
  - `UX-DESIGN-SYSTEM-AC21: one highlighted option at a time`. Open `OCombobox` and press
    `ArrowDown` twice. Expect exactly one `[role=option][data-highlighted]`, and expect it
    to be the second option.
- [ ] **Step 2: Run them** with `pnpm -C ui exec vitest run src/design-system/components/selection.test.ts -t AC21`.
      Expected: the check test FAILS (no `.o-option-check`).
- [ ] **Step 3: Implement.** Add `<ComboboxItemIndicator class="o-option-check">` /
      `<SelectItemIndicator class="o-option-check">` with `<OIcon :icon="Check" />` to the
      items, inside a fixed-width slot at the start (all three item templates of
      OCombobox: virtual, grouped and freeText. The freeText list has no chosen value, so
      leave its indicator out). Replace the `[data-highlighted]` rules in OSelect,
      OCombobox and OMenu with the Global Constraints rule, and make the checked state
      semibold. Add the forced-colours block to each component.
- [ ] **Step 4: Run** the step-2 command plus
      `pnpm -C ui exec vitest related --run src/design-system/components/OSelect.vue src/design-system/components/OCombobox.vue src/design-system/components/OMenu.vue`.
      Expected: PASS.
- [ ] **Step 5: Run the targeted checks:** `eslint` and `prettier --check` on the changed
      files, and `pnpm -C ui check:styles`. Commit with the message
      `UX-DESIGN-SYSTEM: visible highlighted and chosen options (AC21)`.

### Task 2: OCombobox tree options (UX-DESIGN-SYSTEM-AC22, AC23)

**Files:**

- Modify: `ui/src/design-system/components/menu.ts` (`ComboOption`)
- Modify: `ui/src/design-system/components/OCombobox.vue`
- Modify: `ui/src/design-system/gallery/sections/Selection.vue` (add a tree-options
  example: Expenses › Insurance › Liability/Household, Expenses › Tools, Wohnen ›
  Sonstiges, Freizeit › Sonstiges)
- Test: `ui/src/design-system/components/selection.test.ts`

**Interfaces:**

- Produces, in `menu.ts`:

  ```ts
  export interface ComboOption<T extends string> {
    // …existing fields; for tree options `label` is the account's own name
    /** Tree option (UX-DESIGN-SYSTEM 11): the ancestors' names joined with " › ", "" at the top. */
    path?: string;
    /** A row for an ancestor that can't be chosen; listed only while nothing is typed. */
    heading?: boolean;
  }
  /** "Expenses › Insurance › Liability", or the label when the option has no path. */
  export function optionPath(o: { label: string; path?: string }): string;
  ```

- Behaviour, when any option has `path !== undefined` (tree mode):
  - **Nothing typed:** options minus `untilTyped`, headings included. Headings render as
    disabled `ComboboxItem`s with class `o-combobox__heading` (`text-muted`). Indentation
    uses `depth`, as today.
  - **Text typed:** headings are excluded. The default match is
    `optionPath(o).toLocaleLowerCase().includes(q)`. There's no indentation, and the item
    shows the label plus a `<span class="o-combobox__path">` with `path` (only when it
    isn't empty) on its own line, in `text-sm` and `text-muted`.
  - The `aria-label` of every item is `optionPath(o)`.
  - **Closed field:** `display-value` is the label, plus ` (<last path segment>)` when
    another non-heading option has the same label. The input's `title` is
    `optionPath(chosen)`. `chosenLabel` (used by `query`) compares against this displayed
    text.
  - `optionToTake` never returns a heading.
  - **Virtualised and text typed:** items get the class `o-combobox__item--two`
    (`block-size: calc(var(--o-row-height) * 2)`, both lines ellipsised) and the
    virtualiser's `estimate-size` is `72`. While browsing, the current one-line class
    and `36` stay.
  - Lists that aren't tree lists behave exactly as before.

- [ ] **Step 1: Write failing tests** in `selection.test.ts`, with the fixture
      `[{v:'exp',label:'Expenses',path:'',depth:0,heading:true}, {v:'ins',label:'Insurance',path:'Expenses',depth:1,heading:true}, {v:'liab',label:'Liability',path:'Expenses › Insurance',depth:2}, {v:'tools',label:'Tools',path:'Expenses',depth:1}]`:
  - `UX-DESIGN-SYSTEM-AC22: browsing lists the tree; arrows skip headings; clicks on headings do nothing`.
    After opening, the option texts are `['Expenses','Insurance','Liability','Tools']`.
    `ArrowDown` highlights the option named "Expenses › Insurance › Liability", and the
    next `ArrowDown` highlights "Expenses › Tools". Clicking "Insurance" emits no
    `update:modelValue`.
  - `UX-DESIGN-SYSTEM-AC22: searching lists name and path, flat, without headings`.
    Typing `insur` leaves exactly one option. Its accessible name is
    `Expenses › Insurance › Liability`, and its `.o-combobox__path` text is
    `Expenses › Insurance`.
  - `UX-DESIGN-SYSTEM-AC22: Enter and Tab with text typed never take a heading`. Typing
    `exp` and pressing `{Enter}` emits `'liab'`, the first selectable match.
  - `UX-DESIGN-SYSTEM-AC23: the closed field shows the name, with the path as its title`.
    With `modelValue: 'liab'`, the input's value is `Liability` and its `title` is
    `Expenses › Insurance › Liability`.
  - `UX-DESIGN-SYSTEM-AC23: a duplicate name adds its parent`. Use the options Wohnen
    (heading), `s1` Sonstiges (path Wohnen), Freizeit (heading) and `s2` Sonstiges (path
    Freizeit). With `modelValue: 's1'`, the input's value is `Sonstiges (Wohnen)`.
  - `OCombobox: opening with a tree value lists the whole tree`. With `modelValue: 'liab'`,
    clicking the trigger lists all 4 rows.
  - `OCombobox: virtualised tree search uses two-line items`. Use 300 tree options under
    one heading. After typing a query, the rendered options have the class
    `o-combobox__item--two`.
- [ ] **Step 2: Run them** with `pnpm -C ui exec vitest run src/design-system/components/selection.test.ts -t "AC22|AC23|tree"`.
      Expected: FAIL.
- [ ] **Step 3: Implement** `optionPath` and the tree behaviour above in
      `OCombobox.vue`. Then add the gallery example.
- [ ] **Step 4: Run** the step-2 command and the whole `selection.test.ts`. Expected:
      PASS, including all the pre-existing tests.
- [ ] **Step 5: Run the targeted checks** (eslint, prettier, `vitest related` for
      `menu.ts`/`OCombobox.vue`, `check:styles`). Commit with the message
      `UX-DESIGN-SYSTEM: OCombobox tree options (AC22, AC23)`.

### Task 3: Account pickers use tree options (FEAT-REGISTER-AC46)

**Files:**

- Create: `ui/src/shell/tree-options.ts`, with its test `ui/src/shell/tree-options.test.ts`
- Modify: `ui/src/features/register/entry-options.ts` (`categoryOptions`,
  `scopeAccountOptions`)
- Modify: `ui/src/features/register/ExpertSplitEditor.vue:88-106` (replace its own walk
  with `categoryOptions(props.accounts, { self: new Set(), expert: true, language, t })`).
  As a consequence, hidden accounts become `untilTyped` there too, as §5.2 item 4 says
  for the split editors.
- Modify: `ui/src/features/import-bank/TargetAccountDialog.vue:31-36`
- Modify: the tests that assert full-path labels: `entry-options.test.ts`, and any
  register, split editor or review test that finds options by text such as
  `'Food › Groceries'`. Search for `' › '` in `*.test.ts` under `features/`.

**Interfaces:**

- Consumes: `ComboOption.path`/`heading` and `optionPath` (Task 2); `buildTree` and
  `TreeNode` (`shell/tree.ts`).
- Produces:

  ```ts
  /**
   * Tree options (UX-DESIGN-SYSTEM 11) for the accounts `keep` accepts, in sidebar order,
   * with a heading row for every ancestor that isn't kept but has a kept descendant that
   * isn't hidden. Hidden kept accounts (or ones under a hidden ancestor) are untilTyped
   * with `hiddenHint`.
   */
  export function treeComboOptions(
    tree: Tree, // buildTree's result, built with showHidden: true
    keep: (n: TreeNode) => boolean,
    opts: {
      groupLabel?: (g: TreeGroup) => string;
      groups?: readonly TreeGroupNodes[];
      hiddenHint: string;
    },
  ): ComboOption<string>[];
  ```

  Each option has `value: n.id`, `label: n.name`, `path: n.path`, `depth: n.depth` and
  `group`. Headings get `heading: true`. A heading's value is the account id; it's never
  emitted because it can't be chosen. `categoryOptions` keeps its signature and calls
  this with `keep = n => !n.placeholder && !self.has(n.id)`. `scopeAccountOptions` and
  `TargetAccountDialog` call it with their current filters as `keep`, and no group label.

- [ ] **Step 1: Write failing tests**:
  - `tree-options.test.ts`:
    - `placeholders and the parents of kept accounts become headings`. The fixture is
      Food (placeholder) › Groceries, and Salary. The result is
      `[{label:'Food',heading:true,depth:0}, {label:'Groceries',path:'Food',depth:1}, {label:'Salary',path:''}]`.
    - `a placeholder whose children are all hidden yields no heading`. The fixture is
      Old (placeholder) › Gone (hidden). There's no Old heading, and Gone is `untilTyped`.
    - `the register's own account with a child becomes a heading`. The fixture is
      Checking › Pocket, with `keep` excluding Checking. The result is a Checking heading,
      then Pocket.
  - `entry-options.test.ts`: rewrite the `with paths` test to expect `[label, path,
heading]` triples, with `['Food','',true]`, `['Groceries','Food',undefined]`, …
  - `FEAT-REGISTER-AC46: the Category field lists headings, searches by path and shows the name`.
    This is a component test in the existing `EntryFields`/register test file (whichever
    already mounts the entry row). Use Expenses (placeholder) › Insurance (placeholder) ›
    Liability. Opening lists `Expenses` and `Insurance` as disabled options. Typing
    `insur` lists one option, whose `.o-combobox__path` is `Expenses › Insurance`. Choosing
    it leaves the field's value at `Liability`.
- [ ] **Step 2: Run them** with `pnpm -C ui exec vitest run src/shell/tree-options.test.ts src/features/register/entry-options.test.ts -t ""`
      and the AC46 file. Expected: FAIL.
- [ ] **Step 3: Implement** `treeComboOptions` and switch the four callers to it.
- [ ] **Step 4: Run** the step-2 commands, plus
      `pnpm -C ui exec vitest related --run` on every changed source file. Fix the tests
      that looked options up by their old full-path label: look them up by name or by
      accessible name instead, and don't change what they assert. Expected: PASS.
- [ ] **Step 5: Run the targeted checks.** Commit with the message
      `FEAT-REGISTER, FEAT-IMPORT-BANK: account pickers list tree options (AC46)`.

### Task 4: Payment text in the review's Description cell (FEAT-IMPORT-BANK-AC34)

**Files:**

- Create: `ui/src/features/register/NoteLine.vue`. Move the markup and style of
  `noteNode` (`RegisterView.vue:621-633`, `.register__note` at `:1497`) here.
- Modify: `ui/src/features/register/RegisterView.vue`, so that `noteNode` renders
  `h(NoteLine, { text: notes })`
- Modify: `ui/src/features/import-bank/ReviewTable.vue:241-252`. In the Description cell,
  render `h(NoteLine, { text: r.payment_text })` below the description and reason, on
  its own line (the cell becomes a column flex, as `register__description` is).
- Test: `ui/src/features/import-bank/ReviewTable.test.ts`

**Interfaces:**

- Produces: `NoteLine.vue` with the prop `text: string | null`. It renders nothing for
  null, empty or whitespace-only text (via `notePreview`). It renders the first line,
  and when there's more: the first line plus "…" in `aria-hidden`, the full text in an
  `OTooltip` and in an `o-visually-hidden` span. Its root has the class `o-note-line`.

- [ ] **Step 1: Write a failing test** in `ReviewTable.test.ts`:
      `FEAT-IMPORT-BANK-AC34: the Description cell shows the payment text below the description`.
      Use three lines built with `aLine`:
  - "REWE Markt GmbH" with the payment text "REWE SAGT DANKE 4711". Its row's
    `.o-note-line` text is `REWE SAGT DANKE 4711`.
  - "Sammler" with `'Collective debit\nPart 2'`. Its `[aria-hidden=true]` text inside
    `.o-note-line` is `Collective debit…`, and its `.o-visually-hidden` text is the full
    text.
  - "Plain" with `''`. Its row has no `.o-note-line`.
- [ ] **Step 2: Run it** with `pnpm -C ui exec vitest run src/features/import-bank/ReviewTable.test.ts -t AC34`.
      Expected: FAIL.
- [ ] **Step 3: Implement** `NoteLine.vue` and use it in both views.
- [ ] **Step 4: Run** the step-2 command, plus
      `pnpm -C ui exec vitest related --run src/features/register/RegisterView.vue src/features/import-bank/ReviewTable.vue src/features/register/NoteLine.vue`.
      Expected: PASS, including the register's existing note tests.
- [ ] **Step 5: Run the targeted checks**, including `check:styles`. Commit with the
      message `FEAT-IMPORT-BANK: payment text below the description in the review (AC34)`.

### Task 5: Visual check in the running app

- [ ] Run `pnpm -C ui typecheck`. Expected: no errors.
- [ ] Use the `run` skill to start the app (dev server, web mode), and screenshot
      both themes:
  - the gallery's Selection section: highlight, check mark and tree options;
  - a register's Category field, open while browsing and while searching, using a book
    with a category three levels deep;
  - an import review showing payment texts.

  Check that the highlight is clearly visible, that headings look distinct from options,
  that nothing overlaps in the virtualised list (more than 200 accounts), and that long
  names are ellipsised in the narrow review column. Fix what's wrong in the owning task's
  files, rerun that task's targeted checks, and commit the fix.

### Task 6: Full gates and spec status

- [ ] Run `just check`, then `just perf`. Expected: both pass. Don't run e2e (paused).
      If a gate fails, fix the cause, rerun the targeted checks and then the gate once.
- [ ] Set `status: implemented` in UX-DESIGN-SYSTEM, FEAT-REGISTER and FEAT-IMPORT-BANK,
      and in `specs/index.md`. Every criterion of these specs was covered before, and
      AC21–23, AC46 and AC34 are now covered too. Run Prettier on the four files.
- [ ] Commit with the message `UX-DESIGN-SYSTEM, FEAT-REGISTER, FEAT-IMPORT-BANK: implemented`.
      The commit body lists the criteria and their test names.
