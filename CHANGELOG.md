# Changelog

What changes in each KuduCash release, written for the people who use it. The section of a
version becomes the notes of its GitHub release (`just release-notes <version>`), so each
section starts with a heading `## <version>`, and the newest comes first.

## 0.1.0

The first release of KuduCash: double-entry bookkeeping for personal finances, as a
desktop app for Windows, macOS (Apple Silicon) and Linux, and as a self-hosted web server.

- **Books** start from a template and are encrypted by default, with an optional recovery
  key. The desktop app can remember a book's key in your system's keychain.
- **Accounts and categories** in a tree, with starting balances and balances in the
  sidebar.
- **Register:** enter, edit, split, void and delete transactions, in plain language or
  with accounting terms. Amounts are exact decimals, in any number of currencies.
- **Find and filter** transactions across the whole book.
- **Reconcile** an account against a bank statement.
- **Overview** with key figures, what needs your attention and recent transactions.
- **Reports:** net worth, income and spending, where the money goes, spending over time.
- **Prices** of currencies and securities: view, enter and correct them.
- **Undo and redo** for every change, and a history of the whole book and of each item.
- **Import** GnuCash books (XML and SQLite) and bank statements (OFX/QFX, CAMT.053 and
  CSV), with a review step, duplicate matching and category suggestions learned from your
  past transactions.

Not in this release: export, scheduled transactions, budgets and investment features
(see the README).

The installers aren't signed yet, so your system warns before installing them: see
[Installing](https://github.com/newcat/kuducash#installing) in the README.

## 0.1.0-rc.1

Initial release candidate for KuduCash: includes all features planned for 0.1.0
