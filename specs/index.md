# Spec index

Planned and existing specs, in rough dependency order. Status values are defined in
`AGENTS.md` §3.1. Keep this list in sync when you add, rename or retire a spec.

## Foundation (domain model)

| ID | Title | Status |
|----|-------|--------|
| DOM-GLOSSARY | Glossary (`glossary.md`) | accepted |
| DOM-MONEY | Commodities, currencies, amounts, precision and rounding | implemented |
| DOM-BOOK | Book identity, settings and file lifecycle | accepted |
| DOM-ACCOUNT | Accounts, classes and kinds, and the account tree | implemented |
| DOM-TRANSACTION | Transactions, splits, balancing, multi-currency values | implemented |
| DOM-PRICE | Price database and valuation | implemented |
| DOM-HISTORY | Change history, undo/redo and audit | accepted |
| DOM-DATA-MODEL | Persisted data model, connection settings and schema versioning | accepted |

## Security and non-functional

| ID | Title | Status |
|----|-------|--------|
| NFR-SECURITY | Passphrases, recovery keys, sessions, rate limits, transport, logging | accepted |
| NFR-PERFORMANCE | Reference book, budgets, design rules and hot-path tests | accepted |
| NFR-ACCESSIBILITY | Accessibility requirements: not written, covered by UX-PRINCIPLES P10 and UX-DESIGN-SYSTEM | deprecated |
| NFR-I18N | Localisation, number, date and currency formatting | accepted |

## UX foundation

| ID | Title | Status |
|----|-------|--------|
| UX-PRINCIPLES | UX principles, voice and cross-cutting interaction rules | accepted |
| UX-DESIGN-SYSTEM | Tokens, themes, density and base components (styled Reka UI) | implemented |
| UX-APP-SHELL | Navigation, layout, command palette, keyboard model | implemented |

## Features (MVP)

| ID | Title | Status |
|----|-------|--------|
| FEAT-BOOK-CREATE | Create and open a book: setup flow, starter templates, migration screen | implemented |
| FEAT-BOOK-ENCRYPTION | Protect, change passphrase, remove protection, recovery key, remember on device | implemented |
| FEAT-UNLOCK | Unlock screen, recovery-key unlock, remembered devices, locking | implemented |
| FEAT-ACCOUNTS | Manage accounts and categories, starting balances, sidebar balances | accepted |
| FEAT-REGISTER | Account register: view, enter, edit, split, void and delete transactions | accepted |
| FEAT-SEARCH | Find and filter transactions | accepted |
| FEAT-RECONCILE | Reconcile an account against a statement | accepted |
| FEAT-REPORTS-BASIC | Basic reports: net worth, income and spending, where the money goes, spending over time | accepted |
| FEAT-IMPORT-GNUCASH | Import a GnuCash book (XML and SQLite) | implemented |
| FEAT-IMPORT-BANK | Import CSV, OFX/QFX, CAMT.053 | planned |
| FEAT-EXPORT | Export to CSV and open formats | planned |
| FEAT-OVERVIEW | Overview: key figures, what needs attention, recent transactions | accepted |
| FEAT-PRICES | Prices: update prices, view, add and correct prices | accepted |
| FEAT-HISTORY | History views: book-wide list and per-entity changes | accepted |

## Features (Next, after MVP)

| ID | Title | Status |
|----|-------|--------|
| FEAT-SCHEDULED | Scheduled and recurring transactions | planned |
| FEAT-BUDGETS | Budgets | planned |
| FEAT-IMPORT-RULES | Rules for categorising imported transactions automatically | planned |
| FEAT-REPORTS-CUSTOM | Customisable reports and charts | planned |
| FEAT-INVESTMENTS | Buy/sell/dividend forms, lots and capital gains | planned |
| FEAT-COMMODITIES | Manage securities | planned |
| FEAT-BACKUP | Scheduled backups, "Save a copy as", backup retention | planned |
