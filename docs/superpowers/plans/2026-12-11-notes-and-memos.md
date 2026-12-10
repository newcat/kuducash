# Notes on the Row, Memos in the Lines Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** "Note" in the register is the transaction's notes (shown below the description, edited with "Add note"), memos appear only in a transaction's lines, and bank and CSV imports put the payment text into the notes.

**Architecture:**

- **Domain and storage schema:** no change. `Transaction.notes` and `Split.memo` exist and are stored already.
- **Core** (`ocash-app`): register lines gain memo-driven expansion and a value-less line for this account's memo. The register filter also matches notes. `EntryForm` gains `notes`, which QuickFill and Duplicate then copy for free. The statement pipeline renames the memo to `payment_text` and composes it into the notes.
- **API:** DTO changes only (`RegisterLineDto.value` optional, `EntryFormDto.notes`, statement `payment_text`), exposed over both transports by the existing dispatch. `just gen` regenerates the TS types.
- **UI:** a `multiline` variant of `OTextInput`; the register's description cell shows the note; the entry row's note field edits the notes; the plain split editor gets this account's memo line; catalogs follow the new glossary labels.

**Tech Stack:** the existing crates and UI. **No new dependency.**

**Spec:**

- `specs/features/FEAT-REGISTER.md`: 2.7, 3.1, 5.2.7, 5.5, 5.6, 5.10, 6.2, 7.1, 7.2, 9.1, AC38–AC45, resolved questions 19–24.
- `specs/features/FEAT-IMPORT-BANK.md`: section 4 rules 4, 7, 8; 5.5; 6.7; 7.1; AC2, AC6, AC32, AC33.
- `specs/features/FEAT-IMPORT-CSV.md`: 3.1, 3.2 (roles), 6.2, AC3.
- `specs/features/FEAT-HISTORY.md`: section 5 (labels Note and memo).
- `specs/glossary.md`: Memo, Notes, Payment text.
- `specs/ux/UX-DESIGN-SYSTEM.md`: **open question 4** (`OTextInput` `multiline`, AC20). This needs your acceptance first (Task 1).

### Acceptance criteria in this plan

| Spec             | Criteria                                                                                |
| ---------------- | --------------------------------------------------------------------------------------- |
| FEAT-REGISTER    | AC38–AC45 (AC6, AC31, AC35 retired: their tests are renamed to AC38, AC39 and AC40)     |
| FEAT-IMPORT-BANK | AC2, AC6 (renamed field), AC7 (order), AC32, AC33 (AC19 retired: its test becomes AC32) |
| FEAT-IMPORT-CSV  | AC3 (renamed role)                                                                      |
| UX-DESIGN-SYSTEM | AC20 (after Task 1)                                                                     |

### Decisions this plan makes (raise any you disagree with at review)

1. **Line value is optional.** `RegisterLine.value: Option<Decimal>` and `RegisterLineDto.value: DecimalText | null`. `None` is this account's memo line (2.7, AC43). In a sub-account register, every in-scope split with a memo gets such a line, in split order.
2. **Which rows have lines** (`lines()` in `queries/register.rs`), for a non-voided transaction:
   - **Expert:** every split, raw values, when there are more than two splits **or** any split has a memo.
   - **Plain:** others = splits outside the scope. Lines exist when `others.len() >= 2` or any split has a memo. They are the in-scope splits with a memo (value `None`), then every other split (value as today).
3. **Notes text is kept as typed.** The form sends `notes: String`. `form_to_draft` stores `None` when it is empty after `trim()`, otherwise the text unchanged (line breaks kept).
4. **QuickFill touch keys.** `Touched` replaces `'memo'` with `'notes'`. QuickFill copies `notes` unless `'notes'` is touched, and this account's memo (`form.memo`) unless `'split'` is touched, as the lines are.
5. **Payment text is never shortened.** Notes have no length limit (DOM-TRANSACTION). The "Memo in the statement" shortening label (`import_bank.texts.label_memo`, `StatementTexts` label 2) is removed. A description that falls back to the payment text is still shortened as before.
6. **Notes order** (FEAT-IMPORT-BANK 4.4, 4.7, 4.8): payment text, then batch lines, then the "… in the statement" lines of shortened fields, joined with `\n`. `None` when all are empty.
7. **The stored CSV role tag stays `"memo"`.** `CsvRole::Memo` is renamed `CsvRole::PaymentText`, but `csv_layout_json.rs` keeps writing and reading `"memo"`, so saved layouts keep working. The derived reference (6.2) hashes the same column text, so references don't change.
8. **German labels:** Note = "Notiz", Add note = "Notiz hinzufügen", Memo = "Memo", Payment text = "Verwendungszweck" (the usual German banking term).
9. **Screen-reader text of a value-less line** (2.7): the account name only, through a new key `register.lines.speech_memo` = "{account}" (other lines keep `register.lines.speech`).

## Global Constraints

- Decimal values from the API are strings; the UI never converts them to `number` (AGENTS.md §5.4).
- Every test that verifies a criterion names it (`FEAT-REGISTER-AC41: …`, `feat_register_ac41_…`).
- All user-visible text goes through the catalogs (`en.json`, `de.json`); run `pnpm -C ui check:i18n` after catalog changes.
- Notes, memos and payment texts are financial data: they never appear in logs or `Debug` output (NFR-SECURITY 9). Keep the existing redacting `Debug` impls.
- E2E is paused (memory): don't create, change or run e2e tests. If a change breaks e2e compilation or `crates/ocash-devtools/src/e2e_book.rs`, fix only the types.
- Pre-MVP: no migration, no `format_version` bump.

## Review Focus

1. **A note with only whitespace or blank lines.** Expect no note shown and `notes = None` stored, not an empty second line. Pinned in Task 5 (`notes_of_only_whitespace_are_stored_as_none`).
2. **A note whose first line is empty** ("\nsecond"). Expect the row to show the first **non-empty** line, "second", with no "…" because nothing follows it. Pinned in Task 3 (`FEAT-REGISTER-AC41: a note starting with a blank line shows its first non-empty line`).
3. **IME composition in the note field.** `Enter` that confirms a composition must not save. EntryRow already skips `isComposing`, and Task 2 pins that the multiline field doesn't swallow it (`Enter while composing neither saves nor inserts a line break`).
4. **Voided transaction with memos.** Expect no disclosure button and no lines (2.7: voided rows don't expand). Pinned in Task 2 (`a_voided_transaction_with_memos_has_no_lines`).
5. **"Use the bank's" on a line without payment text or notes.** Expect the existing notes to stay. Pinned in Task 7 (`use_the_banks_without_notes_keeps_the_existing_notes`).

---

### Task 1: Gate: accept the multiline text field (UX-DESIGN-SYSTEM open question 4)

**Files:**

- Modify: `specs/ux/UX-DESIGN-SYSTEM.md` (open question 4 → resolved; section 11 `OTextInput` row; AC20; status `accepted`)
- Modify: `specs/index.md`

- [ ] **Step 1:** Ask the human to accept or change the proposal of open question 4. **Don't start Tasks 2 and 6 before.** Tasks 3–5 and 7–9 don't depend on it and can go first.
- [ ] **Step 2:** On acceptance, write the variant into section 11's `OTextInput` row ("Text, search; `multiline`: native `<textarea>`, 1–6 lines, grows, `Shift+Enter` inserts a line break and stops there, `Enter` reaches the form"). Add **UX-DESIGN-SYSTEM-AC20** as proposed, move the question to Resolved questions with "_Proposal accepted_", and set the status to `accepted` (also in `specs/index.md`).
- [ ] **Step 3:** `pnpm -C ui exec prettier --write ../specs/ux/UX-DESIGN-SYSTEM.md ../specs/index.md`, then `--check`.
- [ ] **Step 4: Commit** `UX-DESIGN-SYSTEM: multiline text field (accepted)`.

### Task 2: `OTextInput` multiline variant (UX-DESIGN-SYSTEM-AC20)

**Files:**

- Modify: `ui/src/design-system/components/OTextInput.vue`
- Modify: `ui/src/design-system/gallery/sections/Fields.vue` (one multiline example)
- Test: `ui/src/design-system/components/fields.test.ts`

**Interfaces:**

- Produces: `<OTextInput multiline v-model="…" />`. Prop `multiline?: boolean` (default `false`). Same `modelValue`/`update:modelValue` contract as today.

- [ ] **Step 1: Write the failing tests** in `fields.test.ts`:
  - `UX-DESIGN-SYSTEM-AC20: Shift+Enter inserts a line break and doesn't reach the form; Enter does`: mount inside a `<form @keydown.enter="saved++">` wrapper. Type "a", keydown `Enter` with `shiftKey`, type "b". Expect the emitted value `"a\nb"`, the wrapper's counter `0`, and the textarea's `rows` attribute or computed line count `2`. Then keydown `Enter`: counter `1`, value still `"a\nb"`, and the Enter event's `defaultPrevented` is `true` (no line break inserted).
  - `grows to 6 lines, then scrolls`: value with 9 lines gives `rows` = 6.
  - `Enter while composing neither saves nor inserts a line break`: keydown `Enter` with `isComposing: true`: counter `0`, no `preventDefault` from the component.
- [ ] **Step 2: Run** `pnpm -C ui exec vitest run src/design-system/components/fields.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** the variant: a `<textarea>` with `rows` = clamp(lines in the value, 1, 6), `resize: none` and the single-line field's classes and tokens. On keydown `Enter`: when composing, do nothing. With `shiftKey`, call `stopPropagation()` and let the browser insert the line break. Without it, `preventDefault()` and let the event bubble.
- [ ] **Step 4: Run** the test again (PASS), plus `eslint`, `prettier --check` and `vitest related --run` on the two `.vue` files, and `pnpm -C ui check:styles`.
- [ ] **Step 5: Commit** `UX-DESIGN-SYSTEM: OTextInput multiline variant (AC20)`.

### Task 3: Register lines with memos (FEAT-REGISTER AC39, AC43 display, 2.7)

**Files:**

- Modify: `crates/ocash-app/src/queries/register.rs` (`RegisterLine`, `lines()`)
- Modify: `crates/ocash-api/src/dto/register.rs` (`RegisterLineDto.value: Option<DecimalText>`)
- Generated: `ui/src/api/generated/types.ts` (`just gen`)
- Modify: `ui/src/features/register/RegisterView.vue` (`lineCells`, `linesSpeech`, `PART` unchanged)
- Modify: `ui/src/i18n/locales/en.json`, `de.json` (`register.lines.speech_memo`)
- Test: `crates/ocash-app/tests/register.rs`, `ui/src/features/register/ExpandedRows.test.ts`

**Interfaces:**

- Produces: `pub struct RegisterLine { pub split: SplitId, pub value: Option<Decimal> }`; `RegisterLineDto { split: IdText, value: DecimalText | null }`.

- [ ] **Step 1: Write the failing core tests** in `tests/register.rs`. Rename the two `feat_register_ac31_*` tests to `feat_register_ac39_*`, and change `line_values` to return `(AccountId, Option<Decimal>)`. Then add:
  - `feat_register_ac43_a_two_split_row_with_memos_has_own_memo_line_first`: a −42.50 payment from Checking to Groceries, Checking memo "card 4711", Groceries memo "milk". Plain Checking register: `line_values` = `[(checking, None), (groceries, Some(-42.50))]`.
  - `feat_register_ac43_only_the_other_side_has_a_memo`: Groceries memo only. Plain: `[(groceries, Some(-42.50))]`.
  - `feat_register_ac43_expert_two_splits_with_a_memo_show_both`: expert: `[(checking, Some(-42.50)), (groceries, Some(42.50))]`.
  - `feat_register_ac39_a_row_with_one_other_split_and_no_memos_has_no_lines` (the renamed test keeps this assertion).
  - `a_voided_transaction_with_memos_has_no_lines` (Review Focus 4).
- [ ] **Step 2: Run** `cargo test -p ocash-app --test register ac39 ac43 voided`. Expected: FAIL (compile error on `Option`).
- [ ] **Step 3: Implement** `lines()` per decision 2 and the DTO change. Run `just gen`, then `just gen-check`.
- [ ] **Step 4: Write the failing UI tests** in `ExpandedRows.test.ts`. Rename the AC31 tests to `FEAT-REGISTER-AC39: …` and add:
  - `FEAT-REGISTER-AC43: a two-split row with memos expands; its first line is the memo with Checking and no amount`. Mock row lines `[{ split: own, value: null }, { split: groceries, value: '-42.50' }]`. Expect a disclosure button named "Show categories". After a click, line 1's description cell is "card 4711", its category cell "Checking" and its amount cell empty. Line 2 shows "milk", "Groceries" and `−42.50`.
  - The Category cell's accessible text contains "Checking; Groceries, minus 42 euros 50" (decision 9).
- [ ] **Step 5: Implement**: in `lineCells`, a `null` value renders no amount, debit/credit or status. In `linesSpeech`, a `null` value uses `register.lines.speech_memo` (en/de "{account}").
- [ ] **Step 6: Run** the targeted checks: `cargo fmt --all -- --check`; `cargo clippy -p ocash-app -p ocash-api --all-targets -- -D warnings`; `cargo test -p ocash-app --test register`; `eslint`, `prettier --check` and `vitest related --run` on `RegisterView.vue`; `pnpm -C ui check:i18n`; `pnpm -C ui typecheck`.
- [ ] **Step 7: Commit** `FEAT-REGISTER: expand rows with memos, own memo line (AC39, AC43)`.

### Task 4: The note on the row (FEAT-REGISTER AC41, 3.1)

**Files:**

- Modify: `ui/src/features/register/RegisterView.vue` (description cell; remove `memoOf` and `.register__memo` styles that become unused)
- Create: `ui/src/features/register/note.ts` (pure helper)
- Test: `ui/src/features/register/note.test.ts`, `ui/src/features/register/RegisterView.test.ts`

**Interfaces:**

- Produces: `export function notePreview(notes: string | null): { first: string; more: boolean } | null` in `note.ts`. `first` is the first non-empty line, trimmed. `more` is true when any non-empty text follows it. Returns `null` for `null` or blank notes.

- [ ] **Step 1: Write the failing tests:**
  - `note.test.ts`: `notePreview('Weekly shop')` → `{ first: 'Weekly shop', more: false }`; `'Line one\nLine two'` → `{ first: 'Line one', more: true }`; `'\nsecond'` → `{ first: 'second', more: false }`; `'  \n '` → `null`; `null` → `null`.
  - `RegisterView.test.ts`: `FEAT-REGISTER-AC41: the row shows the note below the description, not the memo`. Row with notes "Weekly shop" and Checking memo "card 4711": the description cell contains "Weekly shop" in the muted element and doesn't contain "card 4711".
  - `FEAT-REGISTER-AC41: a note of several lines shows its first line with "…", the full text in tooltip and accessible text`: notes "Line one\nLine two". The visible text is "Line one…". The `OTooltip` text and the cell's visually hidden text both contain "Line one" and "Line two".
  - `FEAT-REGISTER-AC41: a note starting with a blank line shows its first non-empty line` (Review Focus 2).
- [ ] **Step 2: Run** `pnpm -C ui exec vitest run src/features/register/note.test.ts src/features/register/RegisterView.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** `notePreview` and the cell. When `more` is true, the visible span reads `first + '…'` inside an `OTooltip` with the full notes, plus a visually hidden span with the full notes; the visible span is `aria-hidden`. Without `more`, a plain muted span with `first`.
- [ ] **Step 4: Run** the targeted UI checks for the three files and `pnpm -C ui check:styles`.
- [ ] **Step 5: Commit** `FEAT-REGISTER: show the transaction's note on the row (AC41)`.

### Task 5: Entry form carries notes; QuickFill copies notes and memos (FEAT-REGISTER AC38, AC42, AC43 edit; 5.6, 6.2)

**Files:**

- Modify: `crates/ocash-app/src/queries/entry.rs` (`EntryForm.notes: String`, `form_to_draft`, `transaction_to_form`)
- Modify: `crates/ocash-api/src/dto/entry.rs` (`EntryFormDto.notes: String`, both conversions)
- Generated: `ui/src/api/generated/types.ts`
- Modify: `ui/src/features/register/entry-form.ts` (`EntryFormState.notes`, `newForm`, `toDto`, `fromDto`, `applyQuickfill`, `Touched`), `ui/src/features/register/use-entry.ts` (expert draft takes `form.notes`)
- Test: `crates/ocash-app/tests/entry.rs`, `ui/src/features/register/entry-form.test.ts`

**Interfaces:**

- Produces: `EntryForm { …, memo: String /* this account's split */, notes: String, lines }`. In TS: `EntryFormState.notes: string` and `Touched = 'date' | 'number' | 'category' | 'amount' | 'notes' | 'split'`. `expertDraft(e, header: Pick<EntryFormState, 'date' | 'number' | 'description' | 'notes'>, needsAmount)` (the `notes` parameter goes away).

- [ ] **Step 1: Write the failing core tests** in `tests/entry.rs`:
  - `feat_register_ac42_notes_are_saved_on_the_transaction_and_memos_stay_empty`: `form(checking, -42.50, [line(groceries, -42.50)])` with `notes = "Weekly\nshop"`. Expect `stored.notes == Some("Weekly\nshop")` and every split memo `""`.
  - `notes_of_only_whitespace_are_stored_as_none` (Review Focus 1): `notes = " \n "` → `None`.
  - Change `edit_keeps_split_ids_states_actions_and_notes`: the form from `entry_form` carries `notes == "n"`, and saving it unchanged keeps `Some("n")`.
  - `feat_register_ac43_saving_a_simple_edit_keeps_both_memos`: memos "card 4711" (Checking) and "milk" (Groceries). `entry_form` → `save_entry` unchanged. Both memos are kept.
  - Rename `feat_register_ac6_quickfill_copies_category_amount_direction_and_memo` to `feat_register_ac38_quickfill_copies_note_and_memos`. The source transaction has notes "weekly" and Groceries memo "milk". The QuickFill form has `notes == "weekly"` and `lines[0].memo == "milk"`. Rename `feat_register_ac6_suggestions_…` to `feat_register_ac38_suggestions_…`.
- [ ] **Step 2: Run** `cargo test -p ocash-app --test entry`. Expected: FAIL.
- [ ] **Step 3: Implement** `EntryForm.notes` (decision 3) and the DTO field. Run `just gen` and `just gen-check`.
- [ ] **Step 4: Write the failing UI tests** in `entry-form.test.ts`. Rename the AC6 cases to AC38 and add:
  - `FEAT-REGISTER-AC38: applyQuickfill copies the note and the memos unless touched`: from a DTO with `notes: 'weekly'`, `memo: 'card'` and line memo `'milk'`. A fresh form gets all three. A form with `touched: ['notes']` keeps its own notes. A form with `touched: ['split']` keeps its own memo and lines.
  - `toDto sends notes as typed`: `notes: 'a\nb'` → DTO `notes: 'a\nb'`.
  - `expertDraft takes the notes from the header`.
- [ ] **Step 5: Implement** the TS changes (decision 4).
- [ ] **Step 6: Run** the targeted Rust and UI checks for the changed files, `pnpm -C ui typecheck`, and `cargo test -p ocash-api`.
- [ ] **Step 7: Commit** `FEAT-REGISTER: entry form carries notes, QuickFill copies notes and memos (AC38, AC42, AC43)`.

### Task 6: Note field in the entry row, own memo line in the split editor (FEAT-REGISTER AC40, AC42 UI, AC44; 5.2.7, 5.10, 7.2)

Depends on Tasks 2 and 5.

**Files:**

- Modify: `ui/src/features/register/EntryFields.vue` (the field under Description edits `form.notes` with `OTextInput multiline`; `data-field="notes"`; `showNote` uses `form.notes`; touch `'notes'`)
- Modify: `ui/src/features/register/SplitEditor.vue` (this account's line: memo field `data-part="own-memo"`, account name, no amount)
- Modify: `ui/src/features/register/EntryRow.vue` (`PART.description` stays `'memo'` for lines; the own line uses `'own-memo'`)
- Modify: `ui/src/i18n/locales/en.json`, `de.json` (`register.entry.field.notes` "Note"/"Notiz"; `register.entry.field.memo` "Memo"/"Memo"; `register.split.own_line` "{account}")
- Test: `ui/src/features/register/ExpandedRows.test.ts`, `EntryRow.test.ts`, `SplitEditor.test.ts`, `EntryFields.test.ts`

- [ ] **Step 1: Write the failing tests:**
  - `ExpandedRows.test.ts`: rename the AC35 test to `FEAT-REGISTER-AC40: note, Split and direction are on the second line; Discard and Save end the footer`, with the field found by `[data-field="notes"]` and labelled "Note".
  - `EntryRow.test.ts`: `FEAT-REGISTER-AC42: Add note, Shift+Enter, Enter saves the notes with a line break`. Type "REWE Markt", Groceries, 42.50, click "Add note", type "Weekly", `Shift+Enter`, "shop", `Enter`. The mock client's `save_entry` receives `notes: 'Weekly\nshop'`, `memo: ''` and line memo `''`.
  - `EntryRow.test.ts`: rename the AC6 cases to AC38, and expect the note field to show "weekly" after QuickFill.
  - `SplitEditor.test.ts`: `FEAT-REGISTER-AC44: below the total, a Checking line has a memo field in the Description column`. Open Split on an entry from Checking: the first line has the text "Checking" in the Category column and an input `[data-part="own-memo"]` labelled "Memo". Typing "card 4711" and saving sends `memo: 'card 4711'`.
  - `EntryFields.test.ts`: the note field is collapsed behind "Add note" when `notes` is empty and not expert, and open when `notes` isn't empty.
- [ ] **Step 2: Run** `pnpm -C ui exec vitest run` on the four test files. Expected: FAIL.
- [ ] **Step 3: Implement.** The own line sits between the total and the first category line, in the grid columns of 7.2 (Description, Category; no amount, no remove button).
- [ ] **Step 4: Run** the targeted UI checks, `pnpm -C ui check:i18n`, `pnpm -C ui check:styles` and `pnpm -C ui typecheck`.
- [ ] **Step 5: Commit** `FEAT-REGISTER: note field edits the notes, own memo line in the split editor (AC40, AC42, AC44)`.

### Task 7: The register filter matches notes (FEAT-REGISTER AC45, 9.1)

**Files:**

- Modify: `crates/ocash-app/src/ports.rs` (`SearchRow.notes: Option<String>`)
- Modify: `crates/ocash-storage-sqlite/src/sql/queries.rs` (`SEARCH_SPLITS` selects `t.notes`), `crates/ocash-storage-sqlite/src/checkpoint.rs` (`SearchSplit.notes`, `search_rows` fills `row.notes`)
- Modify: `crates/ocash-app/src/queries/register.rs` (`Matcher::text` checks notes; doc comment)
- Test: `crates/ocash-app/tests/register.rs`

- [ ] **Step 1: Write the failing test** `feat_register_ac45_text_filter_matches_notes`: two transactions, one with notes "Mum's birthday" and descriptions without "birthday". Filter text "birthday" (and "BIRTHDAY", accent-insensitive as the other fields are) gives exactly that row.
- [ ] **Step 2: Run** `cargo test -p ocash-app --test register ac45`. Expected: FAIL.
- [ ] **Step 3: Implement.** Append `t.notes` as the last selected column, so the existing column indexes stay.
- [ ] **Step 4: Run** `cargo fmt --all -- --check`, then `cargo clippy -p <crate> --all-targets -- -D warnings` and `cargo test -p <crate>` for `ocash-app` and `ocash-storage-sqlite`.
- [ ] **Step 5: Commit** `FEAT-REGISTER: the text filter matches notes (AC45)`.

### Task 8: Payment text into the notes (FEAT-IMPORT-BANK AC2, AC6, AC7, AC32, AC33; FEAT-IMPORT-CSV AC3)

**Files:**

- Modify: `crates/ocash-app/src/statement/raw.rs` (`RawLine.memo` → `payment_text`), `crates/ocash-import-bank/src/ofx.rs`, `camt.rs` (fill `payment_text`)
- Modify: `crates/ocash-app/src/statement/candidate.rs` (`ImportCandidate.memo` → `payment_text`; notes per decisions 5 and 6; drop `MAX_MEMO` shortening and label 2)
- Modify: `crates/ocash-app/src/commands/bank_import.rs` (drop `NewLine.memo` and `BankFields.memo`; new transactions get empty memos; "Use the bank's" doesn't touch memos)
- Modify: `crates/ocash-app/src/statement/review.rs`, `matching.rs` (renames; the search key uses description + payment text)
- Modify: `crates/ocash-app/src/statement/csv/apply.rs`, `reference.rs`, the `CsvRole` enum (`Memo` → `PaymentText`), `crates/ocash-storage-sqlite/src/csv_layout_json.rs` (tag stays `"memo"`, decision 7)
- Modify: `crates/ocash-api/src/dto/statement.rs` (`payment_text`); generated types
- Modify: `ui/src/features/import-bank/review.ts`, `queries.ts`, `testing.ts`, `LineDetailsDialog.vue`, `ReviewFilterBar.vue`, `csv/CsvResultTable.vue`, `csv/layout.ts`, `csv/StepColumns.perf.ts` (field and role renames)
- Modify: `crates/ocash-devtools/src/*` only where it stops compiling
- Test: `crates/ocash-app/src/statement/candidate.rs` (unit), `crates/ocash-app/tests/bank_import.rs`, `crates/ocash-app/tests/csv_import.rs`, `crates/ocash-app/src/statement/csv/apply.rs` (unit), `crates/ocash-import-bank/tests/*`, the UI tests of the renamed files

**Interfaces:**

- Produces: `ImportCandidate { …, payment_text: String, notes: Option<String> }`; `CsvRole::PaymentText`; DTO field `payment_text` (TS `payment_text: string`).

- [ ] **Step 1: Write the failing tests:**
  - `candidate.rs`: rename `feat_import_bank_ac6_description_and_memo` to `feat_import_bank_ac6_description_and_payment_text`. It asserts `payment_text == "REWE SAGT DANKE 4711"` and `notes == Some("REWE SAGT DANKE 4711")`.
  - `candidate.rs`: `feat_import_bank_ac7_batch_notes_follow_the_payment_text`: a batch with `payment_text` "Collective debit" and three payments. The notes' first line is "Collective debit", followed by the three "{counterparty}: {text}" lines.
  - `candidate.rs`: replace `long_number_and_memo_are_shortened_too` with `a_long_payment_text_is_kept_whole_in_the_notes` (a 600-character text: notes' first line has 600 characters, and no "Memo in the statement" line).
  - `tests/bank_import.rs`: `feat_import_bank_ac33_new_line_notes_are_the_payment_text`: after import, notes are "REWE SAGT DANKE 4711" and both memos are empty.
  - `tests/bank_import.rs`: rename `feat_import_bank_ac19_use_the_banks` to `feat_import_bank_ac32_use_the_banks_sets_notes_and_keeps_memos`, with AC32's values: Checking memo "card" stays, notes become "REWE SAGT DANKE 4711", the date and description change, and Groceries 30.00 and Household 12.50 stay.
  - `tests/bank_import.rs`: `use_the_banks_without_notes_keeps_the_existing_notes` (Review Focus 5).
  - `csv/apply.rs` unit and `tests/csv_import.rs`: the AC3 test uses `CsvRole::PaymentText` and asserts `payment_text`. Add `a_layout_saved_with_the_memo_tag_still_reads_as_payment_text` in `csv_layout_json.rs` tests.
  - Keep the existing derived-reference tests unchanged; they must still pass with the same hashes.
- [ ] **Step 2: Run** `cargo test -p ocash-app -p ocash-import-bank -p ocash-storage-sqlite`. Expected: FAIL.
- [ ] **Step 3: Implement** the renames and decisions 5–7. Run `just gen` and `just gen-check`, then fix the UI renames so `pnpm -C ui typecheck` passes.
- [ ] **Step 4: Run** the targeted Rust checks for `ocash-app`, `ocash-import-bank`, `ocash-storage-sqlite` and `ocash-api`, `cargo build -p ocash-devtools`, and the UI checks plus `vitest related --run` for each changed UI file.
- [ ] **Step 5: Commit** `FEAT-IMPORT-BANK: payment text goes into the notes (AC2, AC6, AC7, AC32, AC33); FEAT-IMPORT-CSV: Payment text role (AC3)`.

### Task 9: Labels across the app (glossary, FEAT-HISTORY section 5)

**Files:**

- Modify: `ui/src/i18n/locales/en.json`, `de.json`
- Test: `ui/src/features/history/diff.test.ts` (or the existing diff test file), `pnpm -C ui check:i18n`

Catalog values to set (en / de):

| Key                                                    | en                                                                                                                              | de                                                                                                                                                |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| `history.field.notes`                                  | Note                                                                                                                            | Notiz                                                                                                                                             |
| `history.field.memo`                                   | Memo                                                                                                                            | Memo                                                                                                                                              |
| `import.texts.label_memo`                              | Memo ({account})                                                                                                                | Memo ({account})                                                                                                                                  |
| `import.adjustment_kind.memo_shortened`                | Memos shortened                                                                                                                 | Memos gekürzt                                                                                                                                     |
| `import.field.memo`                                    | Memo                                                                                                                            | Memo                                                                                                                                              |
| `import_bank.csv.roles.memo` → `…roles.payment_text`   | Payment text                                                                                                                    | Verwendungszweck                                                                                                                                  |
| `import_bank.csv.result_memo` → `…result_payment_text` | Payment text                                                                                                                    | Verwendungszweck                                                                                                                                  |
| `import_bank.details.memo` → `…details.payment_text`   | Payment text                                                                                                                    | Verwendungszweck                                                                                                                                  |
| `import_bank.filter.search`                            | Search description and payment text                                                                                             | Beschreibung und Verwendungszweck durchsuchen                                                                                                     |
| `import_bank.texts.label_memo`                         | removed (decision 5)                                                                                                            | removed                                                                                                                                           |
| `settings.quick_fill.description`                      | Choosing a suggested description fills in the category, amount, note and memos from the last transaction with that description. | Wählst du eine vorgeschlagene Beschreibung, werden Kategorie, Betrag, Notiz und Memos aus der letzten Buchung mit dieser Beschreibung übernommen. |

- [ ] **Step 1: Write the failing test** `FEAT-HISTORY: a changed transaction lists "Note", and a line its "Memo"`: in the history diff test, a changed `notes` field row is labelled "Note", and a line's memo row is labelled "Memo".
- [ ] **Step 2: Run** it. Expected: FAIL.
- [ ] **Step 3: Implement** the catalog changes. Renamed keys follow the Task 8 field renames, so update their uses.
- [ ] **Step 4: Run** `pnpm -C ui check:i18n`, `vitest related --run` on the touched components, and `pnpm -C ui typecheck`.
- [ ] **Step 5: Commit** `DOM-GLOSSARY: Note and Memo labels; FEAT-HISTORY: Note and memo`.

### Task 10: Close the branch

- [ ] **Step 1:** Grep for leftovers: `rg -n "FEAT-REGISTER-AC(6|31|35)\b|feat_register_ac(6|31|35)_|FEAT-IMPORT-BANK-AC19\b|feat_import_bank_ac19_"` returns nothing outside the specs.
- [ ] **Step 2:** Run the full gates once: `just check` and `just perf` (no e2e, per the e2e pause). Fix failures, rerun the targeted checks, then rerun the gate once.
- [ ] **Step 3:** Set `status: implemented` in FEAT-REGISTER, FEAT-IMPORT-BANK, FEAT-IMPORT-CSV, FEAT-HISTORY and UX-DESIGN-SYSTEM, and in `specs/index.md`. Run Prettier on them.
- [ ] **Step 4: Commit** `FEAT-REGISTER, FEAT-IMPORT-BANK, FEAT-IMPORT-CSV, FEAT-HISTORY, UX-DESIGN-SYSTEM: implemented`. The description lists every criterion with its test name.
