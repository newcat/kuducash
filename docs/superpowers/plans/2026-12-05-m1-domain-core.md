# M1 Domain Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Set up the Cargo workspace with its quality gate, and implement `ocash-domain`:
exact money, commodities, accounts and the account tree, balances, transactions with
all invariants, void/unvoid and edit checks. It is pure Rust with no I/O.

**Architecture:** One library crate, `crates/ocash-domain`, with three modules: `money`,
`account`, `transaction`, plus `ids`, `text` and `error`. Rules that need data beyond one
entity (sibling names, has-splits, commodities) receive it through small read models
(`AccountTree`, `TransactionContext`) that the application layer (M3) will fill from
storage. Ids, timestamps and anything random or time-based are passed in, never created
here (ADR 0003).

**Tech Stack:** Rust 1.90.0 (edition 2024), `rust_decimal`, `jiff` 1.x (only the `alloc`
feature, so no clock), `uuid`, `thiserror`, `icu_normalizer` and `icu_casemap` (ICU4X 2.x),
`proptest`, `rust_decimal_macros` (dev), `just`, `cargo-deny`, GitHub Actions.

**Spec:** `specs/domain/DOM-MONEY.md`, `specs/domain/DOM-ACCOUNT.md`,
`specs/domain/DOM-TRANSACTION.md`; also `AGENTS.md`, `docs/adr/0002`, `0003`, `0005`,
`0009`, `specs/glossary.md`, `specs/nfr/NFR-SECURITY.md` §9.3, `specs/nfr/NFR-I18N.md` §7.5,
and the roadmap `docs/superpowers/plans/2026-12-05-roadmap.md`.

## Global Constraints

- Toolchain pinned in `rust-toolchain.toml`: `channel = "1.90.0"`, components `rustfmt`, `clippy`. Every crate: `edition = "2024"`, `license = "AGPL-3.0-or-later"`, `rust-version = "1.90"` (via `[workspace.package]`).
- `ocash-domain` has **no** I/O, clock, randomness, database, serde-for-transport, Tauri or axum dependencies (docs/architecture.md). `jiff` is used with `default-features = false, features = ["alloc"]`, so `Timestamp::now()` doesn't exist. (chrono was planned first; it is flagged unmaintained by RUSTSEC-2026-0543.)
- No `f32`/`f64` anywhere in the money path: `#![deny(clippy::float_arithmetic, clippy::float_cmp)]` at the top of `ocash-domain/src/lib.rs`. Money is `rust_decimal::Decimal` only (ADR 0005).
- Names follow `specs/glossary.md`: `Commodity`, `Money`, `Account`, `AccountClass`, `AccountKind`, `Transaction`, `Split`, `ReconcileState`, `post_date`, `entered_at`.
- Every error enum implements `pub fn code(&self) -> &'static str`, which returns a stable dotted code (e.g. `"money.commodity_mismatch"`). Errors carry typed parameters, never sentences (NFR-I18N 7.5).
- `Debug` for `Money`, `AccountName`, `Account`, `Split`, `Transaction`, `VoidRecord` and `TransactionError::Unbalanced` prints ids but replaces amounts, values, names, descriptions, memos, notes and reasons with `[redacted]` (NFR-SECURITY 9.3). Error enums and models also derive `PartialEq` (and `Clone` where tests clone them).
- Tests that verify an acceptance criterion carry its id in the name, in snake case: `fn dom_money_ac1_...` (AGENTS.md §4.1). They live in `crates/ocash-domain/tests/<module>.rs`.
- `just check` (fmt check, clippy `-D warnings`, all tests, `cargo deny check`) must pass at the end of every task.
- Commit messages start with the spec id and the criteria covered, e.g. `DOM-MONEY: canonical text and rounding (AC4, AC5, AC6)`, and end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

- **Unicode-equivalent names:** "Café" typed composed (U+00E9) and decomposed (e + U+0301) are the same sibling name, so the second is rejected as a duplicate. Test in Task 6.
- **Negative zero:** `1.00 − 1.00`, or negating `0.00`, must give a zero that formats as `"0.00"`, never `"-0.00"` (rust_decimal keeps a sign bit on zero). Tests in Tasks 2 and 4.
- **Precision extremes:** an 18-decimal amount (`0.000000000000000001`) and a 28-digit integer round-trip exactly through parse and format. Test in Task 2.
- **Almost-canonical strings:** `" 1.00"`, `"1."`, `".5"`, `"1.0"` (scale 2), `"1.000"` (scale 2) and non-ASCII digits are rejected. Test in Task 2.
- **Same account twice, reordered splits:** a transaction with two splits in the same account is valid (rule 7), and reordering unchanged reconciled splits doesn't raise `reconciled_split_changed`. Tests in Tasks 8 and 9.

## Deferred acceptance criteria

These need storage or the application layer. They're covered in later milestones, not here:
DOM-MONEY-AC8 (the "currency in use cannot be deleted" part) → M3 · DOM-ACCOUNT-AC8
(undo) → M3 · DOM-TRANSACTION-AC5/AC6 (recording prices) → M2 · AC13 (register listing;
the ordering function is in M1) → M3 · AC14 (undo) → M3 · AC15 (property over command
sequences) → M3.

## File structure

```
Cargo.toml                         workspace, shared dependencies and package metadata
rust-toolchain.toml                pinned toolchain
justfile                           setup / fmt / test / check
deny.toml                          licence allow-list (AGPL-compatible), advisories
.gitignore
.github/workflows/ci.yml           just check on Linux; cargo test on macOS and Windows
crates/ocash-domain/
  Cargo.toml
  src/lib.rs                       lints, module declarations, re-exports
  src/ids.rs                       CommodityId, AccountId, TransactionId, SplitId
  src/text.rs                      normalized_key, field-length helpers
  src/money/mod.rs                 re-exports, MoneyError
  src/money/scale.rs               Scale
  src/money/rounding.rs            RoundingRule, round
  src/money/canonical.rs           parse/format amount and price, significant_digits
  src/money/iso4217.rs             ISO 4217 table
  src/money/commodity.rs           Namespace, Commodity, uniqueness, scale changes
  src/money/money.rs               Money
  src/account/mod.rs               re-exports, AccountError
  src/account/model.rs             AccountClass, AccountKind, AccountName, Statement, Account
  src/account/tree.rs              AccountTree and its validations
  src/account/balance.rs           own_balance, total_balance, plain_display
  src/transaction/mod.rs           re-exports, TransactionError
  src/transaction/model.rs         ReconcileState, Split, SplitOriginal, VoidRecord, Transaction
  src/transaction/validate.rs      TransactionContext, Catalog, validate
  src/transaction/lifecycle.rs     void, unvoid, check_edit, canonical_cmp
  tests/common/mod.rs              fixtures shared by the test files
  tests/ids.rs  tests/money.rs  tests/commodity.rs  tests/account.rs  tests/tree.rs
  tests/balance.rs  tests/transaction.rs  tests/lifecycle.rs
```

---

### Task 1: Workspace, quality gate and ids

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `justfile`, `deny.toml`, `.gitignore`, `.github/workflows/ci.yml`
- Create: `crates/ocash-domain/Cargo.toml`, `crates/ocash-domain/src/lib.rs`, `crates/ocash-domain/src/ids.rs`
- Test: `crates/ocash-domain/tests/ids.rs`

**Interfaces:**
- Produces: `ocash_domain::ids::{CommodityId, AccountId, TransactionId, SplitId}`. Each has `from_uuid(uuid::Uuid) -> Self`, `as_uuid(&self) -> uuid::Uuid`, `parse(&str) -> Result<Self, IdError>`, `Display` (lowercase hyphenated), and derives `Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug`. `IdError::code()` returns `"id.invalid"`.

- [ ] **Step 1: Create the workspace files**

`Cargo.toml`: `[workspace] members = ["crates/*"]`, `resolver = "3"`. `[workspace.package]`:
edition, license and rust-version as in Global Constraints. `[workspace.dependencies]`:
`rust_decimal = "1"`, `jiff = { version = "1", default-features = false, features = ["alloc"] }`,
`uuid = "1"`, `thiserror = "2"`, `icu_normalizer = "2"`, `icu_casemap = "2"`,
`proptest = "1"`, `rust_decimal_macros = "1"`.

`justfile` (`set shell := ["bash", "-euo", "pipefail", "-c"]`), with these recipes:
- `default: check`
- `setup`: install `cargo-deny` with `cargo install --locked cargo-deny` if `cargo deny --version` fails.
- `fmt`: `cargo fmt --all`
- `test`: `cargo test --workspace`
- `check`: `cargo fmt --all --check`, then `cargo clippy --workspace --all-targets -- -D warnings`, then `cargo test --workspace`, then `cargo deny check`.

`deny.toml`:
- `[licenses] version = 2`, with `allow = ["MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "Unicode-3.0", "MPL-2.0"]`.
- `[advisories] version = 2`.
- `[bans] multiple-versions = "warn"`.

`.gitignore`: `/target`, `node_modules/`.

`ci.yml`: on push and pull request.
- Job `check` (ubuntu-latest): checkout, `taiki-e/install-action` with `just,cargo-deny`, then `just check`.
- Job `test` (matrix macos-latest, windows-latest): checkout, then `cargo test --workspace`.

`crates/ocash-domain/Cargo.toml`: name `ocash-domain`, `*.workspace = true` for the package
fields. Dependencies: rust_decimal, jiff, uuid, thiserror, icu_normalizer, icu_casemap.
Dev-dependencies: proptest, rust_decimal_macros.

`src/lib.rs`: `#![forbid(unsafe_code)]`,
`#![deny(clippy::float_arithmetic, clippy::float_cmp)]`, `pub mod ids;`.

- [ ] **Step 2: Write the failing test** in `tests/ids.rs`

```rust
use ocash_domain::ids::{AccountId, IdError};
use uuid::Uuid;

#[test]
fn ids_round_trip_lowercase_hyphenated() {
    let id = AccountId::from_uuid(Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0001));
    let text = id.to_string();
    assert_eq!(text, "01930000-0000-7000-8000-000000000001");
    assert_eq!(AccountId::parse(&text).unwrap(), id);
    assert_eq!(AccountId::parse(&text.to_uppercase()).unwrap(), id);
}

#[test]
fn ids_reject_garbage() {
    let err = AccountId::parse("not-an-id").unwrap_err();
    assert_eq!(err.code(), "id.invalid");
    assert!(matches!(err, IdError::Invalid));
}
```

- [ ] **Step 3: Run the test to verify it fails**

Run: `cargo test -p ocash-domain --test ids`
Expected: FAIL to compile, because `AccountId` is not defined.

- [ ] **Step 4: Implement the four id newtypes in `src/ids.rs`**

Write a `macro_rules!` that generates each newtype over `uuid::Uuid` with the
interface above. `parse` accepts upper case input, and `Display` writes lower case.

- [ ] **Step 5: Run the gate**

Run: `just setup && just check`
Expected: fmt, clippy, tests (2 passed) and `cargo deny check` all succeed.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml rust-toolchain.toml justfile deny.toml .gitignore .github crates/ocash-domain
git commit -m "Workspace, quality gate and domain ids (ADR 0002, ADR 0009)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: Scale, rounding and canonical text

**Files:**
- Create: `src/money/mod.rs`, `src/money/scale.rs`, `src/money/rounding.rs`, `src/money/canonical.rs`. Modify: `src/lib.rs` (`pub mod money;`)
- Test: `crates/ocash-domain/tests/money.rs`

**Interfaces:**
- Produces (all re-exported from `ocash_domain::money`):
  - `Scale`: `Scale::new(u8) -> Result<Scale, MoneyError>` (0..=18, else `MoneyError::InvalidScale`), and `get(self) -> u8`.
  - `RoundingRule { HalfEven, HalfUp, Down, Up }`, with `Default` = `HalfEven`.
  - `round(value: Decimal, scale: Scale, rule: RoundingRule) -> Decimal`.
  - `parse_amount(text: &str, scale: Scale) -> Result<Decimal, MoneyError>`.
  - `format_amount(value: Decimal, scale: Scale) -> Result<String, MoneyError>`.
  - `parse_price(text: &str) -> Result<Decimal, MoneyError>`.
  - `format_price(value: Decimal) -> String`.
  - `significant_digits(value: Decimal) -> u32`.
  - `MoneyError`, a `thiserror` enum. This task adds `InvalidScale`, `NotCanonical`, `ScaleExceeded { max: u8 }` with codes `money.invalid_scale`, `money.not_canonical`, `money.scale_exceeded`. Later tasks add variants.

- [ ] **Step 1: Write the failing tests** in `tests/money.rs`

```rust
use ocash_domain::money::*;
use rust_decimal_macros::dec;

fn s(n: u8) -> Scale { Scale::new(n).unwrap() }

#[test]
fn dom_money_ac4_canonical_text_uses_commodity_scale() {
    assert_eq!(format_amount(dec!(1000), s(0)).unwrap(), "1000");
    assert_eq!(format_amount(dec!(0.001), s(8)).unwrap(), "0.00100000");
    assert_eq!(format_amount(dec!(12.5), s(2)).unwrap(), "12.50");
    assert_eq!(format_amount(dec!(12.345), s(2)).unwrap_err().code(), "money.scale_exceeded");
}

#[test]
fn dom_money_ac5_non_canonical_strings_are_rejected() {
    for t in ["+1.00", "1,00", "1e2", "01.00", "-0.00"] {
        assert_eq!(parse_amount(t, s(2)).unwrap_err().code(), "money.not_canonical", "{t}");
    }
    assert_eq!(parse_amount("0.00", s(2)).unwrap(), dec!(0));
    assert_eq!(parse_amount("-12.50", s(2)).unwrap(), dec!(-12.50));
}

#[test]
fn dom_money_ac6_rounding_rules() {
    use RoundingRule::*;
    for (v, he, hu, dn, up) in [
        (dec!(2.345), dec!(2.34), dec!(2.35), dec!(2.34), dec!(2.35)),
        (dec!(-2.345), dec!(-2.34), dec!(-2.35), dec!(-2.34), dec!(-2.35)),
    ] {
        assert_eq!(round(v, s(2), HalfEven), he);
        assert_eq!(round(v, s(2), HalfUp), hu);
        assert_eq!(round(v, s(2), Down), dn);
        assert_eq!(round(v, s(2), Up), up);
    }
}

#[test]
fn negative_zero_formats_without_sign() {
    assert_eq!(format_amount(dec!(1.00) - dec!(1.00), s(2)).unwrap(), "0.00");
    assert_eq!(format_amount(-dec!(0.00), s(2)).unwrap(), "0.00");
}

#[test]
fn precision_extremes_round_trip() {
    let tiny = "0.000000000000000001";
    assert_eq!(format_amount(parse_amount(tiny, s(18)).unwrap(), s(18)).unwrap(), tiny);
    let big = "1234567890123456789012345678";
    assert_eq!(format_amount(parse_amount(big, s(0)).unwrap(), s(0)).unwrap(), big);
}

#[test]
fn almost_canonical_strings_are_rejected() {
    for t in [" 1.00", "1.", ".5", "1.0", "1.000", "١٫٠٠", ""] {
        assert!(parse_amount(t, s(2)).is_err(), "{t:?}");
    }
    assert!(parse_amount("1.00", s(0)).is_err());
}

#[test]
fn prices_use_grammar_without_fixed_scale() {
    assert_eq!(parse_price("0.92").unwrap(), dec!(0.92));
    assert_eq!(format_price(dec!(200.000)), "200");
    assert_eq!(format_price(dec!(33.33333333333333)), "33.33333333333333");
    assert!(parse_price("0.920").is_err());
}

#[test]
fn significant_digits_count_the_written_digits() {
    assert_eq!(significant_digits(dec!(1.00)), 3);
    assert_eq!(significant_digits(dec!(0)), 1);
    assert_eq!(significant_digits(dec!(9999999999999999999999999999)), 28);
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p ocash-domain --test money`
Expected: FAIL to compile, because `ocash_domain::money` doesn't exist.

- [ ] **Step 3: Implement `Scale`, `RoundingRule` and `round` in `scale.rs` and `rounding.rs`**

`round` uses `Decimal::round_dp_with_strategy` with `MidpointNearestEven`,
`MidpointAwayFromZero`, `ToZero` and `AwayFromZero`, and normalises negative zero.

- [ ] **Step 4: Implement the four text functions and `significant_digits` in `canonical.rs`**

Parse by hand, without the regex crate. The grammar is
`^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`, with ASCII digits only.
- Amounts require exactly `scale` fraction digits (none at all when the scale is 0), and reject `-` on zero.
- Prices reject trailing fraction zeros.
- `format_amount` errors with `ScaleExceeded` when the value has more non-zero fraction digits than `scale`. Otherwise it writes exactly `scale` digits and never writes `-` on zero.
- `format_price` writes `value.normalize()` without an exponent.
- `significant_digits` is the number of decimal digits of the absolute mantissa (`unscaled` value), with a minimum of 1.

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p ocash-domain --test money`
Expected: 8 passed.

- [ ] **Step 6: Run `just check` and commit**

```bash
git add crates/ocash-domain
git commit -m "DOM-MONEY: scale, rounding and canonical text (AC4, AC5, AC6)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: Commodities, ISO 4217 and normalised keys

**Files:**
- Create: `src/text.rs`, `src/money/iso4217.rs`, `src/money/commodity.rs`. Modify: `src/lib.rs` (`pub mod text;`), `src/money/mod.rs`
- Create: `tests/common/mod.rs`. Test: `tests/commodity.rs`

**Interfaces:**
- Consumes: `Scale`, `MoneyError` (Task 2); `CommodityId`, `TransactionId` (Task 1).
- Produces:
  - `ocash_domain::text::normalized_key(s: &str) -> String`: Unicode NFC (`icu_normalizer`), then full case folding (`icu_casemap`).
  - `ocash_domain::text::char_len(s: &str) -> usize`: the count of code points.
  - `money::IsoCurrency { code: &'static str, minor_unit: u8, name: &'static str }`, `money::iso_currency(code: &str) -> Option<&'static IsoCurrency>`, and `money::ISO_CURRENCIES: &[IsoCurrency]`.
  - `money::Namespace { Currency, Custom(String) }`.
  - `money::Commodity`, with getters `id()`, `namespace()`, `symbol()`, `name()`, `scale()`, `is_currency()`, `symbol_key()`, and these functions:
    - `Commodity::currency(id: CommodityId, iso_code: &str) -> Result<Commodity, MoneyError>`
    - `Commodity::security(id: CommodityId, namespace: &str, symbol: &str, name: &str, scale: u8) -> Result<Commodity, MoneyError>`
    - `Commodity::with_scale(&self, new_scale: u8, stored: impl IntoIterator<Item = (TransactionId, Decimal)>) -> Result<Commodity, MoneyError>`
    - `money::check_unique(existing: &[Commodity], candidate: &Commodity) -> Result<(), MoneyError>`
  - New `MoneyError` variants and codes: `UnknownCurrency` (`money.unknown_currency`), `InvalidNamespace` (`money.invalid_namespace`), `InvalidSymbol` (`money.invalid_symbol`), `InvalidName` (`money.invalid_name`), `CurrencyScaleFixed` (`money.currency_scale_fixed`), `ScaleDecreaseBlocked { transactions: Vec<TransactionId> }` (`money.scale_decrease_blocked`), `DuplicateCommodity` (`money.duplicate_commodity`).
  - In `tests/common/mod.rs` (starting with `#![allow(dead_code)]`, because each test file uses only some of the helpers): `cid(n: u128) -> CommodityId`, `tid(n: u128) -> TransactionId`, `eur()` (id 1), `usd()` (2), `jpy()` (3), `bhd()` (4), and `acme()` (id 10, security `NASDAQ`/`ACME`, scale 4). Later tasks add to this file.

- [ ] **Step 1: Write the failing tests** in `tests/commodity.rs`

```rust
mod common;
use common::*;
use ocash_domain::money::*;
use rust_decimal_macros::dec;

#[test]
fn iso_table_has_standard_minor_units() {
    assert_eq!(eur().scale().get(), 2);
    assert_eq!(jpy().scale().get(), 0);
    assert_eq!(bhd().scale().get(), 3);
    assert!(eur().is_currency());
    assert_eq!(Commodity::currency(cid(99), "ABC").unwrap_err().code(), "money.unknown_currency");
}

#[test]
fn dom_money_ac7_scale_decrease_only_when_amounts_fit() {
    let ok = acme().with_scale(2, [(tid(1), dec!(1.5000)), (tid(2), dec!(2.2500))]).unwrap();
    assert_eq!(ok.scale().get(), 2);
    let err = acme().with_scale(2, [(tid(1), dec!(1.5000)), (tid(3), dec!(1.1250))]).unwrap_err();
    assert_eq!(err, MoneyError::ScaleDecreaseBlocked { transactions: vec![tid(3)] });
    assert_eq!(acme().with_scale(6, []).unwrap().scale().get(), 6);
}

#[test]
fn dom_money_ac8_currency_scale_cannot_change() {
    assert_eq!(eur().with_scale(3, []).unwrap_err().code(), "money.currency_scale_fixed");
}

#[test]
fn dom_money_ac11_security_symbols_unique_per_namespace_ignoring_case() {
    let lower = Commodity::security(cid(11), "NASDAQ", "aapl", "Apple", 4).unwrap();
    let upper = Commodity::security(cid(12), "NASDAQ", "AAPL", "Apple", 4).unwrap();
    assert_eq!(check_unique(&[upper.clone()], &lower).unwrap_err().code(), "money.duplicate_commodity");
    let other_ns = Commodity::security(cid(13), "XETRA", "AAPL", "Apple", 4).unwrap();
    assert!(check_unique(&[upper], &other_ns).is_ok());
}

#[test]
fn security_fields_are_validated() {
    assert_eq!(Commodity::security(cid(14), "nasdaq", "X", "X", 4).unwrap_err().code(), "money.invalid_namespace");
    assert_eq!(Commodity::security(cid(15), "CURRENCY", "X", "X", 4).unwrap_err().code(), "money.invalid_namespace");
    assert_eq!(Commodity::security(cid(16), "FUND", "A B", "X", 4).unwrap_err().code(), "money.invalid_symbol");
    assert_eq!(Commodity::security(cid(17), "FUND", "X", "", 4).unwrap_err().code(), "money.invalid_name");
    assert_eq!(Commodity::security(cid(18), "FUND", "X", "X", 19).unwrap_err().code(), "money.invalid_scale");
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p ocash-domain --test commodity`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `normalized_key` and `char_len` in `src/text.rs`**

- [ ] **Step 4: Fill `ISO_CURRENCIES` in `iso4217.rs`**

Include every active ISO 4217 currency that has a numeric minor unit, from the current
SIX list (code, minor unit, English name), sorted by code. Leave out entries whose minor
unit is "N.A." (precious metals, testing codes); those are securities.

- [ ] **Step 5: Implement `Namespace`, `Commodity` and `check_unique` in `commodity.rs`**

The rules of DOM-MONEY 1–5:
- A custom namespace is 1–32 characters of `[A-Z0-9_]` and is not `CURRENCY`.
- A symbol is 1–32 characters with no whitespace or control characters. A name is 1–200 characters.
- Uniqueness compares `(namespace, symbol_key)`.

`with_scale` returns the offending transaction ids **in input order, without duplicates**.

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p ocash-domain --test commodity`
Expected: 5 passed.

- [ ] **Step 7: Run `just check` and commit**

```bash
git add crates/ocash-domain
git commit -m "DOM-MONEY: commodities, ISO 4217 table, normalised keys (AC7, AC8, AC11)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Money

**Files:**
- Create: `src/money/money.rs`. Modify: `src/money/mod.rs`
- Test: append to `tests/money.rs`

**Interfaces:**
- Consumes: `Commodity`, `Scale`, `significant_digits`, `CommodityId`.
- Produces: `money::Money` (`Clone, PartialEq, Eq`, with redacted `Debug`):
  - `Money::new(amount: Decimal, commodity: CommodityId) -> Money`: normalises negative zero.
  - `Money::zero(commodity: CommodityId) -> Money`, plus `amount(&self) -> Decimal`, `commodity(&self) -> CommodityId`, `is_zero(&self) -> bool`.
  - `checked_add(&self, other: &Money) -> Result<Money, MoneyError>` and `checked_sub(&self, other: &Money) -> Result<Money, MoneyError>`.
  - `neg(&self) -> Money` and `try_cmp(&self, other: &Money) -> Result<std::cmp::Ordering, MoneyError>`.
  - `validate_for(&self, commodity: &Commodity) -> Result<(), MoneyError>`: the commodity id must match, the decimal places must be within the scale, and there must be at most 28 significant digits.
  - `Money::sum<'a>(commodity: CommodityId, items: impl IntoIterator<Item = &'a Money>) -> Result<Money, MoneyError>`.
  - New `MoneyError` variants: `CommodityMismatch` (`money.commodity_mismatch`) and `Overflow` (`money.overflow`; raised for more than 28 significant digits or a `rust_decimal` overflow).

- [ ] **Step 1: Write the failing tests** (append to `tests/money.rs`, adding `mod common; use common::*;` at the top)

```rust
#[test]
fn dom_money_ac1_ten_dimes_make_one_euro() {
    let dime = Money::new(dec!(0.10), eur().id());
    let total = Money::sum(eur().id(), std::iter::repeat(&dime).take(10)).unwrap();
    assert_eq!(total, Money::new(dec!(1.00), eur().id()));
    assert_eq!(format_amount(total.amount(), eur().scale()).unwrap(), "1.00");
}

#[test]
fn dom_money_ac2_mixing_commodities_fails() {
    let e = Money::new(dec!(10.00), eur().id());
    let u = Money::new(dec!(10.00), usd().id());
    assert_eq!(e.checked_add(&u).unwrap_err().code(), "money.commodity_mismatch");
    assert!(e.try_cmp(&u).is_err());
}

#[test]
fn dom_money_ac3_too_many_decimals_rejected_not_rounded() {
    let m = Money::new(dec!(12.345), eur().id());
    assert_eq!(m.validate_for(&eur()).unwrap_err().code(), "money.scale_exceeded");
    assert_eq!(m.amount(), dec!(12.345));
}

#[test]
fn dom_money_ac9_overflow_beyond_28_digits_fails() {
    let a = Money::new(dec!(9999999999999999999999999999), jpy().id());
    let b = Money::new(dec!(1), jpy().id());
    assert_eq!(a.checked_add(&b).unwrap_err().code(), "money.overflow");
}

proptest::proptest! {
    #[test]
    fn dom_money_ac10_sums_are_order_independent(cents in proptest::collection::vec(-10_000_000_000i64..10_000_000_000, 0..50)) {
        let items: Vec<Money> = cents.iter().map(|c| Money::new(rust_decimal::Decimal::new(*c, 2), eur().id())).collect();
        let forward = Money::sum(eur().id(), items.iter()).unwrap();
        let backward = Money::sum(eur().id(), items.iter().rev()).unwrap();
        proptest::prop_assert_eq!(&forward, &backward);
        for m in &items { proptest::prop_assert!(m.checked_add(&m.neg()).unwrap().is_zero()); }
    }
}

#[test]
fn money_debug_is_redacted_and_zero_is_unsigned() {
    let m = Money::new(dec!(42.50), eur().id());
    let text = format!("{m:?}");
    assert!(text.contains("[redacted]") && !text.contains("42.5"));
    let z = m.checked_sub(&m).unwrap();
    assert!(z.is_zero() && !z.amount().is_sign_negative());
    assert!(!Money::zero(eur().id()).neg().amount().is_sign_negative());
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p ocash-domain --test money`
Expected: FAIL to compile, because `Money` isn't defined.

- [ ] **Step 3: Implement `Money` in `money.rs`** with the interface above. All arithmetic goes through `checked_*` and then the 28-digit check. Every constructor and operation result normalises zero.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p ocash-domain --test money`
Expected: 14 passed.

- [ ] **Step 5: Run `just check` and commit**

```bash
git add crates/ocash-domain
git commit -m "DOM-MONEY: Money with exact arithmetic (AC1, AC2, AC3, AC9, AC10)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Accounts

**Files:**
- Create: `src/account/mod.rs`, `src/account/model.rs`. Modify: `src/lib.rs` (`pub mod account;`)
- Test: `tests/account.rs`; extend `tests/common/mod.rs`

**Interfaces:**
- Consumes: `Commodity`, `normalized_key`, `char_len`, ids.
- Produces:
  - `account::AccountClass { Asset, Liability, Equity, Income, Expense }`, with `allowed_kinds(self) -> &'static [AccountKind]` and `default_kind(self) -> AccountKind`, using the table in DOM-ACCOUNT rule 2.
  - `account::AccountKind { Bank, Cash, Investment, Receivable, CreditCard, Loan, Payable, OpeningBalance, Category, Other }`.
  - `account::AccountName`: `parse(&str) -> Result<AccountName, AccountError>` (trims; 1–200 code points; no control characters), `as_str(&self) -> &str`, `key(&self) -> String`, and redacted `Debug`.
  - `account::Statement { pub date: jiff::civil::Date, pub ending_balance: Decimal }`.
  - `account::Account`, with public fields `id, name, class, kind, commodity: CommodityId, parent: Option<AccountId>, placeholder, hidden, code: Option<String>, description: Option<String>, notes: Option<String>, last_statement: Option<Statement>, pending_statement: Option<Statement>`, plus:
    - `Account::new(id: AccountId, name: AccountName, class: AccountClass, kind: Option<AccountKind>, commodity: &Commodity, parent: Option<AccountId>) -> Result<Account, AccountError>`
    - `Account::validate_fields(&self, commodity: &Commodity) -> Result<(), AccountError>`: kind allowed for class, currency requirement (DOM-ACCOUNT rule 3), `code` ≤ 32, `description` ≤ 500.
  - `AccountError` codes: `account.invalid_name`, `account.kind_not_allowed`, `account.commodity_must_be_currency`, `account.field_too_long` (`{ field: &'static str }`). Task 6 adds more.
  - In `tests/common/mod.rs`: `aid(n: u128) -> AccountId`, `name(s: &str) -> AccountName`, and `acct(id: u128, n: &str, class: AccountClass, kind: AccountKind, c: &Commodity, parent: Option<u128>) -> Account`.

- [ ] **Step 1: Write the failing tests** in `tests/account.rs`

```rust
mod common;
use common::*;
use ocash_domain::account::*;

#[test]
fn dom_account_ac1_create_top_level_bank_account() {
    let a = Account::new(aid(1), name("Checking"), AccountClass::Asset, Some(AccountKind::Bank), &eur(), None).unwrap();
    assert_eq!((a.parent, a.placeholder, a.hidden), (None, false, false));
    assert_eq!(a.commodity, eur().id());
}

#[test]
fn dom_account_ac2_kind_must_fit_class() {
    let err = Account::new(aid(2), name("Salary"), AccountClass::Income, Some(AccountKind::Bank), &eur(), None).unwrap_err();
    assert_eq!(err.code(), "account.kind_not_allowed");
    let ok = Account::new(aid(3), name("Salary"), AccountClass::Income, None, &eur(), None).unwrap();
    assert_eq!(ok.kind, AccountKind::Category);
}

#[test]
fn dom_account_ac13_bank_accounts_need_a_currency() {
    let err = Account::new(aid(4), name("Broker"), AccountClass::Asset, Some(AccountKind::Bank), &acme(), None).unwrap_err();
    assert_eq!(err.code(), "account.commodity_must_be_currency");
    assert!(Account::new(aid(5), name("ACME"), AccountClass::Asset, Some(AccountKind::Investment), &acme(), None).is_ok());
}

#[test]
fn account_names_are_trimmed_and_validated() {
    assert_eq!(AccountName::parse("  Groceries ").unwrap().as_str(), "Groceries");
    for bad in ["", "   ", "Tab\tName", &"x".repeat(201)] {
        assert_eq!(AccountName::parse(bad).unwrap_err().code(), "account.invalid_name");
    }
    assert!(AccountName::parse(&"x".repeat(200)).is_ok());
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p ocash-domain --test account`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `model.rs` and `AccountError`** with the interface above. The kinds that require a currency are `Bank, Cash, CreditCard, Loan, Receivable, Payable, OpeningBalance, Category`.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p ocash-domain --test account`
Expected: 4 passed.

- [ ] **Step 5: Run `just check` and commit**

```bash
git add crates/ocash-domain
git commit -m "DOM-ACCOUNT: accounts, classes, kinds and names (AC1, AC2, AC13)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: Account tree rules

**Files:**
- Create: `src/account/tree.rs`. Modify: `src/account/mod.rs`
- Test: `tests/tree.rs`

**Interfaces:**
- Consumes: `Account`, `AccountName::key`, `Commodity`.
- Produces: `account::AccountTree` with:
  - `AccountTree::new(accounts: impl IntoIterator<Item = Account>, with_splits: impl IntoIterator<Item = AccountId>) -> AccountTree`
  - `get(&self, id: AccountId) -> Option<&Account>`
  - `children(&self, parent: Option<AccountId>) -> Vec<&Account>`
  - `descendants(&self, id: AccountId) -> Vec<AccountId>`
  - `full_name(&self, id: AccountId) -> Option<Vec<&AccountName>>` (top level first)
  - `validate_create(&self, account: &Account, commodity: &Commodity) -> Result<(), AccountError>`
  - `validate_update(&self, updated: &Account, commodity: &Commodity) -> Result<(), AccountError>`
  - `validate_delete(&self, id: AccountId) -> Result<(), AccountError>`
  - New `AccountError` codes: `account.not_found`, `account.parent_not_found`, `account.class_mismatch`, `account.duplicate_name`, `account.cycle`, `account.class_change_with_children`, `account.commodity_change_with_splits`, `account.placeholder_with_splits`, `account.delete_with_splits`, `account.delete_with_children`, `account.duplicate_opening_balance`.

- [ ] **Step 1: Write the failing tests** in `tests/tree.rs`

```rust
mod common;
use common::*;
use ocash_domain::account::{AccountClass::*, AccountKind::*, *};

fn food_tree() -> AccountTree {
    AccountTree::new([
        acct(1, "Food", Expense, Category, &eur(), None),
        acct(2, "Groceries", Expense, Category, &eur(), Some(1)),
        acct(3, "Checking", Asset, Bank, &eur(), None),
    ], [aid(3)])
}

#[test]
fn dom_account_ac3_child_class_must_match_parent() {
    let child = acct(9, "Wallet", Asset, Cash, &eur(), Some(1));
    assert_eq!(food_tree().validate_create(&child, &eur()).unwrap_err().code(), "account.class_mismatch");
}

#[test]
fn dom_account_ac4_sibling_names_unique_ignoring_case_and_whitespace() {
    let t = food_tree();
    for n in ["groceries", "Groceries "] {
        let dup = acct(9, n, Expense, Category, &eur(), Some(1));
        assert_eq!(t.validate_create(&dup, &eur()).unwrap_err().code(), "account.duplicate_name");
    }
    assert!(t.validate_create(&acct(9, "Groceries", Expense, Category, &eur(), None), &eur()).is_ok());
    let top_dup = acct(10, "food", Expense, Category, &eur(), None);
    assert_eq!(t.validate_create(&top_dup, &eur()).unwrap_err().code(), "account.duplicate_name");
}

#[test]
fn unicode_equivalent_names_are_duplicates() {
    let t = AccountTree::new([acct(1, "Caf\u{e9}", Expense, Category, &eur(), None)], []);
    let decomposed = acct(2, "Cafe\u{301}", Expense, Category, &eur(), None);
    assert_eq!(t.validate_create(&decomposed, &eur()).unwrap_err().code(), "account.duplicate_name");
}

#[test]
fn dom_account_ac5_moves_cannot_create_cycles() {
    let t = AccountTree::new([
        acct(1, "A", Expense, Category, &eur(), None),
        acct(2, "B", Expense, Category, &eur(), Some(1)),
        acct(3, "C", Expense, Category, &eur(), Some(2)),
    ], []);
    let mut a = t.get(aid(1)).unwrap().clone();
    a.parent = Some(aid(3));
    assert_eq!(t.validate_update(&a, &eur()).unwrap_err().code(), "account.cycle");
}

#[test]
fn dom_account_ac6_accounts_with_splits_are_protected() {
    let t = food_tree();
    let mut c = t.get(aid(3)).unwrap().clone();
    c.placeholder = true;
    assert_eq!(t.validate_update(&c, &eur()).unwrap_err().code(), "account.placeholder_with_splits");
    let mut c = t.get(aid(3)).unwrap().clone();
    c.commodity = usd().id();
    assert_eq!(t.validate_update(&c, &usd()).unwrap_err().code(), "account.commodity_change_with_splits");
    assert_eq!(t.validate_delete(aid(3)).unwrap_err().code(), "account.delete_with_splits");
    assert_eq!(t.validate_delete(aid(1)).unwrap_err().code(), "account.delete_with_children");
    assert!(t.validate_delete(aid(2)).is_ok());
}

#[test]
fn dom_account_ac12_one_opening_balance_account_per_commodity() {
    let t = AccountTree::new([acct(1, "Starting balances", Equity, OpeningBalance, &eur(), None)], []);
    let second = acct(2, "Opening 2", Equity, OpeningBalance, &eur(), None);
    assert_eq!(t.validate_create(&second, &eur()).unwrap_err().code(), "account.duplicate_opening_balance");
    let usd_ob = acct(3, "Starting balances (USD)", Equity, OpeningBalance, &usd(), None);
    assert!(t.validate_create(&usd_ob, &usd()).is_ok());
}

#[test]
fn class_change_only_without_children_and_full_names() {
    let t = food_tree();
    let mut food = t.get(aid(1)).unwrap().clone();
    food.class = Income;
    assert_eq!(t.validate_update(&food, &eur()).unwrap_err().code(), "account.class_change_with_children");
    let path: Vec<&str> = t.full_name(aid(2)).unwrap().iter().map(|n| n.as_str()).collect();
    assert_eq!(path, ["Food", "Groceries"]);
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p ocash-domain --test tree`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `AccountTree` in `tree.rs`**

`validate_create` and `validate_update` both call `Account::validate_fields`, then check
DOM-ACCOUNT rules 5, 6, 8, 9, 10 and 11, plus the commodity rule of rule 3, against the
tree. When updating, the account being updated is excluded from the sibling-name and
opening-balance checks.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p ocash-domain --test tree`
Expected: 7 passed.

- [ ] **Step 5: Run `just check` and commit**

```bash
git add crates/ocash-domain
git commit -m "DOM-ACCOUNT: account tree rules (AC3, AC4, AC5, AC6, AC12)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: Balances and display sign

**Files:**
- Create: `src/account/balance.rs`. Modify: `src/account/mod.rs`
- Test: `tests/balance.rs`

**Interfaces:**
- Consumes: `AccountTree`, `AccountClass`, `MoneyError::Overflow`.
- Produces:
  - `account::own_balance(splits: impl IntoIterator<Item = (jiff::civil::Date, Decimal)>, as_of: jiff::civil::Date) -> Result<Decimal, MoneyError>`: sums the amounts with a date on or before `as_of`.
  - `account::total_balance(tree: &AccountTree, id: AccountId, own: &HashMap<AccountId, Decimal>) -> Result<BTreeMap<CommodityId, Decimal>, MoneyError>`: the account plus all descendants, grouped by each account's commodity. Accounts missing from `own` count as zero.
  - `account::plain_display(class: AccountClass, raw: Decimal) -> Decimal`: negates for `Income` and `Equity` only (DOM-ACCOUNT rule 17 as amended).
  - In `tests/common/mod.rs`: `date(y: i16, m: i8, d: i8) -> jiff::civil::Date`.

- [ ] **Step 1: Write the failing tests** in `tests/balance.rs`

```rust
mod common;
use common::*;
use ocash_domain::account::{AccountClass::*, AccountKind::*, *};
use rust_decimal_macros::dec;
use std::collections::HashMap;

#[test]
fn dom_account_ac9_own_and_total_balance() {
    let t = AccountTree::new([
        acct(1, "Food", Expense, Category, &eur(), None),
        acct(2, "Groceries", Expense, Category, &eur(), Some(1)),
    ], []);
    let own = HashMap::from([(aid(1), dec!(10.00)), (aid(2), dec!(90.00))]);
    assert_eq!(total_balance(&t, aid(1), &own).unwrap()[&eur().id()], dec!(100.00));
    assert_eq!(own[&aid(1)], dec!(10.00));
}

#[test]
fn dom_account_ac10_totals_stay_per_commodity() {
    let t = AccountTree::new([
        acct(1, "Savings", Asset, Other, &eur(), None),
        acct(2, "EUR part", Asset, Bank, &eur(), Some(1)),
        acct(3, "USD part", Asset, Bank, &usd(), Some(1)),
    ], []);
    let own = HashMap::from([(aid(2), dec!(50.00)), (aid(3), dec!(20.00))]);
    let total = total_balance(&t, aid(1), &own).unwrap();
    assert_eq!(total.len(), 2);
    assert_eq!((total[&eur().id()], total[&usd().id()]), (dec!(50.00), dec!(20.00)));
}

#[test]
fn dom_account_ac11_plain_display_sign() {
    assert_eq!(plain_display(Income, dec!(-3000.00)), dec!(3000.00));
    assert_eq!(plain_display(Liability, dec!(-312.40)), dec!(-312.40));
    assert_eq!(plain_display(Expense, dec!(42.50)), dec!(42.50));
}

#[test]
fn own_balance_respects_as_of_date() {
    let splits = [(date(2026, 11, 1), dec!(100.00)), (date(2026, 12, 1), dec!(-950.00))];
    assert_eq!(own_balance(splits, date(2026, 11, 30)).unwrap(), dec!(100.00));
    assert_eq!(own_balance(splits, date(2026, 12, 1)).unwrap(), dec!(-850.00));
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p ocash-domain --test balance`
Expected: FAIL to compile.

- [ ] **Step 3: Implement the three functions in `balance.rs`**, with checked additions and the 28-digit rule (reuse `Money` arithmetic or `significant_digits`).

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p ocash-domain --test balance`
Expected: 4 passed.

- [ ] **Step 5: Run `just check` and commit**

```bash
git add crates/ocash-domain
git commit -m "DOM-ACCOUNT: balances and plain display sign (AC9, AC10, AC11)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: Transactions and their invariants

**Files:**
- Create: `src/transaction/mod.rs`, `src/transaction/model.rs`, `src/transaction/validate.rs`. Modify: `src/lib.rs` (`pub mod transaction;`)
- Test: `tests/transaction.rs`; extend `tests/common/mod.rs`

**Interfaces:**
- Consumes: `Commodity`, `Money::validate_for`, `Account`, `AccountTree`, `own_balance`, ids.
- Produces:
  - `transaction::ReconcileState { NotReconciled, Cleared, Reconciled { on: jiff::civil::Date } }`.
  - `transaction::Split`, with public fields `id: SplitId, account: AccountId, value: Decimal, amount: Decimal, memo: String, action: Option<String>, reconcile: ReconcileState`.
  - `transaction::SplitOriginal { pub split: SplitId, pub value: Decimal, pub amount: Decimal }`.
  - `transaction::VoidRecord { pub reason: String, pub voided_at: jiff::Timestamp, pub originals: Vec<SplitOriginal> }`.
  - `transaction::Transaction`, with public fields `id, currency: CommodityId, post_date: jiff::civil::Date, entered_at: jiff::Timestamp, number: Option<String>, description: String, notes: Option<String>, splits: Vec<Split>, void: Option<VoidRecord>`. `Split`, `VoidRecord` and `Transaction` get redacted `Debug`.
  - `trait TransactionContext { fn commodity(&self, id: CommodityId) -> Option<&Commodity>; fn account(&self, id: AccountId) -> Option<&Account>; }`.
  - `struct Catalog<'a> { pub tree: &'a AccountTree, pub commodities: &'a HashMap<CommodityId, Commodity> }`, which implements it.
  - `transaction::validate(txn: &Transaction, ctx: &impl TransactionContext) -> Result<(), Vec<TransactionError>>`: collects **all** violations (DOM-TRANSACTION rule 8).
  - `TransactionError` variants and codes:
    - `TooFewSplits` (`transaction.too_few_splits`)
    - `Unbalanced { imbalance: Decimal }` (`transaction.unbalanced`)
    - `CurrencyNotACurrency` (`transaction.currency_not_a_currency`)
    - `UnknownCommodity` (`transaction.unknown_commodity`)
    - `UnknownAccount { split: usize }` (`transaction.unknown_account`)
    - `PlaceholderAccount { split: usize }` (`transaction.placeholder_account`)
    - `AmountNotEqualValue { split: usize }` (`transaction.amount_not_equal_value`)
    - `InconsistentSigns { split: usize }` (`transaction.inconsistent_signs`)
    - `ValuePrecision { split: usize }` (`transaction.value_precision`)
    - `AmountPrecision { split: usize }` (`transaction.amount_precision`)
    - `PostDateOutOfRange` (`transaction.post_date_out_of_range`)
    - `FieldTooLong { field: &'static str }` (`transaction.field_too_long`)

    The limits are: post date 1900-01-01 to 9999-12-31; `number` ≤ 32; `description` ≤ 500; `memo` ≤ 500; `action` ≤ 32.
  - In `tests/common/mod.rs`:
    - `sid(n: u128) -> SplitId` and `ts(secs: i64) -> jiff::Timestamp`
    - `split(id: u128, account: u128, value: Decimal, amount: Decimal) -> Split`
    - `txn(id: u128, currency: &Commodity, splits: Vec<Split>) -> Transaction`, with post date 2026-03-01 and `entered_at` `ts(0)`
    - `fixture()`, which returns `(AccountTree, HashMap<CommodityId, Commodity>)` with accounts 1 Checking (EUR bank), 2 Groceries (EUR expense), 3 Savings US (USD bank), 4 ACME shares (ACME investment), 5 Brokerage cash (EUR bank), 6 Fees (EUR expense) and 7 Food (EUR expense, placeholder), and commodities EUR, USD, ACME.

- [ ] **Step 1: Write the failing tests** in `tests/transaction.rs`

```rust
mod common;
use common::*;
use ocash_domain::transaction::*;
use rust_decimal_macros::dec;

fn check(t: &Transaction) -> Result<(), Vec<TransactionError>> {
    let (tree, commodities) = fixture();
    validate(t, &Catalog { tree: &tree, commodities: &commodities })
}

#[test]
fn dom_transaction_ac1_simple_payment_is_valid() {
    let t = txn(1, &eur(), vec![split(1, 1, dec!(-42.50), dec!(-42.50)), split(2, 2, dec!(42.50), dec!(42.50))]);
    assert!(check(&t).is_ok());
}

#[test]
fn dom_transaction_ac2_unbalanced_reports_imbalance() {
    let t = txn(1, &eur(), vec![split(1, 1, dec!(-42.50), dec!(-42.50)), split(2, 2, dec!(42.00), dec!(42.00))]);
    assert_eq!(check(&t).unwrap_err(), vec![TransactionError::Unbalanced { imbalance: dec!(-0.50) }]);
}

#[test]
fn dom_transaction_ac3_needs_two_splits() {
    let t = txn(1, &eur(), vec![split(1, 1, dec!(0.00), dec!(0.00))]);
    assert!(check(&t).unwrap_err().iter().any(|e| e.code() == "transaction.too_few_splits"));
}

#[test]
fn dom_transaction_ac4_amount_equals_value_in_transaction_currency() {
    let t = txn(1, &eur(), vec![split(1, 1, dec!(10.00), dec!(12.00)), split(2, 2, dec!(-10.00), dec!(-10.00))]);
    assert_eq!(check(&t).unwrap_err(), vec![TransactionError::AmountNotEqualValue { split: 0 }]);
}

#[test]
fn rule12_examples_are_valid_and_dom_transaction_ac7_signs_must_agree() {
    let fx = txn(1, &eur(), vec![split(1, 1, dec!(-920.00), dec!(-920.00)), split(2, 3, dec!(920.00), dec!(1000.00))]);
    assert!(check(&fx).is_ok());
    let buy = txn(2, &eur(), vec![
        split(1, 5, dec!(-1005.00), dec!(-1005.00)),
        split(2, 4, dec!(1000.00), dec!(5.0000)),
        split(3, 6, dec!(5.00), dec!(5.00)),
    ]);
    assert!(check(&buy).is_ok());
    let bad = txn(3, &eur(), vec![split(1, 4, dec!(100.00), dec!(-1.0000)), split(2, 5, dec!(-100.00), dec!(-100.00))]);
    assert_eq!(check(&bad).unwrap_err(), vec![TransactionError::InconsistentSigns { split: 0 }]);
}

#[test]
fn dom_transaction_ac8_stock_split_with_zero_value_is_valid() {
    let t = txn(1, &eur(), vec![split(1, 4, dec!(0.00), dec!(5.0000)), split(2, 5, dec!(0.00), dec!(0.00))]);
    assert!(check(&t).is_ok());
}

#[test]
fn dom_transaction_ac9_and_dom_account_ac7_placeholder_accounts_rejected() {
    let t = txn(1, &eur(), vec![split(1, 1, dec!(-5.00), dec!(-5.00)), split(2, 7, dec!(5.00), dec!(5.00))]);
    assert_eq!(check(&t).unwrap_err(), vec![TransactionError::PlaceholderAccount { split: 1 }]);
}

#[test]
fn dom_transaction_ac16_all_violations_reported_together() {
    let mut t = txn(1, &eur(), vec![split(1, 1, dec!(-5.00), dec!(-5.00)), split(2, 7, dec!(4.999), dec!(4.999))]);
    t.description = "x".repeat(501);
    let codes: Vec<&str> = check(&t).unwrap_err().iter().map(|e| e.code()).collect();
    for c in ["transaction.unbalanced", "transaction.placeholder_account", "transaction.value_precision", "transaction.field_too_long"] {
        assert!(codes.contains(&c), "{c} missing in {codes:?}");
    }
}

#[test]
fn same_account_may_appear_in_several_splits() {
    let t = txn(1, &eur(), vec![
        split(1, 1, dec!(-30.00), dec!(-30.00)),
        split(2, 1, dec!(-12.50), dec!(-12.50)),
        split(3, 2, dec!(42.50), dec!(42.50)),
    ]);
    assert!(check(&t).is_ok());
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p ocash-domain --test transaction`
Expected: FAIL to compile.

- [ ] **Step 3: Implement the model types in `model.rs`** with the interface above, including redacted `Debug`.

- [ ] **Step 4: Implement `TransactionContext`, `Catalog` and `validate` in `validate.rs`**

Check DOM-TRANSACTION rules 1–8, in split order. Precision uses `Money::validate_for`
against the transaction currency (value) and the account's commodity (amount). A split
with an unknown account reports `UnknownAccount` and skips the checks that need the
account.

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p ocash-domain --test transaction`
Expected: 9 passed.

- [ ] **Step 6: Run `just check` and commit**

```bash
git add crates/ocash-domain
git commit -m "DOM-TRANSACTION: transactions, splits and invariants (AC1-AC4, AC7, AC8, AC9, AC16)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: Void, unvoid, edit checks, ordering

**Files:**
- Create: `src/transaction/lifecycle.rs`. Modify: `src/transaction/mod.rs`
- Test: `tests/lifecycle.rs`

**Interfaces:**
- Consumes: `Transaction`, `VoidRecord`, `SplitOriginal`, `ReconcileState`, `validate`, `own_balance`.
- Produces:
  - `transaction::void(txn: &Transaction, reason: &str, voided_at: jiff::Timestamp) -> Result<Transaction, TransactionError>`: stores the originals and zeroes every value and amount.
  - `transaction::unvoid(txn: &Transaction) -> Result<Transaction, TransactionError>`: restores the originals exactly.
  - `transaction::EditOutcome { pub reconciled_split_changed: bool }`.
  - `transaction::check_edit(old: &Transaction, new: &Transaction) -> Result<EditOutcome, TransactionError>`.
  - `transaction::canonical_cmp(a: &Transaction, b: &Transaction) -> std::cmp::Ordering`: by `post_date`, then `entered_at`, then `id`.
  - New `TransactionError` variants: `EmptyVoidReason` (`transaction.empty_void_reason`; the reason is empty after trimming), `AlreadyVoided` (`transaction.already_voided`), `NotVoided` (`transaction.not_voided`), `VoidedNotEditable` (`transaction.voided_not_editable`), `IdChanged` (`transaction.id_changed`), `EnteredAtChanged` (`transaction.entered_at_changed`).
  - `reconciled_split_changed` is true when any split of `old` in state `Reconciled` is missing from `new` (matched by `SplitId`), or differs in account, value, amount or reconcile state.

- [ ] **Step 1: Write the failing tests** in `tests/lifecycle.rs`

```rust
mod common;
use common::*;
use ocash_domain::{account::own_balance, transaction::*};
use rust_decimal_macros::dec;

fn payment() -> Transaction {
    txn(1, &eur(), vec![split(1, 1, dec!(-42.50), dec!(-42.50)), split(2, 2, dec!(42.50), dec!(42.50))])
}

#[test]
fn dom_transaction_ac10_void_zeroes_and_unvoid_restores() {
    let voided = void(&payment(), "cheque cancelled", ts(100)).unwrap();
    assert!(voided.splits.iter().all(|s| s.value.is_zero() && s.amount.is_zero()));
    assert_eq!(voided.void.as_ref().unwrap().reason, "cheque cancelled");
    let checking = voided.splits.iter().filter(|s| s.account == aid(1)).map(|s| (voided.post_date, s.amount));
    assert_eq!(own_balance(checking, date(2026, 12, 31)).unwrap(), dec!(0));
    assert_eq!(unvoid(&voided).unwrap(), payment());
}

#[test]
fn dom_transaction_ac11_voided_transactions_need_unvoid_and_reasons() {
    let voided = void(&payment(), "x", ts(100)).unwrap();
    let mut edited = voided.clone();
    edited.description = "changed".into();
    assert_eq!(check_edit(&voided, &edited).unwrap_err().code(), "transaction.voided_not_editable");
    assert_eq!(void(&payment(), "   ", ts(100)).unwrap_err().code(), "transaction.empty_void_reason");
    assert_eq!(void(&voided, "again", ts(101)).unwrap_err().code(), "transaction.already_voided");
    assert_eq!(unvoid(&payment()).unwrap_err().code(), "transaction.not_voided");
}

#[test]
fn dom_transaction_ac12_editing_a_reconciled_split_is_flagged() {
    let mut old = payment();
    old.splits[0].reconcile = ReconcileState::Reconciled { on: date(2026, 3, 31) };
    let mut new = old.clone();
    new.splits[0].value = dec!(-40.00);
    new.splits[0].amount = dec!(-40.00);
    new.splits[1].value = dec!(40.00);
    new.splits[1].amount = dec!(40.00);
    assert!(check_edit(&old, &new).unwrap().reconciled_split_changed);
    let mut memo_only = old.clone();
    memo_only.splits[1].memo = "note".into();
    assert!(!check_edit(&old, &memo_only).unwrap().reconciled_split_changed);
    let mut reordered = old.clone();
    reordered.splits.reverse();
    assert!(!check_edit(&old, &reordered).unwrap().reconciled_split_changed);
}

#[test]
fn dom_transaction_ac13_canonical_order() {
    let mut a = payment(); a.entered_at = ts(300);
    let mut b = payment(); b.id = tid(2); b.entered_at = ts(100);
    let mut c = payment(); c.id = tid(3); c.entered_at = ts(200);
    let mut v = vec![a.clone(), b.clone(), c.clone()];
    v.sort_by(canonical_cmp);
    assert_eq!(v, vec![b, c, a]);
}

#[test]
fn edits_cannot_change_identity_or_entry_time() {
    let mut moved = payment();
    moved.entered_at = ts(999);
    assert_eq!(check_edit(&payment(), &moved).unwrap_err().code(), "transaction.entered_at_changed");
}

proptest::proptest! {
    #[test]
    fn void_unvoid_round_trips_and_balanced_stays_valid(cents in proptest::collection::vec(1i64..10_000_000, 1..6)) {
        let mut splits: Vec<Split> = cents.iter().enumerate()
            .map(|(i, c)| { let v = rust_decimal::Decimal::new(*c, 2); split(i as u128 + 10, 2, v, v) }).collect();
        let total: rust_decimal::Decimal = splits.iter().map(|s| s.value).sum();
        splits.push(split(1, 1, -total, -total));
        let t = txn(1, &eur(), splits);
        let (tree, commodities) = fixture();
        proptest::prop_assert!(validate(&t, &Catalog { tree: &tree, commodities: &commodities }).is_ok());
        let v = void(&t, "r", ts(1)).unwrap();
        proptest::prop_assert!(v.splits.iter().all(|s| s.value.is_zero()));
        proptest::prop_assert_eq!(unvoid(&v).unwrap(), t);
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p ocash-domain --test lifecycle`
Expected: FAIL to compile.

- [ ] **Step 3: Implement the four functions in `lifecycle.rs`** with the interface above.

`check_edit` errors with `VoidedNotEditable` when `old.void` is set, `IdChanged` when the
ids differ, and `EnteredAtChanged` when `entered_at` differs. Balance and invariants stay
with `validate`, which the caller runs too.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p ocash-domain --test lifecycle`
Expected: 6 passed.

- [ ] **Step 5: Run the full gate**

Run: `just check`
Expected: all 51 tests pass, clippy is clean, and `cargo deny check` passes.

- [ ] **Step 6: Commit**

```bash
git add crates/ocash-domain
git commit -m "DOM-TRANSACTION: void, unvoid, edit checks, canonical order (AC10-AC13)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```
