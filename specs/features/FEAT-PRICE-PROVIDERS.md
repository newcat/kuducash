---
id: FEAT-PRICE-PROVIDERS
title: "Price providers: write, test and approve scripts, attach them, fetch prices"
status: draft
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-PRICE,
    DOM-PRICE-PROVIDER,
    DOM-HISTORY,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
    UX-APP-SHELL,
    NFR-I18N,
    NFR-SECURITY,
    NFR-PERFORMANCE,
    FEAT-PRICES,
  ]
---

## Summary

Users write their own **price providers** (DOM-PRICE-PROVIDER): short Luau scripts that
fetch a price from a source of their choice, such as their bank's API. This spec gives
them a place in Settings to write, test, approve and delete providers. It adds an "Online
price" section to a commodity's price list, where the user attaches a provider and enters
the ISIN and parameters. It also adds **Fetch prices** to Update prices (FEAT-PRICES),
which runs every attached provider and saves the results as one undoable step. A guide
explains the contract with worked examples.

## Context & motivation

FEAT-PRICES made typing prices fast, but they are still typed. GnuCash's Finance::Quote
setup means choosing a quote source per security from a fixed list of sources, which
often break. KuduCash lets users bring their own source instead. Writing a provider has to
feel like a small, safe edit-and-try loop: write the script, test it on one fund, see
exactly what came back, save. Fetching then takes one action a month.

## User stories

- As an investor, I want to write a provider in the app and try it on one of my funds
  before saving it, so that I can see that it returns the right price.
- As an investor, I want to attach a provider to each fund and enter its ISIN or my bank's
  fund id, so that the script knows what to ask for.
- As an investor, I want one action that fetches every price, so that updating takes
  seconds, and one undo if the results look wrong.
- As a user who received a book from someone else, I want to see a script and its hosts
  before anything runs, so that I decide what my machine contacts.
- As a user, I want to see which prices couldn't be fetched and why, so that I can fix the
  script or type the price by hand.

## Behaviour

### 1. Routes and navigation

1. `/settings/price-providers`: the provider list (section 2). Settings gets a section
   **Price providers** below **Book** (amendment to UX-APP-SHELL 12.1).
2. `/settings/price-providers/new` and `/settings/price-providers/<provider_id>`: the
   editor (section 3). An unknown id shows "not found" (UX-APP-SHELL 4.5).
3. Routes hold only ids (UX-APP-SHELL 4.1).

### 2. Provider list

1. **View header:** "Price providers", primary action **Add provider**, and a link
   **How to write a provider** (opens the guide, section 6).
2. **Rows** (`KTable`), in order of name: **Name**, **Allowed hosts** (comma-separated),
   **Used by** ("3 securities", "1 currency", "Not used"), **Status** ("Approved on this
   device", or "Needs your approval" with the `triangle-alert` icon). Activating a row
   opens the editor.
3. **Row actions** (action menu and context menu): **Edit**, **Delete…**.
4. **Delete…** opens a confirmation (`KDialog`, destructive), because deletion can't be
   undone (DOM-PRICE-PROVIDER 1.2): "Delete the provider "My bank"? 3 securities use it.
   Their prices stay. They'll have no provider until you choose another one. This can't
   be undone." Buttons **Delete provider** and **Cancel**. With no users, the second
   sentence is left out.
5. **Empty state:** "You have no price providers yet. A provider is a short script that
   fetches prices from a source you choose, for example your bank." with **Add provider**
   and **How to write a provider**.
6. **Loading and errors:** as FEAT-PRICES 3.10.

### 3. Editor

1. **Fields:**
   - **Name** (`KTextInput`), required, unique (DOM-PRICE-PROVIDER 1.1).
   - **Allowed hosts** (`KTextarea`, one host per line), required, 1–10. Inline errors
     per line (P8).
   - **Script** (`KTextarea` in a monospace font, spellcheck off, `Tab` inserts two
     spaces, `Escape` then `Tab` leaves the field so the keyboard isn't trapped). Line
     numbers are shown in the gutter. There's no syntax highlighting.
2. **A new provider** starts from a template: a commented `fetch` function that returns
   a fixed price, with comments pointing to the guide. **Allowed hosts** starts empty.
3. **Save** (primary): validates and saves. On a new provider, this creates and approves
   it (DOM-PRICE-PROVIDER 6.3). The script is saved even if it fails at run time, but a
   Luau syntax error blocks saving: "Line 12: expected 'end'". Leaving the editor with
   unsaved changes asks to keep or discard them (UX-APP-SHELL 4.6 drafts).
4. **Test run** panel, below the script:
   - **Security or currency** (`KCombobox`), default: the first commodity that uses this
     provider, otherwise none. **Price in**: default as FEAT-PRICES 3.5.
   - **Run test** runs the script **as currently typed, without saving it**, with the
     chosen commodity's lookup fields and request (price-in currency, the UI's today).
     It saves nothing. The panel shows a progress state with **Stop** while running.
   - **Result:** for `Fetched`, "1 VWCE = 98.4120 EUR on 21 Dec 2026", plus warnings
     ("This price is from 10 Dec 2026."). For a failure, the plain message of
     DOM-PRICE-PROVIDER (for example "Line 7: The bank answered 401"), with the line
     highlighted in the script.
   - **Log:** the `log` output, in a scrollable monospace box, marked "Shown only here.
     Not saved."
   - **Requests:** each request's method, host, path and status ("GET
     api.mybank.example/funds/12345 → 200, 0.4 s"). Query strings are not shown, since
     they often carry keys.
   - Run test is allowed only when the provider as saved is approved on this device, or
     the provider is new. Otherwise it's disabled, with "Approve this provider to run
     it." The test uses the typed hosts and script.
5. **Approval banner:** on a provider that isn't approved on this device, a
   `KInlineMessage` (warning) at the top of the editor: "This provider was written or
   changed somewhere else. Read the script and the hosts it contacts before you approve
   it. KuduCash won't run it on this device until then." with **Approve**. Approving
   approves the version as saved, not unsaved edits. While there are unsaved edits,
   **Approve** is disabled: "Save or discard your changes first." Saving edits to an
   unapproved provider keeps it unapproved (DOM-PRICE-PROVIDER 6.4).
6. **Delete provider** is in the editor's overflow menu, with the dialog of 2.4.

### 4. Fetching prices (amendment to FEAT-PRICES section 3)

1. **Update prices header:** the primary action **Fetch prices** (amending FEAT-PRICES
   3.1, which had none). It shows when at least one listed row has a provider. It is
   enabled only while the date bar shows the UI's today: otherwise it's disabled with
   "Fetching gets today's prices. Set the date to today."
2. **Which rows:** every listed row (FEAT-PRICES 3.3, including "Not held" rows when shown)
   whose commodity has a provider. For each, the request is (row currency, today). For
   currency rows, the row currency is the book's default currency.
3. **Running:** the UI calls `fetch_price` for each row, **up to 4 at a time**, in row
   order. Each row shows its own state in a new column **Online**: a spinner, then the
   outcome (4.5). The header button becomes **Stop**, which stops new calls. Calls
   already running finish, and their results count.
4. **Saving:** when every row is done (or Stop was pressed and the running calls have
   finished), the UI calls `save_fetched_prices` once with all `Fetched` results. That
   one command writes all prices as `Online` prices (DOM-PRICE rule 2 replaces an
   existing `Online` price with the same key) and **one history entry**, "Fetched 7
   prices". A toast says "Fetched 7 prices. 2 couldn't be fetched." with **Undo**, which
   undoes the whole fetch. With no `Fetched` results, nothing is saved, and the toast says
   "No prices could be fetched." Leaving the view or locking the book before saving
   discards the results. Nothing is saved.
5. **Row outcomes** in the Online column:
   - `Fetched`: `check` icon and "Fetched". Last price and Value update after saving
     (FEAT-PRICES 3.4). If the returned currency differs from the row's, the cell says
     "Saved as 1 VWCE = 105.20 USD", because Last price in the row's currency may not
     change. If valuation then has no path from USD to the row currency (DOM-PRICE rule
     10), it adds "There's no USD rate to convert it. Add a provider for USD or add a
     rate."
   - `PriceIsOld`: as Fetched, plus "This price is from 10 Dec 2026."
   - `NoProvider` (dangling reference): "Provider deleted. Choose another one."
     (linking to the Online price section, 5.1).
   - `NeedsApproval`: "Needs your approval" (link to the editor).
   - `ScriptError`, `InvalidResult`, `NetworkError`, `TimedOut`, `LimitExceeded`:
     `triangle-alert` icon, "Couldn't fetch", and the message of DOM-PRICE-PROVIDER in a
     tooltip and in the row's accessible description, with a link **Open provider**.
6. Rows without a provider show nothing in the Online column. Typing prices works as
   before during and after a fetch (FEAT-PRICES 3.6). A price typed while a fetch is
   running is saved at once as a `User` price. A fetched `Online` price for the same day
   doesn't override it (DOM-PRICE rule 9 precedence).
7. **Screen readers:** the start ("Fetching 9 prices"), and the end with the toast's text,
   are announced (polite). Single rows aren't announced.

### 5. Online price on a commodity (amendment to FEAT-PRICES section 4)

1. The price list of a security or currency (FEAT-PRICES 4) gets a section **Online
   price** above the list:
   - Shown values: provider name (or "No provider", or "Provider deleted"), ISIN, and
     params as "key: value" lines. **Edit…** opens the dialog of 5.2.
   - With no providers in the book: "Prices for VWCE can be fetched with a price
     provider." with a link **Add a provider** (to the provider list).
2. **Edit online price** dialog (`KDialog`):
   - **Provider** (`KSelect`): "None" plus every provider by name. "None" is a normal
     choice (DOM-PRICE-PROVIDER 2.3).
   - **ISIN** (`KTextInput`, securities only), optional, validated inline
     (DOM-PRICE-PROVIDER 2.1).
   - **Parameters:** an editable list of key and value rows, with **Add parameter** and
     a remove button per row. Help text: "Values your provider needs, such as a fund
     number. Don't put passwords or keys here: they're kept in the change history."
   - **Save** runs `set_price_lookup`, one history entry, undoable (P5). **Test** runs
     the chosen provider with the values as typed and shows the result as in 3.4, if the
     provider is approved.
3. The palette command `prices.fetch` ("Fetch prices") opens Update prices with today's
   date and starts fetching. `commodity.editOnlinePrice` ("Edit online price…") is
   available on a commodity's price list.

### 6. Guide

1. `docs/price-providers.md` is the source of the guide. It is bundled with the app and
   shown in the app at `/settings/price-providers/guide`, linked from the editor and the
   provider list. It needs no network (UX-PRINCIPLES-AC17). It is written for people who
   aren't programmers. It covers: what a provider is, a first provider step by step,
   the contract (DOM-PRICE-PROVIDER 3), the host API (5), limits (4.3), approval (6),
   where keys go, and worked examples. The examples are a JSON quote API with an ISIN
   lookup, a price in pence converted to pounds, a USD quote paired with a USD→EUR rate
   provider, and catching a failed request with `pcall`.
2. The guide is part of the repository, and its examples are tested (AC14).

### 7. Core and API additions

Each is part of `kuducash-api` and exposed through both transports (ADR 0003). DTOs
are generated (`just gen`). Decimals are strings (ADR 0005).

1. Queries: `list_price_providers` (with use counts and approval status on this
   device), `get_price_provider`.
2. Commands without history (DOM-PRICE-PROVIDER 1.2): `create_price_provider`,
   `update_price_provider`, `delete_price_provider`, `approve_price_provider`.
3. Command with history: `set_price_lookup(commodity_id, provider_id?, isin?, params)`.
4. `fetch_price(commodity_id, currency, date)` and `test_price_provider(source,
allowed_hosts, commodity_id, isin?, params, currency, date)`: run a script and write
   nothing. They return the outcome, and the test also returns its log and request list.
   `test_price_provider` follows the approval rule of 3.4. Both are cancellable: closing
   the request (web) or dropping the call (desktop) aborts the run.
5. `save_fetched_prices(results[])`: one command, one history entry with origin
   `Desktop` or `Web` and summary key `prices.fetched` (count). It validates every
   result again (DOM-PRICE-PROVIDER 3.4) and rejects the whole call if any is invalid.
6. Web mode: `fetch_price` and `test_price_provider` take up to 30 s, within the server's
   request timeout. The rate limiter allows 4 concurrent script runs per session.
   More wait, so a stuck script can't make requests pile up.

### 8. Amendments

Applied with the acceptance of this spec.

1. **FEAT-PRICES:** 3.1 gets the primary action of 4.1, 3.4 gets the Online column of
   4.5, and section 4 gets the Online price section of 5.1. Out of scope drops "Fetching
   prices online". Its summary's "It has no online quotes" is reworded to "Prices are
   typed in by hand or fetched by the user's price providers (FEAT-PRICE-PROVIDERS)."
2. **UX-APP-SHELL 12.1:** Settings sections are Preferences, Book and **Price
   providers**.

## Acceptance criteria

- **FEAT-PRICE-PROVIDERS-AC1**: Given no providers, then the provider list shows the
  empty state with Add provider. When the user adds "My bank" with host
  `api.mybank.example` and the template script, and saves it, then it is listed as
  "Not used" and "Approved on this device".
- **FEAT-PRICE-PROVIDERS-AC2**: Given the editor with unsaved script text and VWCE
  chosen, when Run test is pressed, then the script as typed runs, and the result "1
  VWCE = 98.4120 EUR on 21 Dec 2026", the log and the request list
  ("GET api.mybank.example/funds/12345 → 200") are shown. The saved provider is
  unchanged, and no price or history entry is written.
- **FEAT-PRICE-PROVIDERS-AC3**: Given a script whose line 7 raises "The bank answered
  401", when tested, then "Line 7: The bank answered 401" is shown and line 7 is
  highlighted. Given a syntax error, then Save is refused with the line and message.
- **FEAT-PRICE-PROVIDERS-AC4**: Given a book whose provider was created on another
  device, when its editor opens, then the approval banner is shown and Run test is
  disabled. When Approve is pressed, then the status becomes "Approved on this
  device" and Run test is enabled. Given unsaved edits, then Approve is disabled.
- **FEAT-PRICE-PROVIDERS-AC5**: Given "My bank" used by 3 securities, when Delete… is
  confirmed, then the provider is gone, the 3 price lists show "Provider deleted", and
  no history entry exists for it. Given Cancel, then nothing changes.
- **FEAT-PRICE-PROVIDERS-AC6**: Given VWCE's price list, when Edit… sets provider "My
  bank", ISIN `IE00BK5BQT80` and param `fund_id = 12345`, then the section shows them, one
  history entry is written, and `Mod+Z` restores "No provider". Given ISIN
  `IE00BK5BQT81`, then the inline error of DOM-PRICE-PROVIDER 2.1 is shown and nothing is
  saved.
- **FEAT-PRICE-PROVIDERS-AC7**: Given Update prices on today with VWCE (provider
  returns 98.41 EUR), ARKK (provider raises an error), USD (provider returns 0.92 EUR)
  and a fund without a provider, when Fetch prices is pressed, then VWCE and USD show
  "Fetched", ARKK shows "Couldn't fetch" with the error, and the fund shows nothing. Two
  `Online` prices are saved in one history entry. The toast reads "Fetched 2 prices. 1
  couldn't be fetched.", and Undo removes both prices.
- **FEAT-PRICE-PROVIDERS-AC8**: Given the date bar on 2026-12-01 (today 2026-12-21),
  then Fetch prices is disabled with its explanation.
- **FEAT-PRICE-PROVIDERS-AC9**: Given VWCE with row currency EUR and a provider
  returning 105.20 USD, and no USD price, when fetched, then the row says "Saved as 1
  VWCE = 105.20 USD" and the no-rate hint, and the `Online` price is stored in USD.
- **FEAT-PRICE-PROVIDERS-AC10**: Given 10 rows with providers, then at most 4
  `fetch_price` calls are in flight at once. When Stop is pressed after 5 have finished
  and 4 are running, then no further call starts, and the 9 results are saved in one
  entry. Given leaving the view before saving, then nothing is saved.
- **FEAT-PRICE-PROVIDERS-AC11**: Given a provider needing approval on this device, when
  fetching, then its rows show "Needs your approval" with a link to the editor, and its
  script doesn't run.
- **FEAT-PRICE-PROVIDERS-AC12**: Given a `User` price typed for VWCE today while a fetch
  is running, when the fetch saves 98.41 `Online` for the same day, then both exist and
  Last price shows the `User` price.
- **FEAT-PRICE-PROVIDERS-AC13**: Given web mode, then every operation of section 7 is
  available through `POST /api/v1/<name>` with the same results as on desktop (transport
  parity test).
- **FEAT-PRICE-PROVIDERS-AC14**: Given the guide's examples, then each runs in the test
  suite against a fake network and returns the result the guide states.
- **FEAT-PRICE-PROVIDERS-AC15**: Given the editor, then every action is reachable by
  keyboard, `Tab` inserts spaces in the script, `Escape` then `Tab` moves focus out, and
  axe reports no violations in the provider list, the editor and the Online price
  dialog (component tests).
- **FEAT-PRICE-PROVIDERS-AC16**: Given a fetch with no `Fetched` results, then nothing is
  saved, no history entry is written, and the toast reads "No prices could be fetched."

## UX notes

- **Keyboard:** the provider list follows `KTable`'s keyboard model. In the editor,
  `Mod+Enter` runs the test and `Mod+S` saves. In Update prices, the Online column is
  read-only and isn't in the tab order. Its links are reached through the row's action
  menu ("Open provider", "Edit online price…").
- **Plain language:** no "Luau", "sandbox", "VM" or "namespace" in plain mode, except in
  the guide and the template's comments. Expert mode shows the outcome kind
  (`ScriptError`, …) next to the message.
- **Large data:** a book with 200 rows with providers fetches in batches of 4. The view
  stays responsive, and rows update one by one. The provider list is small (dozens), so
  it isn't paginated.

### Copy (plain mode, English source)

"Price providers", "Add provider", "How to write a provider", "Used by", "Not used",
"{count} securities", "{count} currencies", "Approved on this device", "Needs your
approval", "Approve", "Run test", "Stop", "Shown only here. Not saved.", "Fetch prices",
"Fetching gets today's prices. Set the date to today.", "Online", "Fetched", "Couldn't
fetch", "Saved as 1 {symbol} = {price} {currency}", "There's no {currency} rate to convert
it. Add a provider for {currency} or add a rate.", "This price is from {date}.", "Provider
deleted. Choose another one.", "Open provider", "Fetched {count} prices.", "{count}
couldn't be fetched.", "No prices could be fetched.", "Online price", "No provider",
"Edit online price", "Parameters", "Add parameter", "Delete provider", and the texts of
sections 2–5.

## Out of scope

- Everything DOM-PRICE-PROVIDER leaves out: built-in providers, scheduled fetching,
  backfill, batch requests, a secrets store, private networks.
- Syntax highlighting, autocompletion and a debugger in the editor.
- Importing and exporting providers as files. Copy and paste works. FEAT-EXPORT must
  decide whether a book export includes providers, which contain keys.
- Mapping GnuCash's commodity `xcode` (often an ISIN) to `isin` on import. This is a
  follow-up for FEAT-IMPORT-GNUCASH.
- Fetching from the Overview, the sidebar or reports. Their "Add a price" links lead to
  Update prices, where Fetch prices is.

## Open questions

None.

## Resolved questions

1. **Fetching is always started by the user** (owner). Automatic fetching may follow in
   its own spec.
2. **One undo for a whole fetch** (4.4). Scripts run per row, so that rows update one by
   one and no request stays open for minutes, and the results are saved in one command.
3. **Only today.** Fetching is enabled only when the date bar shows today (4.1). Older
   prices that a provider returns are accepted with a warning (DOM-PRICE-PROVIDER 3.4).
4. **Where the lookup is edited.** On the commodity's price list (5.1), since securities
   have no edit view until FEAT-COMMODITIES. A later FEAT-COMMODITIES may show the same
   section there.
