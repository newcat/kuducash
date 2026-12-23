---
id: FEAT-PRICES
title: "Prices: update prices, view, add and correct prices"
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-PRICE,
    DOM-BOOK,
    DOM-HISTORY,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
    NFR-PERFORMANCE,
    FEAT-ACCOUNTS,
    FEAT-REGISTER,
    FEAT-HISTORY,
  ]
---

## Summary

KuduCash values securities and foreign currencies with the book's prices (DOM-PRICE).
Prices are typed in by hand or fetched by the user's price providers (FEAT-PRICE-PROVIDERS).
This spec gives the routine task of typing them a view of its own. **Update prices** lists everything the user holds that
needs a price, with its last price and how old it is. The user picks a date and tabs
from row to row, typing the new prices. From each row, the user can drill down to the
**price list** of that security or currency. There, prices can be viewed, added,
corrected and deleted. Every "Add a price" link elsewhere in KuduCash (a missing or stale
value) leads to this view.

## Context & motivation

In GnuCash, updating prices by hand means opening the Price Database, choosing
security, currency, date and source in a dialog for every price, and repeating that for
each fund, every month. Users find it tedious, and so their net worth is often based on
old prices. KuduCash turns it into one form: one row per holding, the last price next to
the field, and the keyboard moving down the list. GnuCash's full price list remains, as
the drill-down for corrections.

## User stories

- As an investor without online quotes, I want to enter this month's prices for all my
  funds in one go, with the keyboard, so that my net worth stays current.
- As a user, I want to see which prices are out of date, so that I know what to update.
- As a user with a USD account, I want to add or correct an exchange rate.
- As a user, I want to see where a price came from (typed by me, from a transaction,
  imported), and correct a wrong one.
- As a user who sees "No price for VWCE", I want to get straight to the place where I
  can add it.

## Behaviour

### 1. Where prices are reached

1. **Prices** in the book menu (UX-APP-SHELL 3.2), the palette command `prices.open`, and
   the shortcut `G` then `P`. All of them open **Update prices** (section 3).
2. **"Add a price" links:** wherever a value is `Missing` or `Stale` (DOM-PRICE rule 12),
   its explanation links to Update prices with that row focused (section 3.7). That
   covers the sidebar tooltips of FEAT-ACCOUNTS 3.3, and later the reports and the
   Overview. The sidebar's markers can't take keyboard focus (the tree's roving focus),
   so the palette command `account.addPrice` (UX notes) gives keyboard users the same
   help: on an account whose value is `Missing` or `Stale`, it opens **Add a price…**
   (section 5) with the account's security preselected (resolved question 9).
3. Prices aren't a main area in the sidebar (UX-APP-SHELL resolved question 5; resolved question 2).

### 2. Routes

1. `/prices`: Update prices. The query parameter `focus=<commodity_id>` focuses that row's
   price field.
2. `/prices/<commodity_id>`: the price list of one security or currency (section 4).
3. Routes hold only ids, never prices or amounts (UX-APP-SHELL 4.1). An unknown commodity
   id shows "not found" (UX-APP-SHELL 4.5).

### 3. Update prices

1. **View header:** the title "Prices". The primary action is **Fetch prices**
   (FEAT-PRICE-PROVIDERS 4.1). The overflow menu
   holds **Show all currencies and securities** (3.8), **Add a price…** (section 5), and
   **Add security…** and **Manage securities** (FEAT-COMMODITIES 1.1 and 2.1).
2. **Date bar** below the header: "Prices on" with an `KDateInput`, default today. It
   applies to every price entered in this view. A date later than today is rejected
   with "Prices can't be dated in the future." (resolved question 4). Changing the
   date doesn't change any saved price. It only sets the date for the next entries,
   and the "Last price" column shows the last price as of that date (3.4).
3. **Rows:** one row per **held commodity**: every security, and every currency other
   than the book's default currency, whose total quantity across all accounts (hidden
   ones included) is not zero as of the chosen date. Securities come first, then
   currencies. Within each group, rows are in order of symbol, so the order stays the
   same from month to month.
4. **Columns:**
   - **Name:** the symbol and name ("VWCE · Vanguard FTSE All-World"; in expert mode with
     its namespace, NFR-I18N 3.3). A link to its price list (section 4).
   - **Held:** the total quantity (`12.375 VWCE`, `USD 1,250.00`).
   - **Last price:** the result of `price_at(commodity, row currency, chosen date, book
policy)` (DOM-PRICE rule 6), as "1 VWCE = 98.41 EUR" (NFR-I18N 3.4), with its date
     beneath it in `text-muted`. A `Stale` result (DOM-PRICE rule 11, the book's
     thresholds) shows the `triangle-alert` icon and "23 days old". A stale price dated
     after the chosen date (the `NearestInTime` policy) shows the icon and its date, but no
     age (resolved question 10). With no price: "No price yet", with the icon. A result through an intermediate currency (DOM-PRICE
     rule 10) says so in its tooltip, with both prices.
   - **New price:** an `KAmountInput` in price mode (UX-DESIGN-SYSTEM) for the value in the row currency (a decimal
     string, ADR 0005), with the currency as its affix, and a label naming the row
     ("New price for VWCE in EUR").
   - **Online:** the state and outcome of fetching that row's price
     (FEAT-PRICE-PROVIDERS 4.4 and 4.6). Rows without a provider reference show nothing.
   - **Value:** the holding's value as of the chosen date, with the price Last price
     shows, from the core (`value_of`, DOM-PRICE rule 12), in the row currency. It updates
     after a save. The UI never multiplies (CLAUDE.md §5.4; resolved question 8).
5. **Row currency:** the currency of the commodity's most recent price **other than
   `Online`** (by date, then rule 9 of DOM-PRICE). Fetching doesn't change it
   (FEAT-PRICE-PROVIDERS 4.3). With no price at all, the book's default currency. A different
   currency can be chosen in the price list (section 5). For currency rows, the price
   is the exchange rate into the book's default currency ("1 USD = 0.92 EUR").
6. **Entering:** typing a value and leaving the field (`Tab`, `Enter`, or moving focus
   elsewhere) saves a `User` price for (commodity, row currency, chosen date). Each
   saved price is its own command and history entry, undone with `Mod+Z`
   (UX-PRINCIPLES P5; resolved question 3). There's no Save button.
   - `Enter` saves and moves to the next row's New price field. `Tab` and `Shift+Tab`
     move as usual.
   - After saving, the field clears, Last price shows the new price with a `check` icon
     and "Saved" for screen readers (polite), and Value updates.
   - **Replacing:** if a `User` price for the same commodity, currency and date already
     exists, it is replaced (DOM-PRICE rule 2). The row says so: "Replaced 98.10 EUR
     entered earlier for this date". Undo brings the old price back.
   - **Validation** (inline, P8): the value must be greater than zero and parse as a
     decimal in the user's locale. "Enter a price greater than zero." Nothing is saved
     while it's invalid, and focus may still move on. The field keeps the invalid text
     and its error.
   - An empty field saves nothing.
7. **Focused row:** `focus=<commodity_id>` scrolls to that row and focuses its New price
   field. If the commodity isn't held (no row), the view shows all commodities (3.8)
   and focuses that row.
8. **Show all currencies and securities:** a toggle in the overflow menu. It adds rows
   for every security that isn't held (for example sold funds, or one just added), and
   every currency that isn't held but has prices or is used by an account, below the held
   ones, under the heading "Not held". This is a per-device preference.
9. **Empty state** (nothing held): "You don't hold any securities or foreign currencies,
   so there are no prices to update." with **Show all currencies and securities**, and
   **Add a price…** as secondary actions. If the book has no securities and no other
   currencies at all, only **Add a price…** and **Add security…** are offered. With
   securities or other currencies, **Add security…** is offered too.
10. **Loading and errors:** `KSkeleton` rows while loading. A failed query shows an
    `KInlineMessage` with **Try again**. A failed save keeps the typed value in the field
    with the error message (P8), and nothing else in the view changes.
11. **Large data:** the rows load in pages (NFR-PERFORMANCE 3.1). The view opens within
    1 s with the reference book.

### 4. The price list of one security or currency

1. **View header:** the symbol and name as the title ("VWCE · Vanguard FTSE All-World").
   The primary action is **Add price** (section 5). The overflow menu holds **Show only
   prices I entered** (a toggle).
2. **Summary line:** the held quantity and the last price as in 3.4, with its status.
3. **The list** is an `KTable` of all prices of this commodity against any currency,
   including inverse prices recorded the other way round (EUR→USD shown on USD's list),
   newest first. Columns:
   - **Date** (`KDate`).
   - **Price**, as recorded: "1 VWCE = 98.41 EUR", or for an inverse price "1 EUR = 1.087
     USD".
   - **Source:** "Entered by you" (`User`), "From a transaction" (`Transaction`),
     "Imported" (`Import`), "Online" (`Online`). Expert mode also shows `entered_at`.
   - Row actions (an action menu and the context menu, UX-DESIGN-SYSTEM `KContextMenu`):
     - **Edit price…** (section 5): `User` and `Import` prices. Editing an `Import` price
       turns it into a `User` price (DOM-PRICE rule 3). The dialog says so: "After you
       change it, this price counts as entered by you."
     - **Delete price**: `User`, `Import` and `Online` prices. Deleted at once, with a
       toast "Deleted the price of {date}" and **Undo** (UX-PRINCIPLES P5).
     - **Go to transaction**: `Transaction` prices. Opens the register with that
       transaction selected. These prices can't be edited or deleted here. They change
       with their transaction (DOM-PRICE rule 5). The row's tooltip says "Change the
       transaction to change this price."
     - **Show history**: opens `/history/prices/<id>` (FEAT-HISTORY 1.4).
4. **Several prices on one date** (from different sources, DOM-PRICE rule 2) are all
   listed. The one the lookup uses (DOM-PRICE rule 9) is marked "Used".
5. **Large data:** a currency with daily rates over 20 years has about 7,300 prices. The
   list loads pages on demand and is virtualised (NFR-PERFORMANCE 3.1). It opens within
   1 s.
6. **Empty state:** "No prices for VWCE yet. Prices are needed to show what your VWCE is
   worth." with **Add price**.
7. **Online price:** a section above the list shows the commodity's price provider, ISIN
   and parameters, with **Edit…** (FEAT-PRICE-PROVIDERS 5.1).
8. **Securities:** a security's page also has its Details and Accounts, a link to
   Securities above the title, and **Edit security…** and **Delete security…** in the
   overflow menu (FEAT-COMMODITIES 3).

### 5. Add or edit a price

1. An `KDialog` "Add a price" or "Edit price", with:
   - **Security or currency** (`KCombobox`; expert: Commodity): fixed when opened from a
     price list or an existing price. Otherwise required, with **Add security…** below it
     (FEAT-COMMODITIES 5.1).
   - **Price in** (`KCombobox` of currencies): default as in 3.5. Must differ from the
     security or currency being priced (DOM-PRICE rule 1).
   - **Date** (`KDateInput`): default today (in the Update prices view: its chosen date).
     It can't be later than today.
   - **Price** (`KAmountInput` in price mode, decimal string): "1 VWCE = [ 98.41 ] EUR". It must be
     greater than zero, with at most 28 significant digits (DOM-PRICE rule 1).
2. **Save** adds a `User` price, or changes the edited price. If another `User` price
   exists for the same commodity, currency and date, the dialog warns before saving:
   "There's already a price for this date (98.10 EUR). Saving replaces it." Saving
   replaces it (DOM-PRICE rule 2), and Undo brings it back.
3. Errors follow P8 inline. The core's validation is authoritative.

### 6. Core and API additions

Like everything else, these views get their data from the core (CLAUDE.md §5.4). Each
addition is part of `kuducash-api` and exposed through both transports.

1. **Update rows:** held commodities (or all of them, with 3.8) as of a date, each with
   its total quantity, row currency, `price_at` result (rate, prices used, dates,
   status), and its value. Paginated.
2. **Price list:** the prices of one commodity (direct and inverse), newest first,
   paginated, optionally only `User` prices, with the "Used" marker of 4.4.
3. **Edit a price:** change the currency, date and value of an existing `User` or
   `Import` price, keeping its id, and setting its source to `User`.
4. **Replace check:** whether a `User` price exists for (commodity, currency, date), and
   its value, for the warning in 5.2.

`set_price` and `delete_price` already exist.

## Acceptance criteria

- **FEAT-PRICES-AC1**: Given a book (default EUR) holding 12.375 VWCE (last price 95.20
  EUR on 2026-11-01), 40 ACME (no price), USD 1,250.00 (rate 0.92 from a transaction on
  2026-12-07), and 0 OLDF (sold), when Prices opens on 2026-12-09, then the rows are
  ACME, VWCE (securities), then USD. OLDF isn't listed. VWCE shows "1 VWCE = 95.2 EUR",
  "1 Nov 2026", the stale icon and "38 days old". ACME shows "No price yet". USD shows
  "1 USD = 0.92 EUR" without the stale icon.
- **FEAT-PRICES-AC2**: Given AC1, when 98.41 is typed into VWCE's New price field and
  Enter is pressed, then a `User` price VWCE→EUR 98.41 dated 2026-12-09 exists, focus is
  in USD's New price field (the next row; ACME comes before VWCE), VWCE's Last price
  shows 98.41 without the stale icon, and Value shows €1,217.82 (from the core). When
  `Mod+Z` is pressed outside the field, then the price is gone and the row is back to
  its previous state.
- **FEAT-PRICES-AC3**: Given AC2's price, when 98.50 is entered for VWCE with the same
  date, then the row shows "Replaced 98.41 EUR entered earlier for this date", only one
  `User` price exists for that date, and undo brings back 98.41.
- **FEAT-PRICES-AC4**: Given a New price of "0", "-5" or "abc", when focus leaves the
  field, then nothing is saved, the field keeps the text, and "Enter a price greater
  than zero." is shown next to it. Given a date later than today in the date bar, then
  "Prices can't be dated in the future." is shown and nothing is saved.
- **FEAT-PRICES-AC5**: Given the date bar set to 2026-10-15, when a price is entered,
  then it is dated 2026-10-15, and the Last price column shows prices as of that date.
- **FEAT-PRICES-AC6**: Given a security account in the sidebar showing "No price for
  VWCE. Add a price.", when the link is activated, then `/prices?focus=<VWCE id>` opens
  with VWCE's New price field focused. Given a commodity that isn't held, then the view
  shows all commodities and that row is focused.
- **FEAT-PRICES-AC7**: Given a book with only EUR accounts and no securities, then
  Prices shows the empty-state text with Add a price…. Given Show all currencies and
  securities is turned on in AC1, then OLDF appears under "Not held".
- **FEAT-PRICES-AC8**: Given USD with a `Transaction` price, a `User` price and an
  `Import` price, and an EUR→USD price of 1.087, when USD's price list opens, then all
  four are listed newest first with their sources, the inverse one as "1 EUR = 1.087
  USD", and the price the lookup uses is marked "Used".
- **FEAT-PRICES-AC9**: Given a `Transaction` price, then its row offers Go to transaction
  (opening the register with the transaction selected) and Show history, but not Edit or
  Delete.
- **FEAT-PRICES-AC10**: Given an `Import` price of 101.00, when it is edited to 100.00,
  then the same price id has value 100.00 and source `User`, and the dialog showed "After
  you change it, this price counts as entered by you."
- **FEAT-PRICES-AC11**: Given a `User` price, when Delete price is chosen, then it is
  deleted without a confirmation dialog, and the toast's Undo restores it with the same
  id (UX-PRINCIPLES-AC3).
- **FEAT-PRICES-AC12**: Given the Add a price dialog with VWCE in EUR on a date that has
  a `User` price of 98.10, then the dialog warns "There's already a price for this date
  (98.10 EUR). Saving replaces it." Given VWCE priced in VWCE, a price of 0, or a future
  date, then saving is refused with an inline message.
- **FEAT-PRICES-AC13**: Given a currency with 7,300 daily prices, then its price list
  shows its first rows within 1 s, and no API response contains more than one page
  (≤ 500 prices). Given the reference book, then Update prices opens within 1 s.
- **FEAT-PRICES-AC14**: Given Update prices, then all rows can be filled in with the
  keyboard alone (Enter moves down, Tab moves through the row's links and fields), each
  New price field has an accessible name naming its row, and the palette lists
  `prices.open`, `prices.add`, `account.addPrice` and the price list's row commands where
  they apply (UX-PRINCIPLES-AC1, AC2).
- **FEAT-PRICES-AC15**: Given plain mode, then no prices view shows the words commodity,
  namespace, or a forbidden term (UX-PRINCIPLES-AC5), and sources use the plain labels
  of 4.3. Given expert mode, then namespaces and `entered_at` are shown.
- **FEAT-PRICES-AC16**: Given VWCE priced only in USD (1 VWCE = 105 USD) and a USD→EUR
  rate, in a book with default currency EUR, then VWCE's row currency is USD, and its
  Value is in USD. Given ACME with no prices, then its row currency is EUR.
- **FEAT-PRICES-AC17**: Given an unknown commodity id in `/prices/<id>`, then "not found"
  is shown. Given a failed save, then the typed value stays in the field with an
  actionable error, and no other row changes.

## UX notes

### Commands

| Id                      | Label (plain)                                              | Shortcut                           | Context                                          |
| ----------------------- | ---------------------------------------------------------- | ---------------------------------- | ------------------------------------------------ |
| `prices.open`           | Update prices                                              | `G` then `P`                       | Global                                           |
| `prices.add`            | Add a price…                                               | —                                  | Global; preselects the commodity in a price list |
| `prices.showAll`        | Show all currencies and securities / Show only what I hold | —                                  | Update prices                                    |
| `price.edit`            | Edit price…                                                | `Enter`                            | Price list, `User` or `Import` price selected    |
| `price.delete`          | Delete price                                               | `Delete` / `Cmd+Backspace` (macOS) | Price list, deletable price selected             |
| `price.goToTransaction` | Go to transaction                                          | `J`                                | Price list, `Transaction` price selected         |
| `price.history`         | Show history                                               | —                                  | Price list, price selected                       |
| `account.addPrice`      | Add a price                                                | —                                  | Account whose value is `Missing` or `Stale`      |

`G` then `P` follows the `G` sequences of UX-APP-SHELL 7.2 and isn't browser-reserved.
`Enter`, `Delete` and `J` match the register's row commands (FEAT-REGISTER).

### Copy (plain mode, English source)

"Prices", "Prices on", "Held", "Last price", "New price", "Value", "New price for
{symbol} in {currency}", "No price yet", "{days} days old", "Saved", "Replaced {price}
entered earlier for this date", "Enter a price greater than zero.", "Prices can't be
dated in the future.", "Not held", "Show all currencies and securities", "Add a
price…", "Add price", "Edit price", "Price in", "Entered by you", "From a transaction",
"Imported", "Used", "After you change it, this price counts as entered by you.",
"Change the transaction to change this price.", "There's already a price for this date
({price}). Saving replaces it.", "Deleted the price of {date}", "You don't hold any
securities or foreign currencies, so there are no prices to update.", "No prices for
{symbol} yet. Prices are needed to show what your {symbol} is worth.", "You haven't
entered any prices for {symbol}. Turn off Show only prices I entered to see them all.",
"Show more", "Enter a date."

### Illustrative layout (Update prices, comfortable, plain)

```
Prices                                                                     ⋯
Prices on [09.12.2026]
──────────────────────────────────────────────────────────────────────────────
 Name                              Held          Last price             New price      Value
 SECURITIES
 ACME · Acme Corp                  40 ACME       ⚠ No price yet         [        ] EUR      —
 VWCE · Vanguard FTSE All-World    12.375 VWCE   1 VWCE = 98.41 EUR ✓   [        ] EUR  €1,217.82
                                                 9 Dec 2026
 CURRENCIES
 USD · US dollar                   USD 1,250.00  1 USD = 0.92 EUR       [        ] EUR  €1,150.00
                                                 7 Dec 2026
```

## Out of scope

- Price charts. FEAT-REPORTS-CUSTOM may add them.
- Importing price files (CSV of quotes). A later import spec may add them.
- Changing the book's price policy and stale thresholds. They are book settings
  (DOM-BOOK rule 2) in Settings → Book.
- Cost basis and gains (FEAT-INVESTMENTS).

## Open questions

None.

## Resolved questions

1. **What the price editor is mainly for.** Routine updates of many prices, or
   occasional corrections? (Proposal: both. An Update prices form as the main view, and
   a price list per security or currency for corrections.)
   _Proposal accepted. Routine monthly updates are the main use; GnuCash makes them
   tedious._
2. **Where Prices lives.** You update prices routinely, so Prices could be a fourth main
   area in the sidebar. UX-APP-SHELL resolved question 5 limits the main areas to
   Overview, Reports and Import. (Proposal: no sidebar entry. Reach it from the book
   menu, the palette, `G P` and the "Add a price" links, which keeps the sidebar calm.
   If monthly use shows it's too hidden, a later UX-APP-SHELL change can add it.)
   _Proposal accepted_
3. **One price per command.** Each saved price in Update prices is its own command and
   undo step (3.6). The alternative is to collect a month's prices and save them with
   one button as a single command. (Proposal: save each row on leaving the field, as
   the register does. There's no Save button elsewhere in KuduCash, and nothing typed is
   lost if the user stops halfway. Undoing a whole month takes one `Mod+Z` per row.)
   _Proposal accepted_
4. **No future prices.** DOM-PRICE allows any date, but Update prices and the dialog
   refuse dates after today (3.2, 5.1). (Proposal: refuse them. A future price would be
   used by `NearestInTime` for today's values, which is almost always a typo.)
   _Proposal accepted_
5. **Currencies in Update prices.** Should foreign currencies be rows next to securities
   (3.3)? Their rates often come from transactions anyway. (Proposal: yes. A USD account
   needs a current rate just as a fund needs a current price, and the stale icon shows
   when one is needed.)
   _Proposal accepted_
6. **Row currency.** The currency of the commodity's most recent price, otherwise the
   book's default currency (3.5)? (Proposal: yes. A fund quoted in USD keeps being
   priced in USD without asking each month.)
   _Proposal accepted_
7. **AC1's USD rate was stale by DOM-PRICE's own rule.** AC1 dated the rate 2026-12-05
   and opened Prices on 2026-12-09: 4 days, more than the default currency threshold of
   3 days (DOM-PRICE rule 11), so the result is `Stale`, yet AC1 said "without the stale
   icon". (Proposal: date the rate 2026-12-07 in AC1 and the illustrative layout, which
   keeps the criterion's intent: a fresh rate next to a stale price.)
   _Proposal accepted_
8. **Value on a date other than today.** 3.4 said Value uses "the newest saved price",
   while Last price is "as of" the chosen date. With the date bar moved back (AC5), the
   row would show one price and a value worked out from another. (Proposal: Value uses
   the chosen date, the same price Last price shows. Both agree whenever the date bar is
   today.)
   _Proposal accepted in review_
9. **A keyboard path for the sidebar's "Add a price" link.** The sidebar's markers can't
   take focus (the tree's roving focus), so 1.2's link is mouse-only. (Proposal: the
   palette command `account.addPrice`, available on an account whose value is `Missing`
   or `Stale`, opening Add a price… with the account's security preselected.)
   _Proposal accepted in review_
10. **The age of a later price.** With `NearestInTime`, the price used can lie after the
    chosen date and be stale, but it isn't "days old". (Proposal: show the icon and its
    date without an age.)
    _Proposal accepted in review_
