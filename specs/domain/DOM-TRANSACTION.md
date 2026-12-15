---
id: DOM-TRANSACTION
title: Transactions, splits, balancing and multi-currency values
status: implemented
depends_on: [DOM-GLOSSARY, DOM-MONEY, DOM-ACCOUNT, DOM-PRICE]
---

## Summary

Defines transactions and their splits, the invariants that keep every book balanced,
how multiple currencies and securities are handled (value and amount), sign
conventions, ordering, editing and voiding.

## Context & motivation

KuduCash adopts GnuCash's proven model. Each transaction has a currency. Each split has a
**value** in that currency (used for balancing) and an **amount** in its account's
commodity. This covers ordinary payments, currency transfers and security trades
uniformly, and allows lossless import from GnuCash. Unlike GnuCash, KuduCash never saves
an unbalanced transaction and never creates "Imbalance" accounts on its own.

## User stories

- As a user, I want to record a payment from my checking account to a category in
  seconds.
- As a user, I want to split one receipt across several categories.
- As a user with foreign accounts, I want to transfer EUR to a USD account and record
  both sides exactly.
- As an investor, I want to record buying shares, including fees.
- As a user, I want to fix mistakes by editing any transaction, and to void a cancelled
  payment while keeping it on record.

## Behaviour

### Structure

1. A **transaction** has:
   - `id` (UUIDv7)
   - `currency`: a commodity in the `CURRENCY` namespace
   - `post_date`: a calendar date from 1900-01-01 to 9999-12-31, with no time and no
     time zone
   - `entered_at`: UTC timestamp, set by the system on creation, never changed
   - `number`: optional, 0–32 characters
   - `description`: 0–500 characters
   - `notes`: optional free text
   - `splits`: an ordered list of **two or more** splits
   - `void`: optional void record (rule 13)
2. A **split** has:
   - `id` (UUIDv7)
   - `account`: a non-placeholder account (DOM-ACCOUNT rule 11)
   - `value`: `Money` in the transaction currency
   - `amount`: `Money` in the account's commodity
   - `memo`: 0–500 characters
   - `action`: optional, 0–32 characters (e.g. "Buy", "Sell", "Dividend")
   - `reconcile_state`: `NotReconciled | Cleared | Reconciled` (default `NotReconciled`)
   - `reconciled_on`: a date, present exactly when the state is `Reconciled`
   - `bank_ref`: optional, 1–255 characters; the bank's reference of the statement line
     the split was imported from or matched with (FEAT-IMPORT-BANK). It has no effect on
     balances. Editing keeps it; duplicating a transaction and QuickFill don't copy it.
     _(Added with the acceptance of FEAT-IMPORT-BANK.)_

### Invariants (enforced by the domain on every save)

3. **Balanced:** the sum of all split values is exactly zero.
4. **Same commodity:** if a split's account commodity equals the transaction currency,
   its `amount` equals its `value`.
5. **Consistent signs:** if both `value` and `amount` are non-zero, they have the same
   sign. Either may be zero while the other isn't (e.g. `amount` non-zero with `value`
   zero for a stock split; `value` non-zero with `amount` zero for a realised gain
   booked against a security account).
6. **Precision:** every value and amount is valid for its commodity (DOM-MONEY rule 7).
7. A transaction may contain several splits for the same account.
8. A transaction that breaks any invariant is rejected as a whole, with every error
   listed. Partial saves never happen.

### Sign convention

9. Values and amounts are stored **debit-positive**: a positive number is a debit
   (increases Asset and Expense balances, decreases Liability, Equity and Income
   balances), and a negative number is a credit.
10. In plain mode, the UI shows "money in / money out" relative to the account being
    viewed. The mapping is part of FEAT-REGISTER. The domain stores only signed numbers.

### Multi-currency and securities

11. The **implied rate** of a split whose commodity differs from the transaction currency
    is `value / amount` (transaction-currency units per unit of the account's
    commodity). Saving such a transaction records a price of source `transaction`
    (DOM-PRICE).
12. Examples (transaction currency EUR):

    _Currency transfer: 920 EUR buys 1,000 USD_

    | Account (commodity) | value (EUR) |      amount |
    | ------------------- | ----------: | ----------: |
    | Checking (EUR)      |     -920.00 | -920.00 EUR |
    | Savings US (USD)    |      920.00 | 1000.00 USD |

    Implied rate: 0.92 EUR per USD.

    _Buying 5 shares at 200 EUR plus 5 EUR fee_

    | Account (commodity)         | value (EUR) |       amount |
    | --------------------------- | ----------: | -----------: |
    | Brokerage cash (EUR)        |    -1005.00 | -1005.00 EUR |
    | ACME shares (ACME, scale 4) |     1000.00 |  5.0000 ACME |
    | Fees (EUR, Expense)         |        5.00 |     5.00 EUR |

    Implied price: 200 EUR per ACME.

### Void

13. **Voiding** keeps a transaction for the record but removes its effect. It requires a
    non-empty reason. Voiding stores the original values and amounts and the reason,
    then sets every split's value and amount to zero. A voided transaction is still
    listed (marked voided) and contributes zero to all balances.
14. **Unvoiding** restores the original values and amounts and removes the void record.
15. A voided transaction can't be edited except by unvoiding it first.

### Editing and deleting

16. Any attribute of a non-voided transaction, and any of its splits, can be edited.
    Splits can be added or removed as long as the invariants hold. An edit replaces
    the transaction atomically and is recorded in the change history (DOM-HISTORY).
17. Editing a split whose state is `Reconciled` is allowed. The command result flags
    that a reconciled split changed, so the UI can warn before confirming (FEAT-REGISTER
    defines the warning).
18. A transaction can be deleted. Deletion is recorded in the change history and can be
    undone with all ids preserved.

### Ordering

19. The **canonical order** of transactions is by `post_date`, then `entered_at`, then
    `id`. Running balances in registers follow this order.

## Acceptance criteria

- **DOM-TRANSACTION-AC1**: Given Checking (EUR) and Groceries (EUR, Expense), when a
  transaction with splits Checking −42.50 and Groceries +42.50 is saved, then it is
  stored and Checking's balance decreases by 42.50 EUR.
- **DOM-TRANSACTION-AC2**: Given splits −42.50 and +42.00, when saved, then it is
  rejected as unbalanced, and the error names the imbalance of −0.50 EUR.
- **DOM-TRANSACTION-AC3**: Given a transaction with a single split, when saved, then it
  is rejected (fewer than two splits).
- **DOM-TRANSACTION-AC4**: Given a split in an EUR account of an EUR transaction with
  value 10.00 and amount 12.00, when saved, then it is rejected (rule 4).
- **DOM-TRANSACTION-AC5**: Given the currency-transfer example in rule 12, when saved,
  then it is stored, Savings US increases by 1000.00 USD, and a price of 0.92 EUR per
  USD with source `transaction` is recorded for its post date.
- **DOM-TRANSACTION-AC6**: Given the share-purchase example in rule 12, when saved, then
  the ACME account balance is 5.0000 ACME and a price of 200 EUR per ACME is recorded.
- **DOM-TRANSACTION-AC7**: Given a split with value +100.00 EUR and amount −1.0000 ACME,
  when saved, then it is rejected (inconsistent signs).
- **DOM-TRANSACTION-AC8**: Given a split in ACME with amount +5.0000 and value 0.00 (a
  stock split), when saved with another balancing split of value 0.00, then it is
  accepted.
- **DOM-TRANSACTION-AC9**: Given a split in a placeholder account, when saved, then it
  is rejected.
- **DOM-TRANSACTION-AC10**: Given a saved transaction, when it is voided with reason
  "cheque cancelled", then all its split values and amounts are zero, the account
  balances no longer include it, it still appears in the register as voided, and
  unvoiding restores the original numbers exactly.
- **DOM-TRANSACTION-AC11**: Given a voided transaction, when an edit is attempted, then
  it is rejected until the transaction is unvoided. Voiding without a reason is
  rejected.
- **DOM-TRANSACTION-AC12**: Given a transaction with a reconciled split, when that split's
  value is edited (keeping the transaction balanced), then the save succeeds and the
  result flags `reconciled_split_changed`.
- **DOM-TRANSACTION-AC13**: Given three transactions on the same post date entered at
  different times, then the register lists them in order of entry, and running balances
  follow that order.
- **DOM-TRANSACTION-AC14**: Given a deleted transaction, when the deletion is undone, then
  the transaction and its splits are restored with their original ids and
  `entered_at`.
- **DOM-TRANSACTION-AC15** (property): For any sequence of valid create, edit, void,
  unvoid and delete operations, the sum of all split values across the book is zero in
  every transaction currency, and every account balance equals the sum of its splits'
  amounts.
- **DOM-TRANSACTION-AC16**: Given a transaction that breaks several invariants, when
  saved, then all violations are reported together and nothing is stored.

## UX notes

n/a (domain spec). FEAT-REGISTER covers entry, the live imbalance display (users can't
save until the transaction balances), and the plain-language money in/out mapping.

## Out of scope

- Scheduled and recurring transactions.
- Lots, cost basis and capital-gains calculation (later investment spec).
- Automatic "Imbalance" or "Orphan" accounts: KuduCash never creates them on its own.
  Importers define their own handling (FEAT-IMPORT-\*).
- Attachments (receipts).

## Open questions

None.

## Resolved questions

- Should `entered_at` ordering be replaceable by a manual order within a day (drag to
  reorder)? (Proposal: not in MVP.)
  _Proposal accepted_
- Should the domain restrict post dates far in the future (e.g. more than 10 years
  ahead) as likely typos, or leave that to a UI warning? (Proposal: UI warning only.)
  _Proposal accepted_
