---
id: FEAT-RECONCILE
title: Reconcile an account against a statement
status: implemented
depends_on:
  [
    DOM-MONEY,
    DOM-ACCOUNT,
    DOM-TRANSACTION,
    DOM-HISTORY,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
    FEAT-REGISTER,
  ]
---

## Summary

Reconciling confirms that an account in KuduCash matches a statement from the bank or card
issuer. The user enters the statement's date and ending balance, ticks the transactions
that appear on the statement, and KuduCash shows the remaining **difference**. At zero, the
ticked transactions become **Reconciled** in one undoable step. A reconciliation can be
paused and resumed (also on another device), missing transactions can be added on the
spot, and a remaining difference can be booked explicitly as an adjustment.

## Context & motivation

GnuCash's reconcile window is a separate window with two lists ("Funds In" and "Funds
Out"), accounting signs, and a "Postpone" button. Users struggle with three things:

- the sign of the ending balance for credit cards,
- what "Postpone" keeps,
- finding why the difference isn't zero, made worse when an earlier reconciled
  transaction was changed without notice.

KuduCash uses one list in register order, the register's plain labels, an ending-balance
field that asks the question in the bank's terms ("Amount owed"), and an explicit hint
when the reconciled starting point has changed since last time.

## User stories

- As a user, I want to check my bank statement against KuduCash once a month, quickly, with
  the keyboard.
- As a credit-card user, I want to type the statement balance exactly as printed.
- As a user, I want to stop halfway and continue later, even on another device.
- As a user, I want to add a transaction I forgot without leaving reconciliation.
- As a user, I want to know when something I reconciled earlier has been changed.

## Behaviour

### 1. Availability

1. Reconciling is available for non-placeholder **Asset and Liability accounts whose
   commodity is a currency**. It isn't offered for categories, Equity accounts, groups or
   security accounts (which are out of scope).
2. **Start:** **Reconcile…** in the register's overflow menu (FEAT-REGISTER 1.2), the tree
   row's context menu, or the palette (`account.reconcile`).

### 2. Statement information (domain addition)

1. Each account gets optional **statement information** (added to DOM-ACCOUNT rule 1):
   - `last_statement`: the date and ending balance of the last finished reconciliation;
   - `pending_statement`: the date and ending balance of a reconciliation in progress.
     Ending balances are `Money` in the account's commodity, stored debit-positive like
     balances (DOM-ACCOUNT rule 15).
2. Setting or clearing `pending_statement` and finishing a reconciliation are commands
   with history entries (DOM-HISTORY).
3. The **reconciled balance** of an account is the sum of the amounts of its splits whose
   state is `Reconciled`, regardless of date. The core computes it.

### 3. Starting a reconciliation

1. **Reconcile…** opens a short `KDialog`, "Reconcile {account}", with:
   - **Statement date** (`KDateInput`). Default: the pending statement's date, otherwise
     the last day of the previous calendar month, if that is after the last statement
     date, otherwise today.
   - **Ending balance** (`KAmountInput`), with a label from the account's class:
     - Asset: "Balance on statement". A leading minus is allowed (overdraft).
     - Liability: "Amount owed on statement". A positive number means debt and is stored
       as a negative balance (DOM-ACCOUNT rule 17). A leading minus means a credit
       balance.

     Default: the pending statement's balance, otherwise empty.

   - **Starting point** (text): "Starting from €2,840.10, reconciled on 31 Oct 2026",
     or "Starting from €0.00, not reconciled before".
2. **Changed starting point:** if `last_statement` exists and its ending balance differs from
   the current reconciled balance, a `warning` `KInlineMessage` in the dialog says:
   "Since your last reconciliation, reconciled transactions changed: the reconciled
   balance was €2,840.10 and is now €2,790.10." It offers **Show changes**, which opens
   the history of this account's reconciled transactions changed since the last
   reconciliation finished (FEAT-HISTORY section 6). The user can continue anyway.
3. **Continue** saves `pending_statement` and opens the reconcile view.

### 4. The reconcile view

1. **Route:** `/accounts/<account_id>/reconcile`. It replaces the register in the main area,
   and Back returns to the register (UX-APP-SHELL 4).
2. **View header:** "Reconcile {account}", with the statement date as subtitle ("Statement
   of 30 Nov 2026") and **Edit statement…** (reopens the dialog of section 3). The primary
   action is **Finish** (section 6).
3. **Summary bar** (sticky below the header), all from the core:

   | Label            | Value                                                                                        |
   | ---------------- | -------------------------------------------------------------------------------------------- |
   | Starting balance | Reconciled balance (2.3)                                                                     |
   | Ticked           | Sum of the ticked rows that aren't reconciled yet, shown as "+€2,400.00 in · −€1,612.35 out" |
   | Ending balance   | From the statement                                                                           |
   | **Difference**   | Ending balance − (starting balance + ticked sum)                                             |

   The **Difference** is the most prominent figure (`--k-text-xl`, semibold):
   - When it isn't zero, it uses `text` with the label "Difference". Typical differences
     are expected while working, so this isn't a warning colour.
   - At zero, it shows `success` with the `circle-check` icon and the text "Balanced".

4. **List:** one row per transaction with at least one non-reconciled split in this account
   and a post date **on or before the statement date**, in date order (oldest first, like
   a statement). It's virtualised (`KTable`). Voided transactions aren't listed.
   - Columns: tick box, Date, Description, Category, Amount (the register's sign and
     colour rules, FEAT-REGISTER 4).
   - **Initially ticked:** rows whose splits in this account are `Cleared`.
   - A toggle **Show transactions after the statement date** adds the later ones,
     visually separated by a divider labelled "After the statement date". While they're
     shown, ticked later rows count in Ticked and the Difference, and Finish reconciles
     them too. While they're hidden, they don't count and stay `Cleared`.
   - A text filter ("Find a payee or amount", like FEAT-REGISTER 9) helps find amounts or
     payees. It never changes the sums.
5. **Ticking** a row (click on the row or the box, or `Space` on the focused row) sets this
   account's splits in that transaction to `Cleared`. Unticking sets them back to
   `NotReconciled`. Each tick is an ordinary command (the same as `C` in the register,
   FEAT-REGISTER 10.9), so `Mod+Z` undoes it. The tick box updates immediately (within
   100 ms, UX-PRINCIPLES P6), and the summary updates when the core confirms.
6. **Tick all shown** and **Untick all shown** (toolbar buttons and palette commands) act on the rows
   currently shown (respecting the filter), as one command each.

### 5. Fixing things while reconciling

1. **Add transaction** (toolbar button; `N` works too) shows the register's entry row
   (FEAT-REGISTER 5) at the top of the list, for this account. A transaction saved from
   here is **ticked automatically**, because it was added from the statement.
2. **Editing a row:** `Enter` on a focused row opens the register's edit row in place
   (FEAT-REGISTER 10.2). Saving updates the list and the sums.
3. **Add an adjustment…:** while the difference isn't zero, a button next to it opens a
   short `KDialog` titled "Add an adjustment":
   - "Book the difference of €4.20 as a transaction?"
   - a **Category** picker (no default);
   - the description, pre-filled with "Reconciliation adjustment" and editable;
   - the date, which is the statement date, shown as "Dated {date}, the statement date";
   - the button **Book the difference**.
     Saving creates a ticked transaction for exactly the difference, so the difference
     becomes zero. KuduCash never books a difference automatically.

### 6. Finishing, pausing, stopping

1. **Finish** is enabled only when the difference is exactly zero. Otherwise its tooltip
   says "The difference must be zero to finish." Finishing is **one command** that:
   - sets every ticked split's state to `Reconciled`, with `reconciled_on` = the statement
     date;
   - sets `last_statement` to the statement and clears `pending_statement`.
     Then the register opens with a toast "Reconciled {account} to {date}." offering
     **Undo**, which restores the previous states and statement information.
2. **Finish later** (a secondary button, and Back or leaving the view in any other way)
   keeps `pending_statement` and every tick. **Reconcile…** later, on any device, resumes
   with the dialog pre-filled. The register shows a subtle `KBadge` "Reconciliation in
   progress" in its summary strip, with a **Continue** action. **Continue** opens the
   reconcile view directly; **Reconcile…** / **Continue reconciling** always opens the
   statement dialog, pre-filled.
3. **Stop reconciling** (in the overflow menu) clears `pending_statement`, after an
   explanation in a short `KDialog`: "Your ticks stay as 'cleared'. Only the statement
   details are forgotten." This is undoable, so no `KConfirmDialog` is used. A toast
   "Stopped reconciling {account}." offers **Undo**.

### 7. Expert mode

1. The list shows Debit and Credit instead of the signed amount (FEAT-REGISTER 3.2). The
   ending-balance field is labelled "Ending balance (debit positive)" and uses raw signs.
   The dialog shows both the raw and the plain interpretation: below the raw field, a hint
   reads "Amount owed: {amount}" for a liability and "Balance: {amount}" otherwise.
2. Expert mode adds no other functions. Reverting past reconciliations happens through
   undo or the split editor's R field (FEAT-REGISTER 10.9).

### 8. Commands

| Id                        | Label                             | Shortcut    | Context                             |
| ------------------------- | --------------------------------- | ----------- | ----------------------------------- |
| `account.reconcile`       | Reconcile… / Continue reconciling | —           | Asset or Liability currency account |
| `reconcile.toggle`        | Tick / Untick                     | `Space`     | Reconcile view, row focused         |
| `reconcile.tickAll`       | Tick all shown                    | —           | Reconcile view                      |
| `reconcile.untickAll`     | Untick all shown                  | —           | Reconcile view                      |
| `reconcile.editStatement` | Edit statement…                   | —           | Reconcile view                      |
| `reconcile.adjust`        | Add an adjustment…                | —           | Reconcile view, difference ≠ 0      |
| `reconcile.finish`        | Finish                            | `Mod+Enter` | Reconcile view, difference = 0      |
| `reconcile.later`         | Finish later                      | —           | Reconcile view                      |
| `reconcile.stop`          | Stop reconciling                  | —           | Reconcile view                      |

`Space` acts only when focus is on a row (not in a text field). `Mod+Enter` isn't
browser-reserved (UX-APP-SHELL 7.4).

## Acceptance criteria

- **FEAT-RECONCILE-AC1**: Given Checking with no previous reconciliation, when Reconcile… is
  opened in December 2026, then the statement date defaults to 30 Nov 2026, the ending
  balance is empty, and the starting point reads "Starting from €0.00, not reconciled
  before".
- **FEAT-RECONCILE-AC2**: Given a Credit card, when the ending balance "312.40" is entered as
  "Amount owed on statement", then the stored statement balance is −312.40 EUR.
- **FEAT-RECONCILE-AC3**: Given Checking with Cleared transactions +2,400.00 and −42.50, and a
  non-cleared −950.00, all before the statement date, then the view lists all three in
  date order, the first two ticked, and Ticked shows "+€2,400.00 in · −€42.50 out".
- **FEAT-RECONCILE-AC4**: Given starting balance €0.00, ending balance €1,407.50 and the
  rows of AC3, when −950.00 is ticked, then the difference is €0.00, shown as "Balanced"
  with the success icon, and Finish becomes enabled.
- **FEAT-RECONCILE-AC5**: Given a balanced reconciliation, when Finish is pressed, then the
  three transactions' Checking splits are Reconciled with `reconciled_on` = statement
  date, `last_statement` holds the statement, `pending_statement` is empty, and a toast
  with Undo appears. Undo restores the Cleared and NotReconciled states and the previous
  statement information.
- **FEAT-RECONCILE-AC6**: Given a non-zero difference, then Finish is disabled with the
  tooltip, and "Add an adjustment…" with category "Bank fees" creates a ticked transaction
  of exactly the difference, dated the statement date, after which the difference is zero.
- **FEAT-RECONCILE-AC7**: Given ticks made and the view left via Back, when Reconcile… is
  opened again (also from another device on the same book), then the dialog is pre-filled
  with the pending statement, and the same rows are ticked. The register shows
  "Reconciliation in progress" with Continue.
- **FEAT-RECONCILE-AC8**: Given "Stop reconciling", then `pending_statement` is cleared, ticks
  remain Cleared, and Undo restores the pending statement.
- **FEAT-RECONCILE-AC9**: Given a transaction added via the entry row in the reconcile view,
  then it is ticked automatically and included in the sums.
- **FEAT-RECONCILE-AC10**: Given a previous reconciliation ending at €2,840.10 and a reconciled
  transaction of 50.00 deleted since, when Reconcile… is opened, then the warning about
  the changed starting point names €2,840.10 and €2,790.10, and "Show changes" lists the
  deletion.
- **FEAT-RECONCILE-AC11**: Given a transaction dated after the statement date, then it is
  hidden until "Show transactions after the statement date" is on, and then it appears
  below the divider.
- **FEAT-RECONCILE-AC12**: Given a focused row, when `Space` is pressed, then it toggles, and
  `Mod+Z` reverts the toggle. Given a text filter, then Tick all ticks only the matching
  rows, in one undo step.
- **FEAT-RECONCILE-AC13**: Given a category, a group, an Equity account or a security account,
  then Reconcile… isn't offered.
- **FEAT-RECONCILE-AC14**: Given a USD account, then all amounts and the difference are in
  USD, with the ISO-code marker per NFR-I18N 3.2.
- **FEAT-RECONCILE-AC15**: Given 5,000 unreconciled transactions, then the view opens within
  1 s (first rows visible), and a tick updates the box immediately and the summary
  within 300 ms.
- **FEAT-RECONCILE-AC16**: Given the reconcile view, then it can be completed with the keyboard
  only, `Mod+Enter` finishes when balanced, and no plain-mode forbidden term appears.

## UX notes

- Copy (English source): "Reconcile {account}", "Statement date", "Balance on statement",
  "Amount owed on statement", "Starting from {amount}, reconciled on {date}", "Statement
  of {date}", "Difference", "Balanced", "Ticked", "Show transactions after the statement
  date", "Add an adjustment…", "Reconciliation adjustment", "Finish", "Finish later",
  "Stop reconciling", "Reconciliation in progress", "Ticked" (the tick column's header),
  "Tick all shown", "Untick all shown", "Find a payee or amount", "Add an adjustment",
  "Dated {date}, the statement date", "Book the difference", "Stopped reconciling
  {account}.".
- Errors: "This reconciliation was finished or stopped, perhaps on another device. Choose
  Reconcile… to start a new one.", "The difference isn't zero any more. Tick the missing
  transactions or add an adjustment, then finish.", "There's no difference to book. You
  can finish now.", "This account can't be reconciled. Only bank, cash, card and loan
  accounts in a currency can."
- History summaries: "Started reconciling '{name}' to {date}", "Stopped reconciling
  '{name}'", "Reconciled '{name}' to {date}".
- Empty list: "Nothing to reconcile up to this date. If the difference isn't zero, add the
  missing transactions." with **Add transaction**.

## Out of scope

- Reconciling security accounts (share quantities).
- Automatic matching against imported statement files (FEAT-IMPORT-BANK may later
  pre-fill the statement and ticks).
- A list or report of past reconciliations.
- Reopening a finished reconciliation other than by undo or the expert split editor.

## Open questions

None.

## Resolved questions

1. **Domain addition.** Add optional `last_statement` and `pending_statement` (date plus
   ending balance) to accounts (section 2), as an amendment to DOM-ACCOUNT, so that
   pausing works across devices and the changed-starting-point warning is possible?
   (Proposal: yes. DOM-ACCOUNT gets the two attributes in its attribute list.)
   _Proposal accepted. DOM-ACCOUNT rule 1 amended._
2. **Ticks are real changes.** Should each tick set the split to Cleared right away (an
   ordinary command, visible in the register, undoable), instead of being kept in a
   temporary reconciliation session? (Proposal: yes. "Cleared" means "seen on a
   statement", so ticks remain true even if the reconciliation is paused or stopped.)
   _Proposal accepted_
3. **Default statement date.** The last day of the previous month (section 3.1)? (Proposal:
   yes, because most statements are monthly.)
   _Proposal accepted_
4. **Single list.** One list in date order, instead of GnuCash's two lists (in and out)?
   (Proposal: yes. It matches the paper statement.)
   _Proposal accepted_
5. **No automatic adjustment.** Finish only at a zero difference, with an explicit "Add an
   adjustment…" (section 5.3)? (Proposal: yes.)
   _Proposal accepted_
6. **Later rows count while shown.** With **Show transactions after the statement date**
   on, ticked later rows count in Ticked and the Difference, and Finish reconciles them
   too; with it off they don't count and stay Cleared. Section 4.4 says only that the
   text filter never changes the sums. (Proposal: as built.)
   _Proposal accepted_
7. **The expert hint's copy** (section 7.1). (Proposal: "Amount owed: {amount}" for a
   liability and "Balance: {amount}" otherwise, below the raw ending-balance field.)
   _Proposal accepted_
8. **New error messages and history summaries.** "This reconciliation was finished or
   stopped, perhaps on another device. Choose Reconcile… to start a new one.", "The
   difference isn't zero any more. Tick the missing transactions or add an adjustment,
   then finish.", "There's no difference to book. You can finish now.", "This account
   can't be reconciled. Only bank, cash, card and loan accounts in a currency can.", and
   the summaries "Started reconciling '{name}' to {date}", "Stopped reconciling
   '{name}'" and "Reconciled '{name}' to {date}". (Proposal: as built.)
   _Proposal accepted_
9. **Continue versus Reconcile….** The register badge's **Continue** opens the reconcile
   view directly, while **Reconcile…** / **Continue reconciling** always opens the
   statement dialog, pre-filled (section 6.2, AC7). (Proposal: as built.)
   _Proposal accepted_
10. **Copy the spec doesn't fix.** The toast after Stop reconciling ("Stopped reconciling
    {account}." with Undo), the adjustment dialog's title "Add an adjustment", its date
    line "Dated {date}, the statement date" and its button "Book the difference", the
    filter's label "Find a payee or amount", the buttons "Tick all shown" and "Untick all
    shown", and the tick column's header "Ticked". (Proposal: as built.)
    _Proposal accepted_
