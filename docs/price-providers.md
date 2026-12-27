# Writing a price provider

KuduCash doesn't come with built-in quote sources. Instead, you write a **price
provider**: a short script that asks a source of your choice for a price. The source can
be your bank, a public quote API or an exchange-rate service. KuduCash runs the script
when you press **Fetch prices** in Prices, and saves what it returns.

Scripts are written in [Luau](https://luau.org), a small, simple language. You don't need
to be a programmer: most providers are 10 to 30 lines. Copy an example below and adjust
it.

## Your first provider

1. Open **Settings → Price providers** and choose **Add provider**.
2. Give it a name, such as "My bank".
3. Under **Allowed hosts**, enter the host name of the API, for example
   `api.mybank.example`. The script can only contact the hosts listed here.
4. Write the script (see below).
5. In **Test run**, pick a fund and choose **Run test**. You see the price that came back,
   anything your script logged, and every request it made. Nothing is saved.
6. When the result looks right, choose **Save**.
7. Open the fund's price list (Prices → the fund), choose **Edit…** under **Online
   price**, and pick the provider. Enter the ISIN or other values your script needs.

From now on, **Fetch prices** in Prices fetches the fund's price. One **Undo** takes back
a whole fetch.

## What a script looks like

Every provider defines one function, `fetch`. KuduCash calls it once for each security or
currency the provider is attached to:

```lua
function fetch(commodity, request)
  -- commodity.symbol  "VWCE"
  -- commodity.name    "Vanguard FTSE All-World"
  -- commodity.isin    "IE00BK5BQT80" (or nil)
  -- commodity.params  { fund_id = "12345" }  -- the parameters you entered
  -- request.currency  "EUR"                  -- the currency KuduCash would like
  -- request.date      "2026-12-21"           -- today
  return { price = decimal("98.41"), currency = "EUR", date = request.date }
end
```

It returns a table with:

- `price`: the price of **one** unit, as a `decimal` (see below) or as text like
  `"98.41"`. It must be greater than zero. A plain Lua number like `98.41` is refused,
  because it could be inexact.
- `currency`: the ISO code of the price's currency (`"EUR"`, `"USD"`). It may differ from
  `request.currency`. See [Prices in another currency](#prices-in-another-currency).
- `date` (optional): the date the price belongs to, such as `"2026-12-19"` for Friday's
  close. It can't be after today. If it's older than your book's stale-price setting
  (by default 7 days for securities and 3 for currencies), KuduCash saves it with a
  warning.

If something goes wrong, call `error("…")` with a message you'll understand later. It is
shown in Prices next to the security.

## What a script can use

| Name                      | What it does                                                                      |
| ------------------------- | --------------------------------------------------------------------------------- |
| `http.get(url, opts)`     | Fetches a URL. `opts` may have `headers` and `query`. Returns `status`, `body`, … |
| `http.post(url, opts)`    | Like `get`, with a `body` (text).                                                 |
| `json.decode(text)`       | Reads JSON. Numbers become exact `decimal` values.                                |
| `json.encode(value)`      | Writes JSON.                                                                      |
| `decimal("1.23")`         | An exact number for prices.                                                       |
| `d:div(x, places)`        | Divides, rounding to `places` decimal places (half to even).                      |
| `d:round(places)`         | Rounds to `places` decimal places (half to even).                                 |
| `log(...)`                | Writes to the test run's log. Shown only there, never saved.                      |
| `string`, `table`, `math` | Luau's standard text, table and math functions.                                   |

Scripts can't read or write files, start programs, or remember anything between runs.

### Exact numbers

Prices must never be rounded by accident, so scripts calculate with `decimal` values:

```lua
local p = decimal("984.12")
local per_share = p:div(10, 4)   -- 98.4120: division always says how many places
local total = per_share * decimal("3")
log(tostring(total))             -- "295.2360"
```

Numbers that come from `json.decode` are already decimals, and they keep their decimal
places (`98.4120` stays `98.4120`). KuduCash drops trailing zeros when it saves the price,
so `98.4120` is saved as `98.412`.

A decimal holds at most 28 digits. If a source sends a number with more, `json.decode`
gives you its text instead, such as `"2.9292474087426768814781433100"`, so a field you
don't need never stops the script.

Mixing a decimal with a plain number (`p * 2`) is an error: write `p * decimal("2")`. To
divide, use `:div` instead of `/`. The divisor may be a whole number (`p:div(100, 4)`).
Comparing a decimal with a plain number with `==` is always false, so compare with
`decimal(…)`: `if p == decimal("0") then …`.

### Limits

Each run may take at most 30 seconds (including waiting for answers), make 10 requests
(redirects count), use 16 MiB of memory, and read 1 MiB per response. A run that hits a
limit ends, even inside `pcall`. A request may also have at most 64 headers, 64 KiB of
headers and 64 KiB of query, and `json.encode` writes at most 1 MiB; going past these
raises an error your script can catch. Requests must use `https`, must go to an allowed
host, and can only reach public internet addresses, never your own network (such as
`192.168.…` or `localhost`). When a request is redirected to another host, your
`Authorization` and other headers aren't sent there.

## Where to put an API key

Write it into the script, for example in a header. Scripts are stored encrypted inside
your book, and changes to them aren't kept in the change history. Don't put keys into a
security's **parameters**: those are kept in the history.

Remember that anyone you give a copy of your book to can read your scripts, keys
included.

## Approving providers

A provider runs only on a device where it was approved. Providers you create are
approved where you created them. If you open a book that someone else wrote, or that was
changed on another computer, KuduCash shows **Needs your approval**. Read the script and
its allowed hosts, then choose **Approve** in the editor.

## Examples

### A JSON quote API, looked up by ISIN

The API answers `{"isin": "IE00BK5BQT80", "last": 98.41, "currency": "EUR",
"date": "2026-12-19"}`.

```lua
function fetch(commodity, request)
  if commodity.isin == nil then
    error("Enter the ISIN of " .. commodity.symbol .. " under Online price.")
  end
  local r = http.get("https://quotes.example.com/v1/quote", {
    query = { isin = commodity.isin, apikey = "YOUR-KEY" },
  })
  if r.status ~= 200 then
    error("The quote service answered " .. r.status)
  end
  local q = json.decode(r.body)
  return { price = q.last, currency = q.currency, date = q.date }
end
```

Allowed hosts: `quotes.example.com`. Result: 1 VWCE = 98.41 EUR on 2026-12-19.

### A price in pence

London prices are often quoted in pence (GBX). The API answers `{"price_gbx": 7412.5}`.

```lua
function fetch(commodity, request)
  local r = http.get("https://lse.example.com/price/" .. commodity.symbol)
  local q = json.decode(r.body)
  return { price = q.price_gbx:div(100, 4), currency = "GBP" }
end
```

Result: 1 VUSA = 74.125 GBP on today's date (the script's `74.1250`, saved without the
trailing zero).

### Prices in another currency

If your source quotes VWCE in USD but your book is in EUR, return the USD price as it is:

```lua
return { price = q.price, currency = "USD" }
```

Then attach a second provider to the **USD** currency that returns the USD→EUR rate.
KuduCash converts through it when it shows your net worth. The API answers
`{"rates": {"EUR": 0.9215}}`:

```lua
function fetch(commodity, request)
  -- attached to USD; request.currency is your book's currency, e.g. "EUR"
  local r = http.get("https://rates.example.com/latest", {
    query = { base = commodity.symbol, symbols = request.currency },
  })
  local q = json.decode(r.body)
  return { price = q.rates[request.currency], currency = request.currency }
end
```

Result: 1 USD = 0.9215 EUR, so a 105.20 USD price is worth 96.94 EUR.

### Handling a failed request

`pcall` catches an error so that the script can try something else:

```lua
function fetch(commodity, request)
  local ok, r = pcall(http.get, "https://primary.example.com/q/" .. commodity.symbol)
  if not ok or r.status ~= 200 then
    log("primary failed, trying backup")
    r = http.get("https://backup.example.com/q/" .. commodity.symbol)
  end
  local q = json.decode(r.body)
  return { price = q.price, currency = q.currency }
end
```

Allowed hosts: `primary.example.com` and `backup.example.com`.
