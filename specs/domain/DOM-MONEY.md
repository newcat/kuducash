---
id: DOM-MONEY
title: Commodities, currencies, amounts, precision and rounding
status: implemented
depends_on: [DOM-GLOSSARY]
---

## Summary

Defines how KuduCash represents money exactly: commodities (currencies and securities),
their precision, the `Money` value type, arithmetic, rounding and the canonical text
form used in storage and the API. Every other money-related spec builds on this one.

## Context & motivation

GnuCash uses rational numbers (`gnc_numeric`) and per-commodity "fractions". That is
exact, but complex. KuduCash uses exact decimals (ADR 0005) with a per-commodity scale. It
keeps the exactness and is simpler to reason about, display and store.

## User stories

- As a user, I want amounts to always add up exactly, so that I can trust every balance.
- As a user with foreign accounts or investments, I want each currency and security to
  have the right precision (JPY without decimals, BTC with 8), so that I can enter real
  values.
- As a user, I want to add my own securities (a fund, a stock, a crypto token), so that I
  can track investments.

## Behaviour

### Commodities

1. A **commodity** has: `id` (UUIDv7), `namespace`, `symbol`, `name`, `scale`. It also
   has `isin`, `price_provider` and `provider_params` (DOM-PRICE-PROVIDER 2).
   - `namespace` is `CURRENCY` or a user-defined namespace (e.g. `NASDAQ`, `FUND`,
     `CRYPTO`): 1–32 characters, uppercase letters, digits and `_`.
   - `symbol`: 1–32 characters, no whitespace or control characters. Unique within
     its namespace (case-insensitive).
   - `name`: 1–200 characters.
   - `scale`: integer 0–18, the number of decimal places of its smallest unit.
2. **Currencies** come from a built-in ISO 4217 table. `symbol` is the ISO code, and
   `scale` is the ISO minor unit (EUR 2, JPY 0, BHD 3). Users cannot create currencies
   outside the table. A currency appears in a book's commodity list when it is first
   used.
3. **Securities** are created by the user (or by import), with a scale of their choice
   (default 4).
4. **Changing scale:** a commodity's scale may be _increased_ at any time. It may be
   _decreased_ only if every stored amount and value in that commodity is exactly
   representable at the new scale. Otherwise the change is rejected with a list of the
   offending transactions. "Every stored amount and value" includes the last and pending
   statement balances of accounts in the commodity. Currency scales follow ISO and cannot
   be changed.
5. A commodity referenced by any account or transaction can't be deleted. A currency
   referenced by a price can't be deleted either. Deleting a security deletes its prices in
   the same command (FEAT-COMMODITIES 4.4).
   _(Rules 4 and 5 were amended with the acceptance of FEAT-COMMODITIES.)_

### Money

6. `Money` is an exact decimal `amount` plus a `commodity`. Amounts use
   `rust_decimal::Decimal`. Binary floating point is never used.
7. **Valid amount:** a `Money` value stored in an account or transaction must have no
   more decimal places than its commodity's scale, and at most 28 significant digits.
   Anything else is a validation error. It is never silently rounded.
8. **Arithmetic:**
   - Addition, subtraction, negation and comparison are defined only between `Money`
     values of the **same commodity**. Mixing commodities is an error.
   - Multiplying by a decimal factor (a price or rate) produces an unrounded
     intermediate. Turning it back into a storable `Money` value requires an explicit
     rounding step (rule 10).
   - Sums of any number of valid amounts are exact (no rounding).
   - Overflow beyond 28 significant digits is an error, never a wrap or a saturation.
9. **Zero** has no sign: `-0.00` is normalised to `0.00`.

### Rounding

10. Rounding always names a **rule** and a **scale**. Supported rules: `HalfEven`
    (default), `HalfUp` (away from zero on .5), `Down` (towards zero), `Up` (away from
    zero). A spec that needs rounding must say which rule and scale it uses. If it says
    nothing, the rule is `HalfEven` at the scale of the target commodity.

### Canonical text form

11. In storage and in the API, an amount is a string matching
    `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`:
    - written with exactly the commodity's scale (EUR `"12.50"`, JPY `"1000"`, BTC
      `"0.00100000"`),
    - no `+`, no exponent, no thousands separators, no leading zeros, `-` only for
      non-zero values.
      Prices and rates (DOM-PRICE) use the same grammar without a fixed scale and with
      trailing zeros removed.
12. Parsing user input (locale separators, currency symbols) is a UI concern
    (NFR-I18N). The domain accepts only the canonical form.

## Acceptance criteria

- **DOM-MONEY-AC1**: Given EUR (scale 2), when `0.10 EUR` is added to itself 10 times,
  then the result is exactly `1.00 EUR`.
- **DOM-MONEY-AC2**: Given `10.00 EUR` and `10.00 USD`, when they are added, then the
  operation fails with a commodity-mismatch error.
- **DOM-MONEY-AC3**: Given EUR (scale 2), when `12.345 EUR` is validated for storage,
  then it is rejected as exceeding the commodity's scale, with no rounding.
- **DOM-MONEY-AC4**: Given JPY (scale 0), when the canonical text of 1000 JPY is
  produced, then it is `"1000"`. Given BTC (scale 8) and 0.001 BTC, then it is
  `"0.00100000"`.
- **DOM-MONEY-AC5**: Given the strings `"+1.00"`, `"1,00"`, `"1e2"`, `"01.00"` and
  `"-0.00"`, when parsed as canonical amounts, then each is rejected (`"-0.00"` is
  rejected as non-canonical; normalised zero is `"0.00"`).
- **DOM-MONEY-AC6**: Given `2.345` rounded to scale 2, then `HalfEven` gives `2.34`,
  `HalfUp` gives `2.35`, `Down` gives `2.34` and `Up` gives `2.35`. Given `-2.345`,
  then the results are `-2.34`, `-2.35`, `-2.34` and `-2.35`.
- **DOM-MONEY-AC7**: Given a security with scale 4 and stored amounts `1.5000` and
  `2.2500`, when its scale is decreased to 2, then the change succeeds. With a stored
  amount `1.1250`, then the change is rejected and names the affected transaction.
- **DOM-MONEY-AC8**: Given a currency in use, when the user tries to change its scale
  or delete it, then both are rejected.
- **DOM-MONEY-AC9**: Given two amounts whose sum would exceed 28 significant digits,
  when they are added, then the operation fails with an overflow error.
- **DOM-MONEY-AC10** (property): For any list of valid amounts in one commodity, the
  sum equals the sum computed in any other order, and `a + (-a) = 0`.
- **DOM-MONEY-AC11**: Given a new security with namespace `NASDAQ` and symbol `AAPL`,
  when a second security `NASDAQ:aapl` is created, then it is rejected as a duplicate.

## UX notes

n/a (domain spec). Display and input formatting is defined in NFR-I18N.

## Out of scope

- Prices, exchange rates and valuation (DOM-PRICE).
- Locale-specific parsing and formatting (NFR-I18N).
- Online quotes.

## Open questions

None.

## Resolved questions

- Should users be able to define custom "currencies" outside ISO 4217 (e.g. historic or
  local currencies), or must these be securities? (Proposal: securities.)
  _Proposal accepted_
- GnuCash allows non-decimal fractions (e.g. 1/32 for some bonds). Proposal: import maps
  them to the smallest decimal scale that represents all values exactly, and reports any
  value that can't be converted exactly (FEAT-IMPORT-GNUCASH).
  _Proposal accepted_
- **28 digits vs. high-precision securities.** Rule 7 caps amounts at 28 significant
  digits, and canonical text (rule 11) always writes the full commodity scale. The
  implementation counts digits as written canonically (integer digits + scale), so a
  commodity with scale 18 (e.g. an 18-decimal crypto token) can hold at most
  9,999,999,999.999999999999999999 units, and a scale-8 commodity at most 10^20.
  Is that limit acceptable, or should high-scale commodities be capped at a lower scale
  (e.g. 12)? (Proposal: accept the limit for now; 10^10 units at scale 18 covers
  personal holdings. Raised during the M1 review; it doesn't block M1.)
  _Proposal accepted_
