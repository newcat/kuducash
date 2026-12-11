# Search and Category Suggestions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Two features on one text index:

- **Search** (`/search`, `/`, the palette's Transactions group): find transactions across the book by words, phrases and amounts, with Close matches for typos, filters, sorting, a total over all results, and a jump into the register. The register's filter adopts the same word rule.
- **Category suggestions** in the statement review: every New line gets a category learned from the most similar past transactions, with a confidence that makes the line ready (Suggested), asks for a check (Check), or leaves it empty.

**Architecture:**

- **Domain** (`ocash-domain`), all pure and deterministic:
  - `search/` – search terms, field matching, highlighting, the optimal string alignment distance and the Close-match rule (FEAT-SEARCH 3.1, 3.8).
  - `search/trigram.rs` – index words, padded trigrams, the suggestion text and its Jaccard similarity (FEAT-IMPORT-RULES 2).
  - `fraction.rs` – an exact non-negative fraction, so that similarities, weights and confidences are compared with the thresholds without rounding (FEAT-IMPORT-RULES 3.6).
  - `suggestion.rs` – neighbours, vote, confidence and level (FEAT-IMPORT-RULES 3, 5).
  - `price/flows.rs` – the flow conversion of FEAT-REPORTS-BASIC 3.4, which search's total uses now and reports will reuse.
- **Storage** (`ocash-storage-sqlite`): **the shared text index** (DOM-DATA-MODEL 3 rule 5): a vocabulary of normalised words, the padded trigrams of each word, and postings from words to transactions. It is written in the same SQL transaction as every insert, replace and delete of a transaction, and rebuilt by the integrity check. Read methods give search and suggestions their candidates; matching and similarity are always re-checked exactly in Rust, so the index only narrows and never decides.
- **Core** (`ocash-app`): `queries/search.rs` (page and total), the register filter moved to search terms, and `statement/suggest.rs`, which runs inside the review's Checking phase.
- **API:** `search_page [list]`, `search_total`, `statement_accept_suggestions`, a `terms` field in the register filter, and suggestion fields in the review DTOs. Both transports through the existing dispatch; `just gen`.
- **UI:** `searchTerms()` (the one tokenizer, with the locale's number parser), opt-in sortable `OTable` headers, a `features/search/` folder, the palette's Transactions group, and the review's markers, filter, summary and **Accept suggestion**.

**Tech Stack:** the existing crates and UI. **One new dependency:** `icu_collator = "2"` in `ocash-app`, for sorting descriptions by the UI language's collation (FEAT-SEARCH 4.6, AC10). It belongs to the ICU4X family the workspace already uses (`icu_normalizer`, `icu_casemap`), with compiled data, and needs no ADR. The change description must say so.

**Spec:**

- `specs/features/FEAT-SEARCH.md`, all sections, AC1–AC25.
- `specs/features/FEAT-IMPORT-RULES.md`, all sections, AC1–AC17.
- Read together with:
  - `specs/domain/DOM-DATA-MODEL.md` 3 (derived data, rule 5 text index);
  - `specs/domain/DOM-PRICE.md` rules 6, 12, 13; `specs/features/FEAT-REPORTS-BASIC.md` 3.3, 3.4 (flows);
  - `specs/domain/DOM-TRANSACTION.md` rules 13 (void) and 19 (canonical order);
  - `specs/features/FEAT-REGISTER.md` 2.4, 2.5, 3, 4, 9.1, resolved question 10;
  - `specs/features/FEAT-IMPORT-BANK.md` 1.1, 2.2, 4.3, 4.4, 5.2–5.6, 7.1, 7.4, 11;
  - `specs/ux/UX-APP-SHELL.md` 4.1, 4.2, 6, 7.2, 11.2; `specs/ux/UX-PRINCIPLES.md` P3, P6, P8, P10, AC1–AC5;
  - `specs/nfr/NFR-I18N.md` 3.2, 4.3–4.5, 8.2, 8.3; `specs/nfr/NFR-PERFORMANCE.md` 2, 3.1, 3.4; `specs/nfr/NFR-SECURITY.md` 9.
- Earlier plans for patterns this plan copies: M7a (register paging, `Matcher`), M9 (statement review), M7c (`history/session.ts` for Back restoring the selection), M11 (feature folder: `present.ts`, `queries.ts`, `commands.ts`, `testing.ts`).

### Acceptance criteria in this plan

| Spec              | Criteria                                                                      |
| ----------------- | ----------------------------------------------------------------------------- |
| FEAT-SEARCH       | AC1–AC25                                                                      |
| FEAT-IMPORT-RULES | AC1–AC17                                                                      |
| FEAT-REGISTER     | AC19 of FEAT-SEARCH covers the amended 9.1; existing register tests must pass |

### Decisions this plan makes (raise any you disagree with at review)

1. **"Note" in FEAT-SEARCH means notes and memos** (needs acceptance, Task 1). FEAT-SEARCH 3.1 still says "the note of any split", from before the Notes/Memo rename. FEAT-REGISTER 9.1 (amended) matches notes **and** memos "using the text rules of FEAT-SEARCH 3.1", and resolved question 23 says search "already" matches notes. The plan matches description, number, **notes and every memo**, and indexes all four. DOM-DATA-MODEL 3 rule 5 then reads "description, number, notes and memos".
2. **The UI tokenizes; the core matches.** `searchTerms(text, formats)` in the UI splits the text into terms (words and phrases, 3.1) and parses each word with the existing locale number parser (`parseNumber`, NFR-I18N 4.3–4.5). The core gets `Vec<SearchTerm>` and never parses locale numbers. Search, the palette and the register all call the same function, so they can't disagree. A word's leading `-` or `−` is dropped before the amount parse (amounts are compared as absolute values).
3. **Term shapes** (`ocash_domain::search::SearchTerm`):
   - `Word { text, amount: Option<Decimal> }`: matches as text **or**, with an amount, as an amount;
   - `Phrase { text }`: text only, never close, never an amount.
4. **Exact text matching** of a term: `fold(field).contains(fold(term))` on description, number, notes, each memo and the names of the accounts considered (search: every account the transaction touches; register: the accounts outside the scope, as today). `fold` is `search_key` applied char by char, which is what lets the core map a match back onto the original text for highlighting (decision 13).
5. **Close match** of a word (3.8): only for a `Word` without an amount, without a digit and of 4 or more chars (after folding). Limit 1 for 4–7 chars, 2 for 8 or more. Field words are the field split at every char that isn't `char::is_alphanumeric()`. Distance is OSA (decision 3 of 3.8).
6. **The text index** (DOM-DATA-MODEL 3 rule 5). Three derived tables, schema v1 edited in place (pre-MVP, no migration):

   ```sql
   -- Derived data (DOM-DATA-MODEL 3 rule 5): the text index of FEAT-SEARCH 8.3 and
   -- FEAT-IMPORT-RULES 6.2. Words are folded and split at non-alphanumeric chars.
   CREATE TABLE text_word (
       id INTEGER PRIMARY KEY,
       word TEXT NOT NULL UNIQUE
   ) STRICT;
   CREATE INDEX text_word_length ON text_word (length(word));
   -- The padded trigrams (FEAT-IMPORT-RULES 2.3) of each word and of each letter run in it.
   CREATE TABLE text_trigram (
       trigram TEXT NOT NULL,
       word_id INTEGER NOT NULL REFERENCES text_word (id) ON DELETE CASCADE,
       PRIMARY KEY (trigram, word_id)
   ) STRICT, WITHOUT ROWID;
   CREATE TABLE text_posting (
       word_id INTEGER NOT NULL REFERENCES text_word (id),
       txn_id TEXT NOT NULL REFERENCES txn (id) ON DELETE CASCADE,
       PRIMARY KEY (word_id, txn_id)
   ) STRICT, WITHOUT ROWID;
   CREATE INDEX text_posting_txn ON text_posting (txn_id);
   ```

   - Indexed text per transaction: description, number, notes, every memo. Words: `search_key` of the field, split at non-alphanumeric chars, non-empty.
   - Trigrams of a word: those of the word itself **and** of each maximal letter run inside it, when the run differs from the word ("rewe4711" also gets the trigrams of "rewe"). This makes every trigram of a suggestion text (letters only, FEAT-IMPORT-RULES 2.2) present in the index for its transaction.
   - Insert: add words (`INSERT OR IGNORE`), their trigrams and postings. Replace: delete the transaction's postings, then insert. Delete: delete postings. After a replace or delete, delete words of the old postings that no posting uses any more (and their trigrams, by cascade).
   - `repair_derived` rebuilds the index and compares it with what was stored, like the checkpoints.

7. **How search uses the index** (only to narrow; Rust re-checks every row):
   - For each term, the **folded term** is split into alphanumeric parts. A part of 3 or more chars: words containing all its (unpadded) trigrams and `instr(word, part) > 0`. A shorter part: `instr(word, part) > 0` over the vocabulary. The term's text candidates are the intersection over its parts of the transactions posting such words. A term without parts gives no restriction.
   - A term also matches through account names and (for a word with an amount) amounts, which the index doesn't hold. Such a term's candidate set is its text candidates **plus** every transaction touching an account whose folded name contains the term. A word with an amount gives **no** restriction (amounts are checked in the scan).
   - Close words add the postings of vocabulary words within the limit: words whose `length` lies within `n ± limit`, checked with OSA in Rust.
   - The query's candidates are the intersection over the terms that restrict. No restricting term: no candidate list; the scan reads every transaction of the period and scope.
   - Candidate ids go to SQL through `json_each`, as the register queries already do.
8. **Suggestion neighbours through the index** (FEAT-IMPORT-RULES 6.2). For a line's trigram set `A` (|A| = a), any past text with similarity ≥ 3/10 shares at least `α = ⌈3a/10⌉` trigrams with it (because `s ≥ 0.3·(a + |B| − s) ≥ 0.3·a`). So the probe is the `a − α + 1` trigrams of `A` that the fewest vocabulary words have (`COUNT(*)` per trigram in `text_trigram`, ties by trigram text), and the candidates are the transactions posting any word with any probe trigram. Every candidate is then loaded and its exact similarity computed in Rust. This is complete: no transaction with similarity ≥ 0.3 can be missed.
9. **Exact arithmetic for confidence.** `Fraction { num: u128, den: u128 }`, reduced by gcd after each operation, with checked arithmetic. Similarity is `shared / union`. A suggestion whose arithmetic overflows is dropped (no suggestion), which can't happen with texts below a few hundred trigrams; a unit test pins the overflow path.
10. **Which past transactions take part** (1.1, 1.2): not voided, exactly two splits, and a category for the target account by 1.2. Upcoming ones count. The "past" text is description + `" "` + the notes up to the first `\n` (the whole notes when there is none).
11. **Suggestion state in the review.** `LineState` gains `suggestion: Option<CategorySuggestion>`. A line's **effective category** is the user's `category`, else the suggestion's category. `ready` for New: a user category, or a suggestion with level `Confident`. Choosing, Set category…, clearing (`set_category(ids, None)`) and Accept set `category` and remove `suggestion`. `carry` keeps the user's categories and never carries suggestions.
12. **When suggestions are computed** (4.8): `StatementReview::suggest(session, job)` runs once after `new` (and after `carry`) in both the bank-file and the CSV path, within the `Checking` phase: `job.set_total(new_lines)`, `job.check()` and `job.advance(1)` per New line. It runs again only from the public `StatementSources::rematch` (FEAT-IMPORT-BANK 7.4) and the `StatementChanged` branch of `commit`, for New lines without a user category. `record_import` (after **Import ready lines**) doesn't call it, so the lines left keep their suggestions (AC12). Identical folded line texts are computed once per call (memo by text).
13. **Highlighting** (4.5). The core returns description and note as `Vec<TextSegment { text: String, marked: bool }>`, cut on the original text (char-by-char folding keeps the map). Exact matches mark the matched substring of every term; close matches mark the whole field word. The UI renders marked segments in `<mark>` with semibold and no colour.
14. **The matched note** (4.2): the first of the transaction's notes (the line that holds the first match) and then its memos in split order that contains a match of any term; `None` when the description, number or account name explains every term.
15. **Columns:** From = accounts of splits with a negative value, To = with a positive value (original values for a voided transaction), in split order, de-duplicated. Expert: Credit = From, Debit = To. Zero-value splits are on neither side.
16. **Open in register** (4.7): with an account filter, the filtered account if it has a split in the transaction, else the account of the first split (split order) within the scope. Without: the first split whose account class is Asset or Liability, else the first split's account. The core returns it as `open_account` on each row.
17. **Sort** (4.6). `SearchSort { key: Date | Description | Amount, descending: bool }`, default `Date` descending. Amount without an account filter: the transaction's amount (4.3) as a number, currency ignored; with one: the account's first signed amount. Description: `icu_collator` for the request's `language` (`"en"` or `"de"`), strength tertiary. Every tie: canonical order (post date, `entered_at`, id) in the same direction as the key.
18. **The total** (5):
    - Asset or Liability filter: the scope's split amounts (voided as zero) grouped by commodity, `value_total` into the chosen account's commodity as of `today` (sent by the UI, as `register_summary` does), in the register's plain or expert sign.
    - Category filter: `PriceTable::flow_total` into the category's commodity, at each post date, in register sign.
    - No account filter: `flow_total` into the default currency, of Expense splits' amounts (Spent) and of Income splits' amounts negated (Received).
    - `flow_total` items are `FlowItem { date, amount: Money, value: Money }`: in the target commodity → amount; transaction currency is the target → value; otherwise grouped by (commodity, date) and converted with `price_at` at that date. Returns `AggregateValuation` (incomplete and stale parts as DOM-PRICE rule 13).
19. **Amount range** compares the transaction's amount (4.3) by absolute value, inclusive. From > to is refused by the core with `AppError::InvalidRequest { code: "search.amount_range" }`; the UI never sends it (it shows the inline error and keeps the previous results).
20. **Status** with a category scope is refused (`search.status_category`); the UI doesn't offer it.
21. **Route** `/search?period=…&from=…&to=…&account=…&sub=0|1&status=…&sort=date|description|amount&dir=asc|desc&close=1`. Text and amount range live in a Pinia store `useSearchSession` (memory only), with the selected transaction per route URL for Back (as `history/session.ts`).
22. **Sortable `OTable` headers.** `OTable` gains an opt-in column property `sortable` and props `sort: { column, descending } | null` and event `sort`. A sortable header is a button in the `columnheader`, with `aria-sort`, activated by click or `Enter`. This follows FEAT-SEARCH 4.6, which is the first spec to sort a table; Task 1 proposes the line in UX-DESIGN-SYSTEM's `OTable` entry.
23. **The palette group** calls `search_page` with the query's terms, `close_matches: false`, no other criteria, `Date` descending, `limit: 5`. It uses its own debounce (the palette's) and drops a response whose query isn't the current one.
24. **Review DTOs.** `LineRowDto.category` stays the effective category; `LineRowDto.suggested: 'confident' | 'check' | null` says it's still a suggestion. `FilterCountsDto.suggested`; `LineFilterDto::Suggested`; `ReviewSummaryDto.suggested` and `to_check`. `needs_category` counts New lines without an effective category or with a `check` suggestion. The confidence never leaves the core.

## Global Constraints

- **The UI does no accounting** (AGENTS.md §5.4): matching, sorting, amounts, totals, conversions, similarity, voting and thresholds are in the core. The UI only tokenizes text and parses typed numbers to `DecimalText`.
- **Money:** `DecimalText` strings in the UI, never `number`. No float anywhere in matching, similarity or confidence (`Fraction`, decision 9).
- **Constants** of FEAT-IMPORT-RULES 5, exactly: minimum similarity `3/10`, neighbours `10`, "don't know" weight `1`, confident `≥ 85/100`, check `≥ 40/100`. One `const` each in `ocash-domain/src/suggestion.rs`.
- **Close-match limits** of FEAT-SEARCH 3.8: words under 4 chars exact; 4–7 → 1; 8 or more → 2.
- **Paging:** at most 500 rows per response (`MAX_PAGE`). The palette asks for 5.
- **Privacy** (NFR-SECURITY 9, FEAT-IMPORT-RULES 6.5): search terms, descriptions, notes, memos, payment texts, category names and amounts never appear in logs or `Debug` output. Every new struct holding them has a redacting `Debug`, like `RegisterFilter`. Nothing is sent over the network beyond the existing transports.
- **Routes** never hold text or amounts (UX-APP-SHELL 4.1). The search text and amount range are never written to browser storage.
- **Derived data:** the index is never written to the history and never decides a domain outcome on its own (Rust re-checks).
- **Copy:** every string is a catalog key in `en.json` and `de.json`, with translator notes for placeholders in `notes.json`. English source texts are the specs' copy lists verbatim (FEAT-SEARCH UX notes, FEAT-IMPORT-RULES UX notes) plus the command labels. German: "Suche", "Ähnliche Treffer" (Close matches), "Vorgeschlagen" (Suggested), "Prüfen" (Check), "Vorschlag übernehmen" (Accept suggestion), "Von" / "An" (From / To). Run `pnpm -C ui check:i18n`.
- **Plain mode:** no forbidden term (UX-PRINCIPLES-AC5) in the search view or the review markers.
- **Tests:** test-first at the unit, component or integration layer, named after the criterion (`FEAT-SEARCH-AC7: …`, `feat_import_rules_ac4_…`). While working, only the targeted checks of AGENTS.md §4.3; `just check` and `just perf` once, in Task 17.
- **No end-to-end work.** The Playwright suite is paused. Don't create, change or run e2e tests and don't add `/search` to `tour`. If a change stops `e2e/` or `crates/ocash-devtools/src/e2e_book.rs` from compiling, fix only the types (deleting a broken e2e test is acceptable) and list it in the change description.
- **Pre-MVP schema:** edit `schema_v1.sql` in place, no migration, no `format_version` bump.
- **Commits:** start with `FEAT-SEARCH:`, `FEAT-IMPORT-RULES:` or both, and end with the session's attribution lines.

## Review Focus

1. **Text that is only quotes or spaces** (`""`, `"  "`, `„“`). Expect it to count as no text: every transaction (with the other criteria), no error and no "No transactions match". Pinned in Task 11 (`only_empty_quotes_give_no_terms`) and Task 8 (`empty_phrase_terms_list_everything`).
2. **Characters that mean something to SQL or patterns** (`%`, `_`, `'`, `\`, `*`). Expect them matched literally: "50%" finds "Rabatt 50%" and nothing else. The index uses `instr` and bound parameters, never `LIKE` or `GLOB`. Pinned in Task 7 (`index_lookup_treats_pattern_characters_literally`).
3. **Folding that changes length** ("Straße" / "STRASSE", "ﬁ" ligatures). Expect "strasse" to find "Straße" through the index as well as in the Rust check, because both fold the same way. Pinned in Task 6 (`folded_words_are_indexed`) and Task 8 (`strasse_finds_strasse_with_eszett`).
4. **Many identical statement lines** (60 × "REWE MARKT"). Expect every one to get the same suggestion, computed once, within the Checking phase's progress. Pinned in Task 10 (`identical_lines_share_one_suggestion`).
5. **A one-letter search on the reference book** ("e"), where the index can't narrow. Expect the first page within the 1 s budget, like every other criterion (FEAT-SEARCH 6.5 "whatever the criteria"). Pinned in Task 12 (`feat_search_ac15_one_letter_search`).

---

### Task 1: Spec edits that need your acceptance

**Files:**

- Modify: `specs/features/FEAT-SEARCH.md` (Open questions)
- Modify: `specs/domain/DOM-DATA-MODEL.md` (3, rule 5) — only after acceptance
- Modify: `specs/ux/UX-DESIGN-SYSTEM.md` (`OTable` row) — only after acceptance

- [ ] **Step 1: Add two open questions to FEAT-SEARCH with proposals**
  - Q9 "**Notes and memos.**" 3.1 says "the note of any split", written before the Notes/Memo rename. (Proposal: 3.1 reads "its description, number, notes, or the memo of any split"; 3.8 and 4.2 likewise say "notes or memo"; DOM-DATA-MODEL 3 rule 5 indexes "description, number, notes and memos".)
  - Q10 "**Sortable table headers.**" 4.6 is the first sortable table. (Proposal: UX-DESIGN-SYSTEM's `OTable` entry gains "Opt-in sortable columns (FEAT-SEARCH 4.6): the header is a button with `aria-sort`, activated by click or `Enter`; repeating reverses.")
- [ ] **Step 2: Format and check:** `pnpm -C ui exec prettier --write ../specs/features/FEAT-SEARCH.md`, then `--check`.
- [ ] **Step 3: Commit** `FEAT-SEARCH: open questions on notes and memos, sortable headers`.
- [ ] **Step 4: Stop and ask the human to accept.** After acceptance: move both to Resolved questions with "_Proposal accepted_", apply the three text changes, Prettier, commit `FEAT-SEARCH, DOM-DATA-MODEL, UX-DESIGN-SYSTEM: notes and memos, sortable headers (accepted)`. Tasks 6, 8 and 13 depend on this.

### Task 2: Search terms and matching in the domain

**Files:**

- Create: `crates/ocash-domain/src/search/mod.rs`, `crates/ocash-domain/src/search/terms.rs`, `crates/ocash-domain/src/search/distance.rs`
- Modify: `crates/ocash-domain/src/lib.rs`, `crates/ocash-domain/src/text.rs` (add `fold_with_map`)
- Test: `crates/ocash-domain/tests/search.rs`

**Interfaces:**

- Produces:
  - `enum SearchTerm { Word { text: String, amount: Option<Decimal> }, Phrase { text: String } }` with constructors `SearchTerm::word(&str)`, `SearchTerm::amount_word(&str, Decimal)`, `SearchTerm::phrase(&str)`; redacting `Debug`.
  - `fn osa_distance(a: &str, b: &str, limit: usize) -> Option<usize>` (chars; `None` above `limit`).
  - `fn close_limit(term: &SearchTerm) -> Option<usize>` (decision 5).
  - `fn field_words(folded: &str) -> impl Iterator<Item = &str>` (split at non-alphanumeric).
  - `struct SearchFields<'a> { description: &'a str, number: Option<&'a str>, notes: Option<&'a str>, memos: Vec<&'a str>, account_keys: Vec<&'a str>, amounts: Vec<Decimal> }` — `account_keys` already folded; `amounts` already absolute.
  - `struct TextQuery` with `TextQuery::new(terms: Vec<SearchTerm>, close: bool) -> TextQuery`, `is_empty(&self) -> bool`, `matches(&self, f: &SearchFields) -> bool`, `highlight(&self, field: &str) -> Vec<TextSegment>`, `terms(&self) -> &[SearchTerm]`.
  - `struct TextSegment { text: String, marked: bool }`.
  - `fn fold_with_map(s: &str) -> (String, Vec<usize>)` in `text.rs`: the folded text and, per folded byte, the original char index it came from.

- [ ] **Step 1: Write the failing tests**

```rust
fn fields<'a>(description: &'a str) -> SearchFields<'a> {
    SearchFields { description, number: None, notes: None, memos: vec![], account_keys: vec![], amounts: vec![] }
}

#[test]
fn feat_search_ac21_words_phrases_and_open_quotes() {
    let berlin = SearchFields { amounts: vec![dec!(12.00)], ..fields("REWE 42 Berlin") };
    let markt = SearchFields { amounts: vec![dec!(42.00)], ..fields("REWE Markt") };
    let words = TextQuery::new(vec![SearchTerm::word("rewe"), SearchTerm::amount_word("42", dec!(42))], false);
    assert!(words.matches(&berlin) && words.matches(&markt));
    let phrase = TextQuery::new(vec![SearchTerm::phrase("rewe 42")], false);
    assert!(phrase.matches(&berlin) && !phrase.matches(&markt));
    let both = TextQuery::new(vec![SearchTerm::phrase("rewe markt"), SearchTerm::amount_word("42", dec!(42))], false);
    assert!(!both.matches(&berlin) && both.matches(&markt));
}

#[test]
fn feat_search_ac1_case_and_accents_fold_and_part_of_word_matches() {
    let q = |w| TextQuery::new(vec![SearchTerm::word(w)], false);
    assert!(q("möbel").matches(&fields("IKEA Möbel")));
    assert!(q("mobel").matches(&fields("IKEA Möbel")));
    assert!(q("arkt").matches(&fields("REWE Markt")));
}

#[test]
fn feat_search_ac2_amount_words_match_exactly() {
    let ikea = SearchFields { amounts: vec![dec!(210.00)], ..fields("IKEA Möbel") };
    assert!(TextQuery::new(vec![SearchTerm::amount_word("210", dec!(210))], false).matches(&ikea));
    assert!(!TextQuery::new(vec![SearchTerm::amount_word("21", dec!(21))], false).matches(&ikea));
    let half = SearchFields { amounts: vec![dec!(42.50)], ..fields("x") };
    assert!(TextQuery::new(vec![SearchTerm::amount_word("42.5", dec!(42.5))], false).matches(&half));
    assert!(!TextQuery::new(vec![SearchTerm::amount_word("42", dec!(42))], false).matches(&half));
}

#[test]
fn feat_search_ac23_close_limits() {
    let close = |w| TextQuery::new(vec![SearchTerm::word(w)], true);
    assert!(close("stadwerk").matches(&fields("Stadtwerke Strom")));
    assert!(close("rewa").matches(&fields("REWE Markt")));
    assert!(close("reew").matches(&fields("REWE Markt")));
    assert!(!close("riwa").matches(&fields("REWE Markt")));
    assert!(!close("rwe").matches(&fields("REWE Markt")));
}

#[test]
fn feat_search_ac24_phrases_amounts_and_digits_never_match_closely() {
    let markt = SearchFields { amounts: vec![dec!(42.50)], ..fields("REWE Markt") };
    assert!(!TextQuery::new(vec![SearchTerm::phrase("reew markt")], true).matches(&markt));
    assert!(!TextQuery::new(vec![SearchTerm::amount_word("42.51", dec!(42.51))], true).matches(&markt));
    assert!(!TextQuery::new(vec![SearchTerm::word("21o")], true).matches(&SearchFields { amounts: vec![dec!(210.00)], ..fields("IKEA Möbel") }));
}

#[test]
fn feat_search_ac22_close_match_marks_the_whole_word() {
    let q = TextQuery::new(vec![SearchTerm::word("reew")], true);
    assert_eq!(q.highlight("REWE Markt"), vec![seg("REWE", true), seg(" Markt", false)]);
    let exact = TextQuery::new(vec![SearchTerm::word("arkt")], false);
    assert_eq!(exact.highlight("REWE Markt"), vec![seg("REWE M", false), seg("arkt", true)]);
}

#[test]
fn osa_counts_a_swap_as_one() {
    assert_eq!(osa_distance("reew", "rewe", 2), Some(1));
    assert_eq!(osa_distance("riwa", "rewe", 1), None);
}

#[test]
fn notes_memos_numbers_and_account_names_match() { /* one assert per field, word "birthday" in notes, "geschenk" in a memo, "inv-7" in number, "groceries" in account_keys */ }

#[test]
fn an_empty_query_matches_everything() { assert!(TextQuery::new(vec![], true).matches(&fields("x"))); }
```

- [ ] **Step 2: Run** `cargo test -p ocash-domain --test search` — expect compile failure (module missing).
- [ ] **Step 3: Implement** the module per decisions 3–5 and 13. A term's folded text is `fold(term.text)`; exact match is `fold(field).contains(term)` for each field; account keys compare with `contains`; amounts with `==` on `Decimal` (so 42.5 == 42.50). `highlight` merges overlapping marked ranges.
- [ ] **Step 4: Run** the tests — PASS. Then `cargo clippy -p ocash-domain --all-targets -- -D warnings`, `cargo fmt --all -- --check`.
- [ ] **Step 5: Commit** `FEAT-SEARCH: search terms, matching and close matches in the domain (AC21–AC24)`.

### Task 3: Trigrams, similarity and exact fractions

**Files:**

- Create: `crates/ocash-domain/src/search/trigram.rs`, `crates/ocash-domain/src/fraction.rs`
- Test: `crates/ocash-domain/tests/trigram.rs`

**Interfaces:**

- Produces:
  - `struct Fraction` (`num`, `den` as `u128`, reduced, `den > 0`), `Fraction::new(num, den) -> Option<Fraction>`, `ZERO`, `ONE`, `checked_add`, `checked_div`, `Ord` (exact cross-multiplication). `Debug` shows `num/den`.
  - `fn index_words(text: &str) -> Vec<String>` (folded, split at non-alphanumeric, non-empty).
  - `fn word_trigrams(word: &str) -> BTreeSet<String>` (padded per FEAT-IMPORT-RULES 2.3, plus the letter runs' trigrams, decision 6) — used by storage.
  - `struct SuggestionText { trigrams: BTreeSet<String> }`, `SuggestionText::new(parts: &[&str]) -> SuggestionText` (2.2 normalisation, then the padded trigrams of each word; **no** letter-run extension: the words are letters only), `is_empty()`.
  - `fn similarity(a: &SuggestionText, b: &SuggestionText) -> Fraction` (Jaccard; 0 when either is empty).

- [ ] **Step 1: Write the failing tests**

```rust
fn sim(a: &str, b: &str) -> Fraction {
    similarity(&SuggestionText::new(&[a]), &SuggestionText::new(&[b]))
}

#[test]
fn feat_import_rules_section_2_table() {
    assert_eq!(sim("REWE Markt 4711 Berlin", "REWE MARKT 0815 BERLIN"), Fraction::ONE);
    assert_eq!(sim("REWE MARKT", "REWE Markt GmbH"), Fraction::new(11, 16).unwrap());
    assert_eq!(sim("REWE Markt Berlin", "REWE Markt Hamburg"), Fraction::new(11, 26).unwrap());
    assert_eq!(sim("REWE Markt", "REWE City"), Fraction::new(5, 16).unwrap());
    assert_eq!(sim("REWE Markt", "REEW City"), Fraction::new(2, 19).unwrap());
    assert_eq!(sim("REWE Markt", "ARAL Tankstelle"), Fraction::ZERO);
}

#[test]
fn rewe_has_the_five_padded_trigrams() {
    let t = SuggestionText::new(&["rewe"]);
    assert_eq!(t.trigrams.iter().cloned().collect::<Vec<_>>(), ["  r", " re", "ewe", "rew", "we "]);
}

#[test]
fn feat_import_rules_ac13_text_without_letters_is_empty() {
    assert!(SuggestionText::new(&["4711 / 0815", ""]).is_empty());
    assert_eq!(sim("4711", "4711"), Fraction::ZERO);
}

#[test]
fn feat_import_rules_ac16_parts_are_joined() {
    assert_eq!(
        SuggestionText::new(&["REWE Markt", "REWE SAGT DANKE 4711"]),
        SuggestionText::new(&["rewe markt rewe sagt danke"])
    );
}

#[test]
fn index_words_keep_digits_and_letter_runs_add_trigrams() {
    assert_eq!(index_words("REWE-Markt 4711"), ["rewe", "markt", "4711"]);
    assert!(word_trigrams("rewe4711").contains("we "));
}

#[test]
fn fraction_compares_exactly_at_the_threshold() {
    assert!(Fraction::new(85, 100).unwrap() >= Fraction::new(17, 20).unwrap());
    assert!(Fraction::new(84_999, 100_000).unwrap() < Fraction::new(85, 100).unwrap());
}

proptest! {
    #[test]
    fn similarity_is_symmetric_and_within_0_and_1(a in "[a-zA-Zäöü0-9 ]{0,40}", b in "[a-zA-Zäöü0-9 ]{0,40}") {
        let s = sim(&a, &b);
        prop_assert_eq!(s, sim(&b, &a));
        prop_assert!(s <= Fraction::ONE);
    }
}
```

- [ ] **Step 2: Run** `cargo test -p ocash-domain --test trigram` — FAIL (missing).
- [ ] **Step 3: Implement.** Normalisation: `search_key`, then every non-`is_alphabetic` char → space, split on whitespace.
- [ ] **Step 4: Run** — PASS; clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-IMPORT-RULES: trigrams, similarity and exact fractions (section 2)`.

### Task 4: The vote

**Files:**

- Create: `crates/ocash-domain/src/suggestion.rs`
- Test: `crates/ocash-domain/tests/suggestion.rs`

**Interfaces:**

- Consumes: `Fraction` (Task 3).
- Produces:
  - `const MIN_SIMILARITY: (u128, u128) = (3, 10)`, `NEIGHBOURS: usize = 10`, `DONT_KNOW: u128 = 1`, `CONFIDENT: (u128, u128) = (85, 100)`, `TO_CHECK: (u128, u128) = (40, 100)`.
  - `struct Neighbour { similarity: Fraction, post_date: Date, entered_at: Timestamp, transaction: TransactionId, category: AccountId }`
  - `enum SuggestionLevel { Confident, Check }`
  - `struct CategorySuggestion { category: AccountId, confidence: Fraction, level: SuggestionLevel }` (redacting `Debug`: level only)
  - `fn suggest(candidates: Vec<Neighbour>, offered: impl Fn(AccountId) -> bool) -> Option<CategorySuggestion>` — 3.1–3.5, 4.2.

- [ ] **Step 1: Write the failing tests** — one per row of the 3.5 table, plus:

```rust
#[test]
fn feat_import_rules_3_5_ten_identical_give_10_of_11() {
    let s = suggest(same(10, groceries()), |_| true).unwrap();
    assert_eq!(s.confidence, Fraction::new(10, 11).unwrap());
    assert_eq!(s.level, SuggestionLevel::Confident);
}
#[test] fn three_identical_give_3_of_4_to_check() { /* 3/4, Check */ }
#[test] fn feat_import_rules_ac6_six_to_four_gives_6_of_11() { /* Groceries, 6/11, Check */ }
#[test]
fn feat_import_rules_ac6_a_tie_goes_to_the_highest_ranked_neighbour() {
    // 5 Groceries, 5 Household; the newest post date is Household.
    assert_eq!(suggest(tie_newest_household(), |_| true).unwrap().category, household());
}
#[test] fn feat_import_rules_ac4_ten_at_11_of_26_give_about_0_81() { /* exactly (110/26)/(110/26+1) = 110/136, Check */ }
#[test] fn feat_import_rules_ac5_one_at_5_of_16_gives_none() { /* 0.3125/1.3125 < 0.4 → None */ }
#[test] fn neighbours_below_3_of_10_are_not_neighbours() { /* similarity 2/19 → None */ }
#[test]
fn feat_import_rules_ac10_unoffered_categories_count_in_the_total() {
    // 8 older Shopping (not offered), 2 newest Household: Household 2/11 → None.
    assert_eq!(suggest(amazon(), |a| a != shopping()), None);
}
#[test] fn only_the_ten_best_vote_and_newer_wins_on_equal_similarity() { /* 12 identical: 10 newest vote */ }
#[test] fn exactly_85_of_100_is_confident() { /* build a case with confidence exactly 17/20 */ }
#[test] fn overflowing_arithmetic_gives_no_suggestion() { /* similarities with huge coprime denominators */ }
```

- [ ] **Step 2: Run** `cargo test -p ocash-domain --test suggestion` — FAIL.
- [ ] **Step 3: Implement** `suggest`: filter `similarity ≥ 3/10`; sort by (similarity desc, post_date desc, entered_at desc, transaction desc); take 10; weights per category in rank order; offered category of max weight, ties to the category of the first-ranked neighbour among them; confidence = weight ÷ (total + 1); level by thresholds; below 40/100 → `None`.
- [ ] **Step 4: Run** — PASS; clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-IMPORT-RULES: nearest-neighbour vote and confidence (section 3)`.

### Task 5: Flow conversion

**Files:**

- Create: `crates/ocash-domain/src/price/flows.rs`
- Modify: `crates/ocash-domain/src/price/mod.rs`
- Test: `crates/ocash-domain/tests/valuation.rs` (extend)

**Interfaces:**

- Produces: `struct FlowItem { date: Date, amount: Money, value: Money }` and `PriceTable::flow_total(&self, items: impl IntoIterator<Item = FlowItem>, target: CommodityId, policy: PricePolicy) -> Result<AggregateValuation, PriceError>` (decision 18).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn feat_search_ac6_flows_convert_at_post_date() {
    // 100.00 EUR expense; 50.00 USD expense in a USD transaction; USD→EUR 0.90 on its date.
    let total = table_with_usd_eur(dec!(0.90)).flow_total(items(), eur(), PricePolicy::NearestInTime).unwrap();
    assert_eq!(total.known, Money::new(dec!(145.00), eur()));
    assert!(!total.is_incomplete());
}
#[test]
fn feat_search_ac6_missing_rate_leaves_the_part_unconverted() {
    let total = PriceTable::default_for_tests().flow_total(items(), eur(), PricePolicy::NearestInTime).unwrap();
    assert_eq!(total.known, Money::new(dec!(100.00), eur()));
    assert_eq!(total.unconverted, vec![Money::new(dec!(50.00), usd())]);
}
#[test] fn the_transaction_value_is_used_when_its_currency_is_the_target() { /* USD amount, EUR value 46.00 → 46.00, no price used */ }
#[test] fn same_commodity_and_date_convert_once() { /* two 0.005 USD items, rate 1 → rounding once */ }
```

- [ ] **Step 2: Run** `cargo test -p ocash-domain --test valuation` — FAIL.
- [ ] **Step 3: Implement** with `value_of` per (commodity, date) group, statuses as in `value_total`.
- [ ] **Step 4: Run** — PASS; clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-SEARCH: flow conversion at post date (FEAT-REPORTS-BASIC 3.4)`.

### Task 6: The text index in storage

**Files:**

- Modify: `crates/ocash-storage-sqlite/src/sql/schema_v1.sql` (decision 6 SQL)
- Create: `crates/ocash-storage-sqlite/src/text_index.rs` (`index_txn`, `unindex_txn`, `rebuild`, `expected` / `stored` for integrity)
- Modify: `crates/ocash-storage-sqlite/src/repo/transaction.rs` (`insert_transaction`, `replace_transaction`, `delete_transaction`), `crates/ocash-storage-sqlite/src/integrity.rs` (`repair_derived`), `crates/ocash-storage-sqlite/src/sql/queries.rs`
- Test: `crates/ocash-storage-sqlite/tests/text_index.rs`

**Interfaces:**

- Consumes: `index_words`, `word_trigrams` (Task 3).
- Produces: index maintained on every transaction write; `Repair` kind `TextIndex` reported by `repair_derived` on a mismatch.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn indexes_description_number_notes_and_memos() {
    let book = book_with(txn("REWE Markt").number("INV-7").notes("birthday\npresent").memo(0, "Geschenk"));
    assert_eq!(words_of(&book, id), ["7", "birthday", "geschenk", "inv", "markt", "present", "rewe"]);
}
#[test] fn replace_drops_old_words_and_orphans() { /* rename "IKEA" → "Möbelhaus": "ikea" gone from text_word */ }
#[test] fn delete_removes_postings() {}
#[test] fn folded_words_are_indexed() { /* "Straße" → word "strasse" */ }
#[test] fn repair_rebuilds_a_damaged_index() { /* delete rows by hand; repair reports TextIndex and restores */ }
proptest! {
    #[test]
    fn the_index_equals_a_rebuild_after_any_writes(ops in write_ops()) {
        // inserts, replaces, deletes, undo of each: stored index == rebuilt index
    }
}
```

- [ ] **Step 2: Run** `cargo test -p ocash-storage-sqlite --test text_index` — FAIL.
- [ ] **Step 3: Implement** per decision 6, inside the existing writer methods (same SQL transaction). The GnuCash importer writes through `insert_transaction`, so imported books are indexed.
- [ ] **Step 4: Run** the new tests and `cargo test -p ocash-storage-sqlite` (existing tests must pass). clippy, fmt.
- [ ] **Step 5: Commit** `FEAT-SEARCH, FEAT-IMPORT-RULES: shared trigram text index (DOM-DATA-MODEL 3.5)`.

### Task 7: Index and scan reads through the store port

**Files:**

- Modify: `crates/ocash-app/src/ports.rs` (`StoreRead` methods and row types), `crates/ocash-storage-sqlite/src/text_index.rs`, `crates/ocash-storage-sqlite/src/store.rs`, `crates/ocash-storage-sqlite/src/sql/queries.rs`, any in-memory test store implementing `StoreRead` (`crates/ocash-app/tests/common`)
- Test: `crates/ocash-storage-sqlite/tests/text_index.rs` (extend)

**Interfaces:**

- Produces on `StoreRead`:
  - `fn text_part_candidates(&self, part: &str) -> Result<Vec<TransactionId>, AppError>` (decision 7, one folded alphanumeric part)
  - `fn index_words_by_length(&self, min: usize, max: usize) -> Result<Vec<String>, AppError>`
  - `fn transactions_with_words(&self, words: &[String]) -> Result<Vec<TransactionId>, AppError>`
  - `fn trigram_word_counts(&self, trigrams: &[String]) -> Result<Vec<(String, u64)>, AppError>`
  - `fn transactions_with_trigrams(&self, trigrams: &[String]) -> Result<Vec<TransactionId>, AppError>`
  - `fn past_transactions(&self, ids: &[TransactionId]) -> Result<Vec<PastTransaction>, AppError>` with `PastTransaction { id, post_date, entered_at, description, notes: Option<String>, voided: bool, accounts: Vec<AccountId> /* split order */ }`
  - `fn search_scan(&self, scan: &SearchScan) -> Result<Vec<ScanRow>, AppError>` with `SearchScan { from: Option<Date>, to: Option<Date>, accounts: Option<Vec<AccountId>> /* has a split in one */, transactions: Option<Vec<TransactionId>>, with_texts: bool }` and `ScanRow { id, post_date, entered_at, currency, description, number, notes, memos: Vec<String> /* empty without texts */, void: bool, splits: Vec<ScanSplit { account, value, amount, state: ReconcileState } /* original values when voided */> }`.
  - All row types with redacting `Debug`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn part_candidates_find_inner_parts() { /* "arkt" → REWE Markt; "re" (2 chars) → REWE Markt and "Rent" */ }
#[test]
fn index_lookup_treats_pattern_characters_literally() {
    // "Rabatt 50%" and "Rabatt 500": part "50" finds both (index narrows only); "%" has no part.
    // A description "a_b": part "a" finds it, but no LIKE-style wildcard is ever applied.
}
#[test] fn words_by_length_filter_by_chars() { /* "möbel" counts 5 */ }
#[test] fn trigram_counts_and_transactions() {}
#[test] fn scan_honours_period_accounts_and_candidates() {}
#[test] fn scan_gives_original_values_of_voided_transactions() {}
```

- [ ] **Step 2: Run** `cargo test -p ocash-storage-sqlite --test text_index` — FAIL.
- [ ] **Step 3: Implement.** Lists go to SQL as JSON through `json_each`. `instr`, never `LIKE`/`GLOB`.
- [ ] **Step 4: Run** — PASS; `cargo clippy -p ocash-storage-sqlite -p ocash-app --all-targets -- -D warnings`.
- [ ] **Step 5: Commit** `FEAT-SEARCH, FEAT-IMPORT-RULES: index and scan reads`.

### Task 8: Search page and total in the core

**Files:**

- Create: `crates/ocash-app/src/queries/search.rs`
- Modify: `crates/ocash-app/src/queries/mod.rs`, `crates/ocash-app/src/error.rs` (codes `search.amount_range`, `search.status_category`), `crates/ocash-app/Cargo.toml` (`icu_collator`), `Cargo.toml` (workspace dep)
- Test: `crates/ocash-app/tests/search.rs`

**Interfaces:**

- Consumes: Tasks 2, 5, 7; `RegisterScope`, `RowStatus`, `SignMode`, `MAX_PAGE`, `check_limit` from `queries/register.rs`.
- Produces:
  - `SearchCriteria { terms: Vec<SearchTerm>, close_matches: bool, from: Option<Date>, to: Option<Date>, account: Option<RegisterScope>, amount_from: Option<Decimal>, amount_to: Option<Decimal>, status: Option<RowStatus>, sort: SearchSort, language: String, sign: SignMode }` (redacting `Debug`)
  - `SearchSort { key: SearchSortKey /* Date | Description | Amount */, descending: bool }`
  - `SearchResultRow { transaction: TransactionId, post_date, number: Option<String>, description: Vec<TextSegment>, note: Option<Vec<TextSegment>>, from: Vec<AccountId>, to: Vec<AccountId>, amount: Money /* 4.3 */, account_amounts: Vec<Money> /* with account filter, display sign */, status: Option<RowStatus>, voided: bool, upcoming: bool, open_account: AccountId }`
  - `SearchPage { total: u64, offset: u64, rows: Vec<SearchResultRow> }`
  - `SearchTotal::Account { total: AggregateValuation } | SearchTotal::Flows { spent: AggregateValuation, received: AggregateValuation }`
  - `BookSession::search_page(&self, c: &SearchCriteria, today: Date, offset: u64, limit: u32) -> Result<SearchPage, AppError>`
  - `BookSession::search_total(&self, c: &SearchCriteria, today: Date) -> Result<SearchTotal, AppError>`

- [ ] **Step 1: Write the failing tests** (a fixture book in `tests/common` with the AC1 and AC4 transactions; one test per criterion, asserting core output):
  - `feat_search_ac1_ikea_finds_both_newest_first` (count 2, order, From/To, amounts; "möbel" and "mobel" find one)
  - `feat_search_ac2_amounts` (`"ikea"+210` → one; 210.00 / 210 → IKEA; 21 → none by amount)
  - `feat_search_ac3_note_match_is_returned_and_marked` (notes "birthday present" → `note` with "birthday" marked)
  - `feat_search_ac4_spent_and_received_and_groceries_total` (412.80 / 0.00; with Groceries: `Account` total 412.80 and `account_amounts` per row)
  - `feat_search_ac5_transfers_count_in_neither`
  - `feat_search_ac6_mixed_currencies_and_missing_rate` (145.00; then 100.00 + unconverted USD 50.00)
  - `feat_search_ac7_subaccounts`
  - `feat_search_ac8_amount_range` (100–250; and from 300 to 250 → `search.amount_range`)
  - `feat_search_ac9_status_on_account_and_refused_on_category`
  - `feat_search_ac10_sort_over_all_results` (600 rows; the largest amount is in the last canonical page but first after sorting; German collation puts "Ärztehaus" among the A's)
  - `feat_search_ac11_open_account` (Checking for "REWE Markt"; Groceries↔Equity → first split's account)
  - `feat_search_ac13_no_criteria_lists_everything_newest_first` and `empty_book_gives_zero`
  - `empty_phrase_terms_list_everything` (Review Focus 1: `Phrase { text: "" }` and `Phrase { text: "  " }` are ignored)
  - `strasse_finds_strasse_with_eszett` (Review Focus 3)
  - `feat_search_ac17_voided_and_upcoming` (both listed, flags set, voided adds nothing to the total)
  - `feat_search_ac22_close_matches_find_reew` (off → none; on → REWE Markt with "REWE" marked; "möbbel" → IKEA Möbel)
  - `feat_search_ac24_close_total_includes_close_matches` (Spent 42.50)
  - `page_size_over_500_is_refused`

- [ ] **Step 2: Run** `cargo test -p ocash-app --test search` — FAIL.
- [ ] **Step 3: Implement.** Pipeline: validate (decisions 19, 20) → candidates (decision 7) → `search_scan` (`with_texts` when any term exists) → `TextQuery::matches` with per-row `SearchFields` (amounts: abs of every split value and amount, and abs of the per-account sum of amounts) → amount range and status → sort keys (decision 17) → slice `offset..offset+limit` → rows (decisions 13–16). `search_total` runs the same filter without paging.
- [ ] **Step 4: Run** — PASS; clippy, fmt; `cargo deny check` (new dependency).
- [ ] **Step 5: Commit** `FEAT-SEARCH: search page and total in the core (AC1–AC13, AC17, AC22, AC24)`.

### Task 9: The register's filter uses search terms

**Files:**

- Modify: `crates/ocash-app/src/queries/register.rs` (`RegisterFilter`, `Matcher`, `active`)
- Test: `crates/ocash-app/tests/register.rs` (extend; adapt existing filter tests to terms)

**Interfaces:**

- Produces: `RegisterFilter { from, to, terms: Vec<SearchTerm>, status }` (the fields `text` and `amount` are gone). `Matcher` builds `SearchFields` from `SearchRow` (account keys: the other accounts' folded names) and uses `TextQuery::new(terms, false)`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn feat_search_ac19_words_each_match_in_the_register() { /* "rewe" + 42.50 → only REWE rows of 42.50 */ }
#[test] fn feat_search_ac19_phrase_in_the_register() { /* Phrase("rewe 42") → only rows containing it */ }
#[test] fn feat_search_ac25_register_never_matches_closely() { /* "reew" → no rows */ }
```

- [ ] **Step 2: Run** `cargo test -p ocash-app --test register` — new tests FAIL to compile.
- [ ] **Step 3: Implement**; rewrite existing filter tests that used `text`/`amount` to terms with the same expectations (a former "text matches amount" test becomes an `amount_word`).
- [ ] **Step 4: Run** `cargo test -p ocash-app` — PASS; clippy.
- [ ] **Step 5: Commit** `FEAT-SEARCH: register filter matches word by word (AC19, AC25)`.

### Task 10: Suggestions in the statement review

**Files:**

- Create: `crates/ocash-app/src/statement/suggest.rs`
- Modify: `crates/ocash-app/src/statement/review.rs` (`LineState`, `LineRow`, `LineFilter::Suggested`, `FilterCounts.suggested`, `ReviewSummary.suggested` / `to_check`, `is_ready`, `set_category`, new `accept_suggestions`), `crates/ocash-app/src/statement/sources.rs` (call sites of decision 12; public `accept_suggestions`)
- Test: `crates/ocash-app/tests/statement_suggestions.rs`

**Interfaces:**

- Consumes: Tasks 3, 4, 7; offered categories as FEAT-IMPORT-BANK 5.3 (reuse the function that fills the review's Category options).
- Produces:
  - `StatementReview::suggest<S: BookStore>(&mut self, session: &BookSession<S>, job: &ImportJob) -> Result<(), AppError>`
  - `LineRow.suggested: Option<SuggestionLevel>` (set exactly when `category` is a suggestion)
  - `StatementSources::accept_suggestions(&self, owner: &str, id: &ImportSourceId, session: &BookSession<S>, lines: &[LineId]) -> Result<ReviewSummary, AppError>`

- [ ] **Step 1: Write the failing tests** (bank path through `StatementSources` with OFX fixtures built in the test; book from `tests/common`):
  - `feat_import_rules_ac1_twelve_rewe_make_the_line_ready`
  - `feat_import_rules_ac2_digits_are_ignored`
  - `feat_import_rules_ac3_three_give_check_then_accept_makes_ready` (Needs a category count includes it)
  - `feat_import_rules_ac4_berlin_hamburg_and_city_markt_are_to_check`
  - `feat_import_rules_ac5_weak_or_distant_give_nothing`
  - `feat_import_rules_ac6_majority_and_tie`
  - `feat_import_rules_ac7_recategorise_and_undo` (9/11 Check, then after undo 10/11 Suggested — via the public `rematch`)
  - `feat_import_rules_ac8_categories_by_target_account` (all four cases)
  - `feat_import_rules_ac9_split_and_voided_transactions_dont_count`
  - `feat_import_rules_ac10_placeholder_or_other_currency_category`
  - `feat_import_rules_ac11_user_choices_survive_rematch` (choose, Set category…, clear; rematch recomputes only suggestions)
  - `feat_import_rules_ac12_counts_and_import_ready_lines_keep_suggestions`
  - `feat_import_rules_ac13_match_already_imported_and_problem_lines_get_none`
  - `feat_import_rules_ac14_csv_review_gets_suggestions`
  - `feat_import_rules_ac16_payment_text_and_first_notes_line` (and: saved transaction equals FEAT-IMPORT-BANK 7.1; no history entry mentions suggestions)
  - `feat_import_rules_ac17_no_texts_in_logs` (capture `tracing` output during an import with a test subscriber; assert no description, payment text or category name appears)
  - `identical_lines_share_one_suggestion` (Review Focus 4: 60 identical lines; equal results; `trigram_word_counts` called once — count calls with a wrapping test store)
  - `cancel_during_suggestions_stops_the_read` (`job.cancel()` from the hook → `import.cancelled`)
  - `feat_import_bank_ac12_still_holds_without_past_transactions` (existing AC12 test runs on an empty book)

- [ ] **Step 2: Run** `cargo test -p ocash-app --test statement_suggestions` — FAIL.
- [ ] **Step 3: Implement** decisions 8, 10, 11, 12, 24. Per line: `SuggestionText::new(&[description, payment_text])`; empty → none. Probe (decision 8) → `transactions_with_trigrams` → `past_transactions` for ids not yet cached in this call → eligible ones with their category for the target (1.2) → `Neighbour`s → `suggest(…, offered)`.
- [ ] **Step 4: Run** `cargo test -p ocash-app` — PASS (bank and CSV import tests included); clippy.
- [ ] **Step 5: Commit** `FEAT-IMPORT-RULES: suggestions in the statement review (AC1–AC14, AC16, AC17)`.

### Task 11: API, both transports and the UI tokenizer

**Files:**

- Create: `crates/ocash-api/src/dto/search.rs`
- Modify: `crates/ocash-api/src/dto/mod.rs`, `crates/ocash-api/src/dto/register.rs` (`RegisterFilterDto.terms`, no `text`/`amount`), `crates/ocash-api/src/dto/statement.rs` (decision 24), `crates/ocash-api/src/operations.rs`, `crates/ocash-api/src/dispatch.rs`, `crates/ocash-api/src/message_keys.rs` (new error codes)
- Generated: `ui/src/api/generated/*` (`just gen`)
- Create: `ui/src/lib/search-terms.ts`, `ui/src/lib/search-terms.test.ts`
- Modify: `ui/src/features/register/RegisterView.vue` (filter computed: `terms: searchTerms(text, formats)`)
- Test: `crates/ocash-api/tests/search_ops.rs`, `crates/ocash-api/tests/statement_ops.rs` (extend), `ui/src/features/register/RegisterView.test.ts` (extend)

**Interfaces:**

- Produces:
  - `SearchTermDto = { kind: 'word' | 'phrase', text: string, amount: DecimalText | null }`
  - `SearchCriteriaDto` (fields of `SearchCriteria`, dates as `DateText`, decimals as `DecimalText`, `account: RegisterScopeDto | null`, `sort: { key: 'date' | 'description' | 'amount', descending: boolean }`, `language: 'en' | 'de'`)
  - `SearchPageRequest { criteria, today, offset, limit }` → `SearchPageDto { total, offset, rows: SearchResultRowDto[] }`; `SearchResultRowDto.description` and `.note` are `TextSegmentDto[]` (`{ text, marked }`)
  - `SearchTotalRequest { criteria, today }` → `SearchTotalDto = { kind: 'account', total: AggregateDto } | { kind: 'flows', spent: AggregateDto, received: AggregateDto }` (reuse the existing aggregate/valuation DTO if one exists; otherwise define it here with `known`, `unconverted`, `status`, `price_dates`)
  - `searchTerms(text: string, formats: string): SearchTermDto[]` in `ui/src/lib/search-terms.ts`:
    - `„ “ ” « »` count as `"`; text between quotes is one `phrase`; an unclosed quote runs to the end; empty or blank phrases are dropped.
    - Other text splits at whitespace into `word`s; each word, minus one leading `-`/`−`, is parsed with `parseNumber` and the Formats separators; a valid number gives `amount` as `DecimalText`.
  - Operations: `search_page [list]: SearchPageRequest => SearchPageDto`, `search_total: SearchTotalRequest => SearchTotalDto`, `statement_accept_suggestions: StatementLinesIdsRequest => ReviewSummaryDto` (reuse the request type of `statement_set_skipped` minus its flag, or define `{ source, lines }`)

- [ ] **Step 1: Write failing transport tests** (`dispatch` through both the Tauri-shaped and HTTP-shaped entry points, as the existing `*_ops.rs` do): `search_page_over_both_transports`, `search_total_over_both_transports`, `search_rejects_501_rows`, `amount_range_error_has_a_message_key`, `accept_suggestions_over_both_transports`, `review_lines_carry_suggested`.
- [ ] **Step 2: Run** `cargo test -p ocash-api` — FAIL.
- [ ] **Step 3: Implement** the DTOs and operations; `just gen`, then `just gen-check`; `cargo test -p ocash-api` — PASS; clippy.
- [ ] **Step 4: Write the failing UI tests** (the register now needs terms to compile):

```ts
it("FEAT-SEARCH-AC21: words, phrases, open and typographic quotes", () => {
  expect(searchTerms("rewe 42", "en-US")).toEqual([w("rewe"), a("42", "42")]);
  expect(searchTerms('"rewe 42', "en-US")).toEqual([p("rewe 42")]);
  expect(searchTerms("„rewe 42“", "de-DE")).toEqual([p("rewe 42")]);
  expect(searchTerms('"rewe markt" 42', "en-US")).toEqual([
    p("rewe markt"),
    a("42", "42"),
  ]);
});
it("FEAT-SEARCH-AC2: 210,00 is an amount in de-DE", () => {
  expect(searchTerms("210,00", "de-DE")).toEqual([a("210,00", "210.00")]);
});
it("only_empty_quotes_give_no_terms", () => {
  expect(searchTerms('""  „“ " ', "en-US")).toEqual([]);
});
it("21O is a word, not an amount", () =>
  expect(searchTerms("21O", "en-US")).toEqual([w("21O")]));
```

and in `RegisterView.test.ts`: `FEAT-SEARCH-AC19: the filter sends terms` (the query sent through the mock `OcashClient` carries `[w('rewe'), a('42.50', '42.50')]`).

- [ ] **Step 5: Run** `pnpm -C ui exec vitest related --run src/lib/search-terms.ts src/features/register/RegisterView.vue` — FAIL.
- [ ] **Step 6: Implement** `searchTerms` and switch the register's filter computed to it (the whole-text `parseAmount` goes away).
- [ ] **Step 7: Run** the same — PASS; eslint and prettier on the UI files; `pnpm -C ui typecheck`.
- [ ] **Step 8: Commit** `FEAT-SEARCH, FEAT-IMPORT-RULES: API operations, DTOs and one tokenizer for search and register (AC19, AC21)`.

### Task 12: Performance

**Files:**

- Modify: `crates/ocash-devtools/tests/hot_paths.rs`, `crates/ocash-devtools/tests/statement_perf.rs`

- [ ] **Step 1: Add ignored perf tests** with `timed(…)` and the 1 s / 2 s budgets of FEAT-SEARCH 6.5 (fails above twice the budget, as the file's other tests):
  - `feat_search_ac15_one_word_search` (a word from the reference book's descriptions, first page of 100, ≤ 500 rows)
  - `feat_search_ac15_search_with_an_amount` (one word + an amount word)
  - `feat_search_ac15_sort_by_description` (no text, all transactions, `Description`)
  - `feat_search_ac15_one_letter_search` (Review Focus 5: "e")
  - `feat_search_ac15_total` (2 s, no account filter, This year)
  - `feat_search_p5_palette_query` (5 rows, 1 s)
  - In `statement_perf.rs`: `feat_import_rules_suggestions_for_500_lines` prints the time with no assertion (FEAT-IMPORT-RULES 6.4: a guide, no tested budget).
- [ ] **Step 2: Run** `cargo test --release -p ocash-devtools --test hot_paths --test statement_perf -- --ignored --nocapture --test-threads=1 search suggestions`. Expected: all pass. If a search test is over budget, **stop and report** the timings: don't add caches or new tables on your own.
- [ ] **Step 3: Commit** `FEAT-SEARCH: performance tests on the reference book (AC15)`.

### Task 13: Sortable `OTable` headers

**Files:**

- Modify: `ui/src/design-system/components/OTable.vue`, `ui/src/design-system/components/table.ts` (column type: `sortable?: boolean`)
- Test: `ui/src/design-system/components/table.test.ts`

- [ ] **Step 1: Write the failing tests**
  - `a sortable header is a button with aria-sort` (`none` / `ascending` / `descending` from the `sort` prop)
  - `click and Enter emit sort with the column id`
  - `headers without sortable stay plain text` (existing tables unchanged)
- [ ] **Step 2: Run** `pnpm -C ui exec vitest related --run src/design-system/components/OTable.vue` — FAIL.
- [ ] **Step 3: Implement** decision 22. The sort direction icon comes from the existing icon set; no colour change; focus visible per the design tokens.
- [ ] **Step 4: Run** — PASS; eslint, prettier, `pnpm -C ui check:styles`.
- [ ] **Step 5: Commit** `FEAT-SEARCH: opt-in sortable OTable headers (4.6)`.

### Task 14: The search view

**Files:**

- Create in `ui/src/features/search/`: `SearchView.vue`, `SearchCriteria.vue`, `SearchTotal.vue`, `ResultText.vue` (segments with `<mark>`), `present.ts` (columns, "Several (n)", speech text), `url.ts` (route ↔ criteria, decision 21), `session.ts` (`useSearchSession`: text, amount range, selected per URL), `queries.ts` (`useSearchPages`, `useSearchTotal`), `commands.ts`, `testing.ts`, and tests `SearchView.test.ts`, `url.test.ts`, `present.test.ts`, `commands.test.ts`
- Modify: `ui/src/shell/router.ts` (`/search`), `ui/src/commands/shortcuts.ts` (remove `/` from `RESERVED_FOR_LATER`; bind `search.open`), `ui/src/commands/global.ts`, `ui/src/i18n/messages/en.json`, `de.json`, `notes.json`

**Interfaces:**

- Consumes: `searchTerms` (Task 11), `OTable` sorting (Task 13), the register's `periodRange` and `PeriodChoice`, the generated `search_page` / `search_total` client methods, `announce.ts`, the connection store (disconnected state).
- Produces: route `/search`; commands `search.open`, `search.clearFilters`, `search.closeMatches`, `search.focusText` (`F`), `searchResult.open` (`Enter`), `searchResult.goToOther` (`J`), `searchResult.history`; `useSearchSession().open(text: string, query: SearchUrl)` for Task 15 (palette, register).

- [ ] **Step 1: Write the failing tests** (`mountShell` with the mock `OcashClient` and recorded requests):
  - `FEAT-SEARCH-AC1: / opens search with focus in the text, results and count` (debounced request; "2 transactions"; From/To/Amount cells)
  - `FEAT-SEARCH 1.1: / again keeps this session's search with its text selected`
  - `FEAT-SEARCH 3.6: Clear filters resets every criterion but the text and Close matches`
  - `FEAT-SEARCH-AC3: the note is shown beneath with the match in <mark>`
  - `FEAT-SEARCH-AC4: summary strip shows Spent · Received, and Total … spent with Groceries`
  - `FEAT-SEARCH-AC6: incomplete total shows the warning icon and Add a price in the tooltip`
  - `FEAT-SEARCH-AC8: from above to shows the inline error and sends no request`
  - `FEAT-SEARCH-AC9: Status is offered only for an account`
  - `FEAT-SEARCH-AC10: activating Amount twice sends sort amount descending`
  - `FEAT-SEARCH-AC11: Enter opens /accounts/<open_account>/transactions/<id>; Back restores text, criteria and selection`
  - `FEAT-SEARCH-AC12: the route holds the period but not the text; a fresh session has empty text and the period` (url.test.ts and the session store reset)
  - `FEAT-SEARCH-AC13: no criteria, empty book, and no matches states` (no total shown on no matches; hint with "Turn on Close matches to allow for typos." when text and close off)
  - `FEAT-SEARCH-AC16: a late response for an older query never replaces the newer one` (mock client resolves "re" after "rew")
  - `FEAT-SEARCH-AC17: voided badge and struck amount, upcoming muted`
  - `FEAT-SEARCH-AC20: keyboard only, polite count announcement, palette lists search.open and row commands, plain mode labels From and To`
  - `FEAT-SEARCH-AC22: Close matches puts close=1 in the route`
  - `disconnected keeps results and sends no new queries`
  - `error shows OInlineMessage with Try again and keeps the criteria`
- [ ] **Step 2: Run** `pnpm -C ui exec vitest related --run src/features/search/SearchView.vue` — FAIL.
- [ ] **Step 3: Implement** the view as in FEAT-SEARCH's illustrative layout: `OTextInput` type search + `OCheckbox` Close matches; Period (`OSelect`), account (`OCombobox`, hidden marked) with Include sub-accounts (`OCheckbox`, default on for accounts with children), amount from/to (`OAmountInput` without affix), Status; summary strip (`OSkeleton` until the total arrives; pending indicators after 300 ms, UX-PRINCIPLES P6); `OTable` paged 100 rows per request, sortable Date / Description / Amount; row menu and context menu. Debounce text 100 ms. Amount display only through `OAmount` / `formatMoney`.
- [ ] **Step 4: Run** the tests — PASS; eslint, prettier, `pnpm -C ui check:i18n`, `pnpm -C ui check:styles`, `pnpm -C ui typecheck`.
- [ ] **Step 5: Commit** `FEAT-SEARCH: the search view (AC1, AC3, AC4, AC6, AC8–AC13, AC16, AC17, AC20, AC22)`.

### Task 15: The palette's Transactions group and Search all accounts

**Files:**

- Create: `ui/src/features/search/palette.ts` (`useTransactionsGroup(query: Ref<string>, prefix: Ref<string | null>)`)
- Modify: `ui/src/commands/palette/CommandPalette.vue`, `ui/src/features/register/RegisterView.vue` and `ui/src/features/register/commands.ts` (`register.searchAll` in the overflow menu)
- Test: `ui/src/commands/palette/palette.test.ts`, `ui/src/features/register/commands.test.ts`

- [ ] **Step 1: Write the failing tests**
  - `FEAT-SEARCH-AC14: #ikea shows only Transactions with both results and Search all transactions for "ikea"` (description, date, amount, From → To muted); choosing the last item opens `/search` with text "ikea"; "ikea" without prefix lists the group after Commands and Go to; "i" (one char, no prefix) shows no group.
  - `FEAT-SEARCH-AC14: choosing a result opens it as 4.7 and closes the palette`
  - `FEAT-SEARCH-AC25: the palette never sends close_matches` (even with `close=1` in the search route)
  - `FEAT-SEARCH-AC18: Search all accounts opens search with the register text and period, no account`
  - `palette drops a response for an older query`
- [ ] **Step 2: Run** `pnpm -C ui exec vitest related --run src/commands/palette/CommandPalette.vue src/features/register/commands.ts` — FAIL.
- [ ] **Step 3: Implement** decision 23. The palette's `#` branch (currently `return []`) shows the group.
- [ ] **Step 4: Run** — PASS; eslint, prettier, check:i18n, typecheck.
- [ ] **Step 5: Commit** `FEAT-SEARCH: transactions in the palette, Search all accounts (AC14, AC18, AC25)`.

### Task 16: Suggestions in the review UI

**Files:**

- Create: `ui/src/features/import-bank/SuggestionBadge.vue`
- Modify: `ui/src/features/import-bank/ReviewTable.vue` (category cell, speech text), `ReviewFilterBar.vue` (Suggested after Needs a category, with its count), `ReviewSummaryBar.vue` ("{n} categories suggested, {m} to check" when n > 0), `review-commands.ts` (`import.acceptSuggestion`, `A`, palette and row context menu, multi-selection), `queries.ts` (mutation), catalogs
- Test: `ui/src/features/import-bank/ReviewTable.test.ts`, `review-commands.test.ts`, `ImportStatementView.test.ts`

- [ ] **Step 1: Write the failing tests**
  - `FEAT-IMPORT-RULES-AC15: markers have the sparkles icon and text; screen readers hear "Groceries, suggested" and "Groceries, suggested, check"`
  - `FEAT-IMPORT-RULES-AC15: A accepts the suggestions of every selected line; also from the palette and the context menu`
  - `FEAT-IMPORT-RULES-AC3: after Accept the marker disappears` (mock summary returns ready)
  - `FEAT-IMPORT-RULES-AC12: Suggested filter count and summary text with plurals`
  - `FEAT-IMPORT-RULES-AC11: choosing a category replaces the marker`
  - `the badge uses the neutral OBadge tone` (no warning tone for Check)
- [ ] **Step 2: Run** `pnpm -C ui exec vitest related --run src/features/import-bank/ReviewTable.vue src/features/import-bank/review-commands.ts` — FAIL.
- [ ] **Step 3: Implement.** The UI shows what the DTO says (`suggested`), never decides readiness.
- [ ] **Step 4: Run** — PASS; eslint, prettier, check:i18n, check:styles, typecheck.
- [ ] **Step 5: Commit** `FEAT-IMPORT-RULES: suggestion markers, filter, summary and Accept suggestion (AC3, AC11, AC12, AC15)`.

### Task 17: Finish

**Files:**

- Modify: `specs/features/FEAT-SEARCH.md`, `specs/features/FEAT-IMPORT-RULES.md` (status `implemented`), `specs/index.md`

- [ ] **Step 1: Check traceability:** `grep -rEo "FEAT-SEARCH-AC[0-9]+|feat_search_ac[0-9]+" crates ui/src | sort -u` lists AC1–AC25; the same for FEAT-IMPORT-RULES AC1–AC17. Fill any gap before going on.
- [ ] **Step 2: Run the full gates once:** `just check`, then `just perf`. (No `just e2e`: paused.) Fix any failure at its cause, rerun the targeted checks, then the failing gate once.
- [ ] **Step 3: Set both specs to `implemented`** in front matter and `specs/index.md`; Prettier on the three files.
- [ ] **Step 4: Commit** `FEAT-SEARCH, FEAT-IMPORT-RULES: implemented`.
- [ ] **Step 5: Change description** lists: both spec IDs and every criterion with its test names; the new dependency `icu_collator` and why; the Task 1 spec edits; decisions 1–24 for review; any e2e type fix; the perf timings from Task 12.
