---
id: DOM-ACCOUNT
title: Accounts, account classes and kinds, and the account tree
status: implemented
depends_on: [DOM-GLOSSARY, DOM-MONEY]
---

## Summary

Defines accounts: their class (which drives the accounting), their kind (which drives
the UX), their commodity, and their place in the account tree, along with the rules
for creating, changing, moving and deleting them.

## Context & motivation

GnuCash has about 13 flat account types that mix accounting meaning (asset vs.
liability) with presentation (bank vs. cash). KuduCash separates the two. A small,
stable **class** is all the math and reports need, and a **kind** carries UX behaviour
that can grow without touching the core. Income and Expense accounts appear as
**categories** in the plain-language UI.

## User stories

- As a new user, I want to set up "Checking", "Credit card" and categories like
  "Groceries" without learning accounting terms.
- As an experienced user, I want a full account hierarchy with any depth, so that I can
  model my finances precisely.
- As a user, I want to reorganise my accounts (rename, move, group, hide) without
  breaking my history.

## Behaviour

### Account attributes

1. An **account** has:
   - `id` (UUIDv7)
   - `name`: 1–200 characters after trimming whitespace; no control characters
   - `class`: `Asset | Liability | Equity | Income | Expense`
   - `kind`: allowed values depend on the class (rule 2)
   - `commodity`: exactly one commodity (DOM-MONEY)
   - `parent`: another account, or none (top level)
   - `placeholder: bool` (default false)
   - `hidden: bool` (default false)
   - `code`: optional account number or code, 0–32 characters
   - `description`: optional, 0–500 characters
   - `notes`: optional free text
   - `last_statement`: optional; the date and ending balance (`Money` in the account's
     commodity, debit-positive) of the last finished reconciliation (FEAT-RECONCILE)
   - `pending_statement`: optional; the date and ending balance of a reconciliation in
     progress (FEAT-RECONCILE)
     _(The two statement attributes were added with the acceptance of FEAT-RECONCILE.)_
   - `statement_ref`: optional, up to 64 characters; the account identifier (e.g. IBAN)
     last seen in a statement imported into this account (FEAT-IMPORT-BANK)
   - `csv_layout`: optional; how this account's bank CSV files are read
     (FEAT-IMPORT-CSV)
     _(`statement_ref` and `csv_layout` were added with the acceptance of FEAT-IMPORT-BANK
     and FEAT-IMPORT-CSV.)_
2. **Kinds per class:**

   | Class     | Allowed kinds                                       | Default    |
   | --------- | --------------------------------------------------- | ---------- |
   | Asset     | `bank`, `cash`, `investment`, `receivable`, `other` | `other`    |
   | Liability | `credit_card`, `loan`, `payable`, `other`           | `other`    |
   | Equity    | `opening_balance`, `other`                          | `other`    |
   | Income    | `category`                                          | `category` |
   | Expense   | `category`                                          | `category` |

   Kinds never affect balances, signs or report membership. They only influence
   presentation and defaults (icons, labels, whether reconciliation is offered), as
   defined in feature and UX specs.

3. **Commodity rules:**
   - Accounts of kind `bank`, `cash`, `credit_card`, `loan`, `receivable`, `payable`,
     `opening_balance` and all Income and Expense accounts must use a **currency**.
   - `investment` and `other` accounts may use any commodity (e.g. one account per held
     security).
   - An account's commodity can be changed only while the account has no splits.

### The account tree

4. Accounts form a tree. Top-level accounts have no parent. There is no limit on
   depth.
5. A child account must have the **same class** as its parent.
6. **Names are unique among siblings.** The comparison ignores case and uses Unicode
   NFC normalisation. Top-level accounts count as siblings of each other.
7. The **full name** of an account is the path of names from the top level, used for
   display and export. The separator is a presentation detail (UI: `›`; GnuCash
   export: `:`), and no character in a name is reserved.
8. **Moving** an account (changing its parent) is allowed when rules 5 and 6 hold for
   the new position and the move does not create a cycle. Its children move with it.
9. **Changing the class** is allowed only for an account with no children. The new
   class must satisfy rule 5, and the kind is reset to the new class's default unless a
   valid kind is given.
10. At most one `opening_balance` account exists per commodity.

### Placeholder and hidden

11. A **placeholder** account cannot be the account of any split. An account that has
    splits cannot be made a placeholder.
12. **Hidden** accounts keep their balances and appear in reports, but are left out of
    pickers and the default account list. Hiding an account does not hide its children.

### Deleting

13. An account can be deleted only if it has **no splits and no children**. (Features
    may offer to move splits and children elsewhere first; that is a separate command.)
14. A deleted account is removed from the tree. Its deletion is recorded in the change
    history and can be undone (DOM-HISTORY).

### Balances

15. An account's **own balance** at a date is the sum of the `amount`s of its splits
    with a post date on or before that date (DOM-TRANSACTION), in the account's
    commodity.
16. An account's **total balance** is its own balance plus its descendants' total
    balances **per commodity**. Converting them to one currency is valuation
    (DOM-PRICE), not part of this spec.
17. **Display sign:** amounts are stored debit-positive (DOM-TRANSACTION). For display in
    plain mode, balances of **Income and Equity** accounts are negated, so their normal
    balances show as positive numbers. Asset, Liability and Expense balances are shown
    with their stored sign. Assets and liabilities therefore show their effect on your
    money (debt is negative, and net worth is their sum), and expense categories show
    what was spent as positive. Expert mode can show raw debit/credit signs.
    _(Amended with the acceptance of FEAT-REGISTER; previously Liability balances were
    negated as well.)_

## Acceptance criteria

- **DOM-ACCOUNT-AC1**: Given no accounts, when the user creates an Asset account
  "Checking" of kind `bank` in EUR, then it exists at the top level with
  `placeholder = false` and `hidden = false`.
- **DOM-ACCOUNT-AC2**: Given an Income account, when kind `bank` is requested, then
  creation is rejected because the kind is not allowed for the class.
- **DOM-ACCOUNT-AC3**: Given an Expense parent "Food", when an Asset child is created
  under it, then creation is rejected (class mismatch).
- **DOM-ACCOUNT-AC4**: Given sibling "Groceries", when a sibling "groceries" or
  "Groceries " (trailing space) is created, then it is rejected as a duplicate. Under a
  different parent it is allowed.
- **DOM-ACCOUNT-AC5**: Given accounts A › B › C, when A is moved under C, then the move
  is rejected as a cycle.
- **DOM-ACCOUNT-AC6**: Given an account with at least one split, when it is made a
  placeholder, or its commodity is changed, or it is deleted, then each is rejected
  with a reason.
- **DOM-ACCOUNT-AC7**: Given a placeholder account, when a transaction with a split in
  it is saved, then the save is rejected.
- **DOM-ACCOUNT-AC8**: Given an account with no splits and no children, when it is
  deleted and the deletion is undone, then the account is restored with all attributes
  and its original id.
- **DOM-ACCOUNT-AC9**: Given Expenses › Food (own splits totalling 10.00 EUR) with child
  Groceries (splits totalling 90.00 EUR), then Food's own balance is 10.00 EUR and its
  total balance is 100.00 EUR.
- **DOM-ACCOUNT-AC10**: Given a parent in EUR with one child in EUR (50.00) and one in
  USD (20.00), then the parent's total balance is reported as {50.00 EUR, 20.00 USD},
  without conversion.
- **DOM-ACCOUNT-AC11**: Given an Income account whose splits sum to `-3000.00` EUR
  (credits), then its plain-mode display balance is `3000.00` EUR and its expert-mode
  balance shows as a credit of 3000.00. Given a Liability account whose splits sum to
  `-312.40` EUR, then its plain-mode display balance is `-312.40` EUR.
- **DOM-ACCOUNT-AC12**: Given an existing EUR `opening_balance` account, when a second
  EUR `opening_balance` account is created, then it is rejected. A USD one is allowed.
- **DOM-ACCOUNT-AC13**: Given an account of kind `bank`, when a security is set as its
  commodity, then it is rejected.

## UX notes

n/a (domain spec). FEAT-ACCOUNTS defines the UI. Plain-language labels are listed in
the glossary.

## Out of scope

- Account templates for new books (FEAT-BOOK-CREATE).
- Moving splits between accounts in bulk, and merging accounts (FEAT-ACCOUNTS).
- Currency conversion of totals (DOM-PRICE).
- Business features (customers, vendors) beyond the `receivable` and `payable` kinds.

## Open questions

None.

## Resolved questions

- GnuCash allows some parent/child type mixes (e.g. a Liability under an Asset). How
  should FEAT-IMPORT-GNUCASH handle trees that break rule 5? (Proposal: re-parent the
  offending subtree to the top level of its class and report it.)
  _Proposal accepted_
- GnuCash "Trading" accounts: map to Equity `other` on import, or reject? (Proposal: map
  and report.)
  _Proposal accepted_
