---
id: DOM-PRICE-PROVIDER
title: Price providers, the script contract, the sandbox and device approval
status: draft
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-PRICE,
    DOM-BOOK,
    DOM-HISTORY,
    DOM-DATA-MODEL,
    NFR-SECURITY,
  ]
---

## Summary

A **price provider** is a small Luau script that the user stores in a book and attaches to
a security or currency. When the user fetches prices, KuduCash runs the script for each
attached commodity, checks the result, and saves it as an `Online` price (DOM-PRICE). This
spec defines the provider, the commodity's price-lookup fields, the script contract, the
host API available to the script, the sandbox and its limits, and the device approval
that keeps scripts from other people's books from running. The engine is decided in ADR
0013 (proposed).

## Context & motivation

GnuCash fetches quotes through Finance::Quote, a Perl library with a fixed set of
sources. Its sources break when sites change, many of them need paid API keys, and adding
a source means patching Perl. KuduCash ships no providers at all. Instead, users write
their own, often in 20–40 lines:

- A user whose bank has an unofficial JSON API can use it, without KuduCash shipping an
  integration it can't test or support.
- A source that quotes in USD can be paired with a second provider for the USD→EUR rate.
  Valuation already goes through one intermediate currency (DOM-PRICE rule 10).

Built-in providers may be added later. They would use the same contract.

## User stories

- As an investor, I want to write a short script that asks my bank's API for my funds'
  prices, so that I don't have to type them in every month.
- As a user whose quote source answers in USD, I want a second script for the USD→EUR
  rate, so that my EUR net worth is right.
- As a user who received a book from someone else, I want none of its scripts to run
  until I've looked at them, so that a book can't make my machine contact the network
  behind my back.
- As a self-hoster, I want scripts unable to reach my home network, so that a script
  can't probe my router or NAS.

## Behaviour

### 1. Price provider

1. A **price provider** has:
   - `id` (UUIDv7)
   - `name`: 1–64 characters, unique within the book (case-insensitive, normalised as
     DOM-DATA-MODEL 1.7)
   - `source`: the Luau source text, 1 byte to 64 KiB of UTF-8
   - `allowed_hosts`: 1–10 host names, each a lowercase DNS name (IDNA-normalised), with
     no scheme, port, path or wildcard. IP literals and `localhost` are rejected:
     "Enter a host name such as api.example.com."
   - `created_at`, `updated_at`: UTC timestamps (from the injected clock)
2. **Not history-recorded.** Providers are configuration, not accounting data. Creating,
   changing and deleting a provider writes **no history entry** and can't be undone
   (amendment 4 to DOM-HISTORY rule 1). This is a deliberate exception to AGENTS.md §5.1
   "edits and deletions are recorded": a provider has no effect on balances, and
   keeping it out of history means an API key written into a script never ends up in
   history states, undo or the audit trail.
3. **API keys belong in the source.** KuduCash has no separate secrets store for
   providers. A key written into the source is encrypted with the book (ADR 0010). Like the
   rest of the source, it shows in the editor and travels with every copy of the book.
4. **Deleting** a provider doesn't touch the commodities that refer to it (2.3).

### 2. Price lookup on a commodity

1. A commodity gains (amendment 1 to DOM-MONEY rule 1):
   - `isin`: optional. 12 characters (two letters, nine letters or digits, one check
     digit), validated with the ISIN check digit, and stored in uppercase. "This isn't a
     valid ISIN. Check it against your statement." Currencies have no ISIN.
   - `price_provider`: optional, the id of a price provider in this book.
   - `provider_params`: an ordered map of up to 20 entries. Keys are 1–32 characters of
     `[a-z0-9_]`, unique. Values are 1–256 characters with no control characters. For
     example `wkn = A1JX52`, `fund_id = 12345`.
2. These fields are part of the commodity, so changing them is a command with a history
   entry, like any commodity edit (DOM-HISTORY). The guide (FEAT-PRICE-PROVIDERS 6) says
   that keys don't belong in params: params are history-recorded, sources aren't.
3. `price_provider` is a **soft reference**: it is not a foreign key, and deleting the
   provider leaves it in place. If it names a provider that doesn't exist, the commodity
   counts as having **no provider**, and its lookup is shown as "Provider deleted"
   (FEAT-PRICE-PROVIDERS). This keeps undo and history restores of commodity edits
   independent of providers. Having no provider is a normal state: some commodities are
   deliberately priced by hand.
4. Currencies may have a provider and params too. That is how exchange rates are
   fetched.

### 3. Script contract

1. A provider script defines a global function `fetch(commodity, request)`. Loading a
   script without one fails with "This script has no fetch function."
2. **`commodity`** is a read-only table:
   `{ namespace, symbol, name, isin, params }`. `isin` is `nil` when unset, and `params`
   is a table of strings (empty when unset).
3. **`request`** is a read-only table `{ currency, date }`:
   - `currency`: the ISO code of the currency the caller wants the price in.
   - `date`: the date being fetched for, as `"YYYY-MM-DD"`. The caller supplies it
     (FEAT-PRICE-PROVIDERS: the UI's today). The core rejects a request date later than
     the caller's today by DOM-PRICE's rule against future prices.
4. **Result:** `fetch` returns a table `{ price, currency, date }`:
   - `price`: a `decimal` (section 5) or a string in canonical decimal form (DOM-MONEY
     rule 11, `.` as the separator, no grouping). It must be greater than zero with at
     most 28 significant digits (DOM-PRICE rule 1). It is stored exactly as returned,
     without rounding. A Luau number is rejected: "Return the price as a decimal, not a
     number."
   - `currency`: an ISO 4217 code from the built-in table (DOM-MONEY rule 2), different
     from the commodity itself. It may differ from `request.currency`.
   - `date`: optional `"YYYY-MM-DD"`, defaulting to `request.date`. It must not be later
     than `request.date`. An earlier date is accepted (weekends, holidays, illiquid
     funds). A date more than 7 days before `request.date` is accepted with the warning
     `PriceIsOld { date }`.
5. **Errors:** a script that calls `error("message")` or raises any other Luau error
   fails with `ScriptError { message, line }`. The message is the script's own text,
   truncated to 500 characters. A result that breaks 3.4 fails with `InvalidResult {
reason }`, naming the field.
6. **Outcome.** Running a provider for one commodity yields exactly one of:
   `Fetched { price, currency, date, warnings }`, `NoProvider`, `NeedsApproval`,
   `ScriptError`, `InvalidResult`, `NetworkError { host, reason }`, `TimedOut` or
   `LimitExceeded { limit }`. Running a provider never writes to the book. Saving is a
   separate command (FEAT-PRICE-PROVIDERS 4).
7. **Example**, with real numbers. A fund at the user's bank quoted per 10 shares, in
   cents:

   ```lua
   function fetch(commodity, request)
     local r = http.get("https://api.mybank.example/funds/" .. commodity.params.fund_id,
       { headers = { Authorization = "Bearer sk-live-123" } })
     if r.status ~= 200 then error("The bank answered " .. r.status) end
     local q = json.decode(r.body)      -- {"cents_per_10": 98412, "ccy": "EUR"}
     local price = q.cents_per_10:div(1000, 4)  -- 984.12 EUR per 10 → 98.4120 per share
     return { price = price, currency = q.ccy, date = request.date }
   end
   ```

   For VWCE with `fund_id = 12345` on 2026-12-21, the outcome is `Fetched { price =
98.4120, currency = EUR, date = 2026-12-21 }`.

### 4. Execution and limits

1. Every call of `fetch` runs in a **fresh Luau VM** with Luau's sandbox mode on. No state
   survives between commodities or between fetches.
2. **Available:** the Luau `string`, `table` and `math` libraries, the basic functions
   (`pairs`, `ipairs`, `select`, `type`, `tostring`, `tonumber`, `pcall`, `error`,
   `assert`, `setmetatable`, `getmetatable`, `rawget`, `rawset`, `rawequal`, `next`,
   `unpack`), and the host API of section 5. Nothing else. Not available: `require`,
   `io`, `os`, `debug`, `loadstring`, `load`, `dofile`, `getfenv`, `setfenv`,
   `collectgarbage` (beyond `"count"`), `newproxy`, coroutines that outlive the call.
3. **Limits** per `fetch` call. Each one, when exceeded, ends the call with
   `LimitExceeded { limit }` or `TimedOut`:

   | Limit                 | Value                            |
   | --------------------- | -------------------------------- |
   | Wall time             | 30 s (`TimedOut`)                |
   | Memory                | 16 MiB                           |
   | HTTP requests         | 10                               |
   | Response body         | 1 MiB per response               |
   | Time per HTTP request | 10 s, connect and read together  |
   | `log` output          | 64 KiB (more is cut, not failed) |

4. Running a provider requires the book to be open (and unlocked, if encrypted). In web
   mode, locking the book, the session ending or the server shutting down aborts running
   calls with no result.
5. Script runs never happen inside the book's single writer, and they never hold it. Other
   commands go on while providers run.

### 5. Host API

1. **`http.get(url, opts?)`** and **`http.post(url, opts?)`**. `opts` may hold `headers`
   (a table of strings), `query` (a table of strings, URL-encoded and appended) and, for
   `post`, `body` (a string). They return `{ status, headers, body }`, with `status` a
   Luau number, `headers` a table with lowercase names, and `body` a string. An HTTP error
   status is a normal response, not an error.
   - The URL's scheme must be `https`. Otherwise: "Providers can only use https."
   - The URL's host must be one of `allowed_hosts`, compared after IDNA normalisation and
     without a trailing dot. Otherwise: "{host} is not in this provider's allowed
     hosts."
   - **Private networks are blocked.** The host name is resolved, and connecting to a
     loopback, private (RFC 1918, RFC 4193), link-local, CGNAT (100.64.0.0/10),
     multicast, broadcast or unspecified address, or an IPv4-mapped form of one, fails
     with "{host} is on a private network, which providers can't reach." The address
     checked is the address connected to, so a name that resolves differently on a
     second lookup can't get past the check.
   - **Redirects** (301, 302, 303, 307, 308) are followed up to 5 times. Each target
     must pass the same three checks.
   - No cookies are kept, and no proxy settings or credentials from the environment are
     used. The `User-Agent` is `KuduCash/<version>`, unless the script sets its own.
   - Connection failures, TLS failures and timeouts fail the call with `NetworkError {
host, reason }`. Scripts can catch them with `pcall`.
2. **`decimal`**: an exact decimal type backed by `rust_decimal` (ADR 0005, ADR 0013).
   - `decimal("98.41")` makes one from canonical text (DOM-MONEY rule 11). Any other text
     raises "'{text}' is not a decimal." `decimal(d)` returns `d`.
   - `+`, `-`, `*`, unary `-`, `==`, `<`, `<=` are exact between two decimals. A result
     beyond 28 significant digits raises an error, never rounds.
   - Division only through **`d:div(divisor, places)`**: `divisor` is a decimal or
     canonical text, and `places` is 0–28. The result is rounded **half to even** to
     `places` decimal places (DOM-MONEY's rounding vocabulary). Division by zero raises
     an error. The `/`, `//`, `%` and `^` operators raise "Use d:div(x, places) to
     divide."
   - `d:round(places)` rounds half to even. `tostring(d)` gives the canonical text form.
   - **No silent conversion.** Mixing a decimal with a Luau number in arithmetic or
     comparison raises "Use decimal(...) instead of a number." Decimals can't be passed
     to `math` functions.
   - Example: `decimal("984.12"):div(10, 4)` → `98.4120`;
     `decimal("0.125"):round(2)` → `0.12`; `decimal("0.135"):round(2)` → `0.14`.
3. **`json.decode(text)`** returns Luau values: objects as tables, arrays as tables with
   indexes from 1, strings as strings, `true` and `false` as booleans, `null` as the
   sentinel `json.null`, and **numbers as `decimal`** (`123.4500` keeps its text
   exactly). A number with an exponent (`1.5e3`) is converted exactly (`1500`). One
   beyond 28 significant digits fails with "This JSON number has too many digits."
   Invalid JSON raises an error with its position.
4. **`json.encode(value)`** writes tables, strings, booleans, `json.null` and decimals
   (in canonical text form, as JSON numbers). Luau numbers that are integers within
   ±2⁵³ are written as integers. Other Luau numbers raise "Use decimal(...) for
   fractional numbers."
5. **`log(...)`** appends its arguments, joined by tabs, to the run's log, which only the
   test run shows (FEAT-PRICE-PROVIDERS 3.4). Log output is never written to app or
   server logs (amendment 5).

### 6. Device approval

1. A provider runs on a device only if it is **approved** there. This applies to fetching
   and to test runs. Otherwise its outcome is `NeedsApproval`.
2. An **approval** is stored on the device, outside the book: in the app data folder on
   desktop, and in the server's data folder in web mode (which counts as one device).
   It is keyed by book id + provider id + the SHA-256 hash of the provider's `source`
   and its sorted `allowed_hosts`.
3. **Creating** a provider on a device approves it there. **Approving** is an explicit
   command, which the UI offers after showing the source and allowed hosts
   (FEAT-PRICE-PROVIDERS 3.5).
4. **Changing** the source or allowed hosts changes the hash. On the device where the
   change is saved, the new version is approved if the version before it was approved
   there. Otherwise it stays unapproved. Saving never approves code that the device
   hadn't approved before. Renaming doesn't change the hash.
5. A change made on another device, in another copy of the book, or by an import, leaves
   the provider unapproved on every device that hasn't approved this exact version.
6. Approvals of deleted providers or forgotten books may stay on the device. They carry
   no secrets (ids and hashes only).

### 7. Amendments

Applied with the acceptance of this spec, by the change that implements it.

1. **DOM-MONEY rule 1:** a commodity also has `isin`, `price_provider` and
   `provider_params` (section 2).
2. **DOM-DATA-MODEL:**
   - 2.3 `commodity` gains `isin` (TEXT, nullable), `price_provider_id` (TEXT, nullable,
     **no** FK, 2.3 above) and `provider_params` (TEXT, a JSON array of `[key, value]`
     pairs in order, nullable).
   - A new table `price_provider`: `id` (TEXT, PK), `name`, `name_key` (unique,
     normalised as 1.7), `source` (TEXT), `allowed_hosts` (TEXT, a JSON array),
     `created_at`, `updated_at`.
   - Section 4: a commodity's serialised history state includes the three new fields.
   - Section 5: format version 2 and _Vmax_ = 2. The migration v1 → v2 adds the columns
     and the table. It transforms stored commodity states by adding the three fields as
     absent. A new fixture `tests/fixtures/books/v2.kuducash` holds providers,
     commodities with each lookup field, a dangling `price_provider_id` and `Online`
     prices.
3. **DOM-PRICE, Out of scope:** "Fetching online quotes" is removed. The `Online` source
   is written by fetching (FEAT-PRICE-PROVIDERS). Rules 2 and 3 apply to it unchanged.
4. **DOM-HISTORY rule 1:** "…that changes book data…" becomes "…that changes book data,
   except price providers (DOM-PRICE-PROVIDER 1.2),…".
5. **NFR-SECURITY:**
   - 9.1 adds to "never logged": provider sources, `log` output, the URLs, headers and
     bodies of provider requests, and fetched prices. 9.2 adds provider ids, outcome
     kinds (without messages) and request counts.
   - 11.2's "Builds never fetch code at runtime" stays true: provider scripts are user
     data in the book, not code that KuduCash loads.
   - A new section 12, **Price provider scripts**: sections 4, 5.1 and 6 of this spec
     are security requirements, and their tests (AC5–AC13) are part of the security
     test suite.
6. **Glossary**, Money section: _Price provider_: a user's script that fetches the
   price of a commodity (`PriceProvider`, UI: "Price provider"). _Price lookup_: a
   commodity's ISIN, provider and parameters (`PriceLookup`, UI: "Online price").

## Acceptance criteria

- **DOM-PRICE-PROVIDER-AC1**: Given a provider named "My bank", when a second provider
  "my BANK" is created, then it is rejected as a duplicate name. Given an allowed host
  `https://api.example.com`, `192.168.1.10`, `*.example.com` or `localhost`, then it is
  rejected. Given `API.Example.com`, then it is stored as `api.example.com`.
- **DOM-PRICE-PROVIDER-AC2**: Given a commodity, when its ISIN is set to `ie00bk5bqt80`,
  then it is stored as `IE00BK5BQT80`. Given `IE00BK5BQT81` (wrong check digit), then it
  is rejected. Given a currency, then setting an ISIN is rejected.
- **DOM-PRICE-PROVIDER-AC3**: Given a commodity using provider P, when P is deleted, then
  the commodity keeps `price_provider = P` and its lookup reports `NoProvider`. No
  history entry is written for the deletion. Given an earlier commodity edit that set
  P, when it is undone and redone after P's deletion, then both succeed.
- **DOM-PRICE-PROVIDER-AC4**: Given creating, renaming, changing and deleting a provider,
  then no history entry is written. Given setting a commodity's ISIN, provider or
  params, then one history entry with the commodity's before and after state is
  written, and undo restores the previous lookup.
- **DOM-PRICE-PROVIDER-AC5**: Given the example script of 3.7 and a fake network
  answering `{"cents_per_10": 98412, "ccy": "EUR"}`, when it runs for VWCE (`fund_id =
12345`) with request (EUR, 2026-12-21), then the outcome is `Fetched { 98.4120, EUR,
2026-12-21 }` and the request went to `https://api.mybank.example/funds/12345` with
  the `Authorization` header.
- **DOM-PRICE-PROVIDER-AC6**: Given scripts returning `price = 98.41` (a Luau number),
  `price = "0"`, `price = "-1"`, `price = "1,5"`, `currency = "XYZ"`, the commodity's own
  currency, or `date = "2026-12-22"` for request date 2026-12-21, then each outcome is
  `InvalidResult` naming the field. Given `date = "2026-12-10"`, then the outcome is
  `Fetched` with the warning `PriceIsOld`. Given no `date`, then the request date is
  used.
- **DOM-PRICE-PROVIDER-AC7**: Given scripts calling `require`, `io.open`,
  `os.execute`, `loadstring`, `debug.getinfo`, `getfenv` or `setfenv`, then each
  outcome is `ScriptError` and nothing outside the VM is affected. Given a global set
  in one call, then it is absent in the next call.
- **DOM-PRICE-PROVIDER-AC8**: Given a script with an endless loop, then the outcome is
  `TimedOut` after 30 s (measured with an injected clock in the test). Given a script
  that allocates 32 MiB, then the outcome is `LimitExceeded(memory)`. Given 11 HTTP
  requests in one call, then the 11th fails with `LimitExceeded(requests)`. Given a
  2 MiB response, then `LimitExceeded(response_size)`.
- **DOM-PRICE-PROVIDER-AC9**: Given `allowed_hosts = [api.example.com]`, when the script
  requests `http://api.example.com/`, `https://other.example.com/`, or
  `https://api.example.com/` redirecting to `https://other.example.com/`, then each
  fails with the matching message of 5.1, and no connection to the refused host is
  made.
- **DOM-PRICE-PROVIDER-AC10**: Given `api.example.com` resolving to `127.0.0.1`,
  `10.0.0.5`, `192.168.1.10`, `169.254.169.254`, `100.64.0.1`, `::1`, `fd00::1`,
  `::ffff:192.168.1.10` or `0.0.0.0`, then the request fails with the private-network
  message and no connection is made. Given a resolver that answers a public address on
  the first lookup and `127.0.0.1` on the second, then no connection to `127.0.0.1` is
  made.
- **DOM-PRICE-PROVIDER-AC11**: Given `json.decode('{"p": 123.4500, "q": 1.5e3}')`, then
  `tostring(p)` is `"123.4500"` and `tostring(q)` is `"1500"`. Given `decimal("984.12"):div(10, 4)`,
  then `98.4120`. Given `decimal("0.125"):round(2)` and `decimal("0.135"):round(2)`, then
  `0.12` and `0.14`. Given `decimal("1") / 3`, `decimal("1") + 1` or
  `decimal("1") < 2`, then each raises the error named in 5.2.
- **DOM-PRICE-PROVIDER-AC12**: Given a provider created on device A, then it runs on
  A. Given the same book opened on device B, then it reports `NeedsApproval` on B until
  it is approved on B, and test runs are refused there too. Given a rename on B, then it
  is still unapproved on B. Given an approved provider whose source is changed and saved
  on A, then it stays approved on A and becomes unapproved on B, which had approved the
  previous version.
- **DOM-PRICE-PROVIDER-AC13**: Given a run whose script logs `"secret"`, requests a URL
  containing `token=abc` and returns 98.41, then neither the app log nor the server log
  contains the source, `secret`, `token=abc` or `98.41`.
- **DOM-PRICE-PROVIDER-AC14**: Given the v1 fixture, when it is migrated, then
  `user_version` is 2, every commodity has no ISIN, provider or params, the table
  `price_provider` exists and is empty, and undo of a commodity edit recorded under v1
  still succeeds. Given the v2 fixture, then it opens without migration.
- **DOM-PRICE-PROVIDER-AC15** (property): Given any sequence of provider operations and
  fetch outcomes that aren't saved, then the book's balances, transactions, prices and
  history are unchanged.

## UX notes

n/a. The UI is in FEAT-PRICE-PROVIDERS. Messages quoted here are the plain-language
texts that it shows. They are localisable, and the core returns codes with parameters,
not English text, except for the script's own error messages.

## Out of scope

- Built-in providers (they would use this contract).
- Scheduled or automatic fetching. Fetching is always started by the user.
- Fetching prices for past dates (backfill): `request.date` is always today
  (FEAT-PRICE-PROVIDERS 4.1).
- One script run for several commodities (batch requests).
- A secrets store for API keys (decided: keys go in the source, 1.3).
- Reaching private networks, and any opt-in for it.
- Host API beyond section 5 (crypto, time, storage between runs, HTML parsing).
- Sharing providers between books, other than copy and paste.

## Open questions

None.

## Resolved questions

1. **Scripting language.** Luau, for its sandbox, small size and simple syntax. See ADR
   0013 for the alternatives.
2. **Secrets.** Keys are written into the source. Providers are not history-recorded, so
   keys never reach history (1.2, 1.3). The owner accepted that a key shows in the
   editor and travels with copies of the book.
3. **Untrusted books.** Device approval (section 6) and declared hosts (5.1).
4. **Arithmetic without floats.** An exact `decimal` type. JSON numbers decode to it, and
   division names its places and rounding. Scripts may convert units as a person with a
   calculator would (5.2).
5. **Private networks.** Blocked, with no opt-in (5.1).
6. **Deleting a provider.** Commodities keep their (now dangling) reference and read as
   having no provider. No history entry is written (1.4, 2.3).
