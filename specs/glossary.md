---
id: DOM-GLOSSARY
title: Glossary
status: accepted
depends_on: []
---

# Glossary

The canonical vocabulary of KuduCash. Specs, code, tests and UI copy use these terms.
**Code name** is the identifier used in Rust and TypeScript. **UI label (plain)** is
what users see by default; **expert mode** shows the accounting term. If a concept is
missing, add it here before using it in a spec.

## Book and security

| Term              | Definition                                                                                                                   | Code name             | UI label (plain)            |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------------- | --------------------- | --------------------------- |
| Book              | A self-contained set of accounting data (accounts, transactions, prices, settings), stored as one `.kuducash` file.          | `Book`                | Book                        |
| Encrypted book    | A book whose file is encrypted with SQLCipher (ADR 0010).                                                                    | `encrypted: bool`     | Protected with a passphrase |
| Passphrase        | The secret a user enters to unlock an encrypted book. Never stored.                                                          | `Passphrase`          | Passphrase                  |
| Recovery key      | The raw database key shown as text; unlocks the book without the passphrase.                                                 | `RecoveryKey`         | Recovery key                |
| Locked / Unlocked | Whether the key of an encrypted book is currently held in memory.                                                            | `LockState`           | Locked / Unlocked           |
| Expert mode       | UI setting that shows accounting terms and full split detail.                                                                | `expert_mode`         | Show accounting details     |
| Plain mode        | The default UI mode: plain-language labels, no accounting jargon (UX-PRINCIPLES P2).                                         | `expert_mode = false` | —                           |
| Density           | Spacing preset of the UI: comfortable (default) or compact.                                                                  | `Density`             | Density                     |
| Language          | App preference: the language of UI text (NFR-I18N).                                                                          | `language`            | Language                    |
| Formats           | App preference: the BCP 47 locale whose conventions apply to numbers, money, dates and the first day of the week (NFR-I18N). | `formats_locale`      | Formats                     |

## Money

| Term                  | Definition                                                                                          | Code name                               | UI label (plain)      |
| --------------------- | --------------------------------------------------------------------------------------------------- | --------------------------------------- | --------------------- |
| Commodity             | Anything that can be counted in an account: a currency, a security, a crypto asset, loyalty points. | `Commodity`                             | Currency / Security   |
| Currency              | A commodity in the `CURRENCY` namespace, identified by its ISO 4217 code.                           | `Commodity` with `namespace = Currency` | Currency              |
| Security              | A non-currency commodity (stock, fund, bond, crypto, …).                                            | `Commodity` with another namespace      | Security              |
| Smallest unit / scale | The number of decimal places a commodity supports (EUR: 2, JPY: 0, BTC: 8).                         | `scale: u8`                             | —                     |
| Money                 | An exact decimal amount paired with a commodity.                                                    | `Money { amount, commodity }`           | Amount                |
| Price                 | The value of one unit of a commodity, expressed in a currency, on a date.                           | `Price`                                 | Price / Exchange rate |
| Price database        | The book's history of prices.                                                                       | `PriceDb`                               | Prices                |
| Price provider        | A user's script that fetches the price of a commodity.                                              | `PriceProvider`                         | Price provider        |
| Price lookup          | A commodity's ISIN, provider and parameters.                                                        | `PriceLookup`                           | Online price          |
| Rounding rule         | A named rule for rounding to a scale (default: half to even).                                       | `RoundingRule`                          | —                     |

## Accounts

| Term                    | Definition                                                                                                      | Code name                                   | UI label (plain)                                                |
| ----------------------- | --------------------------------------------------------------------------------------------------------------- | ------------------------------------------- | --------------------------------------------------------------- |
| Account                 | A named container for splits in one commodity, placed in the account tree.                                      | `Account`                                   | Account (asset, liability, equity) / Category (income, expense) |
| Account class           | One of the five accounting classes: Asset, Liability, Equity, Income, Expense. Determines the math and reports. | `AccountClass`                              | What you own / What you owe / Other / Income / Spending         |
| Account kind            | UX refinement within a class (e.g. bank, cash, credit card). No effect on the math.                             | `AccountKind`                               | Account type                                                    |
| Category                | Plain-language name for an Income or Expense account.                                                           | (an `Account` with class Income or Expense) | Category                                                        |
| Account tree            | The hierarchy of accounts. Every account has exactly one parent, except top-level accounts.                     | `AccountTree`                               | Accounts                                                        |
| Placeholder account     | An account that groups child accounts and cannot hold splits itself.                                            | `placeholder: bool`                         | Group                                                           |
| Opening balance account | An Equity account (kind `opening_balance`) used as the counterpart for starting balances.                       | `AccountKind::OpeningBalance`               | Starting balances                                               |

## Transactions

| Term                 | Definition                                                                                                                                                | Code name                      | UI label (plain)                                                |
| -------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------ | --------------------------------------------------------------- |
| Transaction          | A dated, balanced record of value moving between accounts, made of two or more splits.                                                                    | `Transaction`                  | Transaction                                                     |
| Split                | One line of a transaction: the effect on a single account.                                                                                                | `Split`                        | Split (expert mode only; otherwise the account/category column) |
| Transaction currency | The currency in which the transaction balances.                                                                                                           | `Transaction.currency`         | Currency                                                        |
| Value                | A split's effect in the transaction currency. Values of a transaction sum to zero.                                                                        | `Split.value`                  | Amount                                                          |
| Amount (of a split)  | A split's effect in the account's commodity. Equal to the value when the account commodity is the transaction currency. Called _quantity_ for securities. | `Split.amount`                 | Amount / Shares                                                 |
| Debit / Credit       | The positive / negative direction of a split. KuduCash stores debits as positive and credits as negative numbers.                                         | sign of `value` / `amount`     | Money in / Money out (depends on account class)                 |
| Balanced             | A transaction whose split values sum to exactly zero. Only balanced transactions can be saved.                                                            | `is_balanced()`                | —                                                               |
| Post date            | The calendar date the transaction belongs to (no time, no time zone).                                                                                     | `post_date: NaiveDate`         | Date                                                            |
| Entered at           | The UTC timestamp when the transaction was first recorded. Set by the system.                                                                             | `entered_at`                   | Entered                                                         |
| Number               | Optional free-text reference, e.g. a cheque or invoice number.                                                                                            | `number`                       | Number / Ref.                                                   |
| Description          | Free text describing the transaction, typically the payee.                                                                                                | `description`                  | Description / Payee                                             |
| Memo                 | Free text on a single split. Shown in a transaction's lines (FEAT-REGISTER 2.7, 7).                                                                       | `Split.memo`                   | Memo                                                            |
| Notes                | Free text on a transaction, shown below its description in the register.                                                                                  | `Transaction.notes`            | Note                                                            |
| Reconcile state      | A split's state with respect to bank statements: not reconciled, cleared, reconciled.                                                                     | `ReconcileState`               | — / Cleared / Reconciled                                        |
| Void                 | A state that keeps a transaction for the record but sets its effect to zero, with a reason.                                                               | `Transaction.void`             | Voided                                                          |
| Register             | The list of an account's splits with running balance.                                                                                                     | `Register`                     | Account view                                                    |
| Change history       | The record of every change to a book, used for undo/redo and audit.                                                                                       | `ChangeHistory`                | History / Undo                                                  |
| Import candidate     | A statement line being reviewed before import (FEAT-IMPORT-BANK).                                                                                         | `ImportCandidate`              | Line                                                            |
| Payment text         | The bank's free text of a statement line; imported as the first line of the transaction's notes (FEAT-IMPORT-BANK 4.4).                                   | `ImportCandidate.payment_text` | Payment text                                                    |
| Bank reference       | The bank's id of a statement line, kept on the split it was imported into or matched with (FEAT-IMPORT-BANK).                                             | `Split.bank_ref`               | Bank reference (expert mode only)                               |
| Match                | An existing transaction proposed as the same as an import candidate (FEAT-IMPORT-BANK).                                                                   | `ImportMatch`                  | Match                                                           |
| Category suggestion  | A category proposed for an import candidate, learned from past transactions (FEAT-IMPORT-RULES).                                                          | `CategorySuggestion`           | Suggested                                                       |
| Confidence           | How sure a category suggestion is, from 0 to 1 (FEAT-IMPORT-RULES).                                                                                       | `confidence`                   | — (not shown)                                                   |
| CSV layout           | How a bank's CSV file is read, saved per account (FEAT-IMPORT-CSV).                                                                                       | `CsvLayout`                    | CSV layout                                                      |
| Import report        | The record of what an import adjusted and left out, kept with the import's history entry (FEAT-IMPORT-GNUCASH).                                           | `ImportReport`                 | Import report                                                   |
