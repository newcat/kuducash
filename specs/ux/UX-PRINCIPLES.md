---
id: UX-PRINCIPLES
title: UX principles, voice and cross-cutting interaction rules
status: implemented
depends_on: [DOM-GLOSSARY, DOM-HISTORY]
---

## Summary

Who KuduCash is designed for, the principles every screen follows, the voice of its
copy, and cross-cutting rules for money display, modes, feedback, errors and
accessibility. Feature specs reference these rules instead of repeating them. Where a
feature needs to deviate, it says so explicitly and gives a reason.

## Context & motivation

GnuCash's biggest weakness is its UX. It assumes accounting knowledge, hides important
state, confirms trivial things while letting harmful ones happen silently, and looks
different depending on toolkit and platform. KuduCash competes on UX, so these rules are
as binding as the domain invariants.

## Audience

1. **Primary user: the engaged individual.** Someone who wants real control over
   personal or household finances (several accounts, a budget, some investments,
   perhaps a foreign-currency account), is willing to learn, but is not an
   accountant. Defaults, wording and trade-offs are decided for this person.
2. **Secondary user: the expert** (former GnuCash or ledger users, people who know
   double entry). Served by **expert mode**, **compact density** and complete keyboard
   control, without changing the defaults for the primary user.
3. Not designed for in MVP: business bookkeeping workflows (invoicing, payroll) and
   complete beginners who need guided coaching.

## Principles

Each principle has rules (**must**) that feature specs and reviews check against.

### P1: Trust through precision

- Amounts are always exact, formatted consistently, right-aligned in columns, and set
  in **tabular (fixed-width) numerals**.
- Every computed number can be explained on demand. A balance shows which splits or
  sub-accounts it comes from. A converted value shows the price and its date
  (DOM-PRICE). A total marked incomplete lists what's missing.
- Problems are never hidden. Imbalance while entering, missing or stale prices, and
  unreconciled differences are always visible where they matter.

### P2: Plain language first, accounting on demand

- **Plain mode** is the default. **Expert mode** is a global app preference ("Show
  accounting details").
- Plain mode uses the plain labels from the glossary (e.g. "Category", "Money in /
  Money out", "Starting balances"). These words do **not** appear in plain-mode UI
  text: _debit, credit, split, ledger, journal, equity, placeholder, commodity_.
  "Credit card", the product, is allowed, and so is the verb "split" where FEAT-REGISTER
  uses it (the **Split** button, "Split across several categories"); the noun stays out.
- Expert mode additionally shows: debit/credit columns and raw signs, account classes,
  all splits expanded (FEAT-REGISTER 2.7), commodity namespaces, price sources, and
  history details. Plain mode shows a namespace only as "Exchange", in a security's
  details and form (FEAT-COMMODITIES).
- Transactions with more than two splits are fully usable in plain mode (shown as
  "split across several categories"). Expert mode only changes the presentation.

### P3: Calm

- A quiet, neutral interface. **Colour is reserved for meaning**: state (error,
  warning, success), focus, selection, and data series in charts. No decorative colour.
- Amounts are shown in the normal text colour. "Money in" may use a subtle positive
  tint. Red is reserved for errors, warnings and things that need attention (e.g. over
  budget), **never** for ordinary spending.
- No gamification, nagging, badges or unsolicited tips. Notifications appear only for
  results of the user's own actions or for things that need action.
- Motion is short (≤ 200 ms), purposeful (it shows where something went), and disabled
  when the OS asks for reduced motion.

### P4: Keyboard first, mouse friendly

- Every action can be performed with the keyboard alone, and every interactive element
  shows a visible focus indicator.
- A **command palette** (`Ctrl/Cmd+K`) lists every command available in the current
  context, with its shortcut.
- Shortcuts use `Cmd` on macOS and `Ctrl` elsewhere, are shown in menus, tooltips and
  the palette, and are consistent across views. In web mode, KuduCash doesn't bind
  shortcuts the browser reserves (UX-APP-SHELL lists them).
- Data entry never forces a switch to the mouse. Tab, Shift+Tab and Enter move through
  forms and register rows predictably.

### P5: Never lose work; undo instead of confirm

- Changes are stored immediately (DOM-BOOK). There is no "Save" button.
- **Destructive actions run immediately and offer Undo** in a non-blocking toast
  (DOM-HISTORY), instead of asking "Are you sure?".
- **Confirmation dialogs only for irreversible operations:** history compaction,
  decrypting a book, changing a passphrase (which invalidates the recovery key), book
  migration, and discarding unfinished drafts when closing or locking (UX-APP-SHELL).
  Each dialog names the consequence in one sentence.
- An unfinished edit (e.g. a half-entered transaction that doesn't balance yet) is kept
  as a draft when the user navigates away, and restored on return, for the rest of the
  session.

### P6: Fast, and honest about waiting

- Visible feedback within **100 ms** of every input.
- Any operation taking longer than **300 ms** shows a progress or pending indicator.
  One taking longer than **2 s** shows progress (where measurable) and can be cancelled
  where the operation allows it.
- Long lists (registers, reports, search results) are virtualised and scroll smoothly
  at the sizes defined in NFR-PERFORMANCE.
- The Rust core is authoritative. The UI may show provisional values while typing
  (ADR 0005) but marks results as final only once the core confirms them.

### P7: Progressive disclosure and sensible defaults

- A new book is useful within minutes. Every setting has a good default.
- Advanced fields (number, action, notes, per-split memos, price source…) are
  available but collapsed until used or until expert mode is on.
- No multi-step wizards except where a flow has real dependencies (book creation,
  import mapping).

### P8: Explain, don't block

- Validation is **inline and immediate**, next to the field. It explains what is wrong
  and how to fix it, and doesn't interrupt typing.
- Error messages follow the pattern **what happened → why (if helpful) → what you can
  do**. They never show stack traces, internal codes or raw database errors. Technical
  details go to the log and are available behind a "Details" disclosure.
- Every **empty state** explains what belongs there and offers the primary next action
  (e.g. an empty register: "No transactions yet. Add one, or import a bank statement.").

### P9: Consistency

- One concept, one word, one component, everywhere: glossary terms and design-system
  components only (UX-DESIGN-SYSTEM). New patterns are proposed as `UX-` specs first.
- Desktop and web mode look and behave identically, except where the platform forces a
  difference (e.g. native file dialogs).

### P10: Accessible and inclusive

- Conform to **WCAG 2.2 level AA** in both light and dark themes.
- Colour is never the only carrier of meaning: signs, icons or text accompany it.
- Amounts have screen-reader text that reads naturally in the user's language (e.g.
  "minus 42 euros 50", not "dash four two point five zero").
- Follow OS settings: light/dark theme, reduced motion, text size (layouts work at
  200 % zoom without losing content or functions), and high-contrast modes where the
  platform exposes them.
- All UI text is localisable. Numbers, dates and currencies follow the user's locale
  (NFR-I18N).

### P11: Respect

- No telemetry, analytics or network calls that the user hasn't asked for.
- No dark patterns: no pre-ticked opt-ins, no hidden costs, no guilt-tripping copy.

## Voice and tone

Calm, precise, friendly. Like a competent colleague, not a salesperson or a robot.

| Rule                                 | Do                                                                            | Don't                                   |
| ------------------------------------ | ----------------------------------------------------------------------------- | --------------------------------------- |
| Sentence case                        | "Add transaction"                                                             | "Add Transaction"                       |
| Address the user as "you", concisely | "You can undo this."                                                          | "The user may revert this operation."   |
| No blame                             | "That passphrase doesn't unlock this book."                                   | "Wrong password!"                       |
| Say what to do next                  | "This book is open in another KuduCash window. Close it there and try again." | "Error: database locked (SQLITE_BUSY)." |
| Plain words in plain mode            | "Money out"                                                                   | "Credit"                                |
| Calm, no exclamation marks           | "Import finished: 214 transactions added."                                    | "Awesome! 214 transactions imported!"   |
| Specific numbers                     | "3 transactions couldn't be imported."                                        | "Some transactions failed."             |

## Layout and navigation (summary)

- **Sidebar + main area + command palette.** The sidebar holds the main areas
  (Overview, Reports, …) and the account tree, with accounts and categories as
  separate groups. The main area shows one view at a time. Back and forward navigation
  works with the usual shortcuts and mouse buttons. Details are in UX-APP-SHELL.
- **Density:** _Comfortable_ (default) and _Compact_ (app preference). Both are defined
  by design tokens (UX-DESIGN-SYSTEM).
- **Window sizes:** the desktop app supports windows from 1024 × 640 px. Web mode is
  fully functional from 768 px wide (tablet). Phone layouts are out of scope until a
  mobile spec exists.

## Acceptance criteria

These criteria apply to every feature. Each feature's tests verify them for its own
views. Some are also checked globally by automated tooling.

- **UX-PRINCIPLES-AC1**: Given the command registry, when the command palette is opened
  in any view, then every command available in that view is listed with its shortcut
  (if any). An automated test compares the registry to the palette.
- **UX-PRINCIPLES-AC2**: Given the component gallery (including its shell section) and
  each screen of the end-to-end journey, when it is traversed with Tab and Shift+Tab
  only, then every interactive element is reachable, operable with the keyboard, and
  shows a visible focus indicator (Playwright traversal plus axe).
- **UX-PRINCIPLES-AC3**: Given a destructive action other than the irreversible
  operations listed in P5, when it is performed, then it runs without a confirmation
  dialog and an Undo toast appears. Activating Undo reverts it (DOM-HISTORY).
- **UX-PRINCIPLES-AC4**: Given any table or list column showing amounts, then the amounts
  are right-aligned and rendered with tabular numerals.
- **UX-PRINCIPLES-AC5**: Given plain mode, then no plain-mode UI string in the
  translation catalog contains the forbidden terms from P2 (checked by a lint over the
  catalog, for every shipped language's equivalent term list).
- **UX-PRINCIPLES-AC6**: Given a fresh install, then plain mode, comfortable density and
  the OS theme are active.
- **UX-PRINCIPLES-AC7**: Given the component gallery in light and dark themes, and each
  screen of the end-to-end journey, then automated contrast checks report no WCAG 2.2 AA
  violations.
- **UX-PRINCIPLES-AC8**: Given any state communicated by colour (error, warning,
  positive, over budget), then an icon, sign or text communicates the same state.
- **UX-PRINCIPLES-AC9**: Given the OS setting for reduced motion, then no animation longer
  than 0 ms plays except opacity fades of at most 100 ms.
- **UX-PRINCIPLES-AC10**: Given 200 % browser or OS zoom at the minimum supported window
  size, then all content and functions remain available (scrolling allowed, no clipped
  or overlapping controls).
- **UX-PRINCIPLES-AC11**: Given any view whose primary collection is empty, then it shows
  an explanation and at least one primary action.
- **UX-PRINCIPLES-AC12**: Given any error shown to the user, then it contains no stack
  trace, internal error code or raw database message in the main text, and offers a
  next step.
- **UX-PRINCIPLES-AC13**: Given an operation that takes longer than 300 ms (simulated
  delay), then a pending indicator appears. After 2 s, progress is shown, and
  cancellation is offered if the operation supports it.
- **UX-PRINCIPLES-AC14**: Given a half-entered, unbalanced transaction, when the user
  navigates to another view and back, then the draft is restored unchanged.
- ~~**UX-PRINCIPLES-AC15**: privacy mode~~ (retired: privacy mode was removed during
  review)
- **UX-PRINCIPLES-AC16**: Given web mode, then KuduCash binds none of the browser-reserved
  shortcuts listed in UX-APP-SHELL.
- **UX-PRINCIPLES-AC17**: Given the app running without user-initiated network features,
  then it makes no outgoing network requests other than (in web mode) to its own server.

## UX notes

This spec is itself the UX baseline. Visual details (tokens, components, themes) are in
UX-DESIGN-SYSTEM. Navigation, the shell, shortcuts and the palette are in UX-APP-SHELL.

## Out of scope

- Concrete visual design: colours, typography, spacing values (UX-DESIGN-SYSTEM).
- Concrete shortcuts and the app shell layout (UX-APP-SHELL).
- Onboarding content (FEAT-BOOK-CREATE).
- Mobile layouts.

## Open questions

None.

## Resolved questions

- P2 forbids _credit_ in plain mode, but FEAT-ACCOUNTS 1.1 and FEAT-REGISTER 4.1 use
  "Credit card" as the plain-mode account type. Is "credit card" (the product, not the
  accounting term) allowed? (Proposal: yes. The catalog lint treats "credit card" as an
  allowed phrase, listed in `ui/src/i18n/terms/en.json`, and still flags "credit" on its
  own. No behaviour changes.)
  _Proposal accepted_
- Onboarding: a product tour, or no tour? (Proposal: no tour. A short book-creation
  flow with starter templates, plus helpful empty states, is enough.)
  _Proposal accepted_
- Should privacy mode (blurring all amounts) be part of MVP? (Proposal: yes.)
  _Rejected: privacy mode is removed from the product scope._
- Crash reports: none, or opt-in? (Proposal: none in MVP. Later at most opt-in, showing
  exactly what would be sent; it would need its own spec.)
  _Proposal accepted_
- Is a subtle positive tint for "money in" calm enough, or should all amounts be
  neutral? (Proposal: subtle tint, with a sign always shown. To be validated in
  UX-DESIGN-SYSTEM with real screens.)
  _Proposal accepted_
