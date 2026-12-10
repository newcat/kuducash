# M9 Bank statement import: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A user imports an OFX, QFX or CAMT.053 statement into an account of an open book, on desktop and in web mode. They review every line as New, Match, Already imported, Skipped or Problem, give categories, choose per match, and save the ready lines as one undoable change. Importing the same statement again adds nothing twice.

**Architecture:**

- **New crate `ocash-import-bank`** (ADR 0012 row `ocash-import-*`). It detects the format from the content, reads OFX 1.x (SGML), OFX 2.x (XML), QFX and CAMT.053 (001.02–001.13) safely, and returns a raw, format-neutral `RawStatementFile`. It does no accounting: no scale checks, no matching.
- **`ocash-app` gets a module `statement/`**: the `StatementReader` port and raw model, `to_candidates` (raw line → `ImportCandidate`: sign, scale, date range, texts), pure matching (`match_lines`), the review state (`StatementReview`), the per-transport registry `StatementSources`, and the command `BookSession::import_bank_file`. Undo is the generic undo of DOM-HISTORY: the command records ordinary `Change`s.
- **The review lives in the core, not in the UI.** The transport's `StatementSources` keeps the parsed statement, the matches and the user's decisions, per window (desktop) or session (web), never in the book (§2.5). The UI pages through lines and sends decisions. Counts, ready lines, money in/out and the closing-balance check all come from the core (AGENTS.md §5.4). A 10,000-line statement never travels in one response.
- **Transports.** The statement operations are `lifecycle` scope, because they need both the transport's `StatementSources` and the caller's `BookHandle`. Both transports call one shared helper, `ocash_api::statement::statement_call`. Desktop registers a chosen path with `statement_source_from_path`. Web mode reuses `POST /api/v1/upload` with the header `X-Ocash-Upload-Kind: statement` (ADR 0012, Consequences: "FEAT-IMPORT-BANK reuses import sources and the upload route").
- **UI.** A new feature folder `ui/src/features/import-bank/`, at route `/accounts/:accountId/import`, built like the reconcile view.

**Tech Stack:** Rust (existing workspace), Vue 3 + TS. **No new dependencies:**

- `quick-xml` (already in the workspace) reads XML.
- The OFX 1.x SGML reader is hand-written (about 200 lines).
- Windows-1252 and ISO-8859-1 are decoded with a 32-entry table, so `encoding_rs` isn't needed.

**Spec:** `specs/features/FEAT-IMPORT-BANK.md` (accepted), all sections, AC1–AC31. Read it together with:

- DOM-TRANSACTION rules 1, 2 (`bank_ref`), 9 and 13;
- DOM-ACCOUNT rule 1 (`statement_ref`);
- DOM-DATA-MODEL 2.4 and 2.6;
- DOM-HISTORY rules 2, 9 and AC9;
- FEAT-IMPORT-GNUCASH 5.7, 6.2 and AC32;
- FEAT-REGISTER 4, 5.2 item 4 and 12.1;
- FEAT-RECONCILE 1;
- ADR 0012;
- NFR-SECURITY 9;
- NFR-PERFORMANCE 2.2;
- NFR-I18N 8.3;
- UX-PRINCIPLES P3, P6 and P8.

The spec's amendments to the glossary, DOM-TRANSACTION, DOM-ACCOUNT and DOM-DATA-MODEL are already applied to the specs, but not to the code.

## Prerequisites (state on 2026-12-10)

| Prerequisite                                                   | State                                                                                                                                                                                                           |
| -------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Every `depends_on` spec is built                               | Yes. FEAT-IMPORT-GNUCASH went back to `accepted` only for the `online_id → bank_ref` amendment (Task 3). NFR-PERFORMANCE is `accepted`, and its hot-path harness exists.                                        |
| Import sources, `ImportJob`, the upload route, pending imports | Exist (M8): `ocash-app/src/import/`, `apps/server/src/upload.rs`.                                                                                                                                               |
| Generic undo of `Change` lists, `Origin::Import(String)`       | Exist.                                                                                                                                                                                                          |
| Multi-select in `OTable`                                       | **Missing.** `OTable` has single selection only (`selected: string \| null`). §5.4 needs `Shift`+arrows, `Space` and `Ctrl`/`Cmd`+click. Task 16 adds an opt-in mode and amends UX-DESIGN-SYSTEM (Q2, settled). |
| Overview empty state (FEAT-OVERVIEW 5.1)                       | **Not built.** `OverviewView.vue` is a stub. That entry point comes with FEAT-OVERVIEW; this plan builds the other entry points of §1.                                                                          |

## Global Constraints

- Limits: file **64 MiB**, **100,000** lines per statement (constants `MAX_STATEMENT_BYTES`, `MAX_STATEMENT_LINES`). Over either limit: `import.too_large`, "This file is too large to import."
- Match window: **±7 days** (constant `MATCH_WINDOW_DAYS`). Description words: at least **3** letters.
- Field limits: `bank_ref` 1–255, `statement_ref` 0–64 (empty means none), description 500, number 32, memo 500.
- Eligible targets: non-placeholder accounts of kind `Bank`, `Cash`, `CreditCard` or `Loan`, whose commodity is a currency. Copy for the rest: "Statements can be imported only into bank, cash, card and loan accounts in a currency."
- Amounts are debit-positive from the target account (DOM-TRANSACTION rule 9). OFX `TRNAMT` is used as written. CAMT `CRDT` → +, `DBIT` → −.
- Dates are the calendar date as written: OFX takes the first 8 digits of `DTPOSTED`. Never the machine's time zone. Valid range **1900-01-01..=9999-12-31**.
- History: command `import_bank_file`, origin `Origin::Import("ofx")` (OFX 1.x, 2.x and QFX) or `Origin::Import("camt053")`, summary key `history.import_bank_file` `{count, account, matched}` → "Imported {count} transactions into {account}, matched {matched}".
- No file content in logs or error messages: names, payment texts, amounts, IBANs, account ids and file names. Logs carry counts, phases and codes only. `Debug` of every new type that holds file content redacts it, as `Split`'s `Debug` does.
- XML and SGML readers refuse DTDs and entity declarations, fetch nothing, and limit nesting depth to **64**.
- Money is `Decimal` in Rust and a string in JSON and TS. Never a JS `number`.
- Copy: the exact English strings of the spec's UX notes and behaviour sections, in the i18n catalogs (`en`, plus the other catalogs the i18n check requires).

## Decisions this plan makes (raise any you disagree with at review)

1. **Eligibility follows the kind list of §1.3, not `reconcilable()`.** FEAT-RECONCILE 1.1 allows every Asset or Liability account in a currency, including `Investment`, `Receivable`, `Payable` and `Other` kinds. AC1 needs an `investment` account to be refused. A new `statement_eligible(account, commodity)` in `ocash-app/src/statement/mod.rs` uses the kind list, and the UI mirrors it as `reconcilable` is mirrored today. Task 1 removes the reference to FEAT-RECONCILE from §1.3 (Q1, settled).
2. **A malformed date or amount makes the whole file unreadable** (`import.unreadable`). It isn't a line Problem. §4.8 names only too many decimals and an out-of-range date as Problems. Both of those are read fine and then checked in `to_candidates`.
3. **The full text of a shortened field** goes to the notes as "{field} in the statement: {text}" (catalog text, labels "Description", "Number" and "Memo"), modelled on FEAT-IMPORT-GNUCASH 5.7. The spec says "as in FEAT-IMPORT-GNUCASH 5.7" without its own copy.
4. **"All" hides Already imported lines.** The spec says Already imported lines are "filtered away by default". The filter "All" shows and counts every line except Already imported ones. The filter "Already imported" shows those.
5. **After a partial import, the imported lines become Already imported in the review.** Their transactions' splits are excluded from matching the remaining lines (`StatementReview::created_splits`). Without that, a CAMT line without a reference could be "matched" to the transaction the same review just created for its twin.
6. **"{n} left"** counts the New lines that weren't imported. Skipped, Problem and Already imported lines don't count.
7. **Closing-balance figure** (§5.6), computed in the core as `own_balance_as_of(account, D)` plus:
   - every ready New line dated ≤ D;
   - for every ready Use-the-bank's match whose date moves across D: + its amount if the line date is ≤ D and the existing date is > D, and − its amount in the opposite case;
   - nothing for Keep mine.

   Both figures are shown in plain sign (`plain_display`).

8. **Staleness check (§7.4).** The review keeps a snapshot (`Transaction`) of every matched transaction. `import_bank_file` compares each snapshot with the stored transaction inside the write. It also checks that no split in the account already carries the `bank_ref` of a ready New line, unless the user included that line by hand (§6.1 lets them). Any difference refuses the whole command with `import.statement_changed`. The registry then matches again and keeps every category, skip and choice whose line still allows it.
9. **Statement sources per owner:** at most **2** per window or web session, and more is refused with `import.busy`. A source remembers the `BookId` it was opened for, and is `import.source_gone` on any other book. Locking, closing the window, switching books or ending the session discards the owner's sources. An uploaded file is deleted with its source (§9.1, AC26).
10. **Line ids** are the line's index in file order (`LineId(u32)`). Table order is (date, file order).
11. **Description criterion (§6.3).** Words are runs of letters in `search_key(text)`; digits and punctuation separate words. The criterion matches if the two texts share a word of ≥ 3 letters, or if one `search_key` contains the other (both non-empty). The core returns the shared word as char ranges in both original texts, for highlighting.

## Settled questions

Both questions were settled on 2026-12-10, with the proposals accepted.

- **Q1: Eligible accounts in §1.3.** §1.3 said "the ones that can be reconciled … (FEAT-RECONCILE)" and then listed kinds that are narrower than FEAT-RECONCILE 1.1. _Decision: the kind list holds (decision 1, AC1); §1.3 drops the reference to FEAT-RECONCILE._ Task 1 edits §1.3 to "non-placeholder accounts of kind `bank`, `cash`, `credit_card` or `loan`, in a currency" and records the question under the spec's Resolved questions with "_Proposal accepted_".
- **Q2: Multi-select in `OTable`.** Multi-select is a design-system change, and AGENTS.md §5.4 says new patterns are proposed as `UX-` specs. _Decision: no separate `UX-` spec. `OTable` gets an opt-in `selection="multiple"` mode with exactly the keys of FEAT-IMPORT-BANK 5.4 (`Shift`+arrows, `Space`, `Ctrl`/`Cmd`+click), recorded as an amendment to UX-DESIGN-SYSTEM's `OTable` entry._ Task 16 does both. Single selection stays the default, so existing tables don't change.

## Review Focus

1. **OFX 1.x leaf elements that are closed, unclosed or mixed in one file, with `&amp;` and `&lt;` in `NAME`.** Some banks close some elements and not others. The reader must give the same text either way and decode the five SGML entities. Tested in Task 6.
2. **OFX `TRNAMT` with a comma decimal separator (`-42,50`) or a leading `+`.** Both occur in European OFX exports. The plan accepts `+` and refuses a comma as unreadable. A silent misread such as `-4250` would be a wrong balance. Tested in Task 6.
3. **A Match whose existing transaction has two splits in the target account** (a transfer between two sub-lines of the same account). Keep mine and Use the bank's must change only the matched split, not both. Tested in Task 11.
4. **Re-matching after a refused import with the review's own created splits present** (decision 5): a line imported in portion 1 must never be proposed as a match for a line of portion 2. Tested in Task 10.
5. **A credit card statement where the closing balance is owed money.** The summary must show both figures in the same plain sign. Otherwise "1,234.56" next to "−1,234.56" looks like a large difference. Tested in Task 10.

### Acceptance criteria per task

| Task | Criteria (core / transport / UI part)                                                             |
| ---- | ------------------------------------------------------------------------------------------------- |
| 1    | AC31 core (edit keeps, duplicate and QuickFill don't copy), data model of §10.1–10.3              |
| 2    | AC1 core (eligibility)                                                                            |
| 3    | FEAT-IMPORT-GNUCASH AC32 (first half)                                                             |
| 4    | AC4 (sign stays), AC6 (whitespace, fallback), AC7 (batch), AC8 (problems, counts)                 |
| 5    | AC3 core, AC28 core (DTD, size)                                                                   |
| 6    | AC2 (OFX 1.x, 2.x, QFX), AC4 OFX, AC5 OFX, AC6 OFX, AC10 core, AC27 input                         |
| 7    | AC2 (CAMT .02/.08/.13), AC4 CAMT, AC5 CAMT, AC6 CAMT, AC7 input, AC8 pending, AC25 input          |
| 8    | AC14 core, AC15, AC16, AC17, AC22 core, AC27 core                                                 |
| 9    | (store queries for 8 and 10)                                                                      |
| 10   | AC9, AC10, AC11, AC12, AC25 core, AC27 include                                                    |
| 11   | AC13, AC14, AC18, AC19, AC20, AC21, AC22, AC23, AC24 core, FEAT-IMPORT-GNUCASH AC32 (second half) |
| 12   | API for all, AC29 core                                                                            |
| 13   | AC1 desktop and web, AC26 web, AC28 logs                                                          |
| 14   | AC1 UI, AC11 UI                                                                                   |
| 15   | AC3 UI, AC9 UI, AC10 UI                                                                           |
| 16   | AC12 UI, AC25 UI, AC27 UI                                                                         |
| 17   | AC15 UI, AC17 UI, AC20 UI                                                                         |
| 18   | AC13 UI, AC23 UI, AC24 UI, AC26 UI, §10.3 account field                                           |
| 19   | AC29, AC30, AC26 and AC28 end-to-end, spec status                                                 |

---

### Task 1: `bank_ref` on splits and `statement_ref` on accounts

**Files:**

- Modify: `crates/ocash-domain/src/transaction/{model.rs,validate.rs}`, `crates/ocash-domain/src/account/model.rs`
- Modify: `crates/ocash-storage-sqlite/src/{schema.rs,repo/transaction.rs,repo/account.rs,history_json.rs,codec.rs}` (wherever split and account columns are mapped)
- Modify: `crates/ocash-app/src/commands/transaction.rs` (`build_transaction`), `crates/ocash-app/src/session.rs` (`AccountDraft`), `crates/ocash-app/src/commands/account.rs`
- Modify: `crates/ocash-api/src/dto/{transaction.rs,account.rs}`, then `just gen`
- Modify: `specs/features/FEAT-IMPORT-BANK.md` (§1.3 wording and a Resolved question, Q1)
- Test: `crates/ocash-domain` unit tests, `crates/ocash-storage-sqlite/tests/repo.rs`, `crates/ocash-app/tests/transactions.rs`, `crates/ocash-app/tests/accounts.rs`

**Interfaces:**

- Produces:
  - `Split.bank_ref: Option<String>`;
  - `Account.statement_ref: Option<String>`;
  - `TransactionError::BankRefLength` (code `transaction.bank_ref_length`) for empty or > 255 chars;
  - `AccountError::StatementRefTooLong` for > 64 chars;
  - `AccountDraft.statement_ref: Option<String>`;
  - `AccountDto.statement_ref: string | null`;
  - `SplitDto.bank_ref: string | null`, read-only: not in `SplitDraftDto`.

  The schema is edited in place: column `split.bank_ref`, index `split_bank_ref_idx ON split(account_id, bank_ref) WHERE bank_ref IS NOT NULL`, and column `account.statement_ref`. There is no migration and no `format_version` bump (pre-MVP).

- [ ] **Step 1: Write the failing tests.**
  - Domain: `bank_ref_length_is_checked`: `Some("")` and 256 × `"a"` → `BankRefLength`; 255 chars → ok. `statement_ref_up_to_64`.
  - Storage: `split_bank_ref_round_trips` and `account_statement_ref_round_trips`, through the repo and through history JSON (undo of an update restores `bank_ref: None`).
  - App, `FEAT-IMPORT-BANK-AC31: edit keeps the bank reference`: store a transaction whose Checking split has `bank_ref = Some("F-1")`, edit its description through `update_transaction` with drafts that keep the split ids, and assert `bank_ref == Some("F-1")`.
  - App, `FEAT-IMPORT-BANK-AC31: QuickFill and duplicate don't copy the bank reference`: QuickFill from that transaction, then create from the returned form, and assert that every split has `bank_ref == None`. The duplicate path creates from a draft without split ids and gives the same result.
  - App: `update_account` with `statement_ref = Some("DE89…")` stores it; `Some("")` stores `None`.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-domain -p ocash-storage-sqlite -p ocash-app bank_ref statement_ref AC31`. Expected: compile errors or FAIL.
- [ ] **Step 3: Implement.**
  - `build_transaction` copies `bank_ref` from the `old` split with the same id, and sets `None` for new splits. Drafts never carry `bank_ref`.
  - `Split`'s `Debug` redacts `bank_ref`, and `Account`'s `Debug` redacts `statement_ref`.
  - Edit FEAT-IMPORT-BANK §1.3: change "**Eligible target accounts** are the ones that can be reconciled: non-placeholder accounts of kind `bank`, `cash`, `credit_card` or `loan`, in a currency (FEAT-RECONCILE)." to "**Eligible target accounts** are non-placeholder accounts of kind `bank`, `cash`, `credit_card` or `loan`, in a currency." Under Resolved questions, add: "**Eligible accounts are a kind list, not the reconcilable accounts.** FEAT-RECONCILE 1.1 also allows `investment`, `receivable`, `payable` and `other` accounts in a currency, which AC1 refuses. (Proposal: drop the reference to FEAT-RECONCILE from section 1.3.) _Proposal accepted_". The earlier resolved question "Eligible accounts are the reconcilable ones" keeps its text but gets a pointer to the new one.
- [ ] **Step 4: Regenerate and check.** Run `just gen && just gen-check`. Then run the §4.3 targeted checks for the three crates, `cargo test -p ocash-api`, and `pnpm -C ui typecheck`; the UI's mock fixtures gain the new fields. Format the spec with Prettier. Expected: all pass.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: bank_ref on splits, statement_ref on accounts (AC31 core); eligible accounts are a kind list (§1.3)`.

### Task 2: Statement module skeleton, eligibility and the raw model

**Files:**

- Create: `crates/ocash-app/src/statement/{mod.rs,raw.rs}`
- Modify: `crates/ocash-app/src/lib.rs`, `crates/ocash-app/src/import/mod.rs` (`ImportError::NotAStatement`)
- Test: `crates/ocash-app/src/statement/mod.rs` (unit tests)

**Interfaces:**

- Produces (in `ocash_app::statement`):
  - `pub const MAX_STATEMENT_BYTES: u64 = 64 * 1024 * 1024; pub const MAX_STATEMENT_LINES: usize = 100_000; pub const MATCH_WINDOW_DAYS: i32 = 7;`
  - `pub fn statement_eligible(account: &Account, commodity: &Commodity) -> bool`
  - `pub enum StatementFormat { Ofx1, Ofx2, Camt053 { version: u8 } }`, with `as_str()` (`"ofx1"`, `"ofx2"`, `"camt053"`) and `origin_name()` (`"ofx"` for both OFX variants, `"camt053"`).
  - `pub trait StatementReader: Send + Sync { fn identify(&self, path: &Path) -> Result<Option<StatementFormat>, ImportError>; fn read(&self, path: &Path, job: &ImportJob) -> Result<RawStatementFile, ImportError>; }`
  - `pub struct RawStatementFile { pub format: StatementFormat, pub statements: Vec<RawStatement> }`
  - `pub struct RawStatement { pub account_ref: Option<String>, pub currency: Option<String>, pub period: Option<(Date, Date)>, pub closing: Option<(Date, Decimal)>, pub lines: Vec<RawLine>, pub skipped_pending: u32 }`
  - `pub struct RawLine { pub date: Date, pub amount: Decimal, pub name: String, pub memo: String, pub number: Option<String>, pub bank_ref: Option<String>, pub payments: Vec<RawPayment>, pub fields: Vec<(String, String)> }`. `payments` holds a CAMT batch's `TxDtls`. `fields` holds the line's elements as (path, text) for the line details of §5.8.
  - `pub struct RawPayment { pub counterparty: String, pub text: String }`
  - `ImportError::NotAStatement` with code `import.not_a_statement`.

- [ ] **Step 1: Write the failing test** `FEAT-IMPORT-BANK-AC1: eligible accounts`. Bank, Cash, CreditCard and Loan accounts in EUR → true. Investment in EUR, a Groceries category, a placeholder Bank account, and a Bank account in a security → false.
- [ ] **Step 2: Run it.** Run `cargo test -p ocash-app statement`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement** the types and `statement_eligible`. Give every raw type a redacting `Debug`.
- [ ] **Step 4: Run it again.** Run `cargo test -p ocash-app statement` and clippy. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: statement port, raw model and eligible accounts (AC1 core)`.

### Task 3: GnuCash `online_id` becomes `bank_ref`

**Files:**

- Modify: `crates/ocash-import-gnucash/src/{slots.rs,raw.rs,xml.rs,sqlite.rs,map/transaction.rs,map/mod.rs}` (the not-imported count)
- Test: `crates/ocash-import-gnucash/tests/map_transactions.rs`, `tests/parity.rs`, `tests/support/mod.rs` (builder gains `online_id`)

**Interfaces:**

- Consumes: `Split.bank_ref` (Task 1), `statement_eligible` (Task 2).
- Produces:
  - `RawSplit.online_id: Option<String>` and `RawTransaction.online_id: Option<String>`, replacing `has_online` for splits and transactions;
  - `AdjustmentKind::BankRefShortened`, ordered after the existing kinds, with a code in the same scheme as the others.

  The online-banking "not imported" count now counts only accounts with `import-map*` slots.

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-GNUCASH-AC32: online_id becomes bank_ref`: a split with `online_id` `20261103-0042` → `bank_ref == Some("20261103-0042")`.
  - `transaction_online_id_goes_to_its_only_eligible_split`: a transaction `online_id` with exactly one split in a Bank account → that split. With two such splits → none.
  - `long_online_id_is_shortened`: 300 chars → 255, plus one `BankRefShortened` adjustment.
  - Parity: XML and SQLite give the same result.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-import-gnucash online_id AC32`. Expected: FAIL.
- [ ] **Step 3: Implement.** Read the slot value instead of only its presence. Map it in `map/transaction.rs`. Eligibility uses the mapped account and commodity.
- [ ] **Step 4: Run the checks.** Run `cargo test -p ocash-import-gnucash` and clippy. Then update FEAT-IMPORT-GNUCASH §10.1 only if it still lists online ids; the amendment is already applied, so verify. Expected: all pass.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-GNUCASH: online ids become bank references (AC32 core)`. The second half of AC32 is tested in Task 11.

### Task 4: From raw line to import candidate

**Files:**

- Create: `crates/ocash-app/src/statement/candidate.rs`
- Test: unit tests in the same file

**Interfaces:**

- Consumes: the raw model (Task 2).
- Produces:
  - `pub struct LineId(pub u32)` (Copy, Ord, Hash);
  - `pub enum LineProblem { TooPrecise, DateOutOfRange }`, codes `import.line.too_precise` and `import.line.date_out_of_range`;
  - `pub struct ImportCandidate { pub id: LineId, pub date: Date, pub amount: Decimal, pub description: String, pub memo: String, pub number: Option<String>, pub bank_ref: Option<String>, pub notes: Option<String>, pub problem: Option<LineProblem> }`;
  - `pub struct StatementTexts { pub payments: String /* "{n} payments" */, pub in_statement: String /* "{field} in the statement: {text}" */, pub labels: [String; 3] /* Description, Number, Memo */ }` with `english()`;
  - `pub struct Candidates { pub lines: Vec<ImportCandidate>, pub skipped_zero: u32, pub skipped_pending: u32 }`;
  - `pub fn to_candidates(raw: &RawStatement, scale: u32, texts: &StatementTexts) -> Candidates`.

  Lines keep file order and ids, and zero-amount lines get no id gap check. The rules:
  - whitespace runs become one space, then the text is trimmed;
  - the description falls back to the memo when the name is empty;
  - a `bank_ref` of `NOTPROVIDED` or empty becomes `None`, and one over 255 chars is shortened to 255;
  - a batch (`payments.len() >= 2`) gets the description `payments` with `{n}`, and notes with one line `"{counterparty}: {text}"` per payment;
  - over-long description, number or memo is shortened, with an `in_statement` line in the notes (decision 3).

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC6: description and memo`: name `"  REWE  Markt\tGmbH "` → `"REWE Markt GmbH"`; an empty name with memo `"Card fee"` → description `"Card fee"`.
  - `FEAT-IMPORT-BANK-AC7: batch is one candidate`: −89.40 with 3 payments → one candidate, −89.40, description `"3 payments"`, and notes with 3 lines.
  - `FEAT-IMPORT-BANK-AC8: problems and skipped`: `42.505` at scale 2 → `TooPrecise`; 1899-12-31 → `DateOutOfRange`; a zero amount is not in `lines`, and `skipped_zero == 1`; `skipped_pending` is copied from the raw statement.
  - `notprovided_is_no_reference`.
  - `long_description_is_shortened_with_full_text_in_notes`: 600 chars → 500, and the notes hold `"Description in the statement: <600 chars>"`.
  - `FEAT-IMPORT-BANK-AC4: amounts keep their sign`: −42.50 → −42.50, +1200.00 → 1200.00.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-app candidate`. Expected: FAIL.
- [ ] **Step 3: Implement `to_candidates`.** Use `Decimal::scale()` after `normalize()` for the precision check, so `42.50` at scale 2 is fine and `42.505` isn't.
- [ ] **Step 4: Run them again.** Expected: PASS. Clippy clean.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: statement lines become import candidates (AC4, AC6–AC8 core)`.

### Task 5: Importer crate: recognise the file safely

**Files:**

- Create: `crates/ocash-import-bank/{Cargo.toml,src/lib.rs,src/detect.rs,src/encoding.rs}`, and a workspace member entry
- Create: `tests/fixtures/import/statements/README.md` (synthetic data only), and `not-a-statement/{statement.pdf,book.ocash,camt052.xml,lines.csv}`
- Test: `crates/ocash-import-bank/tests/detect.rs`

**Interfaces:**

- Consumes: `StatementReader`, `StatementFormat`, `ImportError` (Task 2).
- Produces:
  - `pub struct BankStatementReader;`, which implements `StatementReader` (`read` is filled in by Tasks 6 and 7);
  - `pub(crate) fn detect(bytes: &[u8]) -> Option<StatementFormat>`, which looks at the first 4 KiB;
  - `pub(crate) fn load(path: &Path, max: u64) -> Result<Vec<u8>, ImportError>`, which opens read-only, checks the size before reading, and returns `TooLarge` over `max`;
  - `pub(crate) fn decode(bytes: &[u8], charset: Charset) -> Result<String, ImportError>`, with `Charset { Utf8, Ascii, Windows1252, Latin1 }`; invalid sequences → `Unreadable`.

  Detection:
  - `OFXHEADER:100` at the start, after an optional BOM and whitespace → `Ofx1`;
  - `<?OFX` plus an `<OFX>` root → `Ofx2`;
  - an XML root `Document` with namespace `urn:iso:std:iso:20022:tech:xsd:camt.053.001.NN`, NN in 02..=13 → `Camt053 { version: NN }`;
  - anything else → `None`.

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC3: other files are not statements`: each `not-a-statement/*` file → `identify` returns `Ok(None)`, including camt.052, and camt.053.001.14 too.
  - `FEAT-IMPORT-BANK-AC28: size limit`: a sparse 65 MiB file (`set_len`) → `TooLarge` without being read.
  - `the_file_is_not_changed`: bytes and mtime are the same after `identify` and `read`.
  - `windows_1252_decodes`: `0x80` → `€`, `0xE9` → `é`.
  - `invalid_utf8_is_unreadable`.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-import-bank`. Expected: FAIL.
- [ ] **Step 3: Implement.** The crate depends on `ocash-app`, `ocash-domain`, `quick-xml.workspace`, `jiff`, `rust_decimal` and `thiserror`, within the ADR 0012 row. The test-only PDF and `.ocash` files are a few bytes with the right magic numbers.
- [ ] **Step 4: Run the checks.** Run `cargo test -p ocash-import-bank`, clippy and `cargo deny check`. Expected: pass.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: importer crate, safe detection and decoding (AC3, AC28 core)`.

### Task 6: OFX and QFX reader

**Files:**

- Create: `crates/ocash-import-bank/src/{sgml.rs,ofx.rs}`
- Create: fixtures `tests/fixtures/import/statements/twelve/{ofx1-cp1252.ofx,ofx2.ofx,qfx.qfx}` (the same 12 synthetic lines, and at least one name with `é`, `&amp;` and a closed leaf), `ofx-two-statements.ofx`, `ofx-dup-fitid.ofx`, `ofx-card.ofx`
- Test: `crates/ocash-import-bank/tests/ofx.rs`, and `tests/support/mod.rs` (the expected 12 lines, shared with Task 7)

**Interfaces:**

- Produces: `pub(crate) fn read_ofx(text: &str, xml: bool, job: &ImportJob) -> Result<RawStatementFile, ImportError>`. Both syntaxes produce one element tree (`sgml::Node { name, text, children }`), and `ofx.rs` maps the tree, so 1.x and 2.x agree by construction.

  Mapping:

  | Field         | Comes from                                                                                                                                                                 |
  | ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | statements    | `STMTRS` and `CCSTMTRS`; `INVSTMTRS` is skipped                                                                                                                            |
  | `account_ref` | `BANKACCTFROM/ACCTID` or `CCACCTFROM/ACCTID`                                                                                                                               |
  | `currency`    | `CURDEF`                                                                                                                                                                   |
  | `period`      | `BANKTRANLIST/DTSTART..DTEND`                                                                                                                                              |
  | `closing`     | `LEDGERBAL/BALAMT` and `DTASOF`                                                                                                                                            |
  | lines         | `STMTTRN`: `DTPOSTED` (first 8 digits), `TRNAMT` (optional leading `+`; a comma → `Unreadable`), `NAME`, else `PAYEE/NAME`, `MEMO`, `CHECKNUM`, else `REFNUM`, and `FITID` |

  Unknown elements, including Intuit's, are ignored but kept in `fields`.

  SGML rules:
  - the header is `KEY:VALUE` lines up to the first `<`, and `ENCODING`/`CHARSET` choose the `Charset`;
  - a leaf element ends at the next tag;
  - the entities `&amp; &lt; &gt; &quot; &apos;` are decoded, and any other `&…;` → `Unreadable`;
  - `<!` → `Unreadable`;
  - depth is limited to 64.

  For XML, quick-xml's `Event::DocType` → `Unreadable`, and unknown entities → `Unreadable`.

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC2: OFX 1.x, 2.x and QFX give the same 12 lines`: compare `to_candidates(..)` of each with `support::twelve()` (dates, amounts, descriptions, memos), and check that `bank_ref`s equal the `FITID`s.
  - `FEAT-IMPORT-BANK-AC4: OFX signs`: Checking `-42.50` → −42.50 and `+1200.00` → 1200.00; card `-19.99` → −19.99 and `300.00` → 300.00.
  - `FEAT-IMPORT-BANK-AC5: DTPOSTED date as written`: `20261103230000[-5:EST]` → 2026-11-03 (in UTC that's 11-04), and `20261103003000[+13:NZDT]` → 2026-11-03 (in UTC that's 11-02). So no conversion happens in any direction. The reader takes the 8 digits and never calls a `jiff::tz` API, so the machine's zone (UTC, Europe/Berlin, Pacific/Auckland) can't matter.
  - `FEAT-IMPORT-BANK-AC6: OFX without NAME uses MEMO`.
  - `FEAT-IMPORT-BANK-AC10: two statements are listed`: 2 `RawStatement`s with their `account_ref`, currency, period and line counts.
  - `FEAT-IMPORT-BANK-AC28: OFX 2.x with DOCTYPE and entity is unreadable`; also SGML `<!ENTITY`.
  - Review Focus 1: `mixed_closed_and_unclosed_leaves_read_the_same`.
  - Review Focus 2: `comma_amount_is_unreadable`, `plus_amount_reads`.
  - `ofx_dup_fitid_keeps_both_lines` (the reader doesn't deduplicate).
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-import-bank --test ofx`. Expected: FAIL.
- [ ] **Step 3: Implement** `sgml.rs` and `ofx.rs`. Call `job.check()` every 1,000 lines for cancel, and `job.advance` for progress.
- [ ] **Step 4: Run them again.** Expected: PASS. Clippy clean.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: OFX 1.x, 2.x and QFX reader (AC2, AC4–AC6, AC10 OFX)`.

### Task 7: CAMT.053 reader

**Files:**

- Create: `crates/ocash-import-bank/src/camt.rs`
- Create: fixtures `twelve/{camt053-02.xml,camt053-08.xml,camt053-13.xml}`, `camt-batch.xml`, `camt-pending.xml`, `camt-dates.xml`, `camt-closing.xml`, `camt-truncated.xml`, `camt-usd.xml`, `camt-doctype.xml`
- Test: `crates/ocash-import-bank/tests/camt.rs`

**Interfaces:**

- Produces: `pub(crate) fn read_camt(bytes: &[u8], job: &ImportJob) -> Result<RawStatementFile, ImportError>`. It is a streaming quick-xml pass with a path stack, without a DOM. Namespaces are matched by local name inside the detected namespace.

  Mapping per `Stmt`:

  | Field         | Comes from                                                                                                      |
  | ------------- | --------------------------------------------------------------------------------------------------------------- |
  | `account_ref` | `Acct/Id/IBAN`, else `Acct/Id/Othr/Id`                                                                          |
  | `currency`    | `Acct/Ccy`, else the first `Amt@Ccy`                                                                            |
  | `period`      | `FrToDt`                                                                                                        |
  | `closing`     | the `Bal` whose `Tp/CdOrPrtry/Cd` is `CLBD`: `Amt`, signed by `CdtDbtInd`, and `Dt/Dt` or the date of `Dt/DtTm` |
  | lines         | every `Ntry` whose `Sts` (or `Sts/Cd` in .08+) is `BOOK` or `Book`                                              |

  Each line takes:
  - the amount from `Amt`, signed by `CdtDbtInd`; `RvslInd` doesn't flip it;
  - the date from `BookgDt/Dt`, else the date part of `BookgDt/DtTm`, else `ValDt/Dt` or `ValDt/DtTm`;
  - the name: for `DBIT`, `RltdPties/Cdtr/Nm` (or `Cdtr/Pty/Nm` in .08+); for `CRDT`, `Dbtr/Nm` (or `Dbtr/Pty/Nm`), from the only `TxDtls`;
  - the memo: `RmtInf/Ustrd` joined by spaces, else `AddtlNtryInf`;
  - the reference: the entry's `AcctSvcrRef`;
  - with ≥ 2 `TxDtls`: one `RawPayment` per `TxDtls` (counterparty and `Ustrd`).

  Every other `Ntry` adds to `skipped_pending`.

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC2: CAMT .02, .08 and .13 give the same 12 lines as OFX`: compare with `support::twelve()`; references come from `AcctSvcrRef`.
  - `FEAT-IMPORT-BANK-AC4: CAMT signs`: 42.50 `DBIT` → −42.50; 1200.00 `CRDT` → 1200.00.
  - `FEAT-IMPORT-BANK-AC5: booking date, else value date`.
  - `FEAT-IMPORT-BANK-AC6: CAMT debit creditor and Ustrd`: "REWE Markt GmbH" with memo "REWE SAGT DANKE 4711".
  - `FEAT-IMPORT-BANK-AC7: batch entry`: 3 `RawPayment`s, amount −89.40.
  - `FEAT-IMPORT-BANK-AC8: pending entries are counted`: two `PDNG` → `skipped_pending == 2`.
  - `FEAT-IMPORT-BANK-AC25: closing balance`: `(2026-11-30, 1234.56)`.
  - `FEAT-IMPORT-BANK-AC3: truncated CAMT is unreadable`.
  - `FEAT-IMPORT-BANK-AC28: CAMT with DOCTYPE is unreadable`.
  - `usd_statement_currency`: `currency == Some("USD")`.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-import-bank --test camt`. Expected: FAIL.
- [ ] **Step 3: Implement `read_camt`**, and wire `BankStatementReader::read` to dispatch on `detect`. A file that holds no statements reads as zero statements; the review then shows "This statement has no transactions.".
- [ ] **Step 4: Run the tests again.** Run `cargo test -p ocash-import-bank`. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: CAMT.053 reader, versions 02 to 13 (AC2, AC4–AC8, AC25 CAMT)`.

### Task 8: Matching

**Files:**

- Create: `crates/ocash-app/src/statement/matching.rs`
- Test: unit tests there; `crates/ocash-app/tests/properties.rs` (one property)

**Interfaces:**

- Consumes: `ImportCandidate` and `LineId` (Task 4), `ocash_domain::text::search_key`.
- Produces:
  - `pub struct ExistingSplit { pub split: SplitId, pub txn: TransactionId, pub post_date: Date, pub entered_at: Timestamp, pub amount: Decimal, pub description: String, pub number: Option<String>, pub bank_ref: Option<String>, pub voided: bool, pub reconciled: bool }`;
  - `pub enum Criterion { Amount, Date, Description, Number }` and `pub enum Verdict { Matches, DoesNotMatch, NotAvailable }`;
  - `pub struct Score { pub matching: u8, pub available: u8 }`;
  - `pub struct Comparison { pub split: SplitId, pub score: Score, pub verdicts: [Verdict; 4], pub days_apart: i32, pub shared: Option<(Range<usize>, Range<usize>)> }`, where `shared` holds char ranges in the file's text and in ocash's;
  - `pub fn compare(line: &ImportCandidate, s: &ExistingSplit) -> Comparison`;
  - `pub enum MatchStatus { New, Match, AlreadyImported, DuplicateRef { first: LineId }, Problem }`;
  - `pub struct LineMatch { pub status: MatchStatus, pub proposed: Option<SplitId>, pub ranked: Vec<Comparison> }`, where `ranked` holds every candidate split, best first;
  - `pub fn match_lines(lines: &[ImportCandidate], refs_in_book: &HashSet<String>, existing: &[ExistingSplit], ignore: &HashSet<SplitId>) -> Vec<LineMatch>`, indexed like `lines`.

  The algorithm:
  1. Problem lines are `Problem`. A line whose `bank_ref` is in `refs_in_book` is `AlreadyImported`. A later line whose `bank_ref` equals an earlier line's (file order) is `DuplicateRef { first }`.
  2. The candidate splits of a line are those with the same amount, `|days| ≤ 7`, not voided, `bank_ref == None`, and not in `ignore`.
  3. Rank a line's splits by score ratio (`matching / available`, compared exactly as `matching × other.available`), then smaller `|days_apart|`, then canonical order (`post_date`, `entered_at`, `txn`).
  4. Assign one to one. Order the lines by their best score, then date difference, then file order. Each line takes its best split that is still free; a line with none left is `New`.

  Amount always counts as available and matching. Number is `NotAvailable` if either side has none.

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC15: 3 of 4 with details`: existing 2026-11-05 "REWE Markt" −42.50 #1043, line 2026-11-03 "REWE SAGT DANKE 4711" −42.50 #1043 → score 3/4, Date `DoesNotMatch` with `days_apart == -2`, and `shared` covering "REWE" on both sides. Without numbers → 2/3 with Number `NotAvailable`.
  - `FEAT-IMPORT-BANK-AC16: not candidates`: 8 days apart, −42.51, voided, or carrying a `bank_ref` → `New`.
  - `FEAT-IMPORT-BANK-AC17: closer date wins, and lines get their own dates`: one line 2026-11-03 against existing 11-01 and 11-04 → 11-04 is proposed, and `ranked.len() == 2`. Two lines (11-01, 11-04) → each gets the split of its own date.
  - `FEAT-IMPORT-BANK-AC14: references already in the book`.
  - `FEAT-IMPORT-BANK-AC27: duplicate reference in the file`: second line → `DuplicateRef { first: LineId(0) }`.
  - `FEAT-IMPORT-BANK-AC22: transfer split matches`: an existing Savings split +500.00, two days later → `Match`.
  - `description_ignores_case_accents_digits`: "Café 12" vs "CAFE" matches; "AB" vs "AB" has no 3-letter word but matches through "contains".
  - `ignored_splits_are_never_proposed` (decision 5).
- [ ] **Step 2: Add the property test** `match_is_one_to_one`. For generated lines and splits (proptest, amounts from a small set so collisions happen), no split is proposed twice, and every proposed split is within the window and has the same amount.
- [ ] **Step 3: Run them.** Run `cargo test -p ocash-app matching match_is_one_to_one`. Expected: FAIL.
- [ ] **Step 4: Implement**, then run the tests again. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: match lines to existing splits (AC14–AC17, AC22, AC27 core)`.

### Task 9: Store queries for matching

**Files:**

- Modify: `crates/ocash-app/src/ports.rs` (`StoreRead`), `crates/ocash-storage-sqlite/src/{store.rs,sql/queries.rs}`, and the in-memory store in `crates/ocash-app/tests/common` if it implements `StoreRead`
- Test: `crates/ocash-storage-sqlite/tests/repo.rs`

**Interfaces:**

- Produces on `StoreRead`:
  - `fn match_splits(&self, account: AccountId, from: Date, to: Date) -> Result<Vec<ExistingSplit>, AppError>;` returns every split of `account` with a post date in `from..=to`, in canonical order, voided and referenced ones included. Matching filters them.
  - `fn bank_refs_in(&self, account: AccountId, refs: &[String]) -> Result<HashSet<String>, AppError>;` uses `split_bank_ref_idx`, in chunks of 500 parameters.

- [ ] **Step 1: Write the failing tests.** `match_splits_returns_the_window_in_canonical_order`; `bank_refs_in_finds_only_this_account` (the same ref in Savings isn't returned for Checking); `bank_refs_in_handles_1200_refs`. Add a `sql_check.rs` entry if that test lists every query: `EXPLAIN QUERY PLAN` for `bank_refs_in` uses the index.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-storage-sqlite match_splits bank_refs_in`. Expected: FAIL.
- [ ] **Step 3: Implement.** `voided` = the transaction has a void record. `reconciled` = `reconcile_state = 'reconciled'`.
- [ ] **Step 4: Run them again.** Expected: PASS. Clippy clean for both crates.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: store queries for statement matching`.

### Task 10: The review and its registry

**Files:**

- Create: `crates/ocash-app/src/statement/{review.rs,sources.rs}`
- Test: `crates/ocash-app/tests/statement_review.rs` (against the real SQLite store, as the other app tests are), with a `FakeStatementReader` in `tests/common` that returns a given `RawStatementFile`

**Interfaces:**

- Consumes: Tasks 2, 4, 8 and 9; `ImportSourceId`, `ImportJob` and `ImportError` from `import/`.
- Produces in `review.rs`:
  - `pub enum MatchChoice { KeepMine, UseBank, NotAMatch }`;
  - `pub enum LineStatus { New, Match, AlreadyImported, Skipped, Problem }`;
  - `pub enum LineFilter { All, NeedsCategory, Matches, AlreadyImported, Skipped, Problems }` (decision 4);
  - `pub struct LineRow { pub id: LineId, pub status: LineStatus, pub reason: Option<String> /* problem code or "duplicate:<first date>" */, pub date: Date, pub description: String, pub memo: String, pub number: Option<String>, pub amount: Decimal, pub category: Option<AccountId>, pub choice: Option<MatchChoice>, pub score: Option<Score>, pub ready: bool, pub reconciled_match: bool }`;
  - `pub struct FilterCounts { pub all: u64, pub needs_category: u64, pub matches: u64, pub already_imported: u64, pub skipped: u64, pub problems: u64 }`;
  - `pub struct LinePage { pub total: u64, pub counts: FilterCounts, pub rows: Vec<LineRow> }`;
  - `pub struct ClosingCheck { pub date: Date, pub statement: Decimal, pub after_import: Decimal }`, both in plain sign;
  - `pub struct ReviewSummary { pub lines: u64, pub new: u64, pub matches: u64, pub already_imported: u64, pub skipped: u64, pub problems: u64, pub ready: u64, pub money_in: Decimal, pub money_out: Decimal, pub skipped_zero: u32, pub skipped_pending: u32, pub closing: Option<ClosingCheck> }`;
  - `pub struct MatchDetails { pub line: LineId, pub chosen: Option<SplitId>, pub options: Vec<MatchOption> }` with `pub struct MatchOption { pub comparison: Comparison, pub date: Date, pub description: String, pub category: CategoryLabel, pub number: Option<String>, pub amount: Decimal }`. `pub enum CategoryLabel { Account(AccountId), Split }`: the other split's account, or `Split` when the transaction has more than two splits.
- Produces in `sources.rs`:
  - `pub struct StatementSources`, with `new(reader: Arc<dyn StatementReader>) -> Self` and `const MAX_PER_OWNER: usize = 2`;
  - `add(&self, owner: &str, book: BookId, path: PathBuf, file_name: String, owned: bool) -> Result<(ImportSourceId, StatementFormat), AppError>`;
  - `pub struct OpenRequest { pub account: AccountId, pub statement: Option<u32>, pub keep_account: bool }` and `pub struct StatementInfo { pub index: u32, pub account_ref: Option<String>, pub currency: Option<String>, pub period: Option<(Date, Date)>, pub lines: u64 }`;
  - `pub enum OpenOutcome { ChooseStatement(Vec<StatementInfo>), ProposeAccount { account: AccountId }, WrongCurrency { statement: String, account: String }, Review(ReviewSummary) }`, checked in this order: several statements without an index → propose (§1.5, an eligible account other than `account` whose `statement_ref` equals the `account_ref`, unless `keep_account`) → currency → review;
  - `open<S: BookStore>(&self, owner, id, session: &BookSession<S>, req: OpenRequest, texts: &StatementTexts) -> Result<OpenOutcome, AppError>`, which refuses an ineligible account with `AppError::NotEligibleForStatement` (code `import.account_not_eligible`);
  - `lines(&self, owner, id, filter: LineFilter, text: &str, offset: u64, limit: u32) -> Result<LinePage, AppError>`, where the text filter matches `search_key` of description and memo;
  - `summary<S>(&self, owner, id, session: &BookSession<S>) -> Result<ReviewSummary, AppError>`;
  - `set_category<S>(&self, owner, id, session, lines: &[LineId], category: Option<AccountId>) -> Result<ReviewSummary, AppError>`, which applies only to New lines and validates the category as a non-placeholder account in the target currency, other than the target;
  - `set_skipped<S>(&self, owner, id, session, lines: &[LineId], skipped: bool) -> Result<ReviewSummary, AppError>`; including a `DuplicateRef` line makes it New, while Problem and Already imported lines ignore it;
  - `set_choice<S>(&self, owner, id, session, line: LineId, choice: MatchChoice, split: Option<SplitId>) -> Result<ReviewSummary, AppError>`; a reconciled match refuses `UseBank` (§6.8), and `split` picks one of `ranked`;
  - `match_details<S>(&self, owner, id, session, line: LineId) -> Result<MatchDetails, AppError>`;
  - `job`, `discard(owner, id)`, `discard_owner(owner)` and `count(owner)`, as in `ImportSources`.

  Re-matching (after `open`, and after a refused or successful commit) keeps every line's category, skip flag and choice, by `LineId`. A choice whose split is gone falls back to the new proposal. A line that loses its match becomes New and keeps any earlier category.

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC9: wrong currency`: a USD statement into EUR Checking → `WrongCurrency { "USD", "EUR" }`.
  - `FEAT-IMPORT-BANK-AC10: choose one statement`: a two-statement file → `ChooseStatement` with 2 entries; with `statement: Some(1)` only its lines are reviewed.
  - `FEAT-IMPORT-BANK-AC11: remembered account`: Checking has `statement_ref` `DE89370400440532013000`; opening from Savings → `ProposeAccount { checking }`; with `keep_account` → `Review`.
  - `FEAT-IMPORT-BANK-AC12: ready count`: 5 New lines → `ready == 0`; set Groceries on 3 → `ready == 3`, and `counts.needs_category == 2`.
  - `FEAT-IMPORT-BANK-AC25: closing check follows skips`: closing 1,234.56 on 2026-11-30; the figure equals the book balance plus the ready lines; skipping one ready line lowers it by that line's amount.
  - `FEAT-IMPORT-BANK-AC27: include a duplicate`: `set_skipped(false)` on the `DuplicateRef` line → status New.
  - `FEAT-IMPORT-BANK-AC20: reconciled match refuses use bank`.
  - `all_hides_already_imported` (decision 4).
  - Review Focus 4: `own_created_splits_are_not_matched`.
  - Review Focus 5: `card_closing_check_in_plain_sign`: a card statement with closing −250.00 (owed 250.00) and a book owing 200.00 plus a ready −50.00 → statement 250.00 and after import 250.00.
  - `third_source_is_busy`, `source_of_another_book_is_gone`, `owned_file_deleted_on_discard`.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-app --test statement_review`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Reading runs in `ImportPhase::Reading`, and matching in `Checking`.
  - Matching loads `match_splits(account, min_date - 7, max_date + 7)` once.
  - The registry holds `Mutex<HashMap<ImportSourceId, StatementSource>>`. Reading and matching run outside the lock: start the job, release the lock, read, then store.
- [ ] **Step 4: Run them again.** Expected: PASS. Clippy clean.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: review state, filters, summary and statement sources (AC9–AC12, AC20, AC25, AC27 core)`.

### Task 11: The `import_bank_file` command

**Files:**

- Create: `crates/ocash-app/src/commands/bank_import.rs`
- Modify: `crates/ocash-app/src/commands/mod.rs`, `crates/ocash-app/src/summary.rs` (`IMPORT_BANK_FILE`), `crates/ocash-app/src/error.rs` (`StatementChanged`), `crates/ocash-app/src/statement/sources.rs` (`commit`)
- Test: `crates/ocash-app/tests/bank_import.rs`; one property in `tests/properties.rs`

**Interfaces:**

- Consumes: Task 10's registry.
- Produces:
  - `pub struct NewLine { pub line: LineId, pub date: Date, pub description: String, pub number: Option<String>, pub notes: Option<String>, pub memo: String, pub amount: Decimal, pub bank_ref: Option<String>, pub category: AccountId, pub ref_may_repeat: bool }`;
  - `pub struct MatchLine { pub line: LineId, pub split: SplitId, pub expected: Transaction, pub use_bank: Option<BankFields>, pub bank_ref: Option<String> }`;
  - `pub struct BankFields { pub date: Date, pub description: String, pub number: Option<String>, pub memo: String, pub notes: Option<String> }`; a field the file doesn't provide keeps the existing value, so `number: None` means "keep";
  - `pub struct BankImportPlan { pub account: AccountId, pub statement_ref: Option<String>, pub new_lines: Vec<NewLine>, pub matches: Vec<MatchLine> }`;
  - `pub struct BankImportDone { pub added: u64, pub matched: u64, pub created_splits: Vec<SplitId> }`;
  - `BookSession::import_bank_file(&self, origin: Origin, plan: BankImportPlan) -> Result<Committed<BankImportDone>, AppError>`;
  - `AppError::StatementChanged { lines: Vec<LineId> }`, with code `import.statement_changed`;
  - `StatementSources::commit<S>(&self, owner, id, session) -> Result<CommitOutcome, AppError>` with `pub enum CommitOutcome { Done { added: u64, matched: u64, left: u64, summary: ReviewSummary }, Changed(ReviewSummary) }`. `commit` builds the plan from the ready lines and calls the command with `Origin::Import(format.origin_name())`. On `StatementChanged` it re-matches and returns `Changed`. On success it marks those lines imported and adds `created_splits` to the ignore set.

  The command runs `self.command(origin, "import_bank_file", |w| …)`:
  - each new transaction: currency = the account's commodity; two splits, the target's (amount, memo, `Cleared`, `bank_ref`) and the category's (−amount, empty memo); UUIDv7 ids; `entered_at` = clock now; full `transaction::validate`;
  - each match: re-read the transaction and compare it with `expected` (else `StatementChanged`). Set the matched split's `bank_ref`, and `Cleared` if it was `NotReconciled`; `Reconciled` stays. With `use_bank`, set the date, description, number and notes, and the memo of that one split only;
  - before the writes, check `bank_refs_in` for every new line with `!ref_may_repeat` (decision 8);
  - change the account (`statement_ref`) only if it differs;
  - summary `IMPORT_BANK_FILE` with `count`, `account` (name) and `matched`.

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC13: partial import`: 3 of 5 ready → 3 transactions with Checking (`Cleared`, the line's ref) and Groceries splits; `left == 2`; the remaining 2 are still New in `lines`.
  - `FEAT-IMPORT-BANK-AC14: same file again`: after a full import, re-open the source → every line is AlreadyImported and `ready == 0`. An overlapping statement → only the later lines are New.
  - `FEAT-IMPORT-BANK-AC18: keep mine`: fields and splits unchanged, the split `Cleared` with the ref, transaction count unchanged.
  - `FEAT-IMPORT-BANK-AC19: use the bank's`: date 2026-11-03, description "REWE Markt GmbH", Checking memo "REWE SAGT DANKE 4711"; Groceries 30.00 and Household 12.50 unchanged.
  - `FEAT-IMPORT-BANK-AC20: reconciled stays reconciled`.
  - `FEAT-IMPORT-BANK-AC21: not a match creates a new one`.
  - `FEAT-IMPORT-BANK-AC22: transfer keep mine`: one transaction; its Savings split carries the Savings line's ref.
  - `FEAT-IMPORT-BANK-AC23: one history entry, one undo`: 180 new and 25 matched → one entry with origin `import:ofx` and summary params `{count: 180, matched: 25, account: "Checking"}`. `undo` removes the 180 and restores the 25 exactly (`==` against snapshots), with no ref and the earlier reconcile states.
  - `FEAT-IMPORT-BANK-AC24: changed while reviewing`: delete the matched transaction through another `BookSession` call → `Changed`; the line is New, and categories on other lines are kept.
  - `FEAT-IMPORT-GNUCASH-AC32: imported online id is already imported`: a book built through the GnuCash import test support with `online_id` `20261103-0042`, plus an OFX with that `FITID` → AlreadyImported. This test lives in `crates/ocash-import-gnucash/tests/import_book.rs`, with `ocash-import-bank` as a dev-dependency.
  - Review Focus 3: `match_changes_only_the_matched_split`.
  - `statement_ref_is_stored_and_replaced`.
- [ ] **Step 2: Add the property test** `bank_import_undo_restores_the_book`. For a generated book and a generated review (random choices and categories), `import_bank_file` then `undo` leaves every transaction and account equal to before, and the book stays balanced.
- [ ] **Step 3: Run them.** Run `cargo test -p ocash-app --test bank_import` and `cargo test -p ocash-app bank_import_undo`. Expected: FAIL.
- [ ] **Step 4: Implement**, then run the tests again. Expected: PASS. Clippy clean.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: import_bank_file with matches, history and undo (AC13, AC14, AC18–AC24 core)`.

### Task 12: API contract

**Files:**

- Create: `crates/ocash-api/src/dto/statement.rs`, `crates/ocash-api/src/statement.rs`
- Modify: `crates/ocash-api/src/{operations.rs,lib.rs,dto/mod.rs,message_keys.rs}`, `ui/src/api/generated/*` (through `just gen`)
- Create: `crates/ocash-devtools/tests/statement_perf.rs` (ignored; `just perf` gains it in the `justfile`)
- Test: `crates/ocash-api/tests/statement_ops.rs`

**Interfaces:**

- Consumes: Tasks 10 and 11.
- Produces:
  - `pub struct StatementCall<'a, F: BookFiles> { pub sources: &'a StatementSources, pub library: &'a Library<F>, pub handle: &'a BookHandle, pub owner: &'a str }`;
  - `pub fn statement_call<F: BookFiles>(call: &StatementCall<'_, F>, name: &str, request: Value) -> Result<Value, ApiError>`, which reaches the session with `library.with_session(handle, …)`;
  - `pub fn statement_source_response(sources: &StatementSources, owner: &str, book: BookId, path: PathBuf, file_name: String, owned: bool) -> Result<ImportSourceDto, ApiError>`.

  Lifecycle operations, on both web and desktop:

  | Operation                  | Request → response                                                                                                                                |
  | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
  | `statement_open`           | `{source, account, statement: u32 \| null, keep_account, texts}` → `StatementOpenDto` (`choose`, `propose_account`, `wrong_currency` or `review`) |
  | `statement_lines` `[list]` | `{source, filter, text, offset, limit}` → `StatementLinesDto`                                                                                     |
  | `statement_summary`        | `{source}` → `ReviewSummaryDto`                                                                                                                   |
  | `statement_match`          | `{source, line}` → `MatchDetailsDto`                                                                                                              |
  | `statement_set_category`   | `{source, lines, category \| null}` → `ReviewSummaryDto`                                                                                          |
  | `statement_set_skipped`    | `{source, lines, skipped}` → `ReviewSummaryDto`                                                                                                   |
  | `statement_set_choice`     | `{source, line, choice, split \| null}` → `ReviewSummaryDto`                                                                                      |
  | `statement_progress`       | `{source}` → `ImportProgressDto`                                                                                                                  |
  | `cancel_statement`         | `{source}` → `EmptyResponse`                                                                                                                      |
  | `discard_statement_source` | `{source}` → `EmptyResponse`                                                                                                                      |
  | `import_bank_file`         | `{source}` → `ImportBankFileDto` (`done {added, matched, left, summary}` or `changed {summary}`)                                                  |

  Desktop only: `statement_source_from_path: PathRequest => ImportSourceDto` and `choose_statement_file: EmptyRequest => ChosenPathDto`.

  Decimals are strings, and `LineId` is a `u32`. `texts: StatementTextsDto` mirrors `StatementTexts`. New message keys: `import.not_a_statement`, `import.account_not_eligible`, `import.statement_changed`, `import.line.too_precise`, `import.line.date_out_of_range` and `history.import_bank_file`.

- [ ] **Step 1: Write the failing tests.**
  - `statement_ops_round_trip`: drive `statement_call` with a temporary book, a CAMT fixture and the real `BankStatementReader`: open, lines, set category, import, then undo through `call_book`.
  - `contract.rs`: every new operation appears for both transports, except the two desktop-only ones.
  - `message_keys.rs` covers the new codes.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-api statement`. Expected: FAIL.
- [ ] **Step 3: Implement**, then run `just gen` and `just gen-check`.
- [ ] **Step 4: Write the perf test** `FEAT-IMPORT-BANK-AC29: 10,000 lines on the reference book` (ignored, run by `just perf`). A generated 10,000-line OFX against the NFR-PERFORMANCE reference book must open (read and match) in ≤ 3 s, and `import_bank_file` with all lines ready must take ≤ 10 s in release. Print both times. Run `cargo test --release -p ocash-devtools --test statement_perf -- --ignored --nocapture`. Expected: within budget.
- [ ] **Step 5: Run the checks.** Run `cargo test -p ocash-api` and clippy. Expected: PASS.
- [ ] **Step 6: Commit.** Message: `FEAT-IMPORT-BANK: statement operations in ocash-api (AC29 core)`.

### Task 13: Transports

**Files:**

- Modify: `apps/desktop/src/{windows.rs,ipc.rs,dialogs.rs,lib.rs}`, `apps/server/src/{lifecycle.rs,upload.rs,state.rs or wherever AppState lives,sessions code}`, `apps/server/src/config.rs`
- Test: `apps/server/tests/statement.rs`, `apps/server/tests/log_scan.rs` (extend), and desktop unit tests next to `windows.rs` where the GnuCash import has them

**Interfaces:**

- Consumes: Task 12.
- Produces:
  - **Desktop:**
    - each window's `StatementSources` owner is its label;
    - `statement_source_from_path` takes the window's open book id;
    - `choose_statement_file` opens the native dialog with the filters `*.ofx;*.qfx;*.xml;*.camt` and "All files";
    - closing a window, switching its book and locking call `discard_owner(label)`.
  - **Server:**
    - `AppState.statements: StatementSources`;
    - the upload route reads `X-Ocash-Upload-Kind`: `book` (the default, unchanged behaviour) or `statement`;
    - `statement` needs a normal session with an open book (else `session.required`) and has its own limit `MAX_STATEMENT_UPLOAD_BYTES = 64 MiB`, checked against `Content-Length` and while streaming;
    - it registers with `statement_source_response(&s.statements, owner, book_id, …, owned: true)`;
    - ending a session (lock, expiry, sweep) calls `statements.discard_owner`;
    - the statement operations route to `statement_call` with the session's handle.
- [ ] **Step 1: Write the failing tests** (server).
  - `FEAT-IMPORT-BANK-AC1: upload a statement in web mode`: upload a CAMT fixture with the kind header → a token; `statement_open` → review.
  - `statement_upload_needs_a_session`.
  - `statement_upload_over_64_mib_is_too_large`.
  - `FEAT-IMPORT-BANK-AC26: discard deletes the upload`: after `discard_statement_source`, and separately after `lock`, the temp file no longer exists.
  - `FEAT-IMPORT-BANK-AC28: logs carry no statement content`: run a full import, then scan the captured logs for the fixture's names, payment texts, amounts, IBAN and file name, as `log_scan.rs` does for GnuCash.
- [ ] **Step 2: Run them.** Run `cargo test -p ocash-server --test statement`. Expected: FAIL.
- [ ] **Step 3: Implement both transports.** Desktop gets its tests next to the existing import ones: a source from a path, discard on window close.
- [ ] **Step 4: Run the checks.** Run `cargo test -p ocash-server -p ocash-desktop` (the package names as in `Cargo.toml`) and clippy. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: statement sources in both transports and the upload kind (AC1, AC26, AC28)`.

### Task 14: UI entry points, route and target account

**Files:**

- Modify: `ui/src/api/{client.ts,http.ts,tauri.ts,mock.ts}`: `createImportSource(input, kind: 'book' | 'statement' = 'book')`; web sends `X-Ocash-Upload-Kind`, and desktop calls `statement_source_from_path`
- Modify: `ui/src/platform/{platform.ts,desktop.ts,web.ts,fake.ts}`: `chooseStatementFile(): Promise<string | null>`
- Modify: `ui/src/features/accounts/commands.ts`: `account.importStatement`, plus `ops.importStatement(id)` and `ops.statementEligible(a)`, in the palette, the tree context menu and the register toolbar
- Modify: `ui/src/features/register/RegisterView.vue` (toolbar button and the empty state's **Import…**), `ui/src/shell/router.ts` (`/accounts/:accountId/import`, name `account-import`), `ui/src/shell/AppShell.vue` (drop handling)
- Create: `ui/src/features/import-bank/{commands.ts,eligible.ts,TargetAccountDialog.vue}`
- Test: `ui/src/features/accounts/commands.test.ts`, `ui/src/features/import-bank/commands.test.ts`, `ui/src/shell/shell.test.ts` (route)

**Interfaces:**

- Produces:
  - `statementEligible(a: AccountDto, commodities): boolean`, mirroring decision 1;
  - `startStatementImport(d: { router, accountId: string | null, path?: string, file?: File })`, which opens the route; without an account it first opens `TargetAccountDialog`, listing only eligible accounts;
  - `dropStatement(path, d)`. On drop with an open book, the file goes to `createImportSource(…, 'statement')` first. Success → the import route with the open register's account if eligible, else the dialog. `import.not_a_statement` → the existing GnuCash drop (`dropOnOpenWindow`), whose refusal keeps the FEAT-BOOK-CREATE 4.4 message.
- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC1: import statement opens the view`: from the Checking register, run `account.importStatement` → route `/accounts/checking/import`.
  - `FEAT-IMPORT-BANK-AC1: unavailable for categories and investment accounts`: `available()` is false, and `unavailableReason()` is `import_bank.not_eligible`.
  - `palette_without_register_asks_for_the_account`.
  - `drop_statement_starts_import` and `drop_gnucash_book_still_starts_gnucash_import`.
- [ ] **Step 2: Run them.** Run `pnpm -C ui exec vitest related --run <files>`. Expected: FAIL.
- [ ] **Step 3: Implement.** Add catalog keys for the command label, the not-eligible text and the dialog.
- [ ] **Step 4: Run the checks.** Run eslint, prettier and vitest related on the changed files, then `pnpm -C ui check:i18n`. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: entry points, route, target account and drop (AC1 UI)`.

### Task 15: Import view: file, progress, statement, account and errors

**Files:**

- Create: `ui/src/features/import-bank/{ImportStatementView.vue,StepChooseStatement.vue,StatementPicker.vue,flow.ts,queries.ts,present.ts,testing.ts}`
- Test: `ui/src/features/import-bank/{flow.test.ts,ImportStatementView.test.ts}`

**Interfaces:**

- Consumes: Task 12's operations, Task 14's route.
- Produces:
  - `type ImportFlowState = { kind: 'choose' } | { kind: 'reading'; source: string } | { kind: 'pick'; source: string; statements: StatementInfoDto[] } | { kind: 'propose'; source: string; account: string } | { kind: 'error'; code: string } | { kind: 'review'; source: string; summary: ReviewSummaryDto } | { kind: 'result'; … }`;
  - `useStatementFlow(accountId)`, with `chooseFile()`, `upload(file)`, `pick(index)`, `useProposed()`, `keepAccount()`, `cancel()` and `discard()`.

  Progress and **Cancel** appear after 300 ms (`statement_progress` polled as in `ImportProgressView.vue`, which this reuses, or a shared copy if it is GnuCash-specific). The error copy comes from the spec: not a statement, unreadable, too large, wrong currency with **Choose another account**, empty ("This statement has no transactions."), and all already imported ("Everything in this statement is already in {account}." with **Choose another file**). Leaving or unmounting calls `discard_statement_source`.

- [ ] **Step 1: Write the failing tests** (mock client).
  - `FEAT-IMPORT-BANK-AC3: not a statement and unreadable messages`: a `import.not_a_statement` reply shows "ocash can't read this file. Choose an OFX, QFX or CAMT.053 statement from your bank."; `import.unreadable` shows "This statement couldn't be read. It may be damaged."; no review is shown.
  - `FEAT-IMPORT-BANK-AC9: wrong currency message`: "This statement is in USD, but Checking is in EUR. Choose an account in USD."
  - `FEAT-IMPORT-BANK-AC10: statement picker`: the list shows the account id, currency, date range and line count; picking calls `statement_open` with `statement: 1`.
  - `FEAT-IMPORT-BANK-AC11: proposal`: "This statement is for Checking." with **Use Checking** (primary) and **Keep Savings**.
  - `progress_after_300ms_with_cancel` (fake timers, no real waiting).
  - `web_shows_upload_field_desktop_shows_choose_file` (AC1 UI part).
- [ ] **Step 2: Run them.** Run `pnpm -C ui exec vitest related --run <files>`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the checks.** Run eslint, prettier, vitest related, `check:i18n` and `check:styles`. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: choose file, progress, statement picker and account proposal (AC3, AC9–AC11 UI)`.

### Task 16: Review table, filters and summary

**Files:**

- Modify: `ui/src/design-system/components/{OTable.vue,table.ts,table.test.ts}`: opt-in `selection="multiple"` with `selectedKeys: Set<string>`, `Shift`+arrows, `Space` and `Ctrl`/`Cmd`+click (Q2); `specs/ux/UX-DESIGN-SYSTEM.md` (the `OTable` row of the component table)
- Create: `ui/src/features/import-bank/{ReviewTable.vue,ReviewFilterBar.vue,ReviewSummaryBar.vue,LineDetailsDialog.vue,review-commands.ts}`
- Test: `ui/src/features/import-bank/{ReviewTable.test.ts,review-commands.test.ts}`, `ui/src/features/import-bank/ReviewTable.perf.ts` (as `ReconcileView.perf.ts`)

**Interfaces:**

- Consumes: `statement_lines`, `statement_summary`, `statement_set_category`, `statement_set_skipped`.
- Produces:
  - commands in context `view:import`: `import.setCategory` (`K`), `import.skip` (`Delete`), `import.include` (`Shift+Delete`) and `import.commit` (`Mod+Enter`, wired in Task 18);
  - pages from `statement_lines` through TanStack Query's infinite query, keyed by (source, filter, text). Mutations return the summary and invalidate the pages.

  The **Category** cell reuses the register's category `OCombobox` and its "Create category '…'" (FEAT-REGISTER 5.7), filtered to the target currency through the existing account-options helper. **Set category…** opens the same combobox in a small `ODialog` for the selection. Expert mode adds a Number column and shows the bank reference in the line details; "Transfer" is the column label there.

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC12: set category on three lines`: 5 New lines → the button is disabled with "Give at least one line a category."; select 3 with `Shift`+`ArrowDown` and press `K`, choose Groceries → `statement_set_category` is called with those 3 ids, and the summary reads "Ready to import: 3".
  - `FEAT-IMPORT-BANK-AC27: include a skipped duplicate`: the row shows "Same bank reference as the line of 03 Nov 2026"; `Shift`+`Delete` → `statement_set_skipped` with `skipped: false`.
  - `FEAT-IMPORT-BANK-AC25: closing balance sentence`: "The statement says 1,234.56 on 30 Nov 2026. After this import, Checking will be … on that date."; the summary refetches after a skip.
  - `statuses_have_icon_and_text` (AC30 part).
  - `filter_counts_and_text_filter`.
  - `enter_opens_line_details`.
  - `OTable`: `multiple_selection_keys` (Space, Shift+arrows, Ctrl+click, and Mod+click on Mac).
- [ ] **Step 2: Run them.** Run `pnpm -C ui exec vitest related --run <files>`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Write the perf test.** `ReviewTable.perf.ts` (run by `test:perf`) scrolls 10,000 mock rows within the same budget as `RegisterView.perf.ts`. Run `pnpm -C ui test:perf -- ReviewTable`. Expected: within budget.
- [ ] **Step 5: Run the checks.** Run eslint, prettier, vitest related, `check:i18n` and `check:styles`. Expected: PASS.
- [ ] **Step 6: Amend UX-DESIGN-SYSTEM (Q2).** Add to the `OTable` row: "Opt-in multiple selection (`selection="multiple"`; FEAT-IMPORT-BANK 5.4): `Space` toggles the active row, `Shift`+arrow keys extend the selection, `Ctrl`/`Cmd`+click toggles a row and a plain click selects only that row; selected rows carry `aria-selected="true"` and the table `aria-multiselectable="true"`. Single selection stays the default." Run Prettier `--write`, then `--check`, on the spec.
- [ ] **Step 7: Commit.** Message: `FEAT-IMPORT-BANK: review table, filters, multi-select and summary (AC12, AC25, AC27 UI); UX-DESIGN-SYSTEM: OTable multiple selection`.

### Task 17: Match badge, popover and choices

**Files:**

- Create: `ui/src/features/import-bank/{MatchBadge.vue,MatchPopover.vue}`
- Modify: `ui/src/features/import-bank/{ReviewTable.vue,review-commands.ts}`
- Test: `ui/src/features/import-bank/MatchPopover.test.ts`

**Interfaces:**

- Consumes: `statement_match` and `statement_set_choice`.
- Produces: commands `import.keepMine` (`1`), `import.useBank` (`2`) and `import.notAMatch` (`3`), available on a focused Match row. `useBank` is unavailable for `reconciled_match` rows.

  The badge is an `OBadge` with neutral tone, the text "{matching} of {available}" and the aria-label "{matching} of {available} criteria match". Hover, or focus plus `Space`, opens an `OPopover` with:
  - the existing transaction (date, description, category, amount);
  - the four criteria, each with icon and text: "matches", "doesn't match" or "not available", plus the detail line. "Same amount: −42.50"; "2 days apart: 03 Nov 2026 in the file, 05 Nov 2026 in ocash"; "'REWE SAGT DANKE 4711' in the file, 'REWE Markt' in ocash" with the shared word in `<mark>` from the core's char ranges; "No number in the file" or "1043 in the file, 1044 in ocash";
  - "Other possible matches ({n})", each selectable, which calls `statement_set_choice` with `split`.

  `Esc` closes it and returns focus to the badge.

- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC15: popover details`: the 3-of-4 example renders each criterion's text, and `<mark>REWE</mark>` appears on both sides.
  - `FEAT-IMPORT-BANK-AC17: other possible matches`: "Other possible matches (1)"; choosing it calls `statement_set_choice` with that split.
  - `FEAT-IMPORT-BANK-AC20: reconciled offers keep mine and not a match only`.
  - `escape_returns_focus_to_badge` (AC30 part).
  - `keys_1_2_3_choose`.
- [ ] **Step 2: Run them.** Run vitest related on the files. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the checks.** Run eslint, prettier, vitest related and `check:i18n`. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: match badge, details and choices (AC15, AC17, AC20 UI)`.

### Task 18: Import, result, undo, leaving, and the account field

**Files:**

- Create: `ui/src/features/import-bank/ImportResult.vue`
- Modify: `ui/src/features/import-bank/{ImportStatementView.vue,review-commands.ts}`; `ui/src/features/accounts/{AccountDialog.vue,account-form.ts}` (expert field "Statement account number", editable and clearable); `ui/src/features/history/present.ts` (field labels for `bank_ref` and `statement_ref`, and the summary of `history.import_bank_file`)
- Test: `ui/src/features/import-bank/ImportStatementView.test.ts`, `ui/src/features/accounts/AccountDialog.test.ts`, `ui/src/features/history/present.test.ts`

**Interfaces:**

- Consumes: `import_bank_file`, the undo command (`commands/undo.ts`), and the toast's action API.
- Produces:
  - **Import ready lines** calls `import_bank_file`. `done` → the result with "Import finished: {n} transactions added, {m} matched.", an `OToast` with **Undo**, **Show in register** (primary when `left == 0`; it opens the register at the latest imported date), and **Continue reviewing ({n} left)** when `left > 0`;
  - `changed` → the toast "Checking changed while you were reviewing. ocash checked the statement again.", followed by a refetch;
  - the leave guard: a router `beforeRouteLeave`, plus the shell's close request, when any category is set, a choice is changed or a line is skipped. It asks "Discard this import? The categories you chose will be lost." with **Discard** and **Keep working**. **Discard** calls `discard_statement_source`;
  - **Import ready lines** is disabled while disconnected (web).
- [ ] **Step 1: Write the failing tests.**
  - `FEAT-IMPORT-BANK-AC13: continue reviewing (2 left)`.
  - `FEAT-IMPORT-BANK-AC23: undo from the result toast`: the undo command is called once.
  - `FEAT-IMPORT-BANK-AC24: changed message and refetch`.
  - `FEAT-IMPORT-BANK-AC26: leaving asks first`: **Keep working** stays on the route; **Discard** leaves and calls `discard_statement_source`.
  - `no_leave_question_without_decisions`.
  - The account dialog in expert mode shows and clears "Statement account number"; plain mode doesn't show it.
  - The history summary renders "Imported 180 transactions into Checking, matched 25".
- [ ] **Step 2: Run them.** Run vitest related on the files. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the checks.** Run eslint, prettier, vitest related, `check:i18n`, and then `pnpm -C ui typecheck`. Expected: PASS.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: import, result, undo, leave guard and statement account field (AC13, AC23, AC24, AC26 UI)`.

### Task 19: End-to-end journey, full gates and spec status

**Files:**

- Create: `e2e/tests/import-bank.spec.ts`; add the import view to `tour` in `e2e/helpers/views.ts` (axe, zoom, focus)
- Modify: `specs/features/FEAT-REGISTER.md` and `specs/index.md` (FEAT-IMPORT-BANK and FEAT-IMPORT-GNUCASH → `implemented` if every criterion is covered), `docs/architecture.md` (a "Statement import" paragraph under Book lifecycle), `docs/superpowers/plans/2026-12-05-roadmap.md` (M9 row)

- [ ] **Step 1: Write the journey** `FEAT-IMPORT-BANK-AC30: keyboard-only statement import` (web).
  - Open Checking and run **Import statement…** from the palette.
  - Upload a CAMT fixture, set a category on two lines with `Shift`+`ArrowDown` and `K`, open a match's details with `Space`, choose another match, skip one line, import with `Mod+Enter`, and undo from the toast.
  - Along the way, assert the toast copy and that, after **Discard** in a second review, the upload's temp file is gone (AC26 end-to-end, through the server test hook the GnuCash journey uses).
  - The `zz-log-scan` spec gains the fixture's names and IBAN (AC28).
- [ ] **Step 2: Run the new spec once.** Run `just e2e tests/import-bank.spec.ts`. Expected: PASS.
- [ ] **Step 3: Run the full gates.** Run `just check`, `just perf` and `just e2e`. Expected: all pass. AC29's figures are printed by `just perf`. If a gate fails, fix the cause, rerun the targeted checks and then that gate once.
- [ ] **Step 4: Update the docs.**
  - FEAT-REGISTER 12.1 now shows **Import…**. FEAT-OVERVIEW's entry point stays with FEAT-OVERVIEW.
  - Set FEAT-IMPORT-BANK and FEAT-IMPORT-GNUCASH to `implemented` in the front matter and the index.
  - Add the architecture paragraph and the roadmap row.
  - Run Prettier `--write`, then `--check`, on every changed Markdown file.
- [ ] **Step 5: Commit.** Message: `FEAT-IMPORT-BANK: journey, docs, implemented (AC29, AC30)`. In the change description, list every criterion with its test names, and the two spec edits of Q1 and Q2.
