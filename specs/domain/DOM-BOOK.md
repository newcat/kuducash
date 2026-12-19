---
id: DOM-BOOK
title: Book identity, settings and file lifecycle
status: implemented
depends_on: [DOM-GLOSSARY, DOM-MONEY]
---

## Summary

Defines what a book is: its identity, its book-level settings (default currency, fiscal
year, price lookup settings), and its life as a file. That covers creating, opening
(including unlocking and migrating), single-writer access, durability, integrity
checks and closing. KuduCash has no "Save" step: every successful change is stored
immediately.

## Context & motivation

GnuCash asks users to save explicitly (and loses work when they forget). It leaves
`.LCK` lock files behind after crashes ("could not obtain the lock"), and it fills the
book's folder with `.log` and dated backup files. KuduCash stores every change
immediately and durably (undo comes from the change history, DOM-HISTORY), uses locks
that disappear when the process exits, and creates backup files only when there is a
concrete reason.

## User stories

- As a new user, I want to create a book by picking a name and my main currency, and
  start right away.
- As a user, I never want to lose work because I forgot to save or the app crashed.
- As a user, I want a clear explanation when a book can't be opened (wrong passphrase,
  already open elsewhere, made by a newer KuduCash version), with what I can do about it.
- As a user upgrading KuduCash, I want my books upgraded safely, with a way back if
  something goes wrong.

## Behaviour

### Identity

1. A book has:
   - `book_id`: UUIDv7, assigned at creation, never changed (also preserved by copies)
   - `name`: 1–200 characters, editable; defaults to the file name without extension
   - `created_at`: UTC timestamp
   - `created_with`: the KuduCash version that created it
   - `format_version`: the schema version (DOM-DATA-MODEL)

### Book settings

2. Book settings are stored in the book, travel with the file, and apply on every
   device:

   | Setting                           | Type                                              | Default         |
   | --------------------------------- | ------------------------------------------------- | --------------- |
   | `default_currency`                | a currency (required at creation)                 | —               |
   | `fiscal_year_start`               | month and day (`MM-DD`; Feb 29 is not allowed)    | `01-01`         |
   | `price_policy`                    | `NearestInTime` or `LatestOnOrBefore` (DOM-PRICE) | `NearestInTime` |
   | `stale_threshold_securities_days` | integer 0–3650                                    | 7               |
   | `stale_threshold_currencies_days` | integer 0–3650                                    | 3               |

3. Changing `default_currency` never changes stored data. It only affects defaults
   (new accounts, reports) and the intermediate currency for valuation (DOM-PRICE
   rule 10).
4. **App preferences** (language, locale formats, theme, expert mode, recent books,
   remembered keys) belong to the device or user, not the book, and are out of scope
   here.

### The book file

5. A book is **one file** with the extension `.kuducash`. It is a SQLite database
   (unencrypted) or a SQLCipher database (encrypted), per ADR 0004 and ADR 0010.
6. Unencrypted books carry the SQLite `application_id` `0x4B554455` ("KUDU"), so they
   can be recognised without guessing. A file that starts with the plain SQLite header
   but has another `application_id` is **not a KuduCash book**. A file without the plain
   SQLite header is treated as possibly encrypted, and opening it asks for a
   passphrase.
7. KuduCash creates **no** sidecar files next to a book, apart from SQLite's own transient
   `-wal`/`-shm` files while the book is open, and backups under rule 18.

### Creating

8. `CreateBook(path, name, default_currency, encryption)` creates a new book with an
   empty account tree. `encryption` is either a passphrase (the default in the UI,
   ADR 0010) or _none_.
9. Creation **never overwrites** an existing file. If `path` exists, it fails.
10. Creation is atomic: the book is built in a temporary file in the same folder and
    renamed into place only when complete. An interrupted creation leaves no `.kuducash`
    file behind.

### Opening

11. `OpenBook(path, key?)` opens a book for reading and writing. The possible outcomes
    each produce a distinct, user-presentable result:

    | Outcome            | Meaning                                                                                                                        |
    | ------------------ | ------------------------------------------------------------------------------------------------------------------------------ |
    | `Opened`           | Ready to use                                                                                                                   |
    | `NeedsKey`         | Encrypted; ask for passphrase or recovery key                                                                                  |
    | `WrongKey`         | The key doesn't decrypt the file                                                                                               |
    | `NotFound`         | No file at `path`                                                                                                              |
    | `NotAKuduCashBook` | Valid file, but not a KuduCash book                                                                                            |
    | `InUse`            | Already open in another KuduCash process (rule 14)                                                                             |
    | `TooNew`           | `format_version` is newer than this KuduCash supports; the book is not opened, and the message names the book's format version |
    | `NeedsMigration`   | Older `format_version`; can be upgraded (rule 17)                                                                              |
    | `Damaged`          | The file fails validation (rule 20)                                                                                            |

12. Opening validates the `application_id` (unencrypted books), the presence of the
    book metadata, and the `format_version`. This must take well under a second
    regardless of book size.
13. Opening the same book twice **in the same process** (e.g. a second desktop window)
    returns the already-open book rather than opening it again.

### Single writer

14. A book is open in **at most one KuduCash process** at a time (ADR 0004). A second
    process gets `InUse`.
15. The lock is held by the open database connection and is released automatically by
    the operating system when the process exits or crashes. A crash must **never**
    leave a lock behind that blocks the next open.

### Durability: no "Save"

16. Every command that reports success has been **durably committed**: it survives an
    immediate crash or power loss (SQLite `synchronous = FULL`). A command that fails
    changes nothing. There is no "Save" action and no "unsaved changes" state.

### Migrating

17. When a book has an older `format_version`, KuduCash asks before upgrading. Once the
    user agrees, it first writes a **backup copy** (rule 18), then applies the
    migrations (DOM-DATA-MODEL) in one transaction. If migration fails, the original
    file stays unchanged and the backup is kept. After migration, older KuduCash versions
    may report `TooNew`, and the confirmation says so.

### Backups

18. KuduCash writes a backup only **before a migration** and before operations that a
    spec marks as **bulk-destructive** (e.g. undoing an import). A backup is a complete
    copy of the book: same encryption state, same key, same `book_id`. It is named
    `<name>.backup-<YYYYMMDD-HHMMSS>-<reason>.kuducash` and placed in the same folder (or
    a configured backup folder).
19. KuduCash keeps the **two most recent backups per reason** and deletes older ones that
    it created itself. It never deletes files it didn't create.

### Integrity

20. KuduCash records whether a book was **closed cleanly**. When a book that wasn't
    closed cleanly is opened, KuduCash runs a full check: SQLite `integrity_check` plus
    the domain invariants (DOM-TRANSACTION AC15). It reports any problem as `Damaged`
    with details and the most recent backup, if one exists. A user can also run the
    check at any time ("Check book").

### Closing

21. Closing releases the lock, checkpoints the write-ahead log into the main file, marks
    the book as cleanly closed, and (for encrypted books) wipes the key from memory
    (ADR 0010).

### Web mode

22. `kuducash-server` serves the books in its configured books folder. It lists every
    `.kuducash` file by **file name**. The book `name` of an encrypted book isn't readable
    until it is unlocked. Unencrypted books are listed as unavailable in web mode, with
    a note explaining that they must be encrypted first (ADR 0010).

### Stop signals

23. **Stop signals.** When the operating system asks KuduCash to stop (`SIGTERM` or
    `SIGINT` on Linux and macOS, ending the session or a console's Ctrl+C or close on
    Windows), it closes every open book as in rule 21 before it exits:
    - `kuducash-server` stops accepting connections and requests, lets the commands
      already running finish for up to **10 seconds**, then closes the books and exits.
      Sessions end as on a restart (NFR-SECURITY 3 rule 5). A command still running
      after 10 seconds keeps its book open: the process exits without closing it, and
      the next open checks it (rule 20).
    - A **second** stop signal makes the server exit at once, without closing.
    - The desktop app closes its books the same way when it is asked to stop.

## Acceptance criteria

- **DOM-BOOK-AC1**: Given an empty folder, when a book "Household" with default currency
  EUR and no encryption is created, then exactly one file `Household.kuducash` exists. It
  has `application_id` `0x4B554455`, a new `book_id`, `fiscal_year_start` `01-01`, and
  the default price settings from rule 2.
- **DOM-BOOK-AC2**: Given an existing `Household.kuducash`, when a book is created at the same
  path, then creation fails and the existing file is byte-for-byte unchanged.
- **DOM-BOOK-AC3**: Given a creation interrupted before completion (simulated failure),
  then no `.kuducash` file exists at the target path.
- **DOM-BOOK-AC4**: Given an encrypted book, when opened without a key, then the result
  is `NeedsKey`. With a wrong passphrase it is `WrongKey`. With the correct passphrase
  or the recovery key it is `Opened`.
- **DOM-BOOK-AC5**: Given a valid SQLite file created by another application, when
  opened, then the result is `NotAKuduCashBook`.
- **DOM-BOOK-AC6**: Given a book open in process A, when process B opens it, then B gets
  `InUse`. When A is killed (no clean shutdown) and B tries again, then B gets
  `Opened`.
- **DOM-BOOK-AC7**: Given a book with a `format_version` higher than supported, when
  opened, then the result is `TooNew` with the book's format version, and the file is
  unchanged.
- **DOM-BOOK-AC8**: Given a book with an older `format_version`, when the user confirms
  migration, then a backup with reason `migration` exists before any change, and the
  migrated book opens with the current version. Given a migration that fails, then the
  original file is unchanged and the backup exists.
- **DOM-BOOK-AC9**: Given a successful "create transaction" command, when the process is
  killed immediately afterwards, then the transaction is present after reopening.
- **DOM-BOOK-AC10**: Given a book not closed cleanly, when reopened, then a full integrity
  check runs. If it fails, the result is `Damaged`, listing the problems and the latest
  backup.
- **DOM-BOOK-AC11**: Given three migration backups created by KuduCash and one unrelated
  file named like a backup but not created by KuduCash, when a fourth migration backup is
  written, then the two most recent KuduCash backups remain and the unrelated file is
  untouched.
- **DOM-BOOK-AC12**: Given an encrypted book, then its migration backup is encrypted with
  the same key and has the same `book_id`.
- **DOM-BOOK-AC13**: Given default currency EUR with existing USD transactions, when the
  default currency is changed to USD, then no transaction, split or price changes.
- **DOM-BOOK-AC14**: Given `fiscal_year_start` `02-29`, when saved, then it is rejected.
- **DOM-BOOK-AC15**: Given a book that is open, then the only files KuduCash has created
  next to it are the book itself and SQLite's `-wal`/`-shm` files. After a clean close,
  only the book file remains.
- **DOM-BOOK-AC16**: Given a books folder with one encrypted and one unencrypted book,
  when the server lists books, then both file names are listed, the encrypted one as
  unlockable and the unencrypted one as unavailable with an explanation, and no book
  name of the encrypted book is shown.
- **DOM-BOOK-AC17**: Given a book open in a desktop window, when the same book is opened
  from a second window in the same process, then the existing open book is used and no
  `InUse` error occurs.
- **DOM-BOOK-AC18**: Given a book open in `kuducash-server`, when the process receives
  `SIGTERM`, then it exits within 10 seconds, and the book is marked as cleanly closed and
  has no `-wal` file next to it.

## UX notes

n/a (domain spec). FEAT-BOOK-CREATE and FEAT-UNLOCK define the screens. Every
`OpenBook` outcome needs plain-language copy with a next step (e.g. `InUse`: "This book
is open in another KuduCash window or on your KuduCash server. Close it there and try
again.").

## Out of scope

- The book creation UI and starter account templates (FEAT-BOOK-CREATE).
- Encrypting, decrypting and changing the passphrase (FEAT-BOOK-ENCRYPTION).
- Scheduled or periodic backups, and "Save a copy as" (a future FEAT-BACKUP).
- Sync between devices.
- Storing books on network shares (see open questions).

## Open questions

None.

## Resolved questions

- Books on network shares (SMB/NFS) or in sync folders (Dropbox, OneDrive): SQLite
  locking and WAL are unreliable there. (Proposal: not supported in MVP; the docs
  recommend local disks; no automatic detection yet.)
  _Proposal accepted_
- Should opening always run SQLite `quick_check`, not only after an unclean close?
  (Proposal: no; it scales with file size and slows every open. Rule 20 plus the
  manual check is enough.)
  _Proposal accepted_
- Is keeping two backups per reason the right retention? (Proposal: yes, and
  configurable later in FEAT-BACKUP.)
  _Proposal accepted_
- **`TooNew` and the minimum KuduCash version.** Rule 11 says the `TooNew` message names the
  minimum KuduCash version needed. A book written by a newer format version carries no
  information that an older KuduCash could map to a release number. (Proposal: report the
  book's format version, and say "made with a newer version of KuduCash (format N)".
  Alternatively, a later format version could add a `min_reader_version` column to
  `book_meta`.)
  _Proposal accepted_
- **Stop signals.** Neither process closes its books when the operating system asks it to
  stop: `kuducash-server` handles no signal at all, and the desktop app only reacts to
  its windows closing. A `SIGTERM` (`docker stop`, `systemctl stop`, logging out on
  Linux) or a console Ctrl+C ends the process without rule 21. No data is lost
  (rule 16), but the book isn't marked as cleanly closed, so the next open runs the full
  check of rule 20, which takes time on a large book. In a container the server is
  process 1, which ignores `SIGTERM` unless it handles it, so Docker kills it after
  10 seconds (the server README asks for `--init` meanwhile). Should both processes
  close their open books on `SIGTERM` and `SIGINT` (and the Windows equivalents)?
  (Proposal: yes. The server stops accepting requests, lets running commands finish
  for up to 10 seconds, then closes every open book as in rule 21 and exits; a second
  signal exits at once. The desktop app closes its books the same way. Sessions end as
  on a restart (NFR-SECURITY 3, rule 5). A new acceptance criterion: given an open book,
  when the process receives `SIGTERM`, then it exits within 10 seconds and the book is
  marked as cleanly closed.)
  _Proposal accepted_
