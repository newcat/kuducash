---
id: UX-APP-SHELL
title: App shell — layout, navigation, command palette and keyboard model
status: implemented
depends_on:
  [
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    DOM-GLOSSARY,
    DOM-BOOK,
    DOM-ACCOUNT,
    DOM-HISTORY,
  ]
---

## Summary

The frame every view lives in: which screens exist before and after a book is open,
the sidebar with the main areas and the account tree, the main area and its view
header, navigation and history, the command palette, the global keyboard shortcuts and
the browser-reserved shortcuts KuduCash never binds, window titles, focus management, and
where feedback (toasts, banners) appears. Features add their views and commands into
this frame instead of inventing their own navigation.

## Context & motivation

GnuCash opens a separate tab for every account register, report and dialog. Users end
up with dozens of tabs, modal dialogs stacked on top of them, and menus that differ by
platform. Common commands are buried in menus, and shortcuts are incomplete.

UX-PRINCIPLES already decides the overall shape: a **sidebar + main area + command
palette**, one view at a time, back and forward navigation, keyboard first, and desktop
and web looking the same (P4, P9, "Layout and navigation"). It defers the details to
this spec: the layout, the palette, the shortcut list and the browser-reserved
shortcuts (UX-PRINCIPLES-AC1, AC16).

## User stories

- As a primary user, I want to see all my accounts and their balances at a glance, and
  get to any of them in one click, so that I always know where I am.
- As a keyboard user, I want to reach any account, view or command from the keyboard
  without memorising menus, so that daily entry is fast.
- As an expert, I want consistent shortcuts that work the same in every view, so that
  I can build muscle memory.
- As a web-mode user, I want KuduCash to leave my browser's own shortcuts alone, so that I
  can still close tabs, reload and use browser search.
- As a user, I want back and forward to work like in a browser, so that I can jump to a
  transaction and return to where I was.

## Behaviour

### 1. Shell states

The shell is always in exactly one of these states:

| State                | When                                                                              | Shows                                                                                             |
| -------------------- | --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| **Start**            | No book is open (desktop), or no session exists (web mode)                        | The start screen (section 2)                                                                      |
| **Unlock**           | An encrypted book was chosen but isn't unlocked yet, or was locked                | The unlock screen (content in FEAT-UNLOCK)                                                        |
| **Migration needed** | Opening returned `NeedsMigration` (DOM-BOOK rule 17)                              | The migration screen (content in FEAT-BOOK-CREATE), with its confirmation                         |
| **Open**             | A book is open and unlocked                                                       | Sidebar + main area (sections 3–5)                                                                |
| **Fatal**            | The core can't continue (e.g. the book became unreadable, or a web session ended) | A full-window message following P8, with the next step (e.g. "Open another book", "Unlock again") |

1. Outcomes of opening a book that aren't `Opened`, `NeedsKey` or `NeedsMigration`
   (`WrongKey`, `NotFound`, `NotAKuduCashBook`, `InUse`, `TooNew`, `Damaged`,
   DOM-BOOK rule 11) are shown on the screen they came from, as an `KInlineMessage`
   with the next step. They never appear as a modal dialog or a raw error code.
2. **Desktop:** each window shows at most one book. Opening a book that is already open
   in this process focuses its window (DOM-BOOK rule 13). Opening a different book from
   an open window opens it in a new window; the current book stays open.
3. **Web mode:** a session holds exactly one unlocked book (ADR 0007, ADR 0010). To
   switch books, the user locks the current book (which ends the session) and picks
   another on the start screen.

### 2. Start screen

1. One calm column, centred: the KuduCash name, then the list of **recent books**, then
   the actions **Create a book**, **Open a book…** (desktop only, native file dialog via
   the `Platform` interface) and **Import from GnuCash…**.
2. **Desktop:** recent books are app preferences (DOM-BOOK rule 4), listed by book name
   with the folder path in `text-muted` beneath it. A missing file is shown as
   unavailable, with "Remove from list".
3. **Web mode:** the list shows the `.kuducash` files in the server's books directory by
   file name. Unencrypted books are listed as unavailable with the explanation from
   DOM-BOOK rule 22.
4. Empty state (no recent books): "No books yet. Create one to get started, or import
   your GnuCash book." with **Create a book** as the primary action (P8).
5. The list is keyboard navigable (arrow keys, Enter opens). Content and flows behind
   the actions belong to FEAT-BOOK-CREATE, FEAT-UNLOCK and FEAT-IMPORT-GNUCASH.

### 3. Layout of an open book

```
┌───────────────┬──────────────────────────────────────────────────────┐
│ Household  ▾  │ Checking                         [+ Add transaction] ⋯│  ← view header
│ ⌕ Search  ⌘K  │──────────────────────────────────────────────────────│
│               │                                                      │
│ Overview      │                                                      │
│ Reports       │                 view content                         │
│ Import        │                                                      │
│               │                                                      │
│ ACCOUNTS      │                                                      │
│ ▸ Checking  €3,180.25                                                │
│   Savings  €12,400.00                                                │
│ ▾ Credit card  −€312.40                                              │
│               │                                                      │
│ CATEGORIES    │                                                      │
│ ▸ Groceries    €412.80                                               │
│ …             │                                    ┌───────────────┐ │
│               │                                    │ toast  [Undo] │ │
│ ⚙ Settings    │                                    └───────────────┘ │
└───────────────┴──────────────────────────────────────────────────────┘
```

1. **Sidebar** (`nav` landmark) on `k-color-canvas`, and the **main area** (`main`
   landmark) on `k-color-surface`. No top bar or status bar. The desktop window chrome
   follows the OS (UX-DESIGN-SYSTEM 9.4).
2. **Sidebar, top to bottom:**
   1. **Book menu**: the book name, followed by an icon button (`ellipsis-vertical`,
      accessible name "Book menu: {name}") that opens a menu of book-level commands
      (Book settings, Check book, Lock book, Close book on desktop, Open another book…).
      The name itself is plain text, not a control: the icon shows that there is a menu.
   2. **Search field**: looks like a search input and opens the command palette
      (section 6) when clicked or focused. Shows the `Mod+K` hint as `KKbd`.
   3. **Main areas**: Overview, Reports, Import. A feature spec adds a main area only by
      changing this list. Import is not a view of its own: it is a button that starts a
      statement import (**Import a statement…**, FEAT-IMPORT-BANK 1.6), and it is never
      shown as current.
   4. **Account tree** (section 3.1).
   5. **Settings**, pinned at the bottom.
3. **Sidebar width:** 260 px by default, resizable between 200 and 400 px by dragging
   its edge or with the keyboard (arrow keys on the focused resize handle, which has an
   accessible name). The width is an app preference.
4. **Collapsing:** `Mod+\` toggles the sidebar. Collapsed, the main area takes the full
   width, and the palette still reaches everything.
5. **Narrow windows** (web mode from 768 to 1023 px wide, UX-PRINCIPLES): the sidebar is
   collapsed by default and opens as an overlay drawer above the main area, with a
   scrim. `Esc` or choosing an item closes it.
6. **Main area:** one view at a time. Each view starts with a **view header**: the view
   title as the page's only `h1` (`k-text-xl`); for an account, its parent path in
   `text-muted` above the title (a view below another may name that parent there as a
   link to it); at most one primary action (`KButton primary`, at
   most one per view, UX-DESIGN-SYSTEM); and an overflow `KMenu` (`⋯`) with the
   view's other commands. An editor with unsaved changes may show **Discard changes**
   (not primary) beside the primary action. View-specific toolbars sit below the header and are defined
   by feature specs.
7. Views never open in a separate window or tab of their own. Secondary content uses a
   **detail panel** inside the view, or an `KDialog` for short forms. Dialogs are never
   stacked more than one deep.

#### 3.1 Account tree

1. The tree shows the account tree (DOM-ACCOUNT) as a WAI-ARIA tree: arrow keys move
   and expand or collapse, Home and End jump, typing a letter jumps to the next account
   starting with it, and Enter opens the account's view.
2. **Plain mode:** two groups, **Accounts** (Asset and Liability classes) and
   **Categories** (Income and Expense classes). Opening balance accounts don't appear
   in the tree; they are reachable from Settings as "Starting balances". Other Equity
   accounts (kind `other`) appear in a third group, **Other**, after Categories. This
   group is shown only when such accounts exist. **Expert mode:** five groups named by class (Assets, Liabilities, Equity,
   Income, Expenses).
3. Each row shows the account name and its balance as `KAmount` (right-aligned,
   tabular), using the balance definition and the sign rules of FEAT-ACCOUNTS. Group
   (placeholder) rows show their total, in semibold.
4. **Hidden** accounts are left out unless "Show hidden accounts" is on (a command and
   a toggle at the end of the tree) (DOM-ACCOUNT rule 12).
5. The open account is shown as selected (`surface-selected` plus accent bar,
   UX-DESIGN-SYSTEM 8.2). Expanded or collapsed state is remembered per book on this
   device.
6. An account with an unfinished draft (UX-PRINCIPLES P5) shows a small "Draft" badge,
   so a draft is never silently forgotten.
7. Each row has a context menu (`KContextMenu`) with the account commands defined in
   FEAT-ACCOUNTS.
8. The tree is virtualised so that books with thousands of accounts stay responsive
   (NFR-PERFORMANCE).

### 4. Navigation and history

1. Every view has a **route**. Routes identify the view and its main parameters, e.g.
   `/overview`, `/accounts/<account_id>`, `/accounts/<account_id>/transactions/<transaction_id>`,
   `/reports/<report>`, `/settings/<section>`. Feature specs define their
   own routes under these prefixes. A route never contains amounts, descriptions,
   passphrases or other financial data (CLAUDE.md §5.3, NFR-SECURITY).
2. **Back and forward** move through the views visited in this window or tab, restoring
   the scroll position and selection of the view returned to.
   - Desktop: `Alt+←`/`Alt+→` (Windows, Linux), `Cmd+[`/`Cmd+]` (macOS), and mouse
     buttons 4 and 5.
   - Web mode: the browser's own back and forward (buttons, shortcuts and gestures).
     KuduCash binds no shortcut for them.
3. **Web mode deep links:** reloading the page or opening a route URL in a new tab shows
   the same view, provided the session is unlocked. Otherwise the unlock screen
   appears first and then continues to that view. A new tab that doesn't know which
   book to unlock shows the start screen first; the book opened from its list then
   continues to that view.
4. **Desktop:** the window reopens on the last view of the book it shows. On a fresh
   book, it opens on Overview.
5. An unknown or stale route (e.g. a deleted account) shows a "not found" message in
   the main area with a link to Overview, never a blank page.
6. Navigating away from a view with an unfinished edit keeps it as a draft
   (UX-PRINCIPLES P5). The shell provides drafts storage keyed by route for the
   session; features decide what a draft contains.
7. **Closing or locking with a draft.** A draft isn't in the change history and can't
   be undone once discarded. When the desktop window is closed, the book is locked by
   command, or the web session is ended while a draft exists, an `KConfirmDialog` asks
   "Discard your unfinished transaction in Checking?" (naming the account; with
   several: "Discard 2 unfinished transactions?"), with **Discard** and **Go to
   draft** (which cancels and opens the draft). This is one of the confirmation cases
   in UX-PRINCIPLES P5. An idle-timeout lock (NFR-SECURITY) can't wait for an answer:
   it discards drafts without asking, and the unlock screen then says "Unfinished
   transactions were discarded when the book locked."

### 5. Commands

1. Every user action that isn't plain typing in a field is a **command** in one
   **command registry**. Each command has: a stable id (e.g. `transaction.new`), a
   localisable label, an optional shortcut, an optional icon, a context (global, or
   the views and selection it applies to), whether it is available right now, and its
   handler.
2. The **palette, menus, context menus, tooltips and the shortcut help** all read from
   the registry, so a command shows the same label and shortcut everywhere
   (UX-PRINCIPLES P4, AC1).
3. Feature specs list their commands, with ids, labels and shortcuts, in their own UX
   notes. A shortcut may only be added if it doesn't collide with the global shortcuts
   (section 7.2) or the reserved list (section 7.4), in any context where both apply.
   An automated test fails on collisions.
4. **Undo and redo** are global commands. Their palette labels and tooltips include the
   preview from DOM-HISTORY (`peek_undo`, `peek_redo`), e.g. "Undo: Deleted transaction
   'REWE Markt'". When there's nothing to undo, the command is shown but unavailable.

### 6. Command palette

1. Opened with `Mod+K` from anywhere in the open-book state (also while typing in a
   field), or by activating the sidebar search field. It is a modal `KDialog`
   containing an `KCombobox` (Reka `Dialog` + `Combobox`), centred near the top of
   the window, 640 px wide (full width minus margins in narrow windows).
2. With an empty query it shows, in order: **Recent** (the last 5 commands and
   destinations used in this book), then the commands available in the current view,
   then global commands.
3. Typing searches across:
   - **commands** available in the current context, by label and by synonyms;
   - **go to** destinations: accounts and categories (by name and full path, including
     hidden ones, marked as such), main areas, reports and settings sections;
   - **transactions**: the query is passed to FEAT-SEARCH, and the palette shows its
     first results, plus "Search all transactions for '…'" which opens the search view.
4. Results are grouped (Recent, Commands, Go to, Transactions). Each result shows its
   label, an icon, its location or account path in `text-muted`, and its shortcut as
   `KKbd`. Unavailable commands aren't listed.
5. Matching is case- and accent-insensitive, matches word prefixes and initials (e.g.
   "ccard" finds "Credit card"), and ranks exact and prefix matches first. Results
   update within 100 ms of typing (P6), with the accounts of the NFR-PERFORMANCE reference
   book.
6. `↑`/`↓` move, `Enter` runs the command or navigates, `Esc` closes and returns focus to
   where it was. `Tab` doesn't leave the palette.
7. **Prefixes** narrow the search: `>` commands only, `@` accounts and categories only,
   `#` transactions only. The prefixes are shown as hints in the empty palette.
8. In the start, unlock and fatal states, the palette is not available.

### 7. Keyboard model

#### 7.1 Conventions

1. `Mod` means `Cmd` on macOS and `Ctrl` elsewhere (UX-PRINCIPLES P4). Shortcuts are
   shown with the platform's symbols via `KKbd`.
2. **Single-key shortcuts** (a letter, `/` or `?` with no modifier) only work when focus
   is not in a text field, combobox or other editable control. They can be turned off
   with the app preference "Single-key shortcuts" (WCAG 2.2 SC 2.1.4). Turning them off
   leaves every command reachable through the palette and its `Mod` shortcuts.
3. **Sequences** (e.g. `G` then `O`) must be completed within 1 s and follow the same
   rules as single-key shortcuts.
4. Shortcuts that are bound in a field (e.g. arrow keys in an `KAmountInput`) take
   precedence over view and global shortcuts, except `Mod+K` and `Esc`.
5. `Esc` closes the innermost open layer (menu, popover, palette, dialog, drawer), in
   that order. With nothing open, it does nothing at shell level.

#### 7.2 Global shortcuts

| Command                              | Shortcut                                                                | Notes                                                                      |
| ------------------------------------ | ----------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| Open command palette                 | `Mod+K`                                                                 | Also while typing in a field                                               |
| Undo                                 | `Mod+Z`                                                                 | Only outside text fields; inside a text field the field's own undo applies |
| Redo                                 | `Mod+Shift+Z`; also `Ctrl+Y` on Windows and Linux                       | Same rule as Undo                                                          |
| New transaction                      | `N`                                                                     | Single key. In an account view, the account is preselected                 |
| Search transactions                  | `/`                                                                     | Single key. Opens the search view (FEAT-SEARCH)                            |
| Go to account or category…           | `G` then `A`                                                            | Opens the palette with the `@` prefix                                      |
| Go to Overview                       | `G` then `O`                                                            |                                                                            |
| Go to Reports                        | `G` then `R`                                                            |                                                                            |
| Import a statement…                  | `G` then `I`                                                            | Same as the sidebar's Import (section 3.2.3, FEAT-IMPORT-BANK 1.6)         |
| Toggle sidebar                       | `Mod+\`                                                                 |                                                                            |
| Move focus to next / previous region | `F6` / `Shift+F6`                                                       | Cycles sidebar → main area → toasts (if any)                               |
| Focus the newest toast               | `F8`                                                                    | Reka `Toast` viewport hotkey; `Esc` returns focus                          |
| Keyboard shortcuts                   | `?`, and `Mod+/`                                                        | Opens the shortcut help (section 7.3)                                      |
| Settings                             | `Mod+,`                                                                 |                                                                            |
| Lock book                            | `Mod+Shift+L`                                                           | Encrypted books only                                                       |
| Back / Forward                       | Desktop only: `Alt+←`/`Alt+→` (Windows, Linux), `Cmd+[`/`Cmd+]` (macOS) | Web mode uses the browser's own                                            |
| Open a book…                         | Desktop only: `Mod+O`                                                   |                                                                            |
| Close window                         | Desktop only: `Mod+W`                                                   | Closes the book shown in that window                                       |
| Zoom in / out / reset                | Desktop only: `Mod+=` / `Mod+-` / `Mod+0`                               | Web mode uses the browser's zoom                                           |

#### 7.3 Shortcut help

`?` opens an `KDialog` listing every command with a shortcut, from the registry,
grouped as Global and Current view, with a filter field. It reflects the platform's
modifier and whether single-key shortcuts are on.

#### 7.4 Browser-reserved shortcuts (web mode)

In web mode, KuduCash binds **none** of the following, in any view, and never calls
`preventDefault` on them (UX-PRINCIPLES-AC16). `Mod` as above; "1–9" means each digit.

| Shortcut                                                                               | Browser use                                     |
| -------------------------------------------------------------------------------------- | ----------------------------------------------- |
| `Mod+T`, `Mod+Shift+T`, `Mod+N`, `Mod+Shift+N`                                         | New tab, reopen tab, new window, private window |
| `Mod+W`, `Mod+Shift+W`, `Mod+Q`, `Ctrl+F4`, `Alt+F4`                                   | Close tab or window, quit                       |
| `Ctrl+Tab`, `Ctrl+Shift+Tab`, `Ctrl+PageUp`, `Ctrl+PageDown`, `Mod+1–9`, `Cmd+Alt+←/→` | Switch tabs                                     |
| `Mod+L`, `Alt+D`, `F6` _(see note)_                                                    | Address bar                                     |
| `Mod+R`, `Mod+Shift+R`, `F5`, `Ctrl+F5`                                                | Reload                                          |
| `Mod+F`, `Mod+G`, `Mod+Shift+G`, `F3`                                                  | Find in page                                    |
| `Mod+P`, `Mod+S`, `Mod+O`                                                              | Print, save page, open file                     |
| `Mod+D`, `Mod+Shift+D`, `Mod+Shift+B`, `Mod+Shift+O`                                   | Bookmarks                                       |
| `Mod+H`, `Mod+Y`, `Mod+J`, `Mod+Shift+Delete`                                          | History, downloads, clear data                  |
| `Mod+=`, `Mod++`, `Mod+-`, `Mod+0`                                                     | Zoom                                            |
| `Alt+←`, `Alt+→`, `Cmd+[`, `Cmd+]`, `Backspace` (outside fields)                       | Back and forward                                |
| `F11`, `Mod+Shift+F`, `Ctrl+Cmd+F`                                                     | Full screen                                     |
| `F12`, `Mod+Shift+I`, `Mod+Shift+J`, `Mod+Shift+C`, `Mod+U`, `Cmd+Alt+I`               | Developer tools, view source                    |
| `Mod+Shift+M`, `Mod+Shift+Q`, `Mod+E`, `Mod+K` _(see note)_                            | Profile switcher, search bar                    |

Notes:

- **`F6`:** browsers use `F6` to cycle between the page and the browser chrome. In web
  mode, KuduCash's region cycling (7.2) runs only while focus is already inside the page,
  and lets the browser handle the `F6` press that leaves the last region.
- **`Mod+K`:** some browsers use it to focus the search bar. KuduCash deliberately binds
  `Mod+K` for the palette in both modes, because it's the widely known convention for
  command palettes and the browser's search bar has other shortcuts (`Mod+L`, `Alt+D`).
  This is the only exception to the list. See Open questions.
- `Mod+Y` is listed because Chrome on macOS uses `Cmd+Y` for history. On Windows and
  Linux, `Ctrl+Y` for Redo stays allowed in web mode.

### 8. Menus on desktop

1. **macOS:** KuduCash has the native application menu bar (an OS convention), built from
   the command registry: KuduCash (About, Settings, Quit), File (Open a book…, recent
   books, Import a statement…, Close window, Lock book), Edit (Undo, Redo, Cut, Copy,
   Paste, Select all), View (Toggle sidebar, Zoom), Go (Back, Forward, Overview,
   Reports, Go to account…), Window, Help (Keyboard shortcuts).
2. **Windows and Linux:** no menu bar. The book menu, the palette and in-view menus
   cover everything, as in web mode (P9). See Open questions.

### 9. Window and document titles

1. Desktop window title: `<book name> — KuduCash`. Web mode document title:
   `<view title> · <book name> — KuduCash`, so browser tabs and history entries are
   meaningful.
2. In the start, unlock and fatal states the title is `KuduCash`, because an encrypted
   book's name isn't readable before unlock (DOM-BOOK rule 22).
3. Titles contain no amounts.

### 10. Focus, landmarks and announcements

1. The first focusable element in the open-book state is a **"Skip to main content"**
   link, visible on focus.
2. After navigating to a view, focus moves to the view's `h1` (made focusable with
   `tabindex="-1"`), and the new title is announced in a polite live region. Back and
   forward restore focus to the element that was focused when the view was left, if
   it still exists.
3. Opening a layer (menu, palette, dialog, drawer) moves focus into it; closing returns
   focus to the element that opened it (Reka behaviour).
4. Tab order follows visual order: sidebar, then main area, then toasts.

### 11. Feedback placement

1. **Toasts** appear bottom inline-end of the main area, not over the sidebar
   (UX-DESIGN-SYSTEM `KToast`), stacked newest on top, at most 3.
2. **Banners** (`KInlineMessage` across the top of the main area, below the view
   header) are for conditions that affect the whole book and persist until resolved.
   The shell defines these:
   - web mode: "Connection to the KuduCash server was lost. Trying again…", with progress
     and a "Try now" action. Changes made while disconnected are not accepted: the
     view becomes read-only until the connection is back.
   - "This book wasn't closed properly last time. KuduCash checked it and found no
     problems." (success, dismissible) or the `Damaged` result (DOM-BOOK rule 20).
     Feature specs may add banners only for book-wide conditions.
3. **Pending indicators** for operations over 300 ms (P6) appear where the result will
   appear (in the view, or on the button that started it), never as a global spinner
   that blocks the window. Navigation is never blocked by a pending operation.

### 12. Settings

1. Settings is a view with sections in a secondary list on its left: **Preferences**
   (app preferences, stored on this device or, in web mode, in the browser), **Book**
   (book settings, DOM-BOOK rule 2, stored in the book) and **Price providers**
   (FEAT-PRICE-PROVIDERS).
2. Preferences defined so far: Theme (System, Light, Dark), Density (Comfortable,
   Compact), Show accounting details (expert mode), Language and formats (NFR-I18N),
   Single-key shortcuts (on by default). Other specs add theirs here.
3. Preference changes take effect immediately, without a Save button (P5), and are
   also reachable as palette commands (e.g. "Switch to compact density").

## Acceptance criteria

- **UX-APP-SHELL-AC1**: Given no book open on desktop, when KuduCash starts, then the start
  screen shows recent books, "Create a book", "Open a book…" and "Import from
  GnuCash…". Given no recent books, then the empty-state text and "Create a book" as the
  primary action are shown.
- **UX-APP-SHELL-AC2**: Given opening a book returns `InUse`, `WrongKey`, `NotFound`,
  `NotAKuduCashBook`, `TooNew` or `Damaged`, then an inline message with a next step
  appears on the originating screen, and no modal dialog opens.
- **UX-APP-SHELL-AC3**: Given an open book in plain mode, then the sidebar shows the main
  areas (Overview, Reports, Import), an "Accounts" group with Asset and Liability
  accounts, a "Categories" group with Income and Expense accounts, no Equity accounts,
  and Settings. Given expert mode, then five groups named by account class are shown.
- **UX-APP-SHELL-AC4**: Given a hidden account, then it is not in the sidebar tree until
  "Show hidden accounts" is turned on, and it is still found by the palette, marked as
  hidden.
- **UX-APP-SHELL-AC5**: Given focus in the account tree, when using arrow keys, Home, End,
  a letter key and Enter, then focus moves, expands and collapses, jumps by first
  letter, and opens the account's view, per the WAI-ARIA tree pattern.
- **UX-APP-SHELL-AC6**: Given the user navigates Overview → Checking → a transaction, when
  going back twice, then Overview is shown with its previous scroll position, and focus
  returns to the element that was focused there. Going forward shows Checking again.
- **UX-APP-SHELL-AC7**: Given web mode and an unlocked session, when a route URL such as
  `/accounts/<id>` is reloaded, then the same view is shown. Given a locked session,
  then the unlock screen is shown, followed by that view after unlocking.
- **UX-APP-SHELL-AC8**: Given a route for a deleted account, when it is opened, then a
  "not found" message with a link to Overview is shown.
- **UX-APP-SHELL-AC9**: Given any view of an open book, when `Mod+K` is pressed (including
  while typing in a field), then the palette opens with Recent, current-view commands
  and global commands. `Esc` closes it and returns focus to the previous element.
- **UX-APP-SHELL-AC10**: Given a book with accounts "Credit card" and "Cash", when "ccard"
  is typed in the palette, then "Credit card" is the first account result. Given
  `@cash`, then only accounts and categories are listed. Given the NFR-PERFORMANCE
  reference book, then results update within 100 ms of each keystroke (hot-path test
  P5).
- **UX-APP-SHELL-AC11**: Given a transaction "REWE Markt" was just deleted, then the
  palette's Undo command and the Undo tooltip read "Undo: Deleted transaction 'REWE
  Markt'". Given nothing to undo, then Undo is shown as unavailable.
- **UX-APP-SHELL-AC12**: Given the command registry, then every command shown in the
  palette, a menu, a context menu or the shortcut help has the same label and shortcut
  in each place (automated comparison against the registry).
- **UX-APP-SHELL-AC13**: Given the registry, when the shortcut collision test runs, then no
  two commands available in the same context share a shortcut, and no command binds a
  shortcut from the reserved list in section 7.4 except `Mod+K`.
- **UX-APP-SHELL-AC14**: Given web mode, when each shortcut from section 7.4 (except
  `Mod+K`) is dispatched in every view, then KuduCash does not call `preventDefault` and
  runs no command. (Extends UX-PRINCIPLES-AC16.)
- **UX-APP-SHELL-AC15**: Given focus in a text field, when `N`, `/`, `?` or `G` then `O` is
  typed, then the characters are entered into the field and no command runs. Given
  focus outside fields, then the commands run. Given "Single-key shortcuts" turned off,
  then none of these keys runs a command anywhere, and the commands remain available in
  the palette.
- **UX-APP-SHELL-AC16**: Given the open-book state, when `F6` is pressed repeatedly, then
  focus cycles sidebar → main area → toasts (when present). On desktop it wraps; in web
  mode the press that leaves the last region is left to the browser.
- **UX-APP-SHELL-AC17**: Given the user navigates to a view, then focus is on the view's
  `h1` and its title is announced in a polite live region. Given the first Tab press
  after the page loads, then a visible "Skip to main content" link receives focus.
- **UX-APP-SHELL-AC18**: Given a window 768 px wide in web mode, then the sidebar is
  collapsed and opens as an overlay drawer. `Esc` closes it and returns focus to its
  toggle.
- **UX-APP-SHELL-AC19**: Given an open book named "Household" in the Checking view, then
  the desktop window title is "Household — KuduCash" and the web document title is
  "Checking · Household — KuduCash". Given the unlock screen, then the title is "KuduCash".
- **UX-APP-SHELL-AC20**: Given an account with an unfinished draft transaction, then its
  sidebar row shows a "Draft" badge until the draft is saved or discarded.
- **UX-APP-SHELL-AC21**: Given web mode and the server becoming unreachable, then within
  2 s a banner says the connection was lost and that KuduCash is trying again, editing is
  disabled, and navigation between already-loaded views still works. When the
  connection returns, then the banner disappears and editing is enabled again.
- **UX-APP-SHELL-AC22**: Given the Settings view, when Density is changed to Compact, then
  the change applies immediately without a Save button, and the same change is
  available as a palette command.
- **UX-APP-SHELL-AC23**: Given desktop, when a different book is opened from an open
  window, then it opens in a new window and the first book stays open. When a book that
  is already open is opened again, then its existing window is focused.
- **UX-APP-SHELL-AC24**: Given an unfinished draft transaction in Checking, when the
  desktop window is closed or the book is locked by command, then a confirmation asks
  "Discard your unfinished transaction in Checking?". "Go to draft" cancels and opens
  the draft; "Discard" proceeds. Given an idle-timeout lock, then the draft is discarded
  without asking, and the unlock screen says so.
- **UX-APP-SHELL-AC25**: Given a book with an Equity account of kind `other`, then in plain
  mode it appears in an "Other" group after Categories. Given no such account, then no
  "Other" group is shown.

## UX notes

- The palette, tree, menus and dialogs are composed from UX-DESIGN-SYSTEM components
  (`KDialog`, `KCombobox`, `KMenu`, `KContextMenu`, `KInlineMessage`, `KToast`,
  `KKbd`, `KAmount`, `KBadge`, `KEmptyState`). The shell adds no new base components;
  the account tree and the resize handle are shell compositions of them.
- Copy, plain mode: "Accounts", "Categories", "Starting balances", "Show hidden
  accounts", "Search or jump to…" (palette placeholder), "No results for '…'. Try
  another word, or search all transactions." (palette empty state).
- Empty states: an open book with no accounts shows, in the tree, "No accounts yet." with
  an "Add account" action (FEAT-ACCOUNTS).
- Large data: the tree and palette are virtualised; the palette searches incrementally.

## Out of scope

- The content of the start, unlock, migration and import flows (FEAT-BOOK-CREATE,
  FEAT-UNLOCK, FEAT-IMPORT-GNUCASH).
- The Overview, Reports, Search and register views themselves, and their view-specific
  commands and shortcuts (their FEAT- specs).
- Balance definitions and sign rules in the tree (FEAT-ACCOUNTS).
- Idle-lock timeouts (NFR-SECURITY).
- Customisable shortcuts (beyond turning single-key shortcuts off).
- Multiple books open in one window, split views and detachable panels.
- Mobile layouts.

## Open questions

None.

## Resolved questions

1. **`Mod+K` in web mode.** Some browsers use `Ctrl+K`/`Cmd+K` to focus their search bar.
   Should KuduCash bind it anyway (section 7.4 note)? (Proposal: yes. It's the
   established command-palette shortcut, browsers offer `Mod+L`/`Alt+D` instead, and
   the sidebar search field is a mouse alternative.)
   _Proposal accepted_
2. **Single-key shortcuts.** Should KuduCash use single-key shortcuts (`N`, `/`, `?`,
   `G` sequences) at all? `Mod` combinations for "new transaction" are almost all taken
   by browsers (`Mod+N`, `Mod+T`, `Mod+E`…). (Proposal: yes, outside text fields only,
   with a preference to turn them off, on by default, as WCAG 2.1.4 requires.)
   _Proposal accepted_
3. **Windows/Linux menu bar.** Should the desktop app on Windows and Linux have a native
   menu bar like macOS? (Proposal: no. The book menu, palette and in-view menus are
   enough and match web mode; macOS gets one only because the OS always shows it.)
   _Proposal accepted_
4. **Draft on close or lock.** Drafts last for the session (UX-PRINCIPLES P5). What
   happens to an unfinished draft when the window is closed or the book is locked?
   (Proposal: show an `KConfirmDialog` "Discard your unfinished transaction in
   Checking?" with "Discard" and "Go to draft". This adds a fifth case to the
   confirmation list in P5, because a draft isn't in the history and can't be undone.
   The alternative is to keep drafts in the book across sessions, which needs a
   DOM- spec change.)
   _Proposal accepted_
5. **Main areas.** Is Overview, Reports, Import the right MVP list, or should Search
   and History (DOM-HISTORY querying) also be sidebar entries? (Proposal: keep the
   three; search lives in the palette and `/`, and history is reached from a
   transaction or account and from the book menu.)
   _Proposal accepted_

6. **Other Equity accounts in plain mode.** Equity accounts of kind `other` (e.g. from a
   GnuCash import, DOM-ACCOUNT) would be invisible in the plain-mode tree. Also, the
   glossary's plain label for the Equity class is "Equity", but UX-PRINCIPLES P2
   forbids that word in plain mode. (Proposal: show them in plain mode in a third
   group, "Other", after Categories, only when such accounts exist. Raise the glossary
   conflict as a separate glossary fix.)
   _Proposal accepted_
7. **Deep link in a brand-new web tab.** Section 4 rule 3 says a route URL opened in a
   new tab shows the unlock screen first and then continues to that view. A brand-new tab
   without a session doesn't know which book to unlock, and M6a sends it to the start
   screen (`session.missing`), so the deep link is lost. A reload, or a tab whose session
   was locked, keeps its book and follows rule 3. Should the start screen keep `next` and
   pass it on to the book the user picks? (Proposal: yes, when the user opens a book from
   the start screen's list in the same tab.)
   _Proposal accepted_
8. **What the Import area does.** Section 3.2.3 lists Import as a main area, but no
   feature spec defined it: the GnuCash import starts from the start screen and the
   statement import from an account (FEAT-IMPORT-GNUCASH, FEAT-IMPORT-BANK). Should the
   area get a view of its own, be removed, or start an existing flow? (Decision: it
   starts the statement import, **Import a statement…** of FEAT-IMPORT-BANK 1.6, which
   uses the open account if it is eligible and otherwise asks for one. There is no
   `/import` route; `G` then `I` and the macOS File menu run the same command.)
   _Decided_
