---
id: FEAT-COMMODITIES
title: "Securities: list, add, edit and delete securities"
status: accepted
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-ACCOUNT,
    DOM-PRICE,
    DOM-PRICE-PROVIDER,
    DOM-HISTORY,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
    NFR-PERFORMANCE,
    FEAT-ACCOUNTS,
    FEAT-PRICES,
    FEAT-PRICE-PROVIDERS,
  ]
---

## Summary

A **Securities** screen lists every fund, stock and other security in the book. Users
add a security there, correct its details, see the accounts that hold it and its prices,
and delete it when nothing uses it. Adding a security can also create the account that
tracks it, in one step. **Add security…** is available in plain mode wherever a user
would look for it: Securities, Update prices, the Add a price dialog and the account
dialog.

## Context & motivation

Until now, a security could only be added in expert mode, from the Currency field of the
account dialog (FEAT-ACCOUNTS resolved question 5), or by an import. A typo in its name or
symbol could never be corrected. A user who had bought an ETF looked for a way to add it
in Update prices and in the Add a price dialog, and found none.

GnuCash has a Security Editor, but it asks for a namespace, a "fraction traded" and a
quote source before the user can start. It also leaves the user to find out that the
security then needs an account of its own. KuduCash asks for what is on a broker
statement (a name and an ISIN), picks defaults for the rest, and offers the account.

**Why one account per security?** An account has exactly one commodity (DOM-ACCOUNT rule 1), so its balance is one quantity: "12.375 VWCE". Quantities of different securities
can't be added up without prices. GnuCash works the same way. Users don't expect it, so
KuduCash says so where it matters (2.5, 5.2).

## User stories

- As someone who has just bought their first ETF, I want to add it with what my broker's
  statement shows, so that I can track it without learning investment terms.
- As a new investor, I want KuduCash to set up the account for a security, so that I
  don't have to know that it needs one.
- As a user, I want to correct a security's name, symbol or ISIN, so that a typo isn't
  permanent.
- As a user, I want to see all my securities in one place, with how much I own, so that I
  can get from there to their accounts and prices.
- As a user, I want to delete a security that I added by mistake.
- As a user who only wants to follow a price, I want to add a security without an account.

## Behaviour

"Security" is a commodity that isn't a currency (glossary). Currencies are built in
(DOM-MONEY rule 2), so they can't be added, edited or deleted, and aren't listed here.

### 1. The Securities screen

1. **Reached from:** **Securities** in the book menu, directly after **Prices**; the
   palette command `securities.open`; the shortcut `G` then `S`; and **Manage
   securities** in the overflow menu of Update prices. The route is `/securities`.
2. **View header:** the title "Securities", primary action **Add security**.
3. **Rows** (`KTable`), one per security, in two groups:
   - **You own:** securities whose total quantity across all accounts (hidden ones
     included) isn't zero as of today, as in FEAT-PRICES 3.3.
   - **Not held:** all others: sold, never bought, or without an account.

   A group without rows has no heading. Within a group, rows are ordered by name, with
   the collation of the UI language (NFR-I18N 8.1).

4. **Columns:**
   - **Name:** the name, with the symbol and the ISIN beneath it in `text-muted`
     ("VWCE · IE00BK5BQT80"). A missing ISIN, or one equal to the symbol, is left out.
     Expert mode puts the namespace before the symbol ("XETRA:VWCE").
   - **You own:** the total quantity (`12.375 VWCE`). With no account: "No account".
   - **Last price:** as in FEAT-PRICES 3.4, including its stale marker, as of today and in
     the row currency of FEAT-PRICES 3.5. With no price: "No price yet".
5. **Opening a row** (`Enter` or a click) opens the security's page (section 3).
6. **Row actions** (action menu and context menu): **Edit security…**, **Add a price…**,
   **Delete security…**.
7. **Empty state:** "No securities yet. Add a fund, stock or other investment to track
   what you own." with **Add security**.
8. **Loading and errors** as in FEAT-PRICES 3.10. The list loads in pages.

### 2. Adding a security

1. **Add security…** opens an `KDialog` from the Securities screen, the overflow menu of
   Update prices, the palette command `security.add`, the Add a price dialog (5.1) and the
   account dialog (5.2).
2. **Fields**, in order:

   | Field          | Required            | Rules                                                                                                                                          |
   | -------------- | ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
   | Name           | yes                 | DOM-MONEY rule 1                                                                                                                               |
   | ISIN           | if no symbol        | DOM-PRICE-PROVIDER 2.1. Spaces are removed. Help text: "12 characters, on your broker statement"                                               |
   | Symbol         | if no ISIN          | DOM-MONEY rule 1. Help text: "The short trading code, such as VWCE"                                                                            |
   | Exchange       | no (under **More**) | The namespace. Section 2.3                                                                                                                     |
   | Decimal places | yes (under More)    | 0–18, default 4. Help text: "How finely you can own it. Use a higher number if your statement shows more decimals, such as 8 for some cryptos" |

   **More** is collapsed in plain mode and open in expert mode. It opens by itself when a
   field in it has an error.

3. **Defaults** (applied by the core, so every client gets the same result):
   - With no symbol, the ISIN becomes the symbol.
   - The exchange is stored in uppercase, with every character other than `A–Z`, `0–9` and
     `_` replaced by `_`, as FEAT-IMPORT-GNUCASH 4.3 does ("NYSE Arca" → `NYSE_ARCA`).
     With no exchange, the namespace is `OTHER`. The form shows `OTHER` as an empty field.
   - `CURRENCY` is refused as an exchange: "This name is reserved for currencies."
4. **Duplicates:**
   - The same symbol in the same exchange is refused (DOM-MONEY rule 1), on the Symbol
     field: "You already have {name} with the symbol {symbol}. Use another symbol or
     exchange."
   - The same ISIN as another security is allowed, with a warning on the ISIN field while
     typing: "You already have {name} with this ISIN." The user may continue, for example
     to keep the same fund on two exchanges apart.
5. **Account:** the checkbox **Create an account to track what you own**, ticked by
   default. Beneath it: "Each security needs its own account, so that the account's balance
   is a number of shares." When ticked, two fields show:
   - **Account name:** follows Name until the user edits it. DOM-ACCOUNT rules 1 and 6
     apply, with FEAT-ACCOUNTS' duplicate message.
   - **Inside:** a `KCombobox` of Asset accounts, plus "Top level". The default is the
     parent that most accounts of type Investment have (ties: the first in sidebar
     order). If there are no such accounts, or most are at the top level, it is "Top
     level".

   The account has class Asset, kind `investment`, and the new security as its commodity.
   The section isn't shown when the dialog was opened from the account dialog, where the
   user is already creating one.

6. **Saving** (**Add security**) creates the security, and the account if ticked, as **one
   command** with one history entry. If either is invalid, neither is created. Undo
   removes both.
7. **After saving:**
   - Opened from Securities, Update prices or the palette: the security's page opens, with
     the toast "Added {name}", and **Open account** if one was created.
   - Opened from another dialog: the user returns to it with the new security selected and
     everything typed so far kept.

### 3. A security's page

1. The page of a security is the existing price list, `/prices/<commodity_id>`
   (FEAT-PRICES 4), extended for securities. A currency's page doesn't change. "Securities"
   above the title links to the list (UX-APP-SHELL 3.6).
2. The page has, from top to bottom: the summary line (FEAT-PRICES 4.2), **Details** (3.3),
   **Accounts** (3.4), **Online price** (FEAT-PRICE-PROVIDERS 5.1) and the prices.
   **Add price** stays the primary action. The overflow menu gets **Edit security…** and
   **Delete security…**.
3. **Details:** name, symbol, ISIN, exchange and decimal places, with **Edit…**. Missing
   values, and an exchange of `OTHER`, show "—". A symbol equal to the ISIN shows "—" too.
4. **Accounts:** every account in this security, hidden ones included and marked as such,
   by full name with its own balance. Each links to its register. **Create account…** opens
   the account dialog with the type Investment, this security as its currency, and the
   parent default of 2.5. With no accounts: "No account yet. Create one to track what you
   own."

### 4. Editing and deleting

1. **Edit security…** opens the dialog of section 2 with the current values, without the
   account section, and with **Save**. A symbol equal to the ISIN shows as an empty
   Symbol field, so it keeps following the ISIN when that is corrected here.
2. **All fields can be changed**, also while accounts, transactions or prices use the
   security. The same rules and duplicate checks apply as when adding. The change is one
   command with one history entry, and can be undone. Saving without a change writes
   nothing.
   - Accounts keep their names, even if they were named after the security.
   - A price provider gets the new values from the next fetch on.
   - Editing the ISIN in **Edit online price** (FEAT-PRICE-PROVIDERS 5.2) changes the same
     value, and leaves the symbol as it is.
3. **Decimal places** can always be raised. They can be lowered only if every recorded
   amount fits (DOM-MONEY rule 4). Otherwise the field shows: "{count} transactions need
   more decimal places." and lists the first 5 by date and description. The statement
   balances of an account (DOM-ACCOUNT rule 1) count as recorded amounts too. If only
   those don't fit, the field shows: "The statement balance of {account} needs more decimal
   places." No amount is ever rounded.
4. **Delete security…**:
   - **Used by an account:** not possible. A dialog says why: "VWCE can't be deleted,
     because these accounts use it:", with links to the accounts, and the button **Close**.
     Accounts without transactions can be deleted first (FEAT-ACCOUNTS 7).
   - **Not used by an account, but with prices:** a confirmation (`KConfirmDialog`,
     destructive): "Delete VWCE and its 24 prices?" with **Delete security** and
     **Cancel**.
   - **Neither:** deleted at once.

   After deleting, a toast says "Deleted {name}" with **Undo**. From its page, the user
   goes back to Securities. Deleting is one command with one history entry. Undo restores
   the security and all its prices, with their ids, sources and `entered_at`.

5. In a **read-only** book, adding, editing and deleting are disabled, as elsewhere.

### 5. Changes to other views

1. **Add a price dialog** (FEAT-PRICES 5.1): **Add security…** below the Security or
   currency field, unless that field is fixed.
2. **Account dialog** (FEAT-ACCOUNTS 2.1), in both modes, for types that may hold a
   security (DOM-ACCOUNT rule 3): **Add security…** below the Currency field, unless the
   field is locked. With the type Investment, the field's hint is "For a fund or stock,
   choose the security itself. Each security needs its own account."
3. **Update prices** (FEAT-PRICES 3): the overflow menu gets **Add security…** and **Manage
   securities**. **Show all currencies and securities** lists **every** security, also one
   without prices and accounts. Until now, such a security was missing. The empty state of
   FEAT-PRICES 3.9 also offers **Add security…**.

### 6. Core and API additions

Each is part of `kuducash-api` and exposed through both transports (ADR 0003). The book
format doesn't change.

1. **List securities:** a paginated query, as of a date, with what section 1 shows: the
   security, its total quantity, its number of accounts, and its last price with status.
2. **Security usage:** the accounts that use a security (with balances), and its number of
   prices, for 3.4 and 4.4.
3. **`create_security`** also takes an optional ISIN and an optional account (name and
   parent). Symbol and exchange become optional (2.3).
4. **`update_security`** changes name, symbol, exchange, ISIN and scale in one command. It
   refuses currencies.
5. **`delete_commodity`** takes the number of prices that the user agreed to delete (0
   without a confirmation). If the security has a different number, it is refused and
   nothing changes, and the UI asks again with the current number. A security used by an
   account is always refused.

### 7. Amendments

Applied to the other specs with the acceptance of this spec.

1. **DOM-MONEY rule 5** becomes: "A commodity referenced by any account or transaction
   can't be deleted. A currency referenced by a price can't be deleted either. Deleting a
   security deletes its prices in the same command (FEAT-COMMODITIES 4.4)."
2. **FEAT-ACCOUNTS:** the dialog's Currency row (2.1) gets 5.2. The Out of scope note on
   creating securities refers to this spec. Resolved question 5 is marked as superseded.
3. **FEAT-PRICES:** 3.1, 3.8, 3.9 and 5.1 get the changes of section 5, and section 4 those
   of section 3. Out of scope drops creating, renaming and deleting securities.
4. **UX-PRINCIPLES P2:** plain mode shows a namespace only as "Exchange", in a security's
   details and form. Lists and amounts show it only in expert mode, as before
   (NFR-I18N 3.3).
5. **FEAT-HISTORY, Out of scope:** the note on securities no longer says "until
   FEAT-COMMODITIES", because this spec adds no history view (Out of scope).
6. **FEAT-HISTORY 4.3** (and resolved question 10): a commodity's fields are its name,
   symbol, ISIN, exchange and smallest unit, so that every edit of 4.2 is visible. An
   exchange of `OTHER` shows as "—".
7. **DOM-MONEY rule 4:** "every stored amount and value" includes the last and pending
   statement balances of accounts in the commodity.

## Acceptance criteria

- **FEAT-COMMODITIES-AC1**: Given a book holding 12.375 VWCE "Vanguard FTSE All-World"
  (last price 98.41 EUR, today), 40 ACME "Acme Corp" (no price), a sold security OLDF and
  a USD account, when Securities opens, then "You own" lists Acme Corp, then Vanguard FTSE
  All-World, and "Not held" lists OLDF. USD isn't listed. ACME shows "No price yet".
- **FEAT-COMMODITIES-AC2**: Given no securities, then the empty state with Add security is
  shown.
- **FEAT-COMMODITIES-AC3**: Given plain mode, then Add security… is reachable from
  Securities, Update prices, the palette, the Add a price dialog and the account dialog
  with the type Investment. With the type Bank account, it isn't in the account dialog.
- **FEAT-COMMODITIES-AC4**: Given the name "Vanguard FTSE All-World", the ISIN
  `ie00 bk5b qt80` and nothing else, when it is saved, then the security has the ISIN and
  symbol `IE00BK5BQT80`, namespace `OTHER` and scale 4.
- **FEAT-COMMODITIES-AC5**: Given a name but neither ISIN nor symbol, or an ISIN with a
  wrong check digit, when it is saved, then the error is shown at the field and nothing is
  created.
- **FEAT-COMMODITIES-AC6**: Given the exchange "NYSE Arca", then `NYSE_ARCA` is stored.
  Given "currency", then it is refused.
- **FEAT-COMMODITIES-AC7**: Given `XETRA:VWCE` exists, when `vwce` is added with the exchange
  "Xetra", then it is refused as a duplicate. When it is added with another exchange and
  the same ISIN, then a warning names the existing security and saving succeeds.
- **FEAT-COMMODITIES-AC8**: Given the account box is ticked and "My broker" as Inside, when
  the security is saved, then an Asset account of kind `investment` in that security exists
  inside "My broker", and there is one history entry. `Mod+Z` removes both.
- **FEAT-COMMODITIES-AC9**: Given "My broker" already contains an account with the chosen
  name, when the security is saved, then the error is shown at Account name and no security
  exists. Given the box is unticked, then only the security is created.
- **FEAT-COMMODITIES-AC10**: Given two Investment accounts inside "My broker" and one inside
  "Old broker", when the dialog opens, then Inside is "My broker". Given no Investment
  accounts, then it is "Top level".
- **FEAT-COMMODITIES-AC11**: Given the Add a price dialog with a date and price typed, when a
  security is added from it, then the dialog shows the new security selected and keeps the
  date and price. Given the account dialog, then the new security is selected as the
  currency, and the security form had no account section.
- **FEAT-COMMODITIES-AC12**: Given a security with transactions, when its name, symbol,
  exchange and ISIN are changed, then every view shows the new values, all amounts are
  unchanged, and one undo restores the old values.
- **FEAT-COMMODITIES-AC13**: Given a security added with only an ISIN, when the ISIN is
  corrected in Edit security, then the symbol changes with it.
- **FEAT-COMMODITIES-AC14**: Given a security with scale 4 and an amount of 1.1250, when its
  decimal places are set to 6, then it succeeds. When they are set to 2, then it is refused,
  and the transaction is named.
- **FEAT-COMMODITIES-AC15**: Given a security used by an account, when Delete security… is
  chosen, then the dialog lists the account and nothing is deleted.
- **FEAT-COMMODITIES-AC16**: Given a security with 24 prices and no account, when deleting is
  confirmed, then the security and its prices are gone, with one history entry. Undo
  restores all of them unchanged. Given a 25th price was added after the confirmation
  opened, then nothing is deleted and the dialog asks again with 25.
- **FEAT-COMMODITIES-AC17**: Given a currency, then its page has no Details, Edit or Delete,
  and `update_security` refuses it.
- **FEAT-COMMODITIES-AC18**: Given a new security without prices and accounts, when Show all
  currencies and securities is on in Update prices, then it is listed under "Not held".
- **FEAT-COMMODITIES-AC19**: Given a security held in two accounts, one of them hidden, then
  its page lists both with their balances, and the hidden one is marked.
- **FEAT-COMMODITIES-AC20**: Given only the keyboard, then a security can be added, opened,
  edited and deleted.
- **FEAT-COMMODITIES-AC21**: Given a security whose name, exchange and ISIN were changed, when
  the history entry is opened, then it shows each old and new value.
- **FEAT-COMMODITIES-AC22**: Given a security with scale 4, whose transactions all fit scale 2
  but whose account has a pending statement balance of 1.1250, when its decimal places are
  set to 2, then it is refused, the account is named and nothing changes.

## UX notes

### Commands

| Id                | Label (plain)    | Shortcut     | Context                                           |
| ----------------- | ---------------- | ------------ | ------------------------------------------------- |
| `securities.open` | Securities       | `G` then `S` | Global                                            |
| `security.add`    | Add security…    | —            | Global                                            |
| `security.edit`   | Edit security…   | —            | Securities with a row selected; a security's page |
| `security.delete` | Delete security… | —            | Securities with a row selected; a security's page |

`G` then `S` is unused and follows the sequences of UX-APP-SHELL 7.2.

### Plain language

Plain mode says "security", "exchange" and "decimal places", never "commodity",
"namespace" or "scale". The palette finds these commands by the synonyms "ETF", "fund",
"stock", "share", "symbol", "ticker" and "crypto".

### Illustrative layout (plain)

```
Securities                                              [Add security]
──────────────────────────────────────────────────────────────────────
 Name                          You own          Last price
 YOU OWN
 Acme Corp                     40 ACME          ⚠ No price yet
   ACME
 Vanguard FTSE All-World       12.375 VWCE      1 VWCE = 98.41 EUR
   VWCE · IE00BK5BQT80                          23 Dec 2026
 NOT HELD
 Old Fund                      0 OLDF           1 OLDF = 12.10 EUR
   OLDF                                         ⚠ 400 days old
```

```
Add security
  Name            [Vanguard FTSE All-World      ]
  ISIN            [IE00BK5BQT80                 ]
                  12 characters, on your broker statement
  Symbol          [VWCE                         ]
                  The short trading code, such as VWCE
  ▸ More

  ☑ Create an account to track what you own
    Each security needs its own account, so that the
    account's balance is a number of shares.
    Account name  [Vanguard FTSE All-World      ]
    Inside        [My broker                   ▾]
                              [Cancel] [Add security]
```

## Out of scope

- Looking up a security online by name, symbol or ISIN.
- Forms for buying, selling and dividends, cost basis and gains (FEAT-INVESTMENTS).
- An opening position when adding a security (FEAT-ACCOUNTS resolved question 6).
- Merging two securities, and changing a security into a currency.
- Adding or editing currencies (DOM-MONEY rule 2).
- A history view for one security. Its changes stay in the book-wide history, with type
  Book.

## Open questions

None.

## Resolved questions

1. **Where securities are managed** (owner). Three approaches were considered:
   - **A separate Securities screen**, linked with Prices. Each screen has one job, at the
     cost of another entry in the book menu. _Chosen._
   - **Tabs in Prices.** No new entry, but Securities would be hidden behind a screen named
     "Prices", and a finished screen would have to be reworked.
   - **Actions in Update prices.** The least work, but it clutters a screen made for fast
     typing, and mixes in currencies, which can't be edited.
2. **Creating the account with the security** (owner). Offered and ticked by default, since
   beginners don't expect to need one (2.5).
3. **Deleting a security that still has prices** (owner). Allowed after a confirmation,
   as one undoable step, instead of deleting every price by hand first (4.4).
4. **One page per security.** The price list is extended (section 3) instead of adding a
   second page, so existing links keep working.
