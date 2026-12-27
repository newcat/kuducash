# Changelog

What changes in each KuduCash release, written for the people who use it. The section of a
version becomes the notes of its GitHub release (`just release-notes <version>`), so each
section starts with a heading `## <version>`, and the newest comes first.

## Unreleased

### Fixed

- **Price providers:** a number with more than 28 digits in a source's answer no longer
  stops the script with "This JSON number is too large or too precise." The script gets
  such a number as text, so a field it doesn't use can't block the price.
- **Price providers:** a price returned as text with too many digits is now always
  refused. Some were rounded instead.
- **Reports:** a chart's tooltip stays readable when prices are old or missing. Warning
  icons no longer cover the text. In Net worth and Where the money goes, amounts line up
  in a column, and the explanation stands on its own line.

## 0.2.0

KuduCash can now fetch prices for you, and funds, stocks and other securities have a place
of their own.

**Before you update:** this version changes the book format. When you open a book from
0.1.0, KuduCash asks first, writes a backup copy and then upgrades the book. After that,
0.1.0 can't open it any more, so update KuduCash on every device that uses the book.

### New

- **Fetch prices online** with price providers: short scripts (in Luau) that you write or
  paste in, to get prices and exchange rates from a source you choose, such as your bank.
  - Write and test a provider in Settings, under Price providers. A test shows the result,
    the script's log and its requests, and saves nothing.
  - Choose a provider for a security or currency on its price page, with an ISIN and any
    other values the script needs.
  - **Fetch prices** in Update prices then gets today's prices in one go. One undo takes
    them all back.
  - A guide in the app explains everything, with worked examples. You can copy it as a
    whole, for example to give it to an AI assistant that writes the script for you.
  - Scripts run in a sandbox and can contact only the hosts you allow. A provider that was
    written or changed on another device doesn't run until you approve it on yours.
- **Securities screen** in the book menu: every fund, stock and other security, with how
  much you own and its last price.
  - **Add a security** with its name and an ISIN or symbol, and create the account that
    tracks it in the same step. You can also do this from Update prices and from the
    dialogs for prices and accounts. Expert mode is no longer needed.
  - **Correct** a security's name, symbol, ISIN, exchange or decimal places even while
    it's in use. Decimal places can be lowered only if every recorded amount still fits.
  - **Delete** a security that no account uses, together with its prices. You can undo it.

### Improved

- A security's page also shows its details and the accounts that hold it.
- Update prices can list every security, also one without prices and accounts.
- The history shows changes to a security's name, ISIN and exchange.

Not in this release: export, scheduled transactions, budgets, and buy, sell and dividend
forms (see the README).

The installers aren't signed yet, so your system warns before installing them: see
[Installing](https://github.com/newcat/kuducash#installing) in the README.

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
