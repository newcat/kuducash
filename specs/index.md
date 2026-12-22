# Spec index

Planned and existing specs, in rough dependency order. Status values are defined in
`AGENTS.md` §3.1. Keep this list in sync when you add, rename or retire a spec.

## Foundation (domain model)

| ID                                                 | Title                                                           | Status      |
| -------------------------------------------------- | --------------------------------------------------------------- | ----------- |
| [DOM-GLOSSARY](glossary.md)                        | Glossary                                                        | accepted    |
| [DOM-MONEY](domain/DOM-MONEY.md)                   | Commodities, currencies, amounts, precision and rounding        | implemented |
| [DOM-BOOK](domain/DOM-BOOK.md)                     | Book identity, settings and file lifecycle                      | implemented |
| [DOM-ACCOUNT](domain/DOM-ACCOUNT.md)               | Accounts, classes and kinds, and the account tree               | implemented |
| [DOM-TRANSACTION](domain/DOM-TRANSACTION.md)       | Transactions, splits, balancing, multi-currency values          | implemented |
| [DOM-PRICE](domain/DOM-PRICE.md)                   | Price database and valuation                                    | implemented |
| [DOM-PRICE-PROVIDER](domain/DOM-PRICE-PROVIDER.md) | Price providers, script contract, sandbox and device approval   | implemented |
| [DOM-HISTORY](domain/DOM-HISTORY.md)               | Change history, undo/redo and audit                             | implemented |
| [DOM-DATA-MODEL](domain/DOM-DATA-MODEL.md)         | Persisted data model, connection settings and schema versioning | implemented |

## Security and non-functional

| ID                                        | Title                                                                                      | Status      |
| ----------------------------------------- | ------------------------------------------------------------------------------------------ | ----------- |
| [NFR-SECURITY](nfr/NFR-SECURITY.md)       | Passphrases, recovery keys, sessions, rate limits, transport, logging                      | implemented |
| [NFR-PERFORMANCE](nfr/NFR-PERFORMANCE.md) | Reference book, budgets, design rules and hot-path tests                                   | accepted    |
| NFR-ACCESSIBILITY                         | Accessibility requirements: not written, covered by UX-PRINCIPLES P10 and UX-DESIGN-SYSTEM | deprecated  |
| [NFR-I18N](nfr/NFR-I18N.md)               | Localisation, number, date and currency formatting                                         | implemented |

## UX foundation

| ID                                         | Title                                                        | Status      |
| ------------------------------------------ | ------------------------------------------------------------ | ----------- |
| [UX-PRINCIPLES](ux/UX-PRINCIPLES.md)       | UX principles, voice and cross-cutting interaction rules     | implemented |
| [UX-DESIGN-SYSTEM](ux/UX-DESIGN-SYSTEM.md) | Tokens, themes, density and base components (styled Reka UI) | implemented |
| [UX-APP-SHELL](ux/UX-APP-SHELL.md)         | Navigation, layout, command palette, keyboard model          | implemented |

## Features (MVP)

| ID                                                       | Title                                                                                   | Status      |
| -------------------------------------------------------- | --------------------------------------------------------------------------------------- | ----------- |
| [FEAT-BOOK-CREATE](features/FEAT-BOOK-CREATE.md)         | Create and open a book: setup flow, starter templates, migration screen                 | implemented |
| [FEAT-BOOK-ENCRYPTION](features/FEAT-BOOK-ENCRYPTION.md) | Protect, change passphrase, remove protection, recovery key, remember on device         | implemented |
| [FEAT-UNLOCK](features/FEAT-UNLOCK.md)                   | Unlock screen, recovery-key unlock, remembered devices, locking                         | implemented |
| [FEAT-ACCOUNTS](features/FEAT-ACCOUNTS.md)               | Manage accounts and categories, starting balances, sidebar balances                     | implemented |
| [FEAT-REGISTER](features/FEAT-REGISTER.md)               | Account register: view, enter, edit, split, void and delete transactions                | implemented |
| [FEAT-SEARCH](features/FEAT-SEARCH.md)                   | Find and filter transactions                                                            | implemented |
| [FEAT-RECONCILE](features/FEAT-RECONCILE.md)             | Reconcile an account against a statement                                                | implemented |
| [FEAT-REPORTS-BASIC](features/FEAT-REPORTS-BASIC.md)     | Basic reports: net worth, income and spending, where the money goes, spending over time | implemented |
| [FEAT-IMPORT-GNUCASH](features/FEAT-IMPORT-GNUCASH.md)   | Import a GnuCash book (XML and SQLite)                                                  | implemented |
| [FEAT-IMPORT-BANK](features/FEAT-IMPORT-BANK.md)         | Import bank statements: OFX/QFX, CAMT.053, review and matching                          | implemented |
| [FEAT-IMPORT-CSV](features/FEAT-IMPORT-CSV.md)           | Import CSV statements: column layout per account                                        | implemented |
| [FEAT-IMPORT-RULES](features/FEAT-IMPORT-RULES.md)       | Suggest categories for imported transactions, learned from past transactions            | implemented |
| [FEAT-OVERVIEW](features/FEAT-OVERVIEW.md)               | Overview: key figures, what needs attention, recent transactions                        | implemented |
| [FEAT-PRICES](features/FEAT-PRICES.md)                   | Prices: update prices, view, add and correct prices                                     | implemented |
| [FEAT-HISTORY](features/FEAT-HISTORY.md)                 | History views: book-wide list and per-entity changes                                    | implemented |

## Features (Next, after MVP)

| ID                                                       | Title                                                          | Status      |
| -------------------------------------------------------- | -------------------------------------------------------------- | ----------- |
| [FEAT-PRICE-PROVIDERS](features/FEAT-PRICE-PROVIDERS.md) | Price providers: write, test and approve scripts, fetch prices | implemented |
| FEAT-EXPORT                                              | Export to CSV and open formats                                 | planned     |
| FEAT-SCHEDULED                                           | Scheduled and recurring transactions                           | planned     |
| FEAT-BUDGETS                                             | Budgets                                                        | planned     |
| FEAT-REPORTS-CUSTOM                                      | Customisable reports and charts                                | planned     |
| FEAT-INVESTMENTS                                         | Buy/sell/dividend forms, lots and capital gains                | planned     |
| FEAT-COMMODITIES                                         | Manage securities                                              | planned     |
| FEAT-BACKUP                                              | Scheduled backups, "Save a copy as", backup retention          | planned     |
