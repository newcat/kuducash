---
id: FEAT-BOOK-ENCRYPTION
title: Book protection — encrypt, change passphrase, remove protection, recovery key
status: implemented
depends_on:
  [
    DOM-BOOK,
    DOM-HISTORY,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-SECURITY,
    NFR-I18N,
  ]
---

## Summary

How users manage the protection of a book (ADR 0010):

- protect an unprotected book with a passphrase,
- change the passphrase,
- remove protection,
- save the recovery key,
- let this device remember the book.

The spec also defines the **passphrase fields** and the **recovery-key step**, which the
setup flow (FEAT-BOOK-CREATE) reuses. All operations rewrite the book file safely (new
file, verify, rename), are recorded as audit entries (DOM-HISTORY rule 13), and follow
the passphrase, recovery-key and keychain rules of NFR-SECURITY.

## Context & motivation

GnuCash has no file encryption. Users who care rely on disk encryption or third-party
tools. KuduCash protects books by default. Protection only helps if users understand three
things: what the passphrase protects, what happens when they forget it, and what a
recovery key is for. This spec makes each of these operations explain its consequences
in one sentence, and keeps irreversible steps behind the confirmations that
UX-PRINCIPLES P5 allows.

## User stories

- As a user with an unprotected book, I want to add a passphrase later.
- As a user, I want to change my passphrase, for example after sharing it by mistake.
- As a user who wants to inspect my book with other tools, I want to remove protection
  on purpose.
- As a user, I want to save my recovery key in a way that suits me (password manager,
  paper), and be warned clearly if I skip it.
- As a desktop user, I want my own computer to open my book without typing the
  passphrase each time.

## Behaviour

### 1. Where

1. **Settings → Book → Protection** (UX-APP-SHELL 12) shows the current state and the
   available actions:

   | State                      | Status text                                                                                           | Actions                                                                                                                                          |
   | -------------------------- | ----------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
   | Unprotected (desktop only) | "This book isn't protected. Anyone with access to the file can read it." (`warning` `KInlineMessage`) | **Protect with a passphrase…**                                                                                                                   |
   | Protected                  | "Protected with a passphrase."                                                                        | **Change passphrase…**, **Show recovery key…**, **Remove protection…** (desktop only), and the switch **Remember on this device** (desktop only) |

2. The same actions are palette commands (section 10). In web mode only protected books
   exist (ADR 0010), so "Protect" and "Remove protection" aren't offered there.

### 2. Passphrase fields (shared component)

1. `KPassphraseFields` is a composition of design-system components (no new base
   component) with:
   - **Passphrase**: a password field with a show/hide toggle and
     `autocomplete="new-password"`.
   - **Strength feedback** per NFR-SECURITY 1.4.
   - **Repeat passphrase**: an inline mismatch error.
   - The **weak-passphrase warning and acknowledgment** checkbox (NFR-SECURITY 1.3) when
     the score is 2 or lower.
2. **Valid** means: non-empty, both fields equal, and acknowledged if weak. The submit
   button of the surrounding form is enabled only when the fields are valid. Errors
   appear only after the user has left a field or tried to submit, never while typing
   the first characters (UX-PRINCIPLES P8).
3. Used by: the setup flow (FEAT-BOOK-CREATE step 2), Protect (section 3) and Change
   passphrase (section 5).

### 3. Protect an unprotected book (desktop)

1. **Protect with a passphrase…** opens an `KDialog` with:
   - `KPassphraseFields`;
   - **Remember on this device** (checkbox, off by default; disabled with an explanation
     when no keychain is available, NFR-SECURITY 8.3);
   - when kuducash-made backups of this book exist (DOM-BOOK rule 18): **Delete N
     unprotected backups made by KuduCash** (checked by default), with the hint "They
     contain the same data without protection.";
   - an explanation in `text-muted`: "The unprotected file is replaced. On some disks,
     traces of the old file can remain. For complete protection, also turn on disk
     encryption in your system settings."
2. The primary button is **Protect book**. There is no extra confirmation: the action can
   be reversed with "Remove protection", so it isn't in the P5 list.
3. **Process** (section 7) writes an encrypted copy, verifies it, and replaces the
   original. Then the selected backups are deleted, the key is stored in the keychain if
   chosen, and an audit entry "Book protected" is recorded.
4. Then the **recovery-key step** (section 4) is shown. Afterwards, a toast says "Your book
   is now protected."

### 4. Recovery-key step (shared component)

1. A full-window step in the flow it belongs to (setup flow), or in the dialog that led to
   it (Protect, Change passphrase, Show recovery key). Its content:
   - Title: "Save your recovery key"
   - "If you forget your passphrase, this key is the only way to open your book. Keep it
     somewhere safe: in a password manager, or printed on paper. Don't keep it next to
     your book file."
   - The key, in 14 groups of 4 (NFR-SECURITY 2.1), shown in two lines of 7 groups in the
     monospace font, selectable as one string. Screen readers read it group by group,
     spelling the characters.
   - Actions: **Copy** (clipboard rules from NFR-SECURITY 2.4), **Print…** (section
     4.2), and **Save as file…**, which uses the native save dialog on desktop and a
     download in web mode. The default file name is `KuduCash recovery key - <book name>.txt`,
     and its contents are the same as the printout.
   - The checkbox **I've saved my recovery key**, then **Continue**, which is enabled
     when the checkbox is ticked.
   - **Skip for now** (a `ghost` button). It replaces the content with the inline
     `warning` message "Without a recovery key, nobody can open this book if the
     passphrase is forgotten, not even you." and the buttons **Skip anyway** and
     **Back**.
2. **Printout:** a print-only view with the KuduCash name, the book name, the date, the key
   in large monospace groups, and three short instructions (what it is, how to use it on
   the unlock screen, and to keep it safe). It contains no amounts and no other book
   data. It uses the platform's print dialog (desktop via the `Platform` interface,
   web via `window.print()` on the recovery-key step itself, with a print-only layout).
3. Leaving the step by closing the window counts as **Skip anyway**. The key isn't stored
   anywhere (NFR-SECURITY 2.3). Users can show it again later (section 6).

### 5. Change passphrase

1. **Change passphrase…** opens an `KDialog`:
   - **Current passphrase or recovery key**, required even though the book is unlocked,
     so that someone at an unlocked computer can't change it.
   - `KPassphraseFields` for the new passphrase.
   - **Continue**.
2. A wrong current passphrase shows an inline error and doesn't continue. The rate limits
   of NFR-SECURITY 5.1 apply in web mode.
3. **Continue** closes the form and opens an `KConfirmDialog` (one of the P5 cases):
   - Title: "Change passphrase?"
   - Body: "Your current recovery key stops working, and you'll get a new one. Backups
     made earlier keep the old passphrase."
   - Buttons: **Change passphrase** (danger) and **Cancel** (initial focus). Cancel
     returns to Settings without changes, and the entered passphrases are discarded.
4. **Process** (section 7) writes a copy encrypted with the new key, verifies it, and
   replaces the book. Then:
   - **Keychain:** the stored key on this device is replaced with the new one if
     "Remember on this device" was on. Other devices' stored keys stop working and are
     removed when they fail (NFR-SECURITY 8.2).
   - **Web mode:** every other session of this book ends (NFR-SECURITY 4), and the
     current session continues with the new key.
   - An audit entry "Passphrase changed" is recorded.
5. Then the **recovery-key step** shows the new key. Afterwards, a toast says "Passphrase
   changed."

### 6. Show recovery key

1. **Show recovery key…** asks for the **current passphrase** (not the recovery key) in a
   small `KDialog`. When it's correct, the recovery-key step (section 4) shows the
   current key.
2. Each display is recorded as an audit entry "Recovery key shown" (DOM-HISTORY rule 13).
3. Changing the passphrase invalidates every key shown before (section 5.3). The dialog
   says: "This is the recovery key for your current passphrase."

### 7. Rewriting the book file safely

1. Protect, Change passphrase and Remove protection all use the same procedure:
   1. Check that the book's folder has free space of at least the book's size plus 10 %.
      Otherwise, stop with "There isn't enough free space next to your book. Free up
      about {size} and try again."
   2. Write a temporary file in the same folder (NFR-SECURITY 10), using SQLCipher export
      with the target key (or none).
   3. Verify the temporary file: open it with the target key, run `integrity_check`, and
      compare the number of rows of every table with the original.
   4. Replace the original with the temporary file by atomic rename, and reopen the book.
   5. On any failure: delete the temporary file. The original stays unchanged and open,
      and the error is shown with a next step (P8).
2. While the procedure runs, the book is read-only, the action's dialog shows `KPending`
   with progress, and navigation still works (UX-APP-SHELL 11.3). **Cancel** is
   possible until step 4 starts. It deletes the temporary file and changes nothing.
3. Drafts (UX-APP-SHELL 4.6) are kept, because the session continues.
4. **Web mode:** the procedure holds the book's single-writer lock throughout. Other
   sessions see the read-only state until it finishes, or until they are ended
   (section 5.4).

### 8. Remove protection (desktop)

1. **Remove protection…** asks for the **current passphrase or recovery key** in an
   `KDialog`, then shows an `KConfirmDialog` (one of the P5 cases):
   - Title: "Remove protection?"
   - Body: "Anyone with access to the file will be able to read your book. Backups made
     earlier stay protected with the old passphrase."
   - Buttons: **Remove protection** (danger) and **Cancel** (initial focus).
2. **Process** (section 7) writes an unencrypted copy, verifies it, and replaces the book.
   Then the keychain entry is removed and an audit entry "Protection removed" is
   recorded. Afterwards, a toast says "Protection removed."
3. The Protection section then shows the unprotected state with its warning (section 1).

### 9. Remember on this device (desktop)

1. Turning the switch **on** stores the book's key in the OS keychain (NFR-SECURITY 8).
   The book is already unlocked by its owner, so no passphrase is asked. Its description
   reads: "This computer opens the book without asking for the passphrase. Anyone who
   can use your user account here can open it."
2. Turning it **off** removes the key from the keychain immediately.
3. Neither action is a book change, so neither creates a history entry. The setting
   belongs to the device (DOM-BOOK rule 4).

### 10. Commands

| Id                      | Label                                                               | Shortcut | Context                                      |
| ----------------------- | ------------------------------------------------------------------- | -------- | -------------------------------------------- |
| `book.protect`          | Protect with a passphrase…                                          | —        | Unprotected book (desktop)                   |
| `book.changePassphrase` | Change passphrase…                                                  | —        | Protected book                               |
| `book.showRecoveryKey`  | Show recovery key…                                                  | —        | Protected book                               |
| `book.removeProtection` | Remove protection…                                                  | —        | Protected book (desktop)                     |
| `book.rememberOnDevice` | Remember this book on this device / Forget this book on this device | —        | Protected book (desktop, keychain available) |

## Acceptance criteria

- **FEAT-BOOK-ENCRYPTION-AC1**: Given an unprotected book on desktop, when it is protected
  with a passphrase, then the file is encrypted (opening it without a key returns
  `NeedsKey`), all data is unchanged (the same rows in every table), the recovery-key
  step is shown, and an audit entry "Book protected" exists.
- **FEAT-BOOK-ENCRYPTION-AC2**: Given an unprotected book with two kuducash-made migration
  backups, when it is protected with "Delete 2 unprotected backups" checked, then both
  backups are deleted. When it is unchecked, then both remain.
- **FEAT-BOOK-ENCRYPTION-AC3**: Given a failure during verification (simulated), then the
  temporary file is gone, the original file is byte-for-byte unchanged and still open,
  and an error with a next step is shown.
- **FEAT-BOOK-ENCRYPTION-AC4**: Given a folder with less free space than the book size plus
  10 %, then protecting, changing the passphrase or removing protection stops before
  writing, with the free-space message.
- **FEAT-BOOK-ENCRYPTION-AC5**: Given the recovery-key step, then Continue is disabled until
  "I've saved my recovery key" is ticked. "Skip for now" shows the warning with "Skip
  anyway" and "Back".
- **FEAT-BOOK-ENCRYPTION-AC6**: Given the printout of the recovery key, then it contains the
  book name, date, key and instructions, and none of the book's amounts, accounts or
  descriptions.
- **FEAT-BOOK-ENCRYPTION-AC7**: Given "Change passphrase…" with a wrong current passphrase,
  then an inline error is shown and nothing changes. Given the correct one and a new
  passphrase, then Continue opens the confirmation with Cancel focused. Confirming
  re-encrypts the book with the new key, the old passphrase and old recovery key no
  longer unlock it, the new passphrase and new recovery key do, and an audit entry
  "Passphrase changed" exists.
- **FEAT-BOOK-ENCRYPTION-AC8**: Given the current recovery key typed into "Current passphrase
  or recovery key", then changing the passphrase works the same as with the passphrase.
- **FEAT-BOOK-ENCRYPTION-AC9**: Given "Remember on this device" on, when the passphrase is
  changed, then the keychain holds the new key and the book still opens without a
  prompt on this device.
- **FEAT-BOOK-ENCRYPTION-AC10**: Given web mode with two sessions on the book, when the
  passphrase is changed in session A, then session B is ended, and session A continues
  without unlocking again.
- **FEAT-BOOK-ENCRYPTION-AC11**: Given "Show recovery key…" with the correct passphrase, then
  the current key is shown, matching the one shown after the last passphrase change, and
  an audit entry "Recovery key shown" exists. Given the recovery key instead of the
  passphrase, then it is refused.
- **FEAT-BOOK-ENCRYPTION-AC12**: Given a protected book on desktop, when protection is
  removed after the confirmation, then the file is an unencrypted KuduCash book with
  identical data, the keychain entry is gone, and an audit entry "Protection removed"
  exists.
- **FEAT-BOOK-ENCRYPTION-AC13**: Given web mode, then neither "Protect with a passphrase…"
  nor "Remove protection…" is available in Settings or in the palette.
- **FEAT-BOOK-ENCRYPTION-AC14**: Given a rewrite in progress, then the book is read-only,
  progress is shown, navigation works, and Cancel before the replace step leaves no
  temporary file and no change.
- **FEAT-BOOK-ENCRYPTION-AC15**: Given "Remember on this device" switched on, then the
  keychain entry exists without a passphrase prompt. Switched off, then it is removed at
  once. Neither creates a history entry.
- **FEAT-BOOK-ENCRYPTION-AC16**: Given an unfinished draft transaction, when the passphrase is
  changed, then the draft still exists afterwards.
- **FEAT-BOOK-ENCRYPTION-AC17**: Given the passphrase fields, when a weak passphrase is
  entered, then the submit button stays disabled until the acknowledgment is ticked.
  Given mismatching repeat fields, then an inline error appears after leaving the field.
- **FEAT-BOOK-ENCRYPTION-AC18**: Given all dialogs and steps in this spec, then they can be
  completed with the keyboard only, and every irreversible confirmation uses
  `KConfirmDialog` with Cancel focused (UX-DESIGN-SYSTEM-AC13).

## UX notes

- Copy (English source): "Protection", "This book isn't protected. Anyone with access to
  the file can read it.", "Protected with a passphrase.", "Protect with a passphrase…",
  "Change passphrase…", "Show recovery key…", "Remove protection…", "Remember on this
  device", "Save your recovery key", "I've saved my recovery key", "Skip for now", "Skip
  anyway", "Your book is now protected.", "Passphrase changed.", "Protection removed."
- Long operations show `KPending` with progress inside the dialog (UX-PRINCIPLES P6).
- Plain mode: these screens use no forbidden terms. "Encryption" appears only in
  explanatory text ("encrypted on disk"), never as a label.

## Out of scope

- Unlocking and locking (FEAT-UNLOCK).
- Passphrase rules, recovery-key format, keychain and logging details (NFR-SECURITY).
- Re-encrypting existing backups with a new passphrase.
- Disk encryption, and secure deletion of the old file's traces on disk.
- Sharing a book with other people.

## Open questions

None.

## Resolved questions

1. **Showing the recovery key again.** ADR 0010 says the recovery key is "shown once".
   Since the key is in memory while the book is unlocked, KuduCash can show it again after
   the passphrase is re-entered (section 6), and record each display in the audit
   history. (Proposal: allow it, and add a note to ADR 0010 that "once" means "once
   automatically; again on request with the passphrase". Losing the printout shouldn't
   force a passphrase change.)
   _Proposal accepted. Recorded as ADR 0011, which amends ADR 0010._
2. **Current passphrase for changes.** Require the current passphrase (or recovery key) to
   change or remove protection, even though the book is unlocked? (Proposal: yes.)
   _Proposal accepted_
3. **Deleting unprotected backups.** When protecting a book, offer to delete kuducash-made
   unprotected backups, checked by default? (Proposal: yes. They would otherwise undo the
   protection.)
   _Proposal accepted_
4. **Confirming the recovery key was saved.** Use a checkbox, rather than asking the user to
   retype part of the key? (Proposal: checkbox. Retyping adds friction and protects
   little.)
   _Proposal accepted_
5. **Remember without a passphrase.** Turning on "Remember on this device" while unlocked,
   without asking for the passphrase again? (Proposal: yes. The book is already open by
   its owner.)
   _Proposal accepted_
6. **Printing the recovery key (section 4.2).** The spec says web mode prints "via
   `window.print()` on a dedicated print route". M6a prints a print-only block inside the
   recovery-key step instead: a separate route would have to hand the key over through
   shared state, which NFR-SECURITY 7.2 forbids. Should 4.2 say "prints the recovery-key
   step with a print-only layout" instead? (Proposal: yes. The printout is the same.)
   _Proposal accepted_
