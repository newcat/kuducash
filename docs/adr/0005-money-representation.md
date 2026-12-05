# ADR 0005: Money: exact decimals with per-commodity precision

- **Status:** accepted
- **Date:** 2026-12-05

## Context

Floating point cannot represent money exactly. Commodities differ in precision (EUR
0.01, JPY 1, BTC 0.00000001, fund shares often 0.0001), and prices and exchange rates
need more digits than amounts.

## Decision

- Amounts, quantities, prices and rates use **`rust_decimal::Decimal`** (96-bit
  mantissa, up to 28 decimal places).
- An amount is always paired with its **commodity** (`Money { amount, commodity }`).
  Arithmetic across different commodities is impossible without an explicit price or
  rate.
- Each commodity defines its **smallest unit** (scale). Stored split amounts must be
  exact multiples of it; anything else is a validation error, not a silent rounding.
- **Rounding** happens only where a spec says so, and always names a rule (default:
  half-to-even) and a precision.
- **Over the wire and in storage, decimals are strings** (`"1234.50"`), never JSON
  numbers. The UI treats them as opaque values for display and input; any arithmetic the
  UI needs (e.g. live totals while typing) uses a decimal library, never `number`, and
  the server's result is authoritative.
- GnuCash's rational amounts are converted on import. A value that can't be represented
  exactly is reported to the user, never silently rounded.

## Alternatives considered

- *Integer minor units (i64):* simple, but awkward for high-precision commodities and
  prices.
- *Rationals (like GnuCash's gnc_numeric):* maximally exact, but harder to reason about,
  display and store, with little practical benefit over exact decimals.

## Consequences

- `f32`/`f64` and JS `number` are banned in the money path; lints and review enforce it.
- Commodities are a first-class domain concept from day one.
