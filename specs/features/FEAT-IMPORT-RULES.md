---
id: FEAT-IMPORT-RULES
title: Suggest categories for imported transactions, learned from past transactions
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-ACCOUNT,
    DOM-TRANSACTION,
    DOM-HISTORY,
    DOM-DATA-MODEL,
    NFR-I18N,
    NFR-PERFORMANCE,
    NFR-SECURITY,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    FEAT-REGISTER,
    FEAT-SEARCH,
    FEAT-IMPORT-BANK,
    FEAT-IMPORT-CSV,
  ]
---

## Summary

When a statement is imported, KuduCash suggests a category for every **New** line, learned
from how the user categorised similar transactions before. There are no rules to write
or maintain: the book's own history is what KuduCash learns from, so a correction in the
register or an undo counts the next time. Each suggestion has a **confidence**. A
confident suggestion makes the line ready to import right away; a less confident one is
filled in but waits for the user to accept it; with too little evidence the category
stays empty. A 200-line statement of everyday payments goes in with a quick look and a
few decisions instead of 200.

## Context & motivation

README goal: "Everyday tasks (entering a transaction, categorising an import, reconciling
a statement) take few steps." FEAT-IMPORT-BANK leaves every New line's category empty
and was built so that this spec can fill that column without changing the flow
(FEAT-IMPORT-BANK, Context and 5.3).

GnuCash offers two ways to categorise imports:

- **Bayesian matching:** descriptions and memos are split into words, and for each word
  GnuCash counts which account the imported transaction went to. The counts are stored
  in the book (`import-map-bayes`) and only grow from imports, so recategorising a
  transaction in the register later teaches nothing, and the probabilities it computes
  are close to 0 or 1 even on weak evidence.
- **Non-Bayesian matching:** exact text-to-account entries learned from imports.

KuduCash does neither. It looks at the most similar **past transactions in the book**,
whether they were imported, typed in or brought over from GnuCash, and lets them vote.
Nothing is stored apart from a text index, so the suggestions always follow the book as
it is now. The confidence is the winning category's share of the vote, so a threshold
like 0.85 means roughly what it says.

The spec ID keeps its original name (`RULES`) because IDs are never changed; this spec
deliberately has no rules (resolved question 1).

## User stories

- As a user importing a statement, I want lines like ones I've categorised before to come
  with their category already set, so that I only decide the new and unusual ones.
- As a user, I want KuduCash to fill in only what it is sure about and ask me about the
  rest, so that a wrong guess doesn't slip into my books unseen.
- As a user, I want to see at a glance which categories KuduCash chose, and to review them
  together before importing.
- As a user who recategorises a transaction, I want later suggestions to follow my
  correction without maintaining any rules.
- As a user switching from GnuCash, I want suggestions from the first statement on,
  based on the history I brought over.

## Behaviour

### 1. What KuduCash learns from

1. **Past transactions** are all transactions in the book that are not voided and have
   exactly two splits. Transactions with three or more splits are left out, because they
   don't have one category. Upcoming transactions (post date after today) count like any
   other.
2. **The category of a past transaction,** for a given target account (FEAT-IMPORT-BANK
   1.1):
   - if one of its splits is in the target account: the account of the other split;
   - otherwise, if exactly one of its splits is in a category (an Income or Expense
     account): that category;
   - otherwise (a transfer between two other accounts) the transaction doesn't take
     part.

   For example, importing into Checking: "REWE Markt" Checking → Groceries gives
   Groceries; "REWE Markt" Credit card → Groceries gives Groceries; "Sparplan"
   Checking → Savings gives Savings; "Sparplan" Savings → Brokerage takes no part.
   Importing into Credit card: "Kreditkarte" Checking → Credit card gives Checking.

3. **Learning is always current.** The suggestions are computed from the book as it is
   when the statement is read. A recategorisation in the register, an undo, a deleted
   transaction or an imported GnuCash book counts at the next suggestion. Nothing about
   suggestions is written to the book or its history.

### 2. Comparing texts

1. **The text of a past transaction** is its description followed by the first line of
   its notes. **The text of an import candidate** is its description followed by its
   payment text (FEAT-IMPORT-BANK 4.3, 4.4). Both use the same parts, because an
   imported payment text becomes the first line of the notes (FEAT-IMPORT-BANK 7.1).
2. **Normalisation:** the text is folded with the case- and accent-insensitive
   normalisation of NFR-I18N 8.3. Then every character that is not a letter (digits,
   punctuation, symbols) becomes a space, so store numbers, dates and references don't
   count ("REWE MARKT 4711" and "REWE Markt 0815" compare as equal). Runs of spaces
   become one, and the text is trimmed.
3. **Trigrams:** each word of the normalised text is padded with two spaces in front and
   one behind, and every run of three consecutive characters is a trigram ("rewe" →
   `"  r"`, `" re"`, `"rew"`, `"ewe"`, `"we "`). The trigrams of a text are the set of
   the trigrams of its words.
4. **Similarity** of two texts is the number of trigrams they share divided by the number
   of distinct trigrams in either (Jaccard), from 0 (nothing shared) to 1 (the same
   trigrams). A text that is empty after normalisation has similarity 0 to everything.
   Examples:

   | Text A                 | Text B                 | Similarity |
   | ---------------------- | ---------------------- | ---------- |
   | REWE Markt 4711 Berlin | REWE MARKT 0815 BERLIN | 1          |
   | REWE MARKT             | REWE Markt GmbH        | 11/16      |
   | REWE Markt Berlin      | REWE Markt Hamburg     | 11/26      |
   | REWE Markt             | REWE City              | 5/16       |
   | REWE Markt             | REEW City              | 2/19       |
   | REWE Markt             | ARAL Tankstelle        | 0          |

5. The amount, the date and the number of a line are **not** compared: payments to the
   same shop vary widely in amount and belong in the same category (resolved question 6).

### 3. The vote

1. **Neighbours:** of all past transactions that take part (1.2), those with a
   similarity of at least **0.3** to the line's text are candidates. The **10** with the
   highest similarity are the line's neighbours; among equal similarities the newer post
   date wins, then the later `entered_at`, then the higher transaction id. So with many
   identical texts, the most recent ones vote.
2. **Weights:** each neighbour votes for its category (1.2) with its similarity as
   weight. A category's **weight** is the sum of its neighbours' weights.
3. **Offered categories:** only an account that the review's Category field offers
   (FEAT-IMPORT-BANK 5.3: in the target account's currency, not a placeholder, not the
   target account) can be suggested. Neighbours voting for any other account still count
   in the total weight, so a history pointing to a category that can't be used any more
   lowers the confidence instead of being ignored.
4. **Suggestion:** the offered category with the highest weight. On equal weight, the
   category of the highest-ranked neighbour (3.1) among them.
5. **Confidence** = the suggestion's weight ÷ (the sum of all neighbours' weights +
   **1**). The added 1 is the weight of "don't know": a few weak neighbours give a low
   confidence even when they agree, and many close neighbours give a high one. Examples:

   | Neighbours                                       | Confidence           |
   | ------------------------------------------------ | -------------------- |
   | 10 identical texts, all Groceries                | 10/11 ≈ 0.91         |
   | 3 identical texts, all Groceries                 | 3/4 = 0.75           |
   | 6 identical texts Groceries, 4 Household         | 6/11 ≈ 0.55          |
   | 10 at similarity 11/26 ("…Berlin" vs "…Hamburg") | 4.23/5.23 ≈ 0.81     |
   | 1 at similarity 5/16, Groceries                  | 0.3125/1.3125 ≈ 0.24 |
   | none                                             | no suggestion        |

6. **Exact comparison:** confidences are compared with the thresholds of section 4
   exactly, without rounding: 0.85 itself is confident.

### 4. In the review

1. **Which lines:** only **New** lines get a suggestion. Match, Already imported,
   Skipped and Problem lines don't (FEAT-IMPORT-BANK 5.2).
2. **Thresholds:**
   - **Confident** (confidence ≥ **0.85**): the Category field shows the suggestion with
     the marker "Suggested", and the line is **ready** to import.
   - **To check** (≥ **0.4** and < 0.85): the Category field shows the suggestion with
     the marker "Check", and the line is **not ready** until the user accepts it or
     chooses a category.
   - **No suggestion** (< 0.4, or no neighbours): the field stays empty, as before.
3. **Markers** pair the `sparkles` icon with text ("Suggested", "Check") and never rely
   on colour (UX-PRINCIPLES P10). Screen readers hear "Groceries, suggested" or
   "Groceries, suggested, check".
4. **Accept suggestion** (`import.acceptSuggestion`, `A`) on the selected lines turns
   every suggestion among them into the user's choice: the marker disappears and the
   line is ready.
   Next to the marker, two icon buttons do the same for that line alone:
   **Accept suggestion** (`check` icon, same effect as `A`) and **Clear suggestion**
   (`x` icon, same effect as emptying the field: the suggestion and the marker go and the
   line needs a category). Both buttons have the line in their accessible name, are
   reachable with Tab, and act without selecting or opening the line. Afterwards the focus
   is on the line's Category field.
5. **The user's choice always wins.** Choosing a category in the field, **Set
   category…** on a selection, or clearing the field replaces the suggestion and removes
   the marker. A suggestion never replaces a category the user chose.
6. **Filters** (FEAT-IMPORT-BANK 5.5): **Needs a category** lists New lines without a
   category or with a suggestion to check. A new filter **Suggested** lists the lines
   whose category is still a suggestion (Suggested or Check), with its count, so that
   the user can review them together before importing.
7. **Summary bar** (FEAT-IMPORT-BANK 5.6) adds "{n} categories suggested, {m} to check"
   when n > 0.
8. **When suggestions are computed:** once, when the file is read and matched, as part
   of that step and its progress and **Cancel** (FEAT-IMPORT-BANK 2.2). They are not
   recomputed while the user works, so the table doesn't change under them. Lines saved
   by **Import ready lines** don't change the suggestions of the lines left. When the
   statement is matched again because the book changed (FEAT-IMPORT-BANK 7.4), the
   suggestions of lines whose category is still a suggestion are computed again; the
   user's choices are kept.
9. **Saving** is unchanged (FEAT-IMPORT-BANK 7): a ready line with a suggested category is
   saved like one whose category the user chose. Whether a category was suggested is not
   stored.
10. **CSV import** (FEAT-IMPORT-CSV) uses the same review and gets the same suggestions.

### 5. Constants

The behaviour above uses these fixed values. They aren't preferences. They are first
estimates and may be adjusted later against a synthetic sample book (resolved question
9); such a change updates this table and the criteria that depend on it.

| Constant                             | Value |
| ------------------------------------ | ----- |
| Minimum similarity to be a neighbour | 0.3   |
| Number of neighbours                 | 10    |
| Weight of "don't know"               | 1     |
| Confidence for a ready suggestion    | 0.85  |
| Confidence for a suggestion to check | 0.4   |

### 6. Core, storage and performance

1. The suggestions are computed in the core and returned with the review's candidates.
   The UI does no similarity, voting or thresholding (CLAUDE.md §5.4). Each New
   candidate carries its suggested category, if any, and whether it is confident or to
   check. The confidence itself isn't shown in the UI.
2. **One text index for search and suggestions:** neighbours are found through the text
   index of FEAT-SEARCH 8.3, which is built over trigrams so that it serves both the
   search's part-of-word and close matching and the similarity of section 2. There is
   one index, not two.
3. The index is derived data (DOM-DATA-MODEL 3, amended in section 8): it is maintained
   in the same SQL transaction as every change to a transaction, so the suggestions
   after an undo or an edit are never stale, and it can be rebuilt from the book at any
   time.
4. **Speed:** as a guide, suggestions for a 500-line statement over the reference book
   (NFR-PERFORMANCE 1.1) take about 2 s. Like the rest of an import, this is a long
   operation without a tested budget (NFR-PERFORMANCE 2.2) and adds no hot-path test.
5. **Privacy:** everything is computed on the device or the user's own server. Nothing is
   sent anywhere, and no description, payment text or category of a line is logged
   (NFR-SECURITY).

### 7. Commands

| Id                        | Label             | Shortcut | Context                                          |
| ------------------------- | ----------------- | -------- | ------------------------------------------------ |
| `import.acceptSuggestion` | Accept suggestion | `A`      | Review, lines with a suggested category selected |

`A` is free in the review; the app shell uses it only after `G` (UX-APP-SHELL 7).

### 8. Amendments to other specs

Applied with the acceptance of this spec; pre-MVP, the schema is edited in place without
a migration.

1. **FEAT-IMPORT-BANK:**
   - Context: "Until FEAT-IMPORT-RULES exists, KuduCash does not guess categories…" is
     replaced by a reference to this spec.
   - 5.2 **New:** "Needs a category before it can be imported, unless its category was
     suggested with confidence (FEAT-IMPORT-RULES 4.2)."
   - 5.3: "**Every New line starts empty**; KuduCash makes no suggestion." becomes "A New
     line starts with the category suggested by FEAT-IMPORT-RULES, or empty."
   - 5.5 gains the **Suggested** filter, 5.6 the suggestion count, 7.4 the recomputation
     of 4.8, and section 11 the command of section 7.
   - FEAT-IMPORT-BANK-AC12 still holds as written in a book without past transactions;
     its test uses such a book. FEAT-IMPORT-BANK stays `implemented`: its criteria don't
     change, and the new behaviour is covered by the criteria below.
2. **DOM-DATA-MODEL 3** gains rule 5: "**Text index:** a trigram index over each
   transaction's description, number and notes, used by FEAT-SEARCH and
   FEAT-IMPORT-RULES. It is maintained by the storage layer in the same SQL transaction
   as every change to a transaction."
3. **Glossary:** _Category suggestion_: a category proposed for an import candidate,
   learned from past transactions (`CategorySuggestion`, UI: "Suggested"); _Confidence_:
   how sure a category suggestion is, from 0 to 1 (`confidence`, not shown in the UI).

## Acceptance criteria

The books below use Checking (bank, EUR), Credit card (credit_card, EUR), Savings (bank,
EUR), Brokerage (bank, EUR), Groceries and Household (Expense, EUR) unless stated
otherwise. "Past" transactions have two splits, are not voided, and are dated before
the statement. A statement line has the given description and an empty payment text
unless stated otherwise.

- **FEAT-IMPORT-RULES-AC1**: Given 12 past transactions "REWE Markt" Checking →
  Groceries, when a statement for Checking with the New line "REWE MARKT" is read, then
  the line's category is Groceries with the marker "Suggested", and the line counts in
  "Ready to import" (confidence 10/11).
- **FEAT-IMPORT-RULES-AC2**: Given 10 past transactions "REWE Markt 4711 Berlin" Checking
  → Groceries, when the line "REWE MARKT 0815 BERLIN" is read, then Groceries is
  suggested and ready (digits are ignored, similarity 1).
- **FEAT-IMPORT-RULES-AC3**: Given 3 past transactions "REWE Markt" Checking → Groceries,
  when the line "REWE Markt" is read, then Groceries is shown with the marker "Check",
  the line is not ready, and it is listed under Needs a category. When **Accept
  suggestion** is used on it, then the marker disappears and the line is ready.
- **FEAT-IMPORT-RULES-AC4**: Given 10 past transactions "REWE Markt Berlin" Checking →
  Groceries, when the line "REWE Markt Hamburg" is read, then Groceries is suggested to
  check (confidence (10 × 11/26) ÷ (10 × 11/26 + 1) ≈ 0.81). Given 10 past transactions
  "REWE City" → Groceries, when "REWE Markt" is read, then Groceries is suggested to
  check (≈ 0.76).
- **FEAT-IMPORT-RULES-AC5**: Given 1 past transaction "REWE City" Checking → Groceries,
  when the line "REWE Markt" is read, then its category stays empty (confidence ≈ 0.24).
  Given 10 past transactions "REWE Markt" → Groceries, when the line "REEW City" is
  read, then its category stays empty (similarity 2/19, below 0.3, so no neighbours).
- **FEAT-IMPORT-RULES-AC6**: Given past transactions "dm drogerie" Checking → Groceries
  (6) and Checking → Household (4), when "dm drogerie" is read, then Groceries is
  suggested to check (6/11). Given 5 to Groceries and 5 to Household, the newest being
  Household, then Household is suggested to check (5/11, the tie goes to the
  highest-ranked neighbour).
- **FEAT-IMPORT-RULES-AC7**: Given 12 past transactions "REWE Markt" Checking → Groceries,
  when the newest is recategorised to Household in the register and the statement is
  read again, then Groceries is suggested to check (9/11). When that change is undone
  and the statement is read again, then Groceries is suggested and ready (10/11).
- **FEAT-IMPORT-RULES-AC8**: Importing into Checking: given 10 past "REWE Markt"
  Credit card → Groceries, then "REWE Markt" gets Groceries, ready. Given 10 past
  "Sparplan" Checking → Savings, then "Sparplan" gets Savings, ready. Given only 10 past
  "Sparplan" Savings → Brokerage, then "Sparplan" gets no suggestion. Importing into
  Credit card: given 10 past "Kreditkarte" Checking → Credit card, then "Kreditkarte"
  gets Checking, ready.
- **FEAT-IMPORT-RULES-AC9**: Given 10 past "REWE Markt" transactions with three splits
  (Checking → Groceries and Household), and 10 voided "REWE Markt" Checking → Groceries,
  when "REWE Markt" is read, then it gets no suggestion.
- **FEAT-IMPORT-RULES-AC10**: Given past "Amazon" transactions Checking → Shopping (8,
  older) and Checking → Household (2, newest), and Shopping is now a placeholder, when
  "Amazon" is read, then its category stays empty (Household 2/11; Shopping isn't
  offered but counts in the total). Given instead that Shopping is in USD, then the
  same.
- **FEAT-IMPORT-RULES-AC11**: Given the suggestions of AC1 and AC3 in one review, when
  the user chooses Household for the AC1 line and uses **Set category…** with
  Household on the AC3 line, then both show Household without a marker. When the book
  changes so that the statement is matched again (FEAT-IMPORT-BANK 7.4), then both keep
  Household, and a line whose category is still a suggestion gets the newly computed
  one. Clearing a suggested category leaves the field empty and the line not ready.
- **FEAT-IMPORT-RULES-AC12**: Given a review with 3 confident suggestions, 2 to check and
  1 line without, then the **Suggested** filter shows 5, **Needs a category** shows 3,
  and the summary bar reads "5 categories suggested, 2 to check". After **Import ready
  lines**, the remaining lines keep their suggestions unchanged.
- **FEAT-IMPORT-RULES-AC13**: Given a statement line that is a Match, one that is Already
  imported and one that is a Problem, each with a text that has confident neighbours,
  then none of them gets a suggestion. Given a New line whose description and payment
  text contain no letters ("4711 / 0815"), then it gets no suggestion.
- **FEAT-IMPORT-RULES-AC14**: Given the book of AC1, when a CSV statement (FEAT-IMPORT-CSV)
  with the line "REWE MARKT" is read for Checking, then Groceries is suggested and ready.
- **FEAT-IMPORT-RULES-AC15**: Given a confident and a to-check suggestion, then each
  marker has the icon and its text, screen readers announce "Groceries, suggested" and
  "Groceries, suggested, check", **Accept suggestion** is reachable with `A`, in the
  palette and in the row's context menu, and it works on a multi-selection.
- **FEAT-IMPORT-RULES-AC16**: Given the book of AC1 and a line with the payment text
  "REWE SAGT DANKE 4711" and the description "REWE Markt", then the line's text compared
  is "rewe markt rewe sagt danke", and the past transactions' texts include the first
  line of their notes. Given the same line imported, then the saved transaction's notes
  and splits are exactly those of FEAT-IMPORT-BANK 7.1, and the change history has no
  entry about suggestions.
- **FEAT-IMPORT-RULES-AC17**: Given an import in progress, then no request leaves the
  device or the user's server for the suggestions, and the logs of the import contain no
  description, payment text or category name.
- **FEAT-IMPORT-RULES-AC18**: Given a line with a to-check suggestion, then its Category
  cell has the buttons **Accept suggestion** and **Clear suggestion** next to the marker.
  When the user activates the first (click, or Tab to it and Enter), then the marker and
  the buttons disappear, the category stays, the line is ready, and the focus is on the
  line's Category field. When the user activates the second, then the category and the
  marker disappear, the line needs a category, and the focus is on the Category field.
  Activating a button doesn't open the line's details. A line without a suggestion has
  neither button.

## UX notes

- Copy (English source): "Suggested", "Check", "Accept suggestion", "Clear suggestion", "{n} categories
  suggested, {m} to check" (with plural forms), filter "Suggested"; screen-reader text
  "{category}, suggested" and "{category}, suggested, check".
- **Category cell** (illustrative):

  ```
  Status  Date        Description          Category                     Amount
  New     03.11.2026  REWE Markt GmbH      Groceries   ✦ Suggested      −42.50
  New     04.11.2026  dm drogerie          Groceries   ✦ Check          −12.95
  New     05.11.2026  Fahrradladen Kiez    [Choose a category…]          −89.00
  ```

  The marker is an `KBadge` with a neutral tone and the `sparkles` icon; "Check" doesn't
  use a warning colour, because a suggestion to check isn't an error.

- **Keyboard:** `A` accepts the suggestions of the selected lines; `K` (Set category…)
  overrides them. The review's filter bar lists Suggested after Needs a category.
- **Empty and first-use states:** a book without past transactions gives no suggestions,
  and the review looks exactly as in FEAT-IMPORT-BANK. No message explains this.
- **Large data:** suggestions are computed with the reading and matching step and share
  its progress and **Cancel**.

## Out of scope

- Rules written or edited by the user, and a list of what KuduCash has learned.
- Changing the thresholds or the other constants as a preference.
- Explaining a suggestion (which past transactions voted).
- Suggesting a category while typing in the register (QuickFill stays as in
  FEAT-REGISTER 6), and suggesting several splits for one line.
- Using the amount, the date or the bank account of the counterparty for suggestions.
- Learning from the review itself before **Import ready lines** (a category chosen for
  one line doesn't change the suggestions of the others).
- Importing GnuCash's Bayesian or non-Bayesian import maps (FEAT-IMPORT-GNUCASH); the
  history they were learned from is already in the book.

## Open questions

None.

## Resolved questions

1. **A rules engine?** (Decision: no. Categories are learned from past transactions;
   the user maintains nothing.)
   _Decided_
2. **Do suggestions need confirmation?** (Decision: suggestions are confirmed by the
   user, except confident ones, which make the line ready right away.)
   _Decided_
3. **When is a suggestion confident?** (Decision: the method gives a confidence score
   from 0 to 1, and fixed thresholds decide, e.g. confident from 0.85; no hand-written
   conditions.)
   _Decided_
4. **Explaining a suggestion** ("14 of 15 earlier payments to REWE")? (Decision: not
   needed.)
   _Decided_
5. **The method.** Counting words per category (GnuCash's Bayesian matching), the most
   similar past transactions voting (nearest neighbours), or a trained model stored in
   the book? (Decision: nearest neighbours, weighted by similarity. Its confidence is an
   honest share of the vote, it needs no stored model that could become stale after an
   edit or undo, and it is deterministic, so it can be tested with exact numbers. A
   cloud service is ruled out by CLAUDE.md §5.3.)
   _Decided_
6. **The amount as a signal?** (Decision: no. Payments to the same shop range from €10
   to €120 and belong in the same category; only text is compared.)
   _Decided_
7. **One index with search.** (Decision: the trigram index serves both FEAT-SEARCH and
   this spec, and FEAT-SEARCH gains close matching based on it; see FEAT-SEARCH 3.8.)
   _Decided_
8. **"Don't know" weight.** Without it, a few distant neighbours that agree would give a
   confidence of 1. (Decision: a fixed weight of 1 is added to the total, section 3.5.)
   _Decided_
9. **Tuning the constants.** The constants of section 5 are first estimates. (Proposal:
   check them against a synthetic sample book of a year of everyday payments, measuring
   how many lines become ready and how many of those are wrong, and adjust section 5
   and the criteria.)
   _Proposal accepted, but not as a condition for acceptance: the spec is accepted with
   these constants, and they are adjusted later if necessary._
10. **Turning suggestions off.** Should there be a preference to switch suggestions off?
    (Proposal: no. A confident suggestion is visible, filterable and changed with one
    action, and an empty book makes none.)
    _Proposal accepted_
