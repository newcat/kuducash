---
id: FEAT-UNLOCK
title: Unlock and lock — unlock screen, recovery-key unlock, remembered devices, locking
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
    FEAT-BOOK-ENCRYPTION,
    FEAT-BOOK-CREATE,
  ]
---

## Summary

The **unlock screen** (the "Unlock" state of UX-APP-SHELL 1) and everything around
locking:

- unlocking with the passphrase or the recovery key,
- automatic unlocking on desktops that remember the book,
- what happens after a lock (manual, idle, sleep, server restart),
- how several browser tabs stay in step,
- in web mode, how unlocking _is_ logging in (ADR 0010).

## Context & motivation

Unlocking happens every day, so it must be fast and clear, and it must never be
confusing about _which_ book is being unlocked or _why_ it locked. In web mode, the
unlock screen is the server's only login, so it also has to show rate limiting and
failed attempts honestly.

## User stories

- As a user, I want to open my protected book by typing my passphrase and pressing
  Enter.
- As a user who forgot the passphrase, I want to unlock with my recovery key and then
  set a new passphrase.
- As a desktop user who chose "Remember on this device", I want my book to open without
  a prompt.
- As a user coming back to a locked book, I want to know why it locked and whether
  anything was lost.
- As a web-mode user, I want to see if someone has been trying to guess my passphrase.

## Behaviour

### 1. When the unlock screen appears

1. **Desktop:** opening an encrypted book that returns `NeedsKey` (DOM-BOOK rule 11),
   unless a remembered key unlocks it (section 4), and after any lock (section 5).
2. **Web mode:**
   - choosing a book on the start screen (UX-APP-SHELL 2.3);
   - opening a route without an unlocked session (UX-APP-SHELL 4.3; the route is kept and
     opened after unlocking);
   - any API response saying the session is locked or ended (section 6).

### 2. The unlock screen

1. A calm, centred column (`--k-measure`) in the main area. There is no sidebar, because
   no book is open (UX-APP-SHELL 1). The window title is "KuduCash" (UX-APP-SHELL 9.2).
2. **Heading:** "Unlock {book}". `{book}` is the book name if the desktop recent-books list
   knows it (UX-APP-SHELL 2.2), and otherwise the file name. In web mode it's always the
   file name (DOM-BOOK rule 22).
3. **Status message** (`KInlineMessage`, `info`), only when it applies, one at a time, in
   this priority:
   1. "Unfinished transactions were discarded when the book locked." (UX-APP-SHELL 4.7)
   2. "Locked after {n} minutes without activity." (idle lock, NFR-SECURITY 3)
   3. "Locked because your computer went to sleep." / "…the screen was locked."
   4. "The KuduCash server restarted, so your book was locked." (web; known when an existing
      session cookie is rejected as unknown)
   5. "Your session ended after {n} hours." (web, maximum session length)
   6. "Locked on another device or tab." (web, "Lock everywhere", or a passphrase change
      in another session, FEAT-BOOK-ENCRYPTION 5.4)
   7. "The saved passphrase on this device no longer works. Enter the current
      passphrase." (desktop, section 4.3)
4. **Passphrase field** (`autocomplete="current-password"`, show/hide toggle), focused when
   the screen appears. A **"Caps Lock is on"** hint appears below it while Caps Lock is
   detected (with the keyboard event's `getModifierState`).
5. **Remember on this device** (desktop only, checkbox, off by default, disabled with an
   explanation if no keychain is available, NFR-SECURITY 8.3).
6. **Unlock** (primary button). `Enter` in the field also unlocks.
7. **Use recovery key instead** (an `KLink`-styled button) switches the field to a
   recovery-key field (section 3). **Use passphrase instead** switches back.
8. **Secondary actions:** **Open another book…** (desktop: the start screen in the same
   window) and **Choose another book** (web: the start screen).

### 3. Unlocking with the recovery key

1. The recovery-key field uses the monospace font and accepts input per NFR-SECURITY 2.2.
   While typing, it formats the input into groups of 4 with hyphens, without moving the
   cursor unexpectedly. Pasting a whole key works.
2. Checksum errors are shown inline before submitting (NFR-SECURITY 2.2). **Unlock** is
   enabled only for a complete key with a valid checksum.
3. After unlocking with the recovery key, a **banner** (UX-APP-SHELL 11.2, `info`,
   dismissible) appears in the open book: "You unlocked with your recovery key. If you've
   forgotten your passphrase, set a new one now." with the action **Change passphrase…**
   (FEAT-BOOK-ENCRYPTION 5, where the recovery key counts as the current passphrase).

### 4. Remembered devices (desktop)

1. Opening a book with a key in the keychain (NFR-SECURITY 8) unlocks it **without
   showing the unlock screen**. The book opens directly.
2. After a **lock** (manual, idle or sleep) of a remembered book, the unlock screen shows a
   single primary button, **Unlock**, that uses the keychain (one click, no passphrase),
   plus **Use passphrase instead**. This keeps "Lock" meaningful as a visible state, even
   for remembered books.
3. If the remembered key doesn't unlock the book (e.g. the passphrase was changed on
   another device), KuduCash deletes the keychain entry (NFR-SECURITY 8.2) and shows the
   unlock screen with status message 7.
4. Ticking "Remember on this device" on the unlock screen stores the key after a
   successful unlock.

### 5. Locking

1. **Lock book** (`Mod+Shift+L`, UX-APP-SHELL 7.2, available for encrypted books only):
   - follows UX-APP-SHELL 4.7 for drafts (confirmation with "Discard" / "Go to draft");
   - then closes the book's connection and wipes the key (NFR-SECURITY 7.1);
   - in web mode it also ends the session on the server (NFR-SECURITY 4.4);
   - then shows the unlock screen **for the same book**.
2. **Lock everywhere** (web mode, book menu) ends all sessions of the book (NFR-SECURITY
   4.4). Other devices and tabs then show status message 6.
3. **Idle and sleep locks** (NFR-SECURITY 3) work like Lock book, but discard drafts
   without asking and then show status message 1 or 2/3.
4. **Unprotected books** (desktop) can't be locked. The command isn't available, and the
   book menu doesn't show it.
5. Locking isn't a book change, so it creates no history entry.

### 6. Web mode: sessions, tabs and errors

1. **Unlocking is logging in.** Submitting the unlock form sends the passphrase or
   recovery key once (NFR-SECURITY 7.2) to the unlock endpoint. Success sets the session
   cookie (NFR-SECURITY 4.2) and continues to the kept route, or the last route of that
   book in this browser, or Overview.
2. **Rate limiting:** a 429 response disables **Unlock** and shows "Too many attempts. Try
   again in {time}." with a live countdown (NFR-SECURITY 5.1). The field stays usable.
   When the countdown ends, the button is enabled again.
3. **Plain HTTP refused:** when the server refuses unlocking over plain HTTP
   (NFR-SECURITY 5.4), the screen shows that explanation instead of the form.
4. **Several tabs:** tabs of the same browser share the cookie. A lock or unlock in one tab
   is announced to the others via `BroadcastChannel`, so they switch to the unlock screen
   or back to their view within 1 second, without waiting for their next request. Tabs
   without `BroadcastChannel` support switch on their next request.
5. **Locked responses:** any API request answered with "session locked" or "session ended"
   moves the tab to the unlock screen. The current route is kept for after unlocking, and
   the status message follows section 2.3 (server restart, maximum length, locked
   elsewhere).
6. **Failed attempts since the last unlock:** after a successful unlock, if there were
   failed attempts for this book since the previous successful unlock (counted by the
   server in memory, so since the server started at most), a `warning` banner says: "There
   were {count} failed unlock attempts since you last unlocked. The latest was {time}
   from {address}." It's dismissible, and nothing about it is stored in the book.

### 7. After unlocking

1. If the book needs migration, the migration screen follows (FEAT-BOOK-CREATE 5).
2. Otherwise, the open-book state appears: desktop shows the last view of that book
   (UX-APP-SHELL 4.4), and web shows the kept route (6.1).
3. If the book wasn't closed cleanly, the integrity check and its banner follow (DOM-BOOK
   rule 20, UX-APP-SHELL 11.2).

### 8. Errors

1. **Wrong passphrase or recovery key:** "That passphrase doesn't unlock this book." (or
   "That recovery key doesn't unlock this book."). The field is cleared and focused
   (NFR-SECURITY 7.2), and the message is announced politely.
2. **Other outcomes** while unlocking (`Damaged`, `TooNew`, `NotFound`, `InUse`, …) are shown
   inline with a next step (UX-APP-SHELL 1.1).
3. **Pending:** while the key is derived (about a second), the Unlock button shows its
   pending state (UX-DESIGN-SYSTEM `KButton`), and the field is read-only.

### 9. Commands

| Id                    | Label           | Shortcut      | Context                                           |
| --------------------- | --------------- | ------------- | ------------------------------------------------- |
| `book.lock`           | Lock book       | `Mod+Shift+L` | Open encrypted book (defined in UX-APP-SHELL 7.2) |
| `book.lockEverywhere` | Lock everywhere | —             | Web mode, open book                               |

The unlock screen has no palette (UX-APP-SHELL 6.8).

## Acceptance criteria

- **FEAT-UNLOCK-AC1**: Given an encrypted book "My finances" in the desktop recent list, when
  it is opened, then the unlock screen shows "Unlock My finances" with the passphrase
  field focused. Typing the correct passphrase and pressing Enter opens the book on its
  last view.
- **FEAT-UNLOCK-AC2**: Given web mode and a book file `household.kuducash`, when it is chosen on
  the start screen, then the heading is "Unlock household.kuducash" (never the book name).
- **FEAT-UNLOCK-AC3**: Given a wrong passphrase, then the inline error is shown and
  announced, the field is empty and focused, and no book data is loaded.
- **FEAT-UNLOCK-AC4**: Given Caps Lock on while typing in the passphrase field, then the
  "Caps Lock is on" hint is shown. When Caps Lock is turned off, then it disappears.
- **FEAT-UNLOCK-AC5**: Given "Use recovery key instead" and a key pasted without hyphens in
  lower case, then the field shows it grouped, Unlock is enabled, and unlocking works.
  After that, the banner offering "Change passphrase…" appears in the open book.
- **FEAT-UNLOCK-AC6**: Given a recovery key with one wrong character, then the checksum error
  appears before submitting, and Unlock stays disabled.
- **FEAT-UNLOCK-AC7**: Given desktop with the book remembered on this device, when the book is
  opened, then it opens without the unlock screen. After Lock book, then the unlock
  screen shows a one-click "Unlock" that opens it without a passphrase.
- **FEAT-UNLOCK-AC8**: Given a remembered key that no longer works, when the book is opened,
  then the keychain entry is removed and the unlock screen shows "The saved passphrase on
  this device no longer works."
- **FEAT-UNLOCK-AC9**: Given an open encrypted book with a draft, when `Mod+Shift+L` is
  pressed and "Discard" chosen, then the unlock screen for the same book appears, the key
  is no longer in memory (verified via a test hook in a debug build), and no history
  entry is created.
- **FEAT-UNLOCK-AC10**: Given an idle lock with a discarded draft, then the unlock screen
  shows "Unfinished transactions were discarded when the book locked." Given an idle lock
  without drafts, then it shows "Locked after 15 minutes without activity."
- **FEAT-UNLOCK-AC11**: Given an unprotected book on desktop, then "Lock book" isn't in the
  palette or the book menu, and `Mod+Shift+L` does nothing.
- **FEAT-UNLOCK-AC12**: Given web mode and a deep link `/accounts/<id>` without a session, when
  the user unlocks, then that account's register opens.
- **FEAT-UNLOCK-AC13**: Given two tabs of one browser on the same book, when tab A locks,
  then tab B shows the unlock screen within 1 second. When tab A unlocks again, then tab B
  returns to its view within 1 second.
- **FEAT-UNLOCK-AC14**: Given the server restarts while a tab is open, when the tab makes its
  next request, then it shows the unlock screen with "The KuduCash server restarted, so your
  book was locked."
- **FEAT-UNLOCK-AC15**: Given six failed unlocks from one address, then the screen shows "Too
  many attempts. Try again in 1 second." with a countdown, and Unlock is disabled until
  it ends.
- **FEAT-UNLOCK-AC16**: Given three failed attempts from 192.168.1.40 since the last unlock,
  when the correct passphrase is entered, then the warning banner reports 3 attempts with
  the latest time and that address. After a second unlock without failures in between, no
  banner appears.
- **FEAT-UNLOCK-AC17**: Given "Lock everywhere" in session A, then session B's next request
  (or its broadcast) shows "Locked on another device or tab."
- **FEAT-UNLOCK-AC18**: Given an encrypted book needing migration, when it is unlocked, then
  the migration screen appears before the book opens.
- **FEAT-UNLOCK-AC19**: Given the unlock screen, then it can be completed with the keyboard
  only, every field has a visible label, and no plain-mode forbidden term appears.

## UX notes

- Copy (English source): "Unlock {book}", "Passphrase", "Caps Lock is on", "Remember on this
  device", "Unlock", "Use recovery key instead", "Use passphrase instead", "Open another
  book…", "Choose another book", "That passphrase doesn't unlock this book.", "That
  recovery key doesn't unlock this book.", plus the status messages in section 2.3.
- The unlock screen shows no amounts, account names or other book data.
- Pending: the derivation pending state uses `KButton` pending (UX-DESIGN-SYSTEM).

## Out of scope

- Passphrase, recovery key and session rules (NFR-SECURITY).
- Changing the passphrase or protection (FEAT-BOOK-ENCRYPTION).
- OS biometric prompts (Touch ID, Windows Hello) before using a remembered key.
- Several books unlocked in one web session (UX-APP-SHELL 1.3).

## Open questions

None.

## Resolved questions

1. **After a lock with a remembered key.** Show a one-click "Unlock" (section 4.2) instead of
   unlocking automatically again? Automatic unlocking would make "Lock book" look broken.
   NFR-SECURITY 3.3 says "unlocking happens automatically", so this would refine it.
   (Proposal: one-click after a lock; automatic only when opening the book. Update the
   wording of NFR-SECURITY 3.3 accordingly.)
   _Proposal accepted. NFR-SECURITY 3.3 reworded._
2. **Failed-attempts banner.** Show failed unlock attempts since the last unlock, with time
   and address, in web mode (section 6.6)? (Proposal: yes. It's in server memory only and
   never written to the book.)
   _Proposal accepted_
3. **Clearing the field after a wrong passphrase.** (Proposal: yes, per NFR-SECURITY 7.2,
   even though fixing a typo then means retyping.)
   _Proposal accepted_
4. **Tab sync.** Use `BroadcastChannel` to keep tabs in step within 1 second (section 6.4)?
   (Proposal: yes.)
   _Proposal accepted_
