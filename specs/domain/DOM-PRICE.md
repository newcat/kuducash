---
id: DOM-PRICE
title: Price database and valuation
status: implemented
depends_on: [DOM-GLOSSARY, DOM-MONEY, DOM-TRANSACTION, DOM-BOOK]
---

## Summary

Defines the book's price database (the history of what one unit of a commodity is worth
in a currency) and **valuation**: converting amounts into a single currency for
balances and reports. Missing or stale prices are always visible. They are never
silently treated as zero.

## Context & motivation

GnuCash keeps a price database fed by manual entry, by transactions and by online
quotes (Finance::Quote). Reports pick a price by a configurable rule. Its main UX
problem: when a price is missing, values can silently come out as zero, and users
can't tell why their net worth looks wrong. KuduCash keeps the model, records prices from
transactions automatically, and makes every conversion traceable (which price, from
when) and every gap explicit.

## User stories

- As a user with a USD account, I want my net worth in EUR, using the exchange rate of
  the report date.
- As an investor, I want my share holdings valued at the latest known price, and I want
  to see how old that price is.
- As a user, I want to enter or correct a price by hand.
- As a user, I want to see clearly when a value can't be computed because a price is
  missing, and what to do about it.

## Behaviour

### Prices

1. A **price** has:
   - `id` (UUIDv7)
   - `commodity`: the commodity being priced (any commodity)
   - `currency`: a commodity in the `CURRENCY` namespace, different from `commodity`
   - `date`: a calendar date (same range as a post date, DOM-TRANSACTION rule 1)
   - `value`: a decimal greater than zero, meaning 1 unit of `commodity` = `value`
     units of `currency`. Canonical text form without a fixed scale, at most 28
     significant digits (DOM-MONEY rule 11).
   - `source`: `User | Transaction | Import | Online`
   - `transaction`: the originating transaction (present exactly when the source is
     `Transaction`)
   - `entered_at`: UTC timestamp, set by the system
2. **Uniqueness:** for the sources `User`, `Import` and `Online` there is at most one
   price per (`commodity`, `currency`, `date`, `source`). Adding another one replaces
   the existing price, and the replacement is recorded in the change history. Prices
   from different sources coexist.
3. Prices with source `User` can be created, edited and deleted by the user. `Import`
   and `Online` prices can be deleted and overwritten, but not edited by hand (editing
   one turns it into a `User` price).

### Prices recorded from transactions

4. When a transaction is saved, then for every commodity _K_ ≠ transaction currency
   _C_ that has at least one split with non-zero `value` **and** non-zero `amount`,
   one price is recorded:
   - `commodity = K`, `currency = C`, `date = post_date`, `source = Transaction`
   - `value = |Σ value| / |Σ amount|` over those splits, rounded `HalfEven` to 16
     significant digits, with trailing zeros removed.
5. Transaction prices are **derived data**. They are updated when the transaction is
   edited, removed when it is deleted or voided, and restored when it is unvoided or the
   deletion is undone. Users can't edit them directly (they edit the transaction).

### Looking up a price

6. `price_at(commodity, currency, date, policy)` returns a price **result** (rate, the
   prices used, their dates) or **missing**. Policies:
   - `NearestInTime` (default): the price whose date is closest to `date`, before or
     after.
   - `LatestOnOrBefore`: the most recent price on or before `date`, never a later one.
7. **Identity:** if `commodity = currency`, the rate is exactly 1.
8. **Candidates:** direct prices (`commodity → currency`) and inverse prices
   (`currency → commodity`, rate `1 / value` rounded `HalfEven` to 16 significant
   digits).
9. **Choosing among candidates** (applied in order until one remains):
   1. smallest distance in days to `date` (within the policy's allowed range);
   2. on a distance tie, the earlier date;
   3. on the same date, direct before inverse;
   4. then source precedence `User > Transaction > Import > Online`;
   5. then the latest `entered_at`; for several `Transaction` prices on the same date,
      the one from the transaction latest in canonical order.
10. **One intermediate currency:** if there is no direct or inverse candidate, the
    lookup may go through exactly one intermediate currency _M_. It takes
    `price_at(commodity, M)` and `price_at(M, currency)`, both with the same date and
    policy, and multiplies them (16 significant digits, `HalfEven`). _M_ is chosen as
    follows: the currency of the commodity's best price by rule 9 among all currencies;
    if several remain, the book's default currency (DOM-BOOK); then alphabetical ISO
    code. Longer chains are not used.
11. A result is **stale** if any price used lies more than the book's _stale-price
    threshold_ away from `date` (a book setting, default 7 days for securities and 3
    days for currencies; DOM-BOOK). A stale result is still used, but flagged.

### Valuation

12. `value_of(money, target_currency, date, policy)` returns a **valuation**:
    - `status`: `Exact` (same commodity, no conversion), `Converted`, `Stale` or
      `Missing`
    - `amount`: `money.amount × rate`, rounded `HalfEven` to the target currency's
      scale; **absent** when the status is `Missing`
    - `prices_used`: ids and dates of every price involved (empty for `Exact`)
13. **Aggregates** (e.g. a total over several accounts) group amounts **by commodity
    first**, convert each group once, then add. An aggregate's status is the worst of
    its parts (`Missing > Stale > Converted > Exact`). When something is missing, the
    aggregate reports the sum of the convertible parts **plus** the list of commodities
    and amounts that couldn't be converted, and is marked **incomplete**. A missing
    part is never counted as zero. A commodity whose grouped amount is exactly zero
    counts as zero with status `Exact`: it needs no price and doesn't affect the
    aggregate's status (zero is zero at any rate).

## Acceptance criteria

- **DOM-PRICE-AC1**: Given the currency-transfer transaction of DOM-TRANSACTION (920.00
  EUR ↔ 1000.00 USD on 2026-03-01), then a `Transaction` price USD→EUR of `0.92` dated
  2026-03-01 exists and is linked to the transaction. When the transaction is deleted,
  the price is removed. When the deletion is undone, the price is back.
- **DOM-PRICE-AC2**: Given a transaction buying 3.0000 ACME for 100.00 EUR, then the
  recorded price is `33.33333333333333` (16 significant digits).
- **DOM-PRICE-AC3**: Given a stock-split transaction (ACME amount +5.0000, value 0.00),
  then no price is recorded.
- **DOM-PRICE-AC4**: Given a `User` price ACME→EUR on 2026-03-01, when another `User`
  price for the same pair and date is added, then it replaces the first, and the
  replacement can be undone.
- **DOM-PRICE-AC5**: Given ACME→EUR prices on 2026-03-01 (100) and 2026-03-10 (110),
  when looked up with `NearestInTime` for 2026-03-04, then the result is 100. For
  2026-03-08 it is 110. With `LatestOnOrBefore` for 2026-03-08 it is 100.
- **DOM-PRICE-AC6**: Given prices on 2026-03-01 and 2026-03-07 and a lookup for
  2026-03-04 (a tie at 3 days), then the 2026-03-01 price is used.
- **DOM-PRICE-AC7**: Given only an EUR→USD price of 1.25 on a date, when USD→EUR is
  looked up, then the rate is 0.8.
- **DOM-PRICE-AC8**: Given a `User` and a `Transaction` price for the same pair and date,
  then the lookup uses the `User` price.
- **DOM-PRICE-AC9**: Given ACME→USD = 50 and USD→EUR = 0.92 on 2026-03-01, and no
  ACME↔EUR price, when 10.0000 ACME is valued in EUR on 2026-03-01, then the valuation
  is `Converted`, the amount is 460.00 EUR, and both prices are listed in
  `prices_used`.
- **DOM-PRICE-AC10**: Given no prices for ACME at all, when 10.0000 ACME is valued in
  EUR, then the status is `Missing` and no amount is returned.
- **DOM-PRICE-AC11**: Given the default threshold for securities (7 days) and only an
  ACME→EUR price dated 30 days before the valuation date, then the valuation is `Stale`,
  with the amount computed and the price's date reported.
- **DOM-PRICE-AC12**: Given accounts holding 100.00 EUR, 50.00 USD (USD→EUR = 0.9) and
  10.0000 XYZ (no price), when their total is valued in EUR, then the aggregate is
  incomplete, its known sum is 145.00 EUR, and it lists 10.0000 XYZ as unconverted.
- **DOM-PRICE-AC13**: Given two accounts holding 0.005 BHD each (BHD has scale 3) and a
  BHD→EUR price of 1, when their total is valued in EUR, then the result is 0.01 EUR
  (0.010 converted once), not 0.00 EUR (0.005 → 0.00 twice, `HalfEven`). This fixes
  the order "group, then convert, then round".
- **DOM-PRICE-AC14**: Given a price with `value` 0 or negative, or with
  `commodity = currency`, or with a non-currency `currency`, when saved, then it is
  rejected.
- **DOM-PRICE-AC15**: Given a voided transaction, then its price is absent. After
  unvoiding, the price is present again with the same value.
- **DOM-PRICE-AC16**: Given 5000.00 EUR and 0.0000 ACME (all shares sold), when the total
  is valued in EUR with no ACME price available (or only a price older than the stale
  threshold), then the aggregate is 5000.00 EUR, `Exact` and complete, and lists nothing
  as unconverted.

## UX notes

n/a (domain spec). Features that display converted values must show `Stale`,
`Missing` and incomplete states visibly (e.g. a marker with the price date, or "can't
convert 10 XYZ: add a price"), with a direct way to add the missing price. A
`FEAT-PRICES` spec will define the price editor.

## Out of scope

The `Online` source is written by fetching (FEAT-PRICE-PROVIDERS). Rules 2 and 3 apply to it
unchanged.

- Cost basis, lots and average-cost valuation (future investment spec).
- Trading accounts and currency-gain accounting.
- Chains with more than one intermediate currency.

## Open questions

None.

## Resolved questions

- AC13 shows that tiny balances can round differently depending on grouping. Is
  "group by commodity, convert once, then round" the right rule for every report?
  (Proposal: yes, as the default everywhere; individual reports may _also_ show
  per-account converted values, which can then differ from the total by rounding, and
  are labelled as such.)
  _Proposal accepted_
- Default stale-price thresholds: 7 days for securities and 3 days for currencies.
  (Proposal: accept; both editable per book.)
  _Proposal accepted_
- Should prices with source `Import` (e.g. from a GnuCash book) outrank `Transaction`
  prices? (Proposal: no; keep `User > Transaction > Import > Online`, because
  transaction prices reflect what the user actually paid.)
  _Proposal accepted_
- Should `NearestInTime` look into the future at all for dates in the past, e.g. value
  a 2020 balance with a 2024 price if that's the only one? (Proposal: yes, but the
  result is `Stale` and shows the price date, which makes the gap obvious.)
  _Proposal accepted_
- **Zero holdings without a price.** Rule 13 says a missing part is never counted as
  zero. Should a commodity whose grouped amount is exactly zero (e.g. all ACME shares
  sold) still make an aggregate incomplete when it has no price? The amount is zero
  whatever the rate. (Proposal: no. A zero group is converted to zero with status
  `Exact` and doesn't need a price.)
  _Proposal accepted_
