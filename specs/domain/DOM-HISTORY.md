---
id: DOM-HISTORY
title: Change history, undo/redo and audit
status: implemented
depends_on: [DOM-GLOSSARY, DOM-BOOK, DOM-ACCOUNT, DOM-TRANSACTION, DOM-PRICE]
---

## Summary

Every successful change to a book is recorded as one **history entry** in the book
itself. The history drives **undo/redo** (unlimited, and surviving restarts) and
answers "what changed, when, and how?" for the whole book or for a single transaction,
account or price. The history is append-only: undo and redo are recorded too.

## Context & motivation

Since KuduCash has no "Save" step (DOM-BOOK rule 16), undo is the safety net. Every
action, including deletes and imports, must be reversible. GnuCash's undo is limited
and lost on close, and its `.log` files are hard to use. KuduCash keeps a structured,
queryable history inside the book, so it works the same on desktop and in web mode and
survives restarts.

## User stories

- As a user, I want to undo any change, including a delete or an import, even after
  restarting KuduCash.
- As a user, I want to see exactly what will be undone before I do it.
- As a user, I want to see the history of a transaction (when it was created, what was
  changed, when it was voided).
- As a privacy-conscious user, I want to permanently remove old history, so that data I
  deleted is really gone.

## Behaviour

### History entries

1. Every **command** (ADR 0003) that changes book data, except price providers (DOM-PRICE-PROVIDER 1.2), and succeeds produces exactly
   **one history entry**, written in the same database transaction as the change. A
   failed command produces no entry. Queries produce no entries.
2. A history entry has:
   - `seq`: a strictly increasing integer. It defines the order and does not depend on
     the clock.
   - `id` (UUIDv7)
   - `recorded_at`: UTC timestamp (from the injected clock)
   - `kind`: `Command | Undo | Redo | Audit`
   - `command`: the command name (e.g. `create_transaction`, `import_bank_file`)
   - `origin`: `Desktop | Web | Import(<importer>) | System`
   - `summary`: a localisable message key plus parameters, used to show the entry to
     the user (e.g. "Deleted transaction 'REWE' of 42.50 EUR on 2026-03-01")
   - `changes`: the list of affected entities. For each one: entity type
     (`Account | Commodity | Transaction | Price | BookSettings | BookMeta`), entity
     id, and the full **before** and **after** state (`None` for creation or deletion).
     A transaction's state includes its splits.
   - `target`: for `Undo` and `Redo`, the `seq` of the entry undone or redone
   - `details`: for some `Audit` entries, a details document (rule 13)
3. **Derived changes are part of the same entry.** Transaction prices added, updated or
   removed by a transaction change (DOM-PRICE rule 5) appear in that transaction's
   entry.
4. One user action is one command and therefore one entry. A composite action (e.g.
   "move all splits to another account, then delete the account") is a single command.
5. Entries are **never modified**. They can only be removed by compaction (rule 15).

### Undo and redo

6. The **undo stack** is derived from the history: `Command` entries, minus those
   undone and not redone, most recent first. **Undo** applies to the most recent entry
   on that stack. **Redo** applies to the most recently undone entry, and only while no
   new `Command` entry has been recorded since. A new command clears the redo
   possibility.
7. Undo restores every entity in the target entry to its **before** state (creations
   are removed, deletions restored with their original ids and timestamps). Redo
   restores the **after** state. Both run as normal commands: they are validated
   against all domain invariants, applied atomically, and recorded as `Undo` or `Redo`
   entries.
8. Because undo always targets the most recent change, the entities it touches are in
   their recorded **after** state. If that ever isn't true (e.g. a damaged history),
   undo is refused with an error and nothing changes.
9. **Preview:** `peek_undo()` and `peek_redo()` return the summary of what would be undone
   or redone (or nothing), so the UI can show "Undo: Deleted transaction 'REWE' …".
10. **Bulk undo:** if undoing or redoing an entry would touch more than 1,000 entities,
    KuduCash first writes a backup with reason `bulk-undo` (DOM-BOOK rule 18).
11. Undo and redo are **unlimited**, back to the compaction point (rule 15).
12. There is one history per book, regardless of client. In web mode, several browser
    tabs share it: undo always targets the most recent change to the book, whichever
    tab made it.

### Audit-only entries

13. File-level operations are recorded as `Audit` entries **without** before/after data.
    That covers book creation, migration (with from/to `format_version`), encrypting,
    decrypting, changing the passphrase, running an integrity check, and importing a
    book from another program into a new book (FEAT-IMPORT-GNUCASH). They are never
    on the undo stack: undo skips them and continues with the previous `Command` entry.
    Undoing them would require old keys or old formats; an import into a new book is
    undone by deleting the book.
    An `Audit` entry may carry a **details** document; for an import, it is the import
    report. _(Import and details added with the acceptance of FEAT-IMPORT-GNUCASH.)_

### Querying

14. The history can be queried:
    - for the whole book, newest first, paginated, filterable by date range, origin,
      command, entity type and account (entries that changed the account, or a
      transaction with a split in it before or after the change). A page can leave out
      the before/after states and carry each entry's number of changes and whether it is
      currently undone; an entry's changes can then be loaded in pages (FEAT-HISTORY 8);
    - for a single entity (`history_for(entity_type, id)`), returning every entry that
      touched it, with before/after states, so the UI can show a field-level diff.

### Compaction (permanent removal)

15. **Compact history before a date** permanently removes all entries recorded before
    that date. It requires explicit confirmation, writes a backup first (reason
    `compaction`), and is itself recorded as an `Audit` entry. Afterwards:
    - current book data is unchanged;
    - nothing before the compaction point can be undone;
    - data that existed only in removed entries (e.g. old versions of edited
      transactions, deleted transactions) is no longer recoverable from the book. The
      database is rewritten (`VACUUM` with `secure_delete`) so that it doesn't remain
      in free pages.
      The backup written first still contains the removed data, and the confirmation
      dialog says so.

### Format

16. Stored entity states use the same serialisation as the current schema. Migrations
    (DOM-DATA-MODEL) must migrate stored history states along with the data, so that
    undo works across KuduCash upgrades.

## Acceptance criteria

- **DOM-HISTORY-AC1**: Given a book, when a transaction is created and then undone,
  then the transaction no longer exists. When redone, then it exists again with the same
  transaction id, split ids and `entered_at`.
- **DOM-HISTORY-AC2**: Given a currency-transfer transaction edited from 920.00 EUR to
  930.00 EUR, when the edit is undone, then the transaction and its derived USD→EUR
  price are back to 920.00 EUR and 0.92 exactly.
- **DOM-HISTORY-AC3**: Given a transaction deleted and the book closed and reopened, when
  undo is invoked, then the transaction is restored.
- **DOM-HISTORY-AC4**: Given commands A, B, C, when undo is invoked twice, then C and
  then B are undone. When a new command D runs, then redo is no longer possible, and
  the undo stack is D, A.
- **DOM-HISTORY-AC5**: Given a command that fails validation, then no history entry is
  recorded.
- **DOM-HISTORY-AC6**: Given a create followed by an undo, then the history contains two
  entries, a `Command` and an `Undo` whose `target` is the command's `seq`.
- **DOM-HISTORY-AC7**: Given a data change, then a passphrase change, when undo is
  invoked, then the data change is undone, the passphrase stays changed, and the
  history shows the passphrase change as an `Audit` entry.
- **DOM-HISTORY-AC8**: Given the most recent entry is "Deleted transaction 'REWE' of
  42.50 EUR", when `peek_undo()` is called, then it returns that summary and changes
  nothing.
- **DOM-HISTORY-AC9**: Given an import that created 2,000 transactions, when it is
  undone, then a `bulk-undo` backup is written first, and afterwards none of the 2,000
  transactions exist.
- **DOM-HISTORY-AC10**: Given a transaction created, edited twice and voided, when
  `history_for(Transaction, id)` is queried, then it returns four entries in order, each
  with before/after states.
- **DOM-HISTORY-AC11**: Given entries before and after 2026-01-01, including a deleted
  transaction from 2025, when the history is compacted before 2026-01-01, then current
  data is unchanged, a `compaction` backup exists, undo cannot go past the compaction
  point, the deleted transaction's description no longer appears anywhere in the book
  file (byte scan of an unencrypted test book), and an `Audit` entry records the
  compaction.
- **DOM-HISTORY-AC12**: Given the system clock moved backwards between two commands, then
  the entries' `seq` order still matches the order of execution, and undo targets the
  later command.
- **DOM-HISTORY-AC13** (property): For any sequence of valid commands from an initial
  state S0 to a final state Sn, undoing all of them returns exactly to S0, and redoing
  all of them returns exactly to Sn.
- **DOM-HISTORY-AC14**: Given a command and its history entry, when the process is killed
  during the database transaction, then after reopening, either both the change and its
  entry exist or neither does.
- **DOM-HISTORY-AC15**: Given two browser tabs on the same book in web mode, when tab 1
  creates a transaction and tab 2 invokes undo, then tab 1's transaction is undone.

## UX notes

n/a (domain spec). Undo/redo must be reachable everywhere (`Ctrl/Cmd+Z`,
`Ctrl/Cmd+Shift+Z`) and show what they will do. After destructive actions, a
non-blocking "Undone? / Undo" toast is preferred over confirmation dialogs (UX
principles). The history views are defined in a future FEAT-HISTORY spec.

## Out of scope

- Selective undo of an older entry without undoing the later ones.
- Multi-user attribution (web mode is single-user, ADR 0007).
- Undo of app preferences (they aren't book data).
- Exporting the audit trail (future).

## Open questions

None.

## Resolved questions

- Is 1,000 entities the right threshold for a `bulk-undo` backup? (Proposal: yes; it's
  a constant that can be revisited.)
  _Proposal accepted_
- Should history be kept forever by default, or compacted automatically (e.g. after
  N years)? (Proposal: kept forever by default; compaction is manual only. A typical
  book's history stays well within size budgets, which NFR-PERFORMANCE will verify.)
  _Proposal accepted_
- Should deleting a transaction offer "delete permanently" (removing it from history
  right away)? (Proposal: no; normal deletes stay undoable, and compaction covers
  permanent removal. That avoids a second, confusing kind of delete.)
  _Proposal accepted_
