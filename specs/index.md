# Spec index

Planned and existing specs, in rough dependency order. Status values are defined in
`AGENTS.md` §3.1. Keep this list in sync when you add, rename or retire a spec.

## Foundation (domain model)

| ID | Title | Status |
|----|-------|--------|
| DOM-GLOSSARY | Glossary (`glossary.md`) | accepted |
| DOM-MONEY | Commodities, currencies, amounts, precision and rounding | accepted |
| DOM-BOOK | Book: identity, settings, file lifecycle | planned |
| DOM-ACCOUNT | Accounts, classes and kinds, and the account tree | accepted |
| DOM-TRANSACTION | Transactions, splits, balancing, multi-currency values | accepted |
| DOM-PRICE | Price database and valuation. Decided: GnuCash-style price history (manual, auto-recorded from transactions, online later); "nearest in time" by default; missing prices flagged, never treated as zero | planned |
| DOM-HISTORY | Change history, undo/redo, audit | planned |
| DOM-DATA-MODEL | Persisted data model and schema versioning | planned |

## Security and non-functional

| ID | Title | Status |
|----|-------|--------|
| NFR-SECURITY | Passphrases, sessions, rate limits, logging rules | planned |
| NFR-PERFORMANCE | Size targets and responsiveness budgets | planned |
| NFR-ACCESSIBILITY | Accessibility requirements | planned |
| NFR-I18N | Localisation, number, date and currency formatting | planned |

## UX foundation

| ID | Title | Status |
|----|-------|--------|
| UX-PRINCIPLES | UX principles and voice (plain language, progressive disclosure) | planned |
| UX-DESIGN-SYSTEM | Tokens, base components, themes | planned |
| UX-APP-SHELL | Navigation, layout, command palette, keyboard model | planned |

## Features (MVP)

| ID | Title | Status |
|----|-------|--------|
| FEAT-BOOK-CREATE | Create and open a book (incl. starter account templates) | planned |
| FEAT-BOOK-ENCRYPTION | Encrypt, decrypt, change passphrase, recovery key | planned |
| FEAT-UNLOCK | Unlock and lock on desktop and in web mode | planned |
| FEAT-ACCOUNTS | Manage the account tree | planned |
| FEAT-REGISTER | Account register: view, enter, edit, void transactions | planned |
| FEAT-SEARCH | Find and filter transactions | planned |
| FEAT-RECONCILE | Reconcile an account against a statement | planned |
| FEAT-REPORTS-BASIC | Balance sheet, income statement, balances over time | planned |
| FEAT-IMPORT-GNUCASH | Import a GnuCash book (XML and SQLite) | planned |
| FEAT-IMPORT-BANK | Import CSV, OFX/QFX, CAMT.053 | planned |
| FEAT-EXPORT | Export to CSV and open formats | planned |
