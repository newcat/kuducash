# Spec index

Planned and existing specs, in rough dependency order. Status values are defined in
`AGENTS.md` §3.1. Keep this list in sync when you add, rename or retire a spec.

## Foundation (domain model)

| ID | Title | Status |
|----|-------|--------|
| DOM-GLOSSARY | Glossary (`glossary.md`) | accepted |
| DOM-MONEY | Commodities, currencies, amounts, precision and rounding | accepted |
| DOM-BOOK | Book identity, settings and file lifecycle | accepted |
| DOM-ACCOUNT | Accounts, classes and kinds, and the account tree | accepted |
| DOM-TRANSACTION | Transactions, splits, balancing, multi-currency values | accepted |
| DOM-PRICE | Price database and valuation | accepted |
| DOM-HISTORY | Change history, undo/redo and audit | accepted |
| DOM-DATA-MODEL | Persisted data model and schema versioning | planned |

## Security and non-functional

| ID | Title | Status |
|----|-------|--------|
| NFR-SECURITY | Passphrases, recovery keys, sessions, rate limits, transport, logging | accepted |
| NFR-PERFORMANCE | Size targets and responsiveness budgets | planned |
| NFR-ACCESSIBILITY | Accessibility requirements | planned |
| NFR-I18N | Localisation, number, date and currency formatting | accepted |

## UX foundation

| ID | Title | Status |
|----|-------|--------|
| UX-PRINCIPLES | UX principles, voice and cross-cutting interaction rules | accepted |
| UX-DESIGN-SYSTEM | Tokens, themes, density and base components (styled Reka UI) | accepted |
| UX-APP-SHELL | Navigation, layout, command palette, keyboard model | accepted |

## Features (MVP)

| ID | Title | Status |
|----|-------|--------|
| FEAT-BOOK-CREATE | Create and open a book: setup flow, starter templates, migration screen | accepted |
| FEAT-BOOK-ENCRYPTION | Protect, change passphrase, remove protection, recovery key, remember on device | accepted |
| FEAT-UNLOCK | Unlock screen, recovery-key unlock, remembered devices, locking | accepted |
| FEAT-ACCOUNTS | Manage accounts and categories, starting balances, sidebar balances | accepted |
| FEAT-REGISTER | Account register: view, enter, edit, split, void and delete transactions | accepted |
| FEAT-SEARCH | Find and filter transactions | planned |
| FEAT-RECONCILE | Reconcile an account against a statement | accepted |
| FEAT-REPORTS-BASIC | Balance sheet, income statement, balances over time | planned |
| FEAT-IMPORT-GNUCASH | Import a GnuCash book (XML and SQLite) | planned |
| FEAT-IMPORT-BANK | Import CSV, OFX/QFX, CAMT.053 | planned |
| FEAT-EXPORT | Export to CSV and open formats | planned |
