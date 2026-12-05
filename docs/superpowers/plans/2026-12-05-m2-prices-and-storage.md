# M2 Prices and Storage Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add book settings, prices and valuation to `ocash-domain`, and build `ocash-storage-sqlite`. The storage crate provides:
- the v1 schema;
- creating, opening and closing books, with every `OpenBook` outcome;
- SQLCipher encryption;
- the single-writer lock;
- persistence for commodities, accounts, transactions, prices and settings;
- backups and the migrations framework.

**Architecture:**
- **Domain:** two new modules, both pure (no I/O, clock or randomness).
  - `book` holds the book name and book settings.
  - `price` holds the price model, prices derived from transactions, lookup and valuation.
- **Storage:** a new crate, `crates/ocash-storage-sqlite`.
  - A `Book` owns one SQLite connection behind a `Mutex`.
  - Reads go through `Book::read(|r: &BookReader| …)`. Writes go through `Book::write(|w: &BookWriter| …)`, which runs in one SQL transaction: it commits on `Ok` and rolls back on `Err`.
  - Encrypted books are always keyed with a raw key, `x'<hex>'`. The key is derived by ocash itself with SQLCipher 4's KDF, so it is computed once, the recovery key is available, and no passphrase text ever goes into SQL.
  - All SQL lives in two files, which the static check of DOM-DATA-MODEL-AC6 scans.
- **Not in M2:**
  - `ocash-app` ports, commands and history are M3.
  - Storage exposes concrete methods, and M3 wraps them behind ports.

**Tech Stack:**
- Rust 1.100.1, edition 2024.
- Workspace dependencies:
  - `rusqlite` 0.43 with feature `bundled-sqlcipher-vendored-openssl` (ADR 0004, ADR 0010).
  - `zeroize` 1.9 (ADR 0010).
  - `tempfile` 3.27, for atomic creation, `0600` permissions and no-clobber rename.
  - `pbkdf2` 0.13 and `sha2` 0.11, for SQLCipher 4's KDF in Rust.
  - `getrandom` 0.4, for the salt.
  - `uuid` with `v7`, for `book_id` and the default currency's id.
  - `jiff` with `std` in the storage crate only, for the system clock.
  - `regex` (dev only), for the SQL check.
- Already in use: `rust_decimal`, `thiserror`, `icu_normalizer` (NFC for passphrases) and `proptest`.

**Spec:**
- Main specs: `specs/domain/DOM-PRICE.md`, `specs/domain/DOM-DATA-MODEL.md`, `specs/domain/DOM-BOOK.md` and `specs/nfr/NFR-SECURITY.md` (§1.1–1.2, §7.1, §9.3, §10).
- Also read: `docs/adr/0004`, `0005`, `0009`, `0010`, `docs/architecture.md`, `AGENTS.md` and the roadmap `docs/superpowers/plans/2026-12-05-roadmap.md`.

### Acceptance criteria in M2

| Spec | Done in M2 | Partly done in M2 (M3 finishes it) | Later |
|------|-----------|------------------------------------|-------|
| DOM-PRICE | AC2, AC3, AC5–AC14 | AC1 (the derived price; delete and undo are M3), AC15 (domain derivation; void and unvoid commands are M3) | AC4 (replace with undo, M3) |
| DOM-DATA-MODEL | AC1–AC7, AC12, AC13, AC15 | — | AC8–AC10, AC14 (checkpoints, history, compaction: M3); AC11 (the v1 fixture needs real history entries: M3); AC16 (e2e, M6) |
| DOM-BOOK | AC1–AC8, AC11–AC15, AC17 | AC10 (SQLite and foreign-key check; the domain-invariant check is M3) | AC9 (M3, needs commands), AC16 (M4) |
| NFR-SECURITY | AC22 | AC1, AC3 (storage side: NFC normalisation and the empty-passphrase rule) | the rest (M4–M6) |

The v1 fixture is committed in M3, together with the first real history rows. Format v1 hasn't been released before then, so nothing exists that it would have to match.

## Global Constraints

- **Domain purity:** `ocash-domain` stays pure. No new dependency, and no `jiff` `std` feature in it.
- **Storage dependencies:** the storage crate may depend only on `ocash-domain`, rusqlite and small crates. Never on Tauri or axum (`docs/architecture.md`).
- **Unsafe code:**
  - Both crates start with `#![forbid(unsafe_code)]`.
  - The storage crate copies the domain's lint header: `#![deny(clippy::float_arithmetic, clippy::float_cmp)]` and `#![warn(clippy::must_use_candidate, clippy::return_self_not_must_use)]`.
- **Decimals in storage:**
  - Decimal columns are TEXT in canonical form. Amounts and values have exactly their commodity's scale (`format_amount`). Prices use `format_price`.
  - SQL never does arithmetic, aggregation, `CAST`, `MIN`/`MAX` or numeric comparison on them (DOM-DATA-MODEL 1.3).
- **SQL location:** every SQL statement of the storage crate lives in `crates/ocash-storage-sqlite/src/sql/schema_v1.sql` or `crates/ocash-storage-sqlite/src/sql/queries.rs` (`pub(crate) const` strings). PRAGMA statements built in code are the only exception.
- **Timestamps** are stored as `YYYY-MM-DDTHH:MM:SS.mmmZ`.
  - A `Timestamp` with sub-millisecond precision is rejected with `StorageError::TimestampPrecision`; it is never silently truncated.
  - `SystemClock` returns timestamps truncated to milliseconds.
  - Dates are stored as `YYYY-MM-DD`.
- **Enumerations** are stored as the snake_case values listed in DOM-DATA-MODEL §2, mapped by exhaustive `match` in both directions.
- **Error codes:** every error enum has `pub fn code(&self) -> &'static str` with a stable dotted code.
  - Domain: `book.*`, `price.*`.
  - Storage: `storage.*`, `key.*`.
- **Error contents:** no error message contains an amount, price, name, description, passphrase or key. Paths are allowed (NFR-SECURITY 9.2).
- **Secrets:**
  - `Passphrase`, `RawKey` and `BookKey` hold their bytes in `zeroize::Zeroizing`.
  - They don't implement `Clone`, `Display` or `PartialEq`, and their `Debug` prints `[redacted]` (NFR-SECURITY 7.1).
  - The raw-key PRAGMA text is built in a `Zeroizing<String>`.
- **Connection order:** the connection is configured in DOM-DATA-MODEL §6 order, with one ruled exception. `PRAGMA locking_mode = EXCLUSIVE` is set right after `PRAGMA key` and before the first read.
  - Reason: §6 also requires that exclusive WAL needs no `-shm` file, and that only holds when exclusive mode is set before the first access.
  - Side effect: the lock is held from the validation read onward.
  - The final PRAGMA values are unchanged.
- **Read-only opening:** opening never writes to a file that it doesn't return as `Opened`. This covers `NotAnOcashBook`, `TooNew`, `NeedsMigration`, `NeedsKey`, `WrongKey` and `Damaged`. Validation happens before `journal_mode = WAL` and before the `clean_close` write.
- **Constants:**
  - `APPLICATION_ID = 0x4F43_4153`, `VMAX = 1`.
  - SQLCipher 4 KDF: PBKDF2-HMAC-SHA512, 256,000 iterations, 32-byte key, 16-byte salt taken from the first 16 bytes of the file.
  - Checkpoint interval 1,024 (the table is created in v1; it is filled in M3).
- **Tests:**
  - Test names that verify an acceptance criterion carry its id in snake case, for example `fn dom_price_ac5_…`.
  - Domain tests live in `crates/ocash-domain/tests/`, storage tests in `crates/ocash-storage-sqlite/tests/`.
  - Unit tests that need crate internals live in `#[cfg(test)] mod tests` beside the code.
- **Gate:** `just check` passes at the end of every task.
- **Commits:**
  - Messages start with the spec id and the criteria covered, for example `DOM-PRICE: lookup policies and candidates (AC5, AC6, AC7, AC8)`.
  - They end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
  - New dependencies are justified in the commit message (AGENTS.md §5.3).

## Review Focus

1. **Opening must not modify a file it rejects.** A plain SQLite file from another app, a `TooNew` book or a `NeedsMigration` book must stay byte-for-byte unchanged (no switch to WAL, no `clean_close` write). Tests are in Task 7.
2. **Reopening an encrypted book in the same process without the key.** If the book is reopened without the right key, the registry must not hand out the open book. In web mode, every session is one process, so this would be a login bypass. The registry returns the open book only when it is unencrypted or the supplied key matches. Without a key it returns `NeedsKey`. Test in Task 9.
3. **Sub-millisecond timestamps.** An `entered_at` with nanoseconds would round-trip differently. That makes `check_edit` report `EnteredAtChanged` and changes the canonical order, so storage must reject it. Test in Task 5.
4. **Transaction price when the amounts cancel out.** If ACME moves between two ACME accounts in one EUR transaction with non-zero values (Σ amount = 0), no price is recorded, and nothing panics or divides by zero. Test in Task 2.
5. **Passphrases with quotes, backslashes and non-ASCII characters** create and open books, and the passphrase text never reaches SQL. Test in Task 8.

---

### Task 1: Domain: new ids and book settings

**Files:**
- Modify: `crates/ocash-domain/src/ids.rs` (add `BookId` and `PriceId` to the macro invocations)
- Create: `crates/ocash-domain/src/book.rs`
- Modify: `crates/ocash-domain/src/lib.rs` (add `pub mod book;`)
- Test: `crates/ocash-domain/tests/book.rs`

**Interfaces:**
- Produces:
  - `BookId` and `PriceId`, with the same API as the other ids.
  - `BookName::parse(&str) -> Result<BookName, BookError>`, `as_str()`, and a redacted `Debug`. The rules are AccountName's: trimmed, 1–200 code points, no control characters.
  - `FiscalYearStart { month: u8, day: u8 }`:
    - `parse("MM-DD") -> Result<_, BookError>`, `Display` giving `MM-DD`, `Default` = `01-01`.
    - Months 01–12. Days valid in a non-leap year, so `02-29` is rejected.
  - `PricePolicy { NearestInTime (default), LatestOnOrBefore }`.
  - `StaleThresholds`:
    - `new(securities_days: u16, currencies_days: u16) -> Result<_, BookError>`, each 0–3650.
    - `securities_days()`, `currencies_days()`, `Default` = 7 / 3.
  - `BookSettings { pub default_currency: CommodityId, pub fiscal_year_start: FiscalYearStart, pub price_policy: PricePolicy, pub stale: StaleThresholds }`:
    - `BookSettings::new(default_currency) -> BookSettings` uses the defaults of DOM-BOOK rule 2.
    - `validate(&self, commodities: &HashMap<CommodityId, Commodity>) -> Result<(), BookError>`.
  - `BookError` codes: `book.invalid_name`, `book.invalid_fiscal_year_start`, `book.threshold_out_of_range`, `book.unknown_commodity`, `book.default_currency_not_a_currency`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn dom_book_rule2_defaults() {
    let s = BookSettings::new(eur().id());
    assert_eq!(s.fiscal_year_start.to_string(), "01-01");
    assert_eq!(s.price_policy, PricePolicy::NearestInTime);
    assert_eq!((s.stale.securities_days(), s.stale.currencies_days()), (7, 3));
}

#[test]
fn dom_book_ac14_fiscal_year_start_rejects_feb_29() {
    assert_eq!(FiscalYearStart::parse("02-29").unwrap_err().code(), "book.invalid_fiscal_year_start");
    for bad in ["13-01", "00-10", "04-31", "1-01", "01-1", "0101", ""] {
        assert!(FiscalYearStart::parse(bad).is_err(), "{bad}");
    }
    assert_eq!(FiscalYearStart::parse("02-28").unwrap().to_string(), "02-28");
    assert_eq!(FiscalYearStart::parse("12-31").unwrap().to_string(), "12-31");
}

#[test]
fn stale_thresholds_range() {
    assert!(StaleThresholds::new(3650, 0).is_ok());
    assert_eq!(StaleThresholds::new(3651, 3).unwrap_err().code(), "book.threshold_out_of_range");
}

#[test]
fn default_currency_must_be_a_known_currency() {
    let commodities: HashMap<_, _> = [eur(), acme()].into_iter().map(|c| (c.id(), c)).collect();
    assert!(BookSettings::new(eur().id()).validate(&commodities).is_ok());
    assert_eq!(BookSettings::new(acme().id()).validate(&commodities).unwrap_err().code(),
               "book.default_currency_not_a_currency");
    assert_eq!(BookSettings::new(usd().id()).validate(&commodities).unwrap_err().code(),
               "book.unknown_commodity");
}

#[test]
fn book_name_rules_and_redaction() {
    assert_eq!(BookName::parse("  Household ").unwrap().as_str(), "Household");
    assert!(BookName::parse("   ").is_err());
    assert!(BookName::parse(&"x".repeat(201)).is_err());
    assert!(BookName::parse("a\u{7}b").is_err());
    assert!(!format!("{:?}", BookName::parse("Household").unwrap()).contains("Household"));
}
```

- [ ] **Step 2: Run `cargo test -p ocash-domain --test book`.** Expected: it fails to compile, because the `book` module doesn't exist yet.
- [ ] **Step 3: Implement** `book.rs` and the two ids, following the Interfaces block. `BookName` reuses AccountName's checks through a shared private helper: move the check into `text.rs` as `pub(crate) fn check_name(text: &str) -> Option<String>`, which returns the trimmed name or `None`.
- [ ] **Step 4: Run `cargo test -p ocash-domain`.** Expected: every test passes, including the 60 existing ones.
- [ ] **Step 5: Run `just check`, then commit:** `DOM-BOOK: book name and settings (AC14)`.

---

### Task 2: Domain: prices and transaction prices

**Files:**
- Modify: `crates/ocash-domain/src/money/rounding.rs` (add `round_significant`)
- Create: `crates/ocash-domain/src/price/mod.rs` (`PriceError`, re-exports), `crates/ocash-domain/src/price/model.rs`, `crates/ocash-domain/src/price/derive.rs`
- Modify: `crates/ocash-domain/src/lib.rs` (`pub mod price;`)
- Modify: `crates/ocash-domain/tests/common/mod.rs` (add `pid` and `price` helpers)
- Test: `crates/ocash-domain/tests/price.rs`

**Interfaces:**
- Consumes:
  - `Transaction` and `TransactionContext` (M1).
  - `significant_digits` and `parse_price` from `money::canonical`.
- Produces:
  - `pub fn round_significant(value: Decimal, digits: u32, rule: RoundingRule) -> Decimal` in `money`. It returns the value with trailing zeros removed. When the value has more than 16 integer digits, it rounds at integer positions: divide by 10^k, round to scale 0, multiply back.
  - `pub const PRICE_DIGITS: u32 = 16`.
  - `PriceSource { User, Transaction, Import, Online }`.
  - `Price { pub id: PriceId, pub commodity: CommodityId, pub currency: CommodityId, pub date: Date, pub value: Decimal, pub source: PriceSource, pub transaction: Option<TransactionId>, pub entered_at: Timestamp }`. Its `Debug` redacts `value`.
  - `pub fn validate_price(price: &Price, commodities: &HashMap<CommodityId, Commodity>) -> Result<(), Vec<PriceError>>`. It collects every violation.
  - `TransactionPrice { pub commodity: CommodityId, pub currency: CommodityId, pub date: Date, pub value: Decimal }`, with a redacted `Debug`.
  - `pub fn transaction_prices(txn: &Transaction, ctx: &impl TransactionContext) -> Result<Vec<TransactionPrice>, PriceError>`. Results are sorted by commodity id.
  - `Price::from_transaction(id: PriceId, txn: &Transaction, tp: &TransactionPrice) -> Price`:
    - `source = Transaction`, `transaction = Some(txn.id)`.
    - `entered_at = txn.entered_at`. **This is a ruling:** rule 9.5 orders same-date `Transaction` prices by the transaction's canonical order. All of them share `date = post_date`, so ordering by (`entered_at`, transaction id) is exactly that canonical order. `entered_at` can't change on edit (DOM-TRANSACTION), so the derived value is stable.
  - `PriceError` codes:
    - `price.not_positive`, `price.same_commodity`, `price.currency_not_a_currency`, `price.unknown_commodity`.
    - `price.date_out_of_range` (1900-01-01 to 9999-12-31).
    - `price.too_many_digits` (more than 28 significant digits).
    - `price.transaction_link` (`transaction` must be present exactly when `source = Transaction`).
    - `price.unknown_account`.
    - `price.overflow`.
- The derivation rule follows DOM-PRICE rule 4, with these specifics:
  - Group splits by the commodity *K* of their account, skipping *K* = transaction currency.
  - Keep only splits where both `value` and `amount` are non-zero.
  - If either sum is zero, there is no price for that *K* (Review Focus 4).
  - Otherwise the price is `round_significant(|Σv| / |Σa|, 16, HalfEven)`, computed with `checked_div`. An overflow returns `PriceError::Overflow`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn round_significant_examples() {
    use RoundingRule::HalfEven;
    assert_eq!(round_significant(dec!(100) / dec!(3), 16, HalfEven).to_string(), "33.33333333333333");
    assert_eq!(round_significant(dec!(2) / dec!(3), 16, HalfEven).to_string(), "0.6666666666666667");
    assert_eq!(round_significant(dec!(0.920000), 16, HalfEven).to_string(), "0.92");
    assert_eq!(round_significant(dec!(12345678901234567890), 16, HalfEven).to_string(), "12345678901234570000");
    assert_eq!(round_significant(dec!(0.00000000000000000012345), 3, HalfEven).to_string(), "0.000000000000000000123");
}

#[test]
fn dom_price_ac1_currency_transfer_records_usd_eur_price() {
    let (tree, commodities) = fixture();
    let ctx = Catalog { tree: &tree, commodities: &commodities };
    // 920.00 EUR out of Checking, 1000.00 USD into Savings US, transaction currency EUR
    let t = txn(1, &eur(), vec![split(1, 1, dec!(-920.00), dec!(-920.00)),
                                split(2, 3, dec!(920.00), dec!(1000.00))]);
    let prices = transaction_prices(&t, &ctx).unwrap();
    assert_eq!(prices.len(), 1);
    assert_eq!((prices[0].commodity, prices[0].currency, prices[0].date), (usd().id(), eur().id(), date(2026, 3, 1)));
    assert_eq!(prices[0].value.to_string(), "0.92");
    let p = Price::from_transaction(pid(9), &t, &prices[0]);
    assert_eq!((p.source, p.transaction, p.entered_at), (PriceSource::Transaction, Some(t.id), t.entered_at));
}

#[test]
fn dom_price_ac2_sixteen_significant_digits() {
    // buy 3.0000 ACME for 100.00 EUR from Brokerage cash
    let t = txn(1, &eur(), vec![split(1, 4, dec!(100.00), dec!(3.0000)),
                                split(2, 5, dec!(-100.00), dec!(-100.00))]);
    assert_eq!(derive(&t)[0].value.to_string(), "33.33333333333333");
}

#[test]
fn dom_price_ac3_stock_split_records_no_price() {
    let t = txn(1, &eur(), vec![split(1, 4, dec!(0.00), dec!(5.0000)),
                                split(2, 4, dec!(0.00), dec!(0.0000))]);
    assert!(derive(&t).is_empty());
}

#[test]
fn amounts_cancelling_out_record_no_price() {
    // a second ACME account 8 moves 2 shares out of account 4 and in to account 8, with
    // values ±50.00; Σ amount = 0
    let t = /* splits: (4: -50.00, -2.0000), (8: 50.00, 2.0000) over a fixture extended by account 8 (ACME) */;
    assert!(derive_with_account8(&t).is_empty());
}

#[test]
fn dom_price_ac15_voided_transaction_has_no_price_and_unvoid_restores_it() {
    let t = /* the AC1 transfer */;
    let voided = void(&t, "duplicate", ts(100)).unwrap();
    assert!(derive(&voided).is_empty());
    assert_eq!(derive(&unvoid(&voided).unwrap())[0].value.to_string(), "0.92");
}

#[test]
fn dom_price_ac14_invalid_prices_rejected() {
    let commodities: HashMap<_, _> = [eur(), usd(), acme()].into_iter().map(|c| (c.id(), c)).collect();
    let code = |p: Price| validate_price(&p, &commodities).unwrap_err()[0].code();
    assert_eq!(code(price(1, &acme(), &eur(), date(2026, 3, 1), dec!(0), PriceSource::User)), "price.not_positive");
    assert_eq!(code(price(1, &acme(), &eur(), date(2026, 3, 1), dec!(-1), PriceSource::User)), "price.not_positive");
    assert_eq!(code(price(1, &eur(), &eur(), date(2026, 3, 1), dec!(1), PriceSource::User)), "price.same_commodity");
    assert_eq!(code(price(1, &eur(), &acme(), date(2026, 3, 1), dec!(1), PriceSource::User)), "price.currency_not_a_currency");
    let mut linked = price(1, &acme(), &eur(), date(2026, 3, 1), dec!(1), PriceSource::User);
    linked.transaction = Some(tid(1));
    assert_eq!(code(linked), "price.transaction_link");
    assert!(validate_price(&price(1, &acme(), &eur(), date(2026, 3, 1), dec!(101.5), PriceSource::User), &commodities).is_ok());
}
```

Helpers to add to `tests/common/mod.rs`:
- `pid(n: u128) -> PriceId`.
- `price(n: u128, commodity: &Commodity, currency: &Commodity, d: Date, value: Decimal, source: PriceSource) -> Price`. It sets `entered_at = ts(n as i64)`, and `transaction = Some(tid(n))` only when the source is `Transaction`.

`derive` in `tests/price.rs` wraps `transaction_prices` with the M1 `fixture()` catalog. Write the two commented test bodies out in full.

- [ ] **Step 2: Run `cargo test -p ocash-domain --test price`.** Expected: it fails to compile.
- [ ] **Step 3: Implement** `round_significant`, `Price`, `validate_price`, `transaction_prices` and `Price::from_transaction`, following the Interfaces block.
- [ ] **Step 4: Run `cargo test -p ocash-domain`.** Expected: every test passes.
- [ ] **Step 5: Run `just check`, then commit:** `DOM-PRICE: price model and transaction prices (AC1 partly, AC2, AC3, AC14, AC15 partly)`.

---

### Task 3: Domain: price lookup

**Files:**
- Create: `crates/ocash-domain/src/price/lookup.rs`
- Test: `crates/ocash-domain/tests/price_lookup.rs`

**Interfaces:**
- Consumes: `Price`, `PriceSource`, `BookSettings`, `PricePolicy`, `round_significant`.
- Produces:
  - `PriceTable::new(prices: Vec<Price>, commodities: HashMap<CommodityId, Commodity>, settings: BookSettings) -> PriceTable`. It owns its data and indexes prices by unordered commodity pair.
  - `PriceUse { pub id: PriceId, pub date: Date, pub inverse: bool }`.
  - `Rate { pub value: Decimal, pub prices_used: Vec<PriceUse>, pub stale: bool }`. Its `Debug` redacts `value`.
  - `PriceLookup { Found(Rate), Missing }`.
  - `PriceTable::price_at(&self, commodity: CommodityId, currency: CommodityId, date: Date, policy: PricePolicy) -> PriceLookup`.
- **Algorithm (DOM-PRICE rules 6–11):**
  - **Identity:** the rate is exactly `1`, with no prices used and `stale = false`.
  - **Candidates:**
    - Direct prices `commodity → currency`.
    - Inverse prices `currency → commodity`, with rate `round_significant(1 / value, 16, HalfEven)`.
    - `LatestOnOrBefore` keeps only candidates dated on or before `date`.
  - **Ranking:** order the candidates by:
    1. distance in days, ascending;
    2. date, ascending;
    3. direct before inverse;
    4. source rank (`User` 0, `Transaction` 1, `Import` 2, `Online` 3);
    5. `entered_at`, descending;
    6. transaction id, descending.
  - **Intermediate currency** (only when there is no direct or inverse candidate):
    - Gather every price that links `commodity` to some currency *M* other than `currency`. It may be direct (`commodity → M`) or inverse (`M → commodity`, where *M* is a currency).
    - Rank them by the same key. *M* is the other side of the best one.
    - If two candidates tie on every key, prefer `settings.default_currency`, then the lower ISO symbol.
    - The result is `price_at(commodity, M)` × `price_at(M, currency)`, each using direct and inverse candidates only, then `round_significant(…, 16, HalfEven)`.
    - It is `Missing` if either part is missing. Nothing else is tried.
  - **Stale:** a price used is stale when `|price.date − date|` in days is greater than the threshold. The threshold is `currencies_days` if both sides of the stored price are currencies, otherwise `securities_days`. A rate is stale if any price it used is stale.

- [ ] **Step 1: Write the failing tests**

```rust
fn table(prices: Vec<Price>) -> PriceTable {
    let commodities = [eur(), usd(), acme(), bhd()].into_iter().map(|c| (c.id(), c)).collect();
    PriceTable::new(prices, commodities, BookSettings::new(eur().id()))
}
fn rate(t: &PriceTable, c: &Commodity, cur: &Commodity, d: Date, p: PricePolicy) -> Rate {
    match t.price_at(c.id(), cur.id(), d, p) { PriceLookup::Found(r) => r, PriceLookup::Missing => panic!("missing") }
}
use PriceSource::*; use PricePolicy::*;

#[test]
fn identity_rate_is_one() {
    let r = rate(&table(vec![]), &eur(), &eur(), date(2026, 3, 1), NearestInTime);
    assert_eq!((r.value, r.prices_used.len(), r.stale), (dec!(1), 0, false));
}

#[test]
fn dom_price_ac5_policies() {
    let t = table(vec![price(1, &acme(), &eur(), date(2026, 3, 1), dec!(100), User),
                       price(2, &acme(), &eur(), date(2026, 3, 10), dec!(110), User)]);
    assert_eq!(rate(&t, &acme(), &eur(), date(2026, 3, 4), NearestInTime).value, dec!(100));
    assert_eq!(rate(&t, &acme(), &eur(), date(2026, 3, 8), NearestInTime).value, dec!(110));
    assert_eq!(rate(&t, &acme(), &eur(), date(2026, 3, 8), LatestOnOrBefore).value, dec!(100));
    assert!(matches!(t.price_at(acme().id(), eur().id(), date(2026, 2, 28), LatestOnOrBefore), PriceLookup::Missing));
}

#[test]
fn dom_price_ac6_distance_tie_takes_earlier_date() {
    let t = table(vec![price(1, &acme(), &eur(), date(2026, 3, 1), dec!(100), User),
                       price(2, &acme(), &eur(), date(2026, 3, 7), dec!(110), User)]);
    let r = rate(&t, &acme(), &eur(), date(2026, 3, 4), NearestInTime);
    assert_eq!((r.value, r.prices_used[0].date), (dec!(100), date(2026, 3, 1)));
}

#[test]
fn dom_price_ac7_inverse_price() {
    let t = table(vec![price(1, &eur(), &usd(), date(2026, 3, 1), dec!(1.25), User)]);
    let r = rate(&t, &usd(), &eur(), date(2026, 3, 1), NearestInTime);
    assert_eq!((r.value, r.prices_used[0].inverse), (dec!(0.8), true));
}

#[test]
fn dom_price_ac8_user_price_beats_transaction_price() {
    let t = table(vec![price(1, &acme(), &eur(), date(2026, 3, 1), dec!(100), Transaction),
                       price(2, &acme(), &eur(), date(2026, 3, 1), dec!(105), User)]);
    assert_eq!(rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime).value, dec!(105));
}

#[test]
fn direct_beats_inverse_on_the_same_date_and_later_transaction_wins() {
    let t = table(vec![price(1, &eur(), &usd(), date(2026, 3, 1), dec!(1.25), User),
                       price(2, &usd(), &eur(), date(2026, 3, 1), dec!(0.81), Import)]);
    assert_eq!(rate(&t, &usd(), &eur(), date(2026, 3, 1), NearestInTime).value, dec!(0.81));
    let t = table(vec![price(5, &acme(), &eur(), date(2026, 3, 1), dec!(100), Transaction),
                       price(6, &acme(), &eur(), date(2026, 3, 1), dec!(101), Transaction)]);
    assert_eq!(rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime).value, dec!(101)); // later entered_at
}

#[test]
fn one_intermediate_currency_only() {
    let t = table(vec![price(1, &acme(), &usd(), date(2026, 3, 1), dec!(50), User),
                       price(2, &usd(), &eur(), date(2026, 3, 1), dec!(0.92), User)]);
    let r = rate(&t, &acme(), &eur(), date(2026, 3, 1), NearestInTime);
    assert_eq!((r.value, r.prices_used.len()), (dec!(46.00), 2));
    // ACME→USD, USD→BHD, BHD→EUR would need two intermediates: missing
    let t = table(vec![price(1, &acme(), &usd(), date(2026, 3, 1), dec!(50), User),
                       price(2, &usd(), &bhd(), date(2026, 3, 1), dec!(0.38), User),
                       price(3, &bhd(), &eur(), date(2026, 3, 1), dec!(2.4), User)]);
    assert!(matches!(t.price_at(acme().id(), eur().id(), date(2026, 3, 1), NearestInTime), PriceLookup::Missing));
}

#[test]
fn stale_thresholds_by_kind() {
    let t = table(vec![price(1, &usd(), &eur(), date(2026, 3, 1), dec!(0.9), User),
                       price(2, &acme(), &eur(), date(2026, 3, 1), dec!(100), User)]);
    assert!(!rate(&t, &usd(), &eur(), date(2026, 3, 4), NearestInTime).stale);   // 3 days: currency limit
    assert!(rate(&t, &usd(), &eur(), date(2026, 3, 5), NearestInTime).stale);
    assert!(!rate(&t, &acme(), &eur(), date(2026, 3, 8), NearestInTime).stale);  // 7 days: security limit
    assert!(rate(&t, &acme(), &eur(), date(2026, 3, 9), NearestInTime).stale);
}
```

`dec!(46.00) == dec!(46)` holds for `Decimal`'s `PartialEq`, so the comparison doesn't depend on the scale.

- [ ] **Step 2: Run `cargo test -p ocash-domain --test price_lookup`.** Expected: it fails to compile.
- [ ] **Step 3: Implement** `lookup.rs`, following the Interfaces block. The ranking is one key function used by both the direct lookup and the choice of *M*.
- [ ] **Step 4: Run `cargo test -p ocash-domain`.** Expected: every test passes.
- [ ] **Step 5: Run `just check`, then commit:** `DOM-PRICE: price lookup (AC5, AC6, AC7, AC8)`.

---

### Task 4: Domain: valuation and aggregates

**Files:**
- Create: `crates/ocash-domain/src/price/valuation.rs`
- Modify: `specs/domain/DOM-PRICE.md` (add an Open question, see Step 6)
- Test: `crates/ocash-domain/tests/valuation.rs`

**Interfaces:**
- Consumes: `PriceTable`, `PriceLookup`, `Rate`, `PriceUse`, `Money`, `exact_add`, `round`.
- Produces:
  - `ValuationStatus { Exact, Converted, Stale, Missing }`. It derives `Ord` in that order, so "worst" is `max`.
  - `Valuation { pub status: ValuationStatus, pub amount: Option<Money>, pub prices_used: Vec<PriceUse> }`.
  - `PriceTable::value_of(&self, money: Money, target: CommodityId, date: Date, policy: PricePolicy) -> Result<Valuation, PriceError>`:
    - The amount is `round(money.amount × rate, target.scale, HalfEven)`, computed with `checked_mul`.
    - Errors: `price.unknown_commodity` (target unknown), `price.currency_not_a_currency` (target is not a currency), `price.overflow`.
  - `AggregateValuation { pub status: ValuationStatus, pub known: Money, pub unconverted: Vec<Money>, pub prices_used: Vec<PriceUse> }`, with `pub fn is_incomplete(&self) -> bool` (status is `Missing`):
    - `unconverted` is sorted by commodity id.
    - `prices_used` is de-duplicated by id, in first-use order.
  - `PriceTable::value_total(&self, items: impl IntoIterator<Item = Money>, target: CommodityId, date: Date, policy: PricePolicy) -> Result<AggregateValuation, PriceError>`:
    - It groups by commodity with `exact_add`, converts each group once, then adds the converted amounts with `exact_add` (DOM-PRICE rule 13).
    - A group of zero still needs a price. That is the literal reading of rule 13 ("never counted as zero"), and Step 6 raises the question.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn exact_valuation_needs_no_price() {
    let v = table(vec![]).value_of(Money::new(dec!(12.34), eur().id()), eur().id(), date(2026, 3, 1), NearestInTime).unwrap();
    assert_eq!((v.status, v.amount.unwrap().amount(), v.prices_used.len()), (ValuationStatus::Exact, dec!(12.34), 0));
}

#[test]
fn dom_price_ac9_converted_through_usd() {
    let t = table(vec![price(1, &acme(), &usd(), date(2026, 3, 1), dec!(50), User),
                       price(2, &usd(), &eur(), date(2026, 3, 1), dec!(0.92), User)]);
    let v = t.value_of(Money::new(dec!(10.0000), acme().id()), eur().id(), date(2026, 3, 1), NearestInTime).unwrap();
    assert_eq!(v.status, ValuationStatus::Converted);
    assert_eq!(format_amount(v.amount.unwrap().amount(), eur().scale()).unwrap(), "460.00");
    assert_eq!(v.prices_used.iter().map(|u| u.id).collect::<Vec<_>>(), vec![pid(1), pid(2)]);
}

#[test]
fn dom_price_ac10_missing_has_no_amount() {
    let v = table(vec![]).value_of(Money::new(dec!(10.0000), acme().id()), eur().id(), date(2026, 3, 1), NearestInTime).unwrap();
    assert_eq!((v.status, v.amount), (ValuationStatus::Missing, None));
}

#[test]
fn dom_price_ac11_stale_still_computed() {
    let t = table(vec![price(1, &acme(), &eur(), date(2026, 3, 1), dec!(100), User)]);
    let v = t.value_of(Money::new(dec!(1.0000), acme().id()), eur().id(), date(2026, 3, 31), NearestInTime).unwrap();
    assert_eq!(v.status, ValuationStatus::Stale);
    assert_eq!(v.amount.unwrap().amount(), dec!(100.00));
    assert_eq!(v.prices_used[0].date, date(2026, 3, 1));
}

#[test]
fn dom_price_ac12_incomplete_aggregate() {
    let xyz = Commodity::security(cid(11), "OTC", "XYZ", "Xyz", 4).unwrap();
    let t = table_with(vec![price(1, &usd(), &eur(), date(2026, 3, 1), dec!(0.9), User)], &[xyz.clone()]);
    let a = t.value_total([Money::new(dec!(100.00), eur().id()), Money::new(dec!(50.00), usd().id()),
                           Money::new(dec!(10.0000), xyz.id())], eur().id(), date(2026, 3, 1), NearestInTime).unwrap();
    assert!(a.is_incomplete());
    assert_eq!(format_amount(a.known.amount(), eur().scale()).unwrap(), "145.00");
    assert_eq!(a.unconverted, vec![Money::new(dec!(10.0000), xyz.id())]);
}

#[test]
fn dom_price_ac13_group_then_convert_then_round() {
    let t = table(vec![price(1, &bhd(), &eur(), date(2026, 3, 1), dec!(1), User)]);
    let a = t.value_total([Money::new(dec!(0.005), bhd().id()), Money::new(dec!(0.005), bhd().id())],
                          eur().id(), date(2026, 3, 1), NearestInTime).unwrap();
    assert_eq!(format_amount(a.known.amount(), eur().scale()).unwrap(), "0.01");
}

#[test]
fn target_must_be_a_currency() {
    let e = table(vec![]).value_of(Money::new(dec!(1.00), eur().id()), acme().id(), date(2026, 3, 1), NearestInTime).unwrap_err();
    assert_eq!(e.code(), "price.currency_not_a_currency");
}
```

`table_with(prices, extra_commodities)` is a variant of the Task 3 helper. Move both helpers into `tests/common/mod.rs`.

- [ ] **Step 2: Run `cargo test -p ocash-domain --test valuation`.** Expected: it fails to compile.
- [ ] **Step 3: Implement** `valuation.rs`, following the Interfaces block.
- [ ] **Step 4: Run `cargo test -p ocash-domain`.** Expected: every test passes.
- [ ] **Step 5: Run `just check`, then commit:** `DOM-PRICE: valuation and aggregates (AC9, AC10, AC11, AC12, AC13)`.
- [ ] **Step 6: Add Open question 1 to DOM-PRICE.** The status stays `accepted`, as with DOM-MONEY's question. Wording:

  > "**Zero holdings without a price.** Rule 13 says a missing part is never counted as zero. Should a commodity whose grouped amount is exactly zero (e.g. all ACME shares sold) still make an aggregate incomplete when it has no price? The amount is zero whatever the rate. (Proposal: no. A zero group is converted to zero with status `Exact` and doesn't need a price. Until decided, the implementation follows the literal rule.)"

  Commit as `DOM-PRICE: open question on zero holdings without a price`.

---

### Task 5: Storage crate, codecs and errors

**Files:**
- Modify: `Cargo.toml`:
  - Add the workspace member `crates/ocash-storage-sqlite`.
  - Add `version = "0.1.0"` to `[workspace.package]`, and set `version.workspace = true` in both crates.
  - New workspace dependencies:
    - `rusqlite = { version = "0.43", features = ["bundled-sqlcipher-vendored-openssl"] }`
    - `zeroize = "1.9"`
    - `tempfile = "3.27"`
    - `pbkdf2 = "0.13"`
    - `sha2 = "0.11"`
    - `getrandom = "0.4"`
    - `regex = "1"`
    - `uuid` with features `["v7"]` in the storage crate only
  - `[profile.dev.package."*"] opt-level = 2`. Without it, the debug-build PBKDF2 (256,000 rounds) takes seconds per test.
- Create: `crates/ocash-storage-sqlite/Cargo.toml`, `crates/ocash-storage-sqlite/src/lib.rs`, `crates/ocash-storage-sqlite/src/error.rs`, `crates/ocash-storage-sqlite/src/clock.rs`, `crates/ocash-storage-sqlite/src/codec.rs`
- Modify: `deny.toml`, only if `cargo deny check` reports a licence outside the allow-list. List the crate and licence in the commit message.
- Test: `crates/ocash-storage-sqlite/tests/codec.rs`

**Interfaces:**
- Produces:
  - `StorageError`, a `thiserror` enum. Its codes:
    - `storage.sqlite`: wraps the rusqlite error, which is kept as a source. Its message carries the SQLite error code only.
    - `storage.io`: wraps `std::io::Error`.
    - `storage.already_exists { path }`.
    - `storage.constraint`: a SQLite constraint violation.
    - `storage.corrupt_row { table: &'static str, column: &'static str }`: a stored value doesn't decode.
    - `storage.not_found`.
    - `storage.timestamp_precision`.
    - `storage.invalid_input`: a domain value that can't be stored, for example a decimal that doesn't fit its scale.
    - `storage.migration_failed { backup: PathBuf }`.
    - `storage.wrong_state`: a book used after close.
  - `pub trait Clock: Send + Sync { fn now(&self) -> Timestamp; }`, `pub struct SystemClock;`, where `now()` returns UTC truncated to whole milliseconds.
  - In `codec` (pub(crate), but re-exported under `#[doc(hidden)] pub mod codec` so the integration tests can reach it):
    - `format_timestamp(Timestamp) -> Result<String, StorageError>` and `parse_timestamp(&str) -> Option<Timestamp>`.
    - `format_date(Date) -> String` and `parse_date(&str) -> Option<Date>`.
    - `class_to_text` / `class_from_text`, and the same pairs for `kind`, `reconcile_state`, `price_source` and `price_policy`.
    - `parse_amount_column` and `parse_price_column`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn timestamps_are_utc_millis_and_sort_as_text() {
    let t: Timestamp = "2026-11-28T13:05:00.120Z".parse().unwrap();
    assert_eq!(codec::format_timestamp(t).unwrap(), "2026-11-28T13:05:00.120Z");
    assert_eq!(codec::parse_timestamp("2026-11-28T13:05:00.120Z"), Some(t));
    assert_eq!(codec::format_timestamp(Timestamp::from_second(0).unwrap()).unwrap(), "1970-01-01T00:00:00.000Z");
}

#[test]
fn sub_millisecond_timestamps_are_rejected() {
    let t = Timestamp::new(0, 1_500).unwrap(); // 1.5 µs
    assert_eq!(codec::format_timestamp(t).unwrap_err().code(), "storage.timestamp_precision");
}

#[test]
fn system_clock_has_millisecond_precision() {
    assert_eq!(SystemClock.now().subsec_nanosecond() % 1_000_000, 0);
}

#[test]
fn enums_round_trip_as_snake_case() {
    for k in [AccountKind::CreditCard, AccountKind::OpeningBalance] {
        assert_eq!(codec::kind_from_text(codec::kind_to_text(k)), Some(k));
    }
    assert_eq!(codec::kind_to_text(AccountKind::CreditCard), "credit_card");
    assert_eq!(codec::reconcile_state_to_text(&ReconcileState::NotReconciled), "not_reconciled");
    assert_eq!(codec::price_policy_to_text(PricePolicy::LatestOnOrBefore), "latest_on_or_before");
    assert_eq!(codec::kind_from_text("done"), None);
}

#[test]
fn dates_round_trip() {
    assert_eq!(codec::format_date(jiff::civil::date(1900, 1, 1)), "1900-01-01");
    assert_eq!(codec::parse_date("9999-12-31"), Some(jiff::civil::date(9999, 12, 31)));
    assert_eq!(codec::parse_date("2026-2-1"), None);
}
```

- [ ] **Step 2: Run `cargo test -p ocash-storage-sqlite --test codec`.** Expected: it fails to compile. The first build compiles SQLCipher and OpenSSL, which takes several minutes. `perl`, `make` and a C compiler are needed; all three are present locally.
- [ ] **Step 3: Implement** `error.rs`, `clock.rs` and `codec.rs`. Timestamps are formatted with jiff's `strftime("%Y-%m-%dT%H:%M:%S%.3fZ")` on the UTC zoned value. `parse_timestamp` accepts only that exact shape: 24 characters, ending in `Z`.
- [ ] **Step 4: Run `cargo test -p ocash-storage-sqlite`, then `just check`.** Expected: both pass, and `cargo deny` reports `licenses ok`.
- [ ] **Step 5: Commit:** `DOM-DATA-MODEL: storage crate, codecs and errors (§1.2–1.6)`. The message lists each new dependency with a one-line reason.

**CI note:** the Windows job builds the vendored OpenSSL, which needs Perl. GitHub's Windows runners include Strawberry Perl. There's no remote yet, so this can't be verified locally. The task description should mention it.

---

### Task 6: Schema v1, migrations runner and the SQL check

**Files:**
- Create:
  - `crates/ocash-storage-sqlite/src/sql/schema_v1.sql`
  - `crates/ocash-storage-sqlite/src/sql/queries.rs` (starts empty)
  - `crates/ocash-storage-sqlite/src/sql/mod.rs`
  - `crates/ocash-storage-sqlite/src/schema.rs`
- Test: `crates/ocash-storage-sqlite/tests/schema.rs` and `crates/ocash-storage-sqlite/tests/sql_check.rs`

**Interfaces:**
- Produces:
  - `pub(crate) struct Migration { pub to: u32, pub history: HistoryStates, pub apply: fn(&rusqlite::Transaction<'_>) -> Result<(), StorageError> }` and `pub(crate) enum HistoryStates { Unaffected, Transformed }`. Each step has to declare one or the other (DOM-DATA-MODEL 5.3).
  - `pub(crate) struct Schema { pub create: &'static str, pub migrations: &'static [Migration] }`, with `fn vmax(&self) -> u32` returning `1 + migrations.len()`. `pub(crate) const SCHEMA: Schema` has no migrations. Re-export `pub const VMAX: u32 = 1;` and assert it equals `SCHEMA.vmax()` in a unit test.
  - `pub(crate) fn create_schema(tx: &rusqlite::Transaction<'_>, schema: &Schema) -> Result<(), StorageError>`. It runs `schema.create`, then sets `application_id` and `user_version = schema.vmax()`.
  - `pub(crate) fn run_migrations(conn: &mut rusqlite::Connection, schema: &Schema, from: u32) -> Result<(), StorageError>`. It runs all steps from `from` to `vmax` in **one** SQL transaction, sets `user_version` inside that transaction, and rolls everything back on any error.
  - `#[doc(hidden)] pub fn apply_schema_for_tests(conn: &mut rusqlite::Connection) -> Result<(), StorageError>`, used by the integration tests on an in-memory database.
- **DDL rules** (the tables themselves come from DOM-DATA-MODEL §2):
  - Every table is `STRICT`, with columns in the spec's order.
  - The derived `account_checkpoint (account_id, ordinal, txn_id, split_id, balance)`:
    - primary key (`account_id`, `ordinal`);
    - FK `account_id → account(id) ON DELETE CASCADE`;
    - no FKs on `txn_id` or `split_id`, because it's a cache that M3 invalidates.
  - **CHECKs for "present exactly when":**
    - `(void_reason IS NULL) = (voided_at IS NULL)`
    - `(void_value IS NULL) = (void_amount IS NULL)`
    - `(reconcile_state = 'reconciled') = (reconciled_on IS NOT NULL)`
    - `(source = 'transaction') = (txn_id IS NOT NULL)`
    - both statement date/balance pairs
  - **Other CHECKs:**
    - Booleans `IN (0, 1)`.
    - Enumerations `IN (…)`.
    - `origin IN ('desktop','web','system') OR origin GLOB 'import:?*'`.
    - `post_date BETWEEN '1900-01-01' AND '9999-12-31'`. This is a text comparison on a date, which is allowed.
    - `fiscal_year_start GLOB '[01][0-9]-[0-3][0-9]' AND fiscal_year_start <> '02-29'`.
    - Thresholds `BETWEEN 0 AND 3650`.
    - `scale BETWEEN 0 AND 18`.
    - `id = 1` for both single-row tables.
  - **No CHECK on any decimal column.** That would be a numeric comparison; the domain enforces those rules.
  - **Indexes:**
    - `account (parent_id, name_key)` UNIQUE.
    - `account (name_key) WHERE parent_id IS NULL` UNIQUE.
    - `account (commodity_id) WHERE kind = 'opening_balance'` UNIQUE.
    - `txn (post_date, entered_at, id)`.
    - `split (txn_id, position)` UNIQUE.
    - `split (account_id, ord_post_date, ord_entered_at, txn_id)`.
    - `price (commodity_id, currency_id, date, source) WHERE source IN ('user','import','online')` UNIQUE.
    - `price (commodity_id, currency_id, date)`.
    - `price (txn_id)`.
    - `history_entry (recorded_at)`.
    - `history_entry (target_seq)`.
    - `history_change (entity_type, entity_id, entry_seq)`.
  - **Foreign keys:**
    - `split.txn_id` is the only `ON DELETE CASCADE` (besides the checkpoint table).
    - `price.txn_id` stays restrictive, so a transaction can't be deleted while its derived prices exist. M3 deletes those prices first and records the change in the history.

- [ ] **Step 1: Write the failing tests**

```rust
// tests/schema.rs — an in-memory database with the schema applied
const TABLES: &[(&str, &[&str])] = &[
    ("book_meta", &["id", "book_id", "name", "created_at", "created_with", "clean_close", "history_floor_seq"]),
    ("book_settings", &["id", "default_currency_id", "fiscal_year_start", "price_policy",
                        "stale_threshold_securities_days", "stale_threshold_currencies_days"]),
    ("commodity", &["id", "namespace", "symbol", "symbol_key", "name", "scale"]),
    ("account", &["id", "parent_id", "name", "name_key", "class", "kind", "commodity_id", "placeholder", "hidden",
                  "code", "description", "notes", "last_statement_date", "last_statement_balance",
                  "pending_statement_date", "pending_statement_balance"]),
    ("txn", &["id", "currency_id", "post_date", "entered_at", "number", "description", "notes", "void_reason", "voided_at"]),
    ("split", &["id", "txn_id", "position", "account_id", "value", "amount", "memo", "action", "reconcile_state",
                "reconciled_on", "void_value", "void_amount", "ord_post_date", "ord_entered_at"]),
    ("price", &["id", "commodity_id", "currency_id", "date", "value", "source", "txn_id", "entered_at"]),
    ("history_entry", &["seq", "id", "recorded_at", "kind", "command", "origin", "summary_key", "summary_params", "target_seq"]),
    ("history_change", &["entry_seq", "position", "entity_type", "entity_id", "before", "after"]),
    ("account_checkpoint", &["account_id", "ordinal", "txn_id", "split_id", "balance"]),
];

#[test]
fn every_table_is_strict_with_the_spec_columns() { /* PRAGMA table_list → strict = 1; pragma_table_info names == TABLES */ }

#[test]
fn dom_data_model_ac3_sqlite_rejects_wrong_types_unknown_accounts_and_unknown_states() {
    // seed one commodity, account, txn with valid rows (helper `seed_minimal`), then each of these fails:
    //   INSERT split with value = 10 (INTEGER)        → constraint/datatype error
    //   INSERT split with account_id = <unknown uuid> → FOREIGN KEY constraint failed
    //   INSERT split with reconcile_state = 'done'    → CHECK constraint failed
}

#[test]
fn dom_data_model_ac4_unique_indexes() {
    // top-level "Cash" (name_key "cash") then "cash" (name_key "cash") → second rejected
    // two kind='opening_balance' accounts with the EUR commodity_id    → second rejected
    // children named "cash" under two different parents                → both accepted
}

#[test]
fn present_exactly_when_checks() { /* void_reason without voided_at rejected; source 'user' with txn_id rejected */ }
```

```rust
// tests/sql_check.rs
const DECIMAL_COLUMNS: &[&str] = &["value", "amount", "void_value", "void_amount", "balance",
                                   "last_statement_balance", "pending_statement_balance"];

#[test]
fn dom_data_model_ac6_no_sql_arithmetic_on_decimal_columns() {
    // Scan src/sql/schema_v1.sql and every string literal in src/sql/queries.rs.
    // For each column c in DECIMAL_COLUMNS (word-bounded, optionally table-qualified), reject:
    //   (SUM|TOTAL|AVG|MIN|MAX|CAST|ABS|ROUND)\s*\([^)]*\bc\b
    //   \bc\b\s*([-+*/%<>]|<=|>=|BETWEEN)    and    ([-+*/%<>]|<=|>=)\s*\bc\b
    //   \bc\b\s*=\s*-?[0-9]                   (numeric literal comparison)
    // Assert no violations; on failure print file and offending line.
}

#[test]
fn sql_check_catches_violations() {
    // run the same checker over synthetic snippets:
    // "SELECT SUM(amount) FROM split", "WHERE s.value > 0", "ORDER BY CAST(balance AS REAL)" → each flagged
    // "WHERE value = ?1", "INSERT INTO split (value) VALUES (?1)" → not flagged
}

#[test]
fn sql_lives_only_in_the_sql_module() {
    // every src/**/*.rs outside src/sql/ contains no string literal starting with
    // SELECT, INSERT, UPDATE, DELETE, CREATE, DROP or ALTER (case-insensitive); PRAGMA is allowed
}
```

Write the three placeholder bodies in `schema.rs` out in full. The checker is a function inside `tests/sql_check.rs`, and both `sql_check` tests call it. Comments (`--` lines) in the `.sql` file are skipped.

- [ ] **Step 2: Run `cargo test -p ocash-storage-sqlite --test schema --test sql_check`.** Expected: it fails to compile.
- [ ] **Step 3: Implement** `schema_v1.sql`, `schema.rs` and `apply_schema_for_tests`, following the Interfaces block.
- [ ] **Step 4: Write the unit tests for the runner** in `schema.rs`, with a test-only `Schema` that has one step (`to: 2`, creating table `t2`) and one failing step:
  - `migration_steps_run_in_one_transaction_and_set_user_version`: start at version 1, run, and `user_version` is 2 with `t2` existing.
  - `failed_migration_rolls_back_everything`: with steps 1→2 (succeeds) and 2→3 (returns an error), `user_version` stays 1 and `t2` doesn't exist.
- [ ] **Step 5: Run `cargo test -p ocash-storage-sqlite`, then `just check`.** Expected: both pass.
- [ ] **Step 6: Commit:** `DOM-DATA-MODEL: schema v1, migration runner, SQL check (AC3, AC4, AC6)`.

---

### Task 7: Create, open and close unencrypted books

**Files:**
- Create:
  - `crates/ocash-storage-sqlite/src/connection.rs` (header detection, configuration)
  - `crates/ocash-storage-sqlite/src/book.rs` (`Book`, `BookReader`, `BookWriter`, create, open, close)
  - `crates/ocash-storage-sqlite/src/integrity.rs`
- Modify: `crates/ocash-storage-sqlite/src/sql/queries.rs` (book_meta and book_settings statements)
- Modify: `specs/domain/DOM-BOOK.md` (add an Open question, see Step 7)
- Test: `crates/ocash-storage-sqlite/tests/common/mod.rs` and `crates/ocash-storage-sqlite/tests/book_open.rs`

**Interfaces:**
- Consumes: `Schema`, `create_schema`, `Clock`, codecs, `BookName`, `BookSettings` and `Commodity::currency`.
- Produces:
  - `pub enum Encryption { None, Passphrase(Passphrase) }`. Only `None` is accepted in this task; Task 8 adds the passphrase.
  - `pub struct NewBook<'a> { pub path: &'a Path, pub name: Option<BookName>, pub default_currency: &'a str, pub encryption: Encryption }`. `default_currency` is an ISO code. When `name` is `None`, the file stem is used.
  - `pub fn create_book(new: NewBook<'_>, clock: &dyn Clock) -> Result<Book, StorageError>`.
  - `pub enum OpenOutcome<B> { Opened(B), NeedsKey, WrongKey, NotFound, NotAnOcashBook, InUse, TooNew { format_version: u32 }, NeedsMigration { format_version: u32 }, Damaged(DamageReport) }`.
  - `pub fn open_book(path: &Path, key: Option<BookKey>) -> Result<OpenOutcome<Book>, StorageError>`. `BookKey` is defined in Task 8. In this task, create `key.rs` with only `pub enum BookKey {}`, and Task 8 fills it in.
  - `pub struct DamageReport { pub problems: Vec<IntegrityProblem>, pub latest_backup: Option<PathBuf> }` and `pub enum IntegrityProblem { Sqlite(String), ForeignKey { table: String, rowid: i64 } }`. `latest_backup` stays `None` until Task 10.
  - `BookMeta { pub book_id: BookId, pub name: BookName, pub created_at: Timestamp, pub created_with: String, pub format_version: u32, pub history_floor_seq: i64 }`.
  - `Book` methods:
    - `path(&self) -> &Path`.
    - `read<T>(&self, f: impl FnOnce(&BookReader<'_>) -> Result<T, StorageError>) -> Result<T, StorageError>`.
    - `write<T>(&self, f: impl FnOnce(&BookWriter<'_>) -> Result<T, StorageError>) -> Result<T, StorageError>`.
    - `close(self) -> Result<(), StorageError>`.
    - `Drop` does the same clean close, ignoring errors, unless the book is already closed.
    - `Book` is `Send + Sync`: it holds `Mutex<Option<Connection>>`.
  - `BookReader`: `meta() -> Result<BookMeta, _>`, `settings() -> Result<BookSettings, _>`.
  - `BookWriter` derefs to `BookReader` and adds `update_settings(&BookSettings) -> Result<(), _>`.
  - `pub(crate) fn create_book_with(new, clock, before_publish: impl FnOnce(&Path) -> Result<(), StorageError>)`. It's the seam for DOM-BOOK-AC3.
- **create_book steps (DOM-BOOK rules 8–10, NFR-SECURITY 10):**
  1. If the path exists, fail with `AlreadyExists`.
  2. Create a temp file in the parent folder with `tempfile::Builder::new().prefix(".ocash-create-").suffix(".tmp").tempfile_in(parent)?.into_temp_path()`. On unix it gets mode `0600`, and it's removed on drop.
  3. Open a rusqlite connection on it with `journal_mode = MEMORY`, so no sidecar files appear during the build.
  4. In one transaction, run `create_schema` and insert:
     - `book_meta`: a new UUIDv7 `book_id`, the name, `clock.now()`, `env!("CARGO_PKG_VERSION")`, `clean_close = 1`, `history_floor_seq = 0`.
     - the default currency commodity, with a new UUIDv7 id;
     - `book_settings`, from `BookSettings::new`.
  5. Close the connection, then call `before_publish(temp)`.
  6. Run `temp.persist_noclobber(path)`. An "exists" error maps to `AlreadyExists`.
  7. Return `open_book(path, key)`, expecting `Opened`. Any other outcome is a `StorageError::WrongState`.
- **open_book steps:**
  1. A missing path gives `NotFound`, and a directory gives `NotAnOcashBook`.
  2. Read the first 16 bytes:
     - `b"SQLite format 3\0"`: the unencrypted path. A supplied key is ignored.
     - anything else: `NeedsKey` without a key (Task 8 handles a supplied key).
  3. Open the connection: `busy_timeout = 0`, `locking_mode = EXCLUSIVE`.
  4. Read `application_id`, `user_version` and the presence of the `book_meta` table. A busy or locked error here gives `InUse`.
  5. Validate, without writing anything:
     - `application_id ≠ APPLICATION_ID` gives `NotAnOcashBook`.
     - `user_version > VMAX` gives `TooNew`.
     - `0 < user_version < VMAX` gives `NeedsMigration`.
     - `user_version = 0` or no `book_meta` row gives `Damaged`.
  6. Set `foreign_keys = ON`, `journal_mode = WAL`, `synchronous = FULL`, `temp_store = MEMORY` and `secure_delete = ON`.
  7. If `clean_close = 0`, run the integrity check: `PRAGMA integrity_check`, then `PRAGMA foreign_key_check`. Any problem gives `Damaged` and closes the connection.
  8. `UPDATE book_meta SET clean_close = 0`. This write also takes the exclusive lock.
  9. Return `Opened`.
- **close:**
  1. `UPDATE book_meta SET clean_close = 1`.
  2. `PRAGMA wal_checkpoint(TRUNCATE)`.
  3. Close the connection. SQLite removes `-wal` and `-shm` on the last close.

- [ ] **Step 1: Write the failing tests**

Common helpers:
- `FixedClock(Timestamp)` implements `Clock`.
- `new_book(dir: &Path, stem: &str) -> Book` creates with EUR and no encryption.
- `files_in(dir) -> Vec<String>` returns the sorted file names.
- `raw(path) -> rusqlite::Connection` opens a plain connection with `foreign_keys = ON`.

```rust
#[test]
fn dom_book_ac1_and_dom_data_model_ac1_create_unencrypted_book() {
    let dir = tempfile::tempdir().unwrap();
    let book = create_book(NewBook { path: &dir.path().join("Household.ocash"), name: None,
                                     default_currency: "EUR", encryption: Encryption::None }, &clock()).unwrap();
    let meta = book.read(|r| r.meta()).unwrap();
    assert_eq!((meta.name.as_str(), meta.format_version), ("Household", 1));
    let s = book.read(|r| r.settings()).unwrap();
    assert_eq!((s.fiscal_year_start.to_string(), s.price_policy), ("01-01".into(), PricePolicy::NearestInTime));
    assert_eq!((s.stale.securities_days(), s.stale.currencies_days()), (7, 3));
    book.close().unwrap();
    assert_eq!(files_in(dir.path()), vec!["Household.ocash"]);
    let c = raw(&dir.path().join("Household.ocash"));
    assert_eq!(c.pragma_query_value(None, "application_id", |r| r.get::<_, i64>(0)).unwrap(), 0x4F43_4153);
    assert_eq!(c.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0)).unwrap(), 1);
    assert_eq!(count(&c, "book_meta"), 1);
    assert_eq!(count(&c, "book_settings"), 1);
}

#[test]
fn two_books_get_different_book_ids() { /* create A and B, compare meta.book_id */ }

#[test]
fn dom_book_ac2_never_overwrites() {
    // write b"precious" to Household.ocash; create_book at that path → Err code "storage.already_exists";
    // file bytes still b"precious"; no ".ocash-create-*" files remain in the folder
}

#[test]
fn dom_data_model_ac2_connection_settings() {
    // open book; book.read(|r| r.pragmas()) returns (foreign_keys 1, journal_mode "wal", synchronous 2,
    // locking_mode "exclusive", temp_store 2, secure_delete 1).
    // BookReader::pragmas() is #[doc(hidden)] pub, for this test only.
}

#[test]
fn dom_book_ac5_other_sqlite_file_is_not_an_ocash_book_and_stays_unchanged() {
    // rusqlite creates other.db with one table; bytes_before = fs::read
    // open_book → NotAnOcashBook; bytes equal; no -wal/-shm files
}

#[test]
fn dom_book_ac7_and_dom_data_model_ac12_too_new_is_refused_unchanged() {
    // create, close; raw: PRAGMA user_version = 2; close raw; bytes_before
    // open_book → TooNew { format_version: 2 }; bytes unchanged
}

#[test]
fn format_version_zero_is_damaged_and_unchanged() {
    // a book with user_version set to 0 is Damaged (no valid format version), file unchanged.
    // NeedsMigration is tested in Task 11 with a test schema (VMAX is 1, so no older version exists yet).
}

#[test]
fn not_found_and_directory() { /* missing path → NotFound; a directory → NotAnOcashBook */ }

#[test]
fn dom_book_ac15_only_book_and_sqlite_files_while_open_and_only_book_after_close() {
    // while open: files_in ⊆ {"B.ocash", "B.ocash-wal", "B.ocash-shm"}; after close: exactly ["B.ocash"]
}

#[test]
fn dom_book_ac10_unclean_close_runs_the_check_and_reports_damage() {
    // create, close; raw (foreign_keys OFF): UPDATE book_meta SET clean_close = 0; INSERT a split row
    // referencing a missing txn/account (requires a valid-looking row); close raw
    // open_book → Damaged(report) with an IntegrityProblem::ForeignKey { table: "split", .. }
    // Second test: clean_close = 0 without corruption → Opened
}

#[cfg(unix)]
#[test]
fn nfr_security_ac22_new_book_is_0600() {
    use std::os::unix::fs::PermissionsExt;
    // create; metadata(path).permissions().mode() & 0o777 == 0o600
}
```

In-crate unit test, in `book.rs`:

```rust
#[test]
fn dom_book_ac3_interrupted_creation_leaves_nothing() {
    // create_book_with(..., |_| Err(StorageError::Io(io::Error::other("simulated")))) → Err
    // target path doesn't exist; folder contains no files at all
}
```

Write each commented body out in full. Every test that compares bytes reads the file with `std::fs::read` after every connection to it has been closed.

- [ ] **Step 2: Run `cargo test -p ocash-storage-sqlite`.** Expected: it fails to compile.
- [ ] **Step 3: Implement** `connection.rs`, `book.rs` and `integrity.rs`, following the Interfaces block.
- [ ] **Step 4: Run `cargo test -p ocash-storage-sqlite`.** Expected: every test passes. If `PRAGMA user_version` doesn't fail on a locked file in step 4 of `open_book`, add a `SELECT count(*) FROM sqlite_schema` read to that step. Record it as a ruling.
- [ ] **Step 5: Run `just check`.** Expected: it passes.
- [ ] **Step 6: Commit:** `DOM-BOOK: create, open and close unencrypted books (AC1, AC2, AC3, AC5, AC7, AC10 partly, AC15); DOM-DATA-MODEL (AC1, AC2, AC12); NFR-SECURITY (AC22)`.
- [ ] **Step 7: Add Open question 1 to DOM-BOOK.** The status stays `accepted`. Wording:

  > "**`TooNew` and the minimum ocash version.** Rule 11 says the `TooNew` message names the minimum ocash version needed. A book written by a newer format version carries no information that an older ocash could map to a release number. (Proposal: report the book's format version, and say 'made with a newer version of ocash (format N)'. Alternatively, a later format version could add a `min_reader_version` column to `book_meta`.)"

  `OpenOutcome::TooNew` carries `format_version` until this is decided. Commit as `DOM-BOOK: open question on TooNew's minimum version`.

---

### Task 8: Encryption (SQLCipher)

**Files:**
- Modify: `crates/ocash-storage-sqlite/src/key.rs` (fill it in), `crates/ocash-storage-sqlite/src/connection.rs`, `crates/ocash-storage-sqlite/src/book.rs`
- Test: `crates/ocash-storage-sqlite/tests/encryption.rs`

**Interfaces:**
- Produces:
  - `Passphrase::new(text: &str) -> Result<Passphrase, KeyError>`:
    - It normalises to NFC into a `Zeroizing<String>`, using `icu_normalizer`'s `normalize_to` so there's no plain intermediate `String`.
    - The result must be 1–1,024 code points.
    - `KeyError` codes: `key.empty`, `key.too_long`.
  - `RawKey::from_bytes(bytes: [u8; 32]) -> RawKey`, with `as_bytes(&self) -> &[u8; 32]`.
  - `pub enum BookKey { Passphrase(Passphrase), Raw(RawKey) }`.
  - `pub fn derive_raw_key(passphrase: &Passphrase, salt: &[u8; 16]) -> RawKey`. It uses `pbkdf2::pbkdf2_hmac::<sha2::Sha512>` with 256,000 rounds.
  - `pub(crate) fn key_pragma(key: &RawKey, salt: Option<&[u8; 16]>) -> Zeroizing<String>` returns `PRAGMA key = "x'<64 hex>'"`, or `"x'<64 hex><32 hex>'"` when a salt is given.
  - `Book::raw_key(&self) -> Option<&RawKey>`. M6 uses it to produce the recovery key and the keychain entry.
- **Creating encrypted:**
  - Generate 16 salt bytes with `getrandom::fill`.
  - Derive the key and execute `key_pragma(&key, Some(&salt))` before any other statement on the temp connection.
  - SQLCipher 4 stores that salt as the first 16 bytes of the file, so the passphrase also opens the book in any SQLCipher 4 tool.
- **Opening a file without the plain header, with a key:**
  - For `BookKey::Passphrase`, read the salt from the file's first 16 bytes and derive the raw key.
  - Execute `key_pragma(&raw, None)`, then `locking_mode = EXCLUSIVE`, then read.
  - `SQLITE_NOTADB` gives `WrongKey`, and `SQLITE_BUSY` gives `InUse`.
  - If the key decrypts the file but `book_meta` or `user_version ≥ 1` is missing, the result is `NotAnOcashBook`.
  - Encrypted books also carry `application_id`, but it isn't required (DOM-BOOK rule 6 asks for it on unencrypted books).
  - A file shorter than 16 bytes, opened with a key, gives `WrongKey`.

- [ ] **Step 1: Write the failing tests**

```rust
fn pass(s: &str) -> Passphrase { Passphrase::new(s).unwrap() }

#[test]
fn dom_book_ac4_needs_key_wrong_key_passphrase_and_recovery_key() {
    // create "E.ocash" with Encryption::Passphrase(pass("glacier tulip mortar violin")); close
    // open_book(path, None)                                      → NeedsKey
    // open_book(path, Some(BookKey::Passphrase(pass("wrong"))))  → WrongKey
    // open_book(path, Some(BookKey::Passphrase(pass("glacier tulip mortar violin")))) → Opened; read meta ok; close
    // salt = first 16 bytes of the file; raw = derive_raw_key(&pass(..), &salt)
    // open_book(path, Some(BookKey::Raw(raw)))                   → Opened
}

#[test]
fn encrypted_book_opens_with_plain_sqlcipher_pragma_key() {
    // ADR 0010: no lock-in. raw rusqlite connection: PRAGMA key = 'glacier tulip mortar violin';
    // SELECT name FROM book_meta succeeds; this test builds the literal from a fixed ASCII test passphrase
}

#[test]
fn encrypted_file_has_no_plaintext_header_or_book_name() {
    // bytes don't start with b"SQLite format 3\0"; the book name "Secret Household" doesn't occur in the file
}

#[test]
fn nfr_security_ac1_composed_and_decomposed_passphrases_open_the_same_book() {
    // create with pass("caf\u{e9} tulip"); open with pass("cafe\u{301} tulip") → Opened
}

#[test]
fn nfr_security_ac3_empty_passphrase_rejected_single_character_accepted() {
    assert_eq!(Passphrase::new("").unwrap_err().code(), "key.empty");
    assert!(Passphrase::new("x").is_ok());
    assert!(Passphrase::new(&"é".repeat(1024)).is_ok());
    assert_eq!(Passphrase::new(&"é".repeat(1025)).unwrap_err().code(), "key.too_long");
}

#[test]
fn passphrases_with_quotes_backslashes_and_unicode_work() {
    // create and reopen with pass(r#"it's "x" \ é ü 漢字"#)
}

#[test]
fn key_types_never_print_secrets() {
    assert_eq!(format!("{:?}", pass("hunter2")), "[redacted]");
    assert_eq!(format!("{:?}", RawKey::from_bytes([7; 32])), "[redacted]");
}
```

Write each commented body out in full. Keep the passphrase-derived opens to the minimum the assertions need, because each one costs a KDF run.

- [ ] **Step 2: Run `cargo test -p ocash-storage-sqlite --test encryption`.** Expected: it fails.
- [ ] **Step 3: Implement** `key.rs` and the encrypted paths in `connection.rs` and `book.rs`, following the Interfaces block.
- [ ] **Step 4: Run `cargo test -p ocash-storage-sqlite`.** Expected: every test passes, including all Task 7 tests.
- [ ] **Step 5: Run `just check`, then commit:** `DOM-BOOK: encrypted books with SQLCipher (AC4); NFR-SECURITY (AC1, AC3 storage side)`.

---

### Task 9: Single writer and the same-process registry

**Files:**
- Create: `crates/ocash-storage-sqlite/src/registry.rs`
- Test: `crates/ocash-storage-sqlite/tests/lock.rs`

**Interfaces:**
- Produces:
  - `pub struct BookRegistry` (`Default`, `Send + Sync`), containing `Mutex<HashMap<PathBuf, Weak<Book>>>` keyed by `fs::canonicalize(path)`.
  - `BookRegistry::open(&self, path: &Path, key: Option<BookKey>) -> Result<OpenOutcome<Arc<Book>>, StorageError>`:
    - If the book is already open in this process and is unencrypted, it returns the existing `Arc`. A supplied key is ignored.
    - If the book is already open and encrypted:
      - With no key, the result is `NeedsKey`.
      - With a key, the key is derived with the file's salt and compared to `book.raw_key()` in constant time (an XOR fold over the 32 bytes). A match returns the existing `Arc`; otherwise the result is `WrongKey`.
    - Otherwise it calls `open_book` and registers the result.
  - `BookRegistry::close(&self, book: Arc<Book>) -> Result<(), StorageError>`. If `Arc::into_inner` gives the last reference, it calls `Book::close` and removes the entry. Otherwise it just drops this reference.

- [ ] **Step 1: Write the failing tests**

```rust
/// A helper process: when OCASH_TEST_HOLD_BOOK is set, it opens that book, prints "ready",
/// and blocks until killed. Otherwise it returns immediately.
#[test]
fn lock_holder_helper() {
    let Ok(path) = std::env::var("OCASH_TEST_HOLD_BOOK") else { return };
    let outcome = open_book(Path::new(&path), None).unwrap();
    assert!(matches!(outcome, OpenOutcome::Opened(_)));
    println!("ready");
    std::io::stdout().flush().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(120));
}

fn spawn_holder(path: &Path) -> std::process::Child {
    // Command::new(std::env::current_exe()) args ["--exact", "lock_holder_helper", "--nocapture", "--test-threads=1"]
    // env OCASH_TEST_HOLD_BOOK=path, stdout piped; read lines until one equals "ready"
}

#[test]
fn dom_book_ac6_and_dom_data_model_ac15_second_process_gets_in_use_until_the_first_is_killed() {
    // create + close book; child = spawn_holder(path)
    // open_book(path, None) → InUse (and no file is left changed by the attempt)
    // child.kill(); child.wait()
    // open_book(path, None) → Opened   (a crash leaves no lock behind)
}

#[test]
fn dom_book_ac17_same_process_reopen_returns_the_open_book() {
    // registry.open twice → both Opened, Arc::ptr_eq; no InUse
}

#[test]
fn same_process_reopen_of_encrypted_book_requires_the_key() {
    // registry.open(path, Some(passphrase)) → Opened(a)
    // registry.open(path, None) → NeedsKey; registry.open(path, Some(wrong)) → WrongKey
    // registry.open(path, Some(correct)) → Opened(b), Arc::ptr_eq(&a, &b)
}

#[test]
fn registry_close_releases_only_with_the_last_reference() {
    // a = open, b = open; registry.close(a) → book still usable via b; registry.close(b);
    // open_book(path, None) in this process → Opened (the lock is released)
}
```

Write each commented body out in full.

- [ ] **Step 2: Run `cargo test -p ocash-storage-sqlite --test lock`.** Expected: the registry tests fail to compile. Run the single-writer test once against the Task 7 code: it should already pass, because exclusive locking comes from Task 7. If it does, record it in the task description as a test that confirms existing behaviour rather than one that started red.
- [ ] **Step 3: Implement** `registry.rs`, following the Interfaces block.
- [ ] **Step 4: Run `cargo test -p ocash-storage-sqlite`.** Expected: every test passes. The child process must not outlive the test, so every exit path kills it.
- [ ] **Step 5: Run `just check`, then commit:** `DOM-BOOK: single writer and same-process reopen (AC6, AC17); DOM-DATA-MODEL (AC15)`.

---

### Task 10: Repository: commodities, accounts, transactions, prices

**Files:**
- Create: `crates/ocash-storage-sqlite/src/repo/mod.rs`, `crates/ocash-storage-sqlite/src/repo/commodity.rs`, `crates/ocash-storage-sqlite/src/repo/account.rs`, `crates/ocash-storage-sqlite/src/repo/transaction.rs`, `crates/ocash-storage-sqlite/src/repo/price.rs`
- Modify: `crates/ocash-storage-sqlite/src/sql/queries.rs`
- Test: `crates/ocash-storage-sqlite/tests/repo.rs`

**Interfaces:**
- Consumes: the domain's `Commodity`, `Account`, `Transaction`, `Price`, `format_amount`, `parse_amount` and `format_price`/`parse_price`.
- Produces:
  - `BookReader` methods, each returning `Result<_, StorageError>`:
    - `commodities() -> Vec<Commodity>`
    - `accounts() -> Vec<Account>`
    - `transaction(TransactionId) -> Option<Transaction>`
    - `account_split_amounts(AccountId) -> Vec<(Date, Decimal)>`, in canonical order
    - `prices() -> Vec<Price>`
    - `prices_for_transaction(TransactionId) -> Vec<Price>`
  - `BookWriter` methods:
    - `insert_commodity(&Commodity)`
    - `insert_account(&Account)`, `update_account(&Account)`, `delete_account(AccountId)`
    - `insert_transaction(&Transaction)`, `replace_transaction(&Transaction)`, `delete_transaction(TransactionId)`
    - `insert_price(&Price)`, `delete_price(PriceId)`
  - An update or delete of a missing id gives `StorageError::NotFound`.
  - A unique or foreign-key violation gives `StorageError::Constraint`. M3 maps it, for example to the replacement rule of DOM-PRICE rule 2.
- **Rules:**
  - Storage doesn't re-validate domain rules; `ocash-app` does that before writing (M3). It does reject values that can't be stored: a decimal that doesn't fit the commodity scale, or a sub-millisecond timestamp, gives `InvalidInput` or `TimestampPrecision`.
  - Decimals are formatted with the scale of their commodity:
    - a split's `value` uses the transaction currency's scale;
    - its `amount` uses the scale of the account's commodity;
    - statement balances use the account commodity's scale.
    - The scales are read inside the same SQL transaction.
  - The derived columns `name_key` and `symbol_key` are computed by the domain (`AccountName::key`, `Commodity::symbol_key`).
  - The ordering copies `ord_post_date` and `ord_entered_at` are written with every split insert. `replace_transaction` updates the `txn` row and deletes and reinserts its splits, all in the caller's write.
  - A void is stored as `void_reason`/`voided_at` on `txn`. Each `SplitOriginal` becomes `void_value`/`void_amount` on its split. Loading rebuilds the same `VoidRecord`, with originals in split position order.
  - Reading a row that doesn't decode gives `CorruptRow { table, column }`. It never panics and never silently fixes the value.
  - Commodities are rebuilt with `Commodity::currency` for namespace `CURRENCY`. A stored scale that differs from the ISO scale gives `CorruptRow`. Securities use `Commodity::security`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn round_trips_preserve_every_field() {
    // insert eur/usd/acme-equivalents (the book's EUR from creation + USD + a security),
    // a nested account tree with code/description/notes/both statements,
    // a transaction with number, notes, memo, action, cleared and reconciled splits,
    // a voided transaction (void via ocash_domain::transaction::void), a price of each source
    // (Transaction price linked to its txn); read everything back; assert_eq! with the originals
}

#[test]
fn dom_data_model_ac5_ten_times_ten_cents_is_exactly_one_euro() {
    // 10 transactions of 0.10 EUR from Checking to Groceries
    // own_balance(r.account_split_amounts(checking_in), date(9999,12,31)) == dec!(1.00) (Groceries side)
    // raw SQL after close: every split.value for Groceries is the TEXT "0.10" (typeof = 'text')
}

#[test]
fn amounts_use_their_commodity_scale() {
    // a EUR transaction moving 1000.00 USD into Savings US: value stored "920.00", amount "1000.00";
    // a JPY account amount stored "1000" (scale 0); a BHD amount "0.005"
}

#[test]
fn values_that_dont_fit_the_scale_are_rejected() {
    // split value 1.005 in EUR → Err code "storage.invalid_input"; nothing written (write rolled back)
}

#[test]
fn write_rolls_back_on_error() {
    // book.write(|w| { w.insert_transaction(&t1)?; Err(StorageError::NotFound) }) → Err; transaction(t1) is None
}

#[test]
fn transaction_price_blocks_deleting_its_transaction() {
    // insert txn + its Transaction price; delete_transaction → Err code "storage.constraint";
    // delete_price then delete_transaction → Ok and splits are gone (cascade)
}

#[test]
fn duplicate_user_price_for_same_pair_date_is_a_constraint_error() { /* DOM-PRICE rule 2 at the DB level */ }

#[test]
fn corrupt_decimal_is_reported_not_panicked() {
    // close; raw: UPDATE split SET value = '0.1' (wrong scale); reopen; transaction(id) → Err CorruptRow { table: "split", column: "value" }
}

proptest! {
    #[test]
    fn dom_data_model_ac7_ordering_copies_always_match(ops in ops_strategy()) {
        // ops: Insert { post_date, entered_at_ms }, Replace { idx, new post_date }, Delete { idx }
        // over a fixed 2-account fixture, balanced 2-split EUR transactions;
        // after each op: SELECT count(*) FROM split s JOIN txn t ON s.txn_id = t.id
        //   WHERE s.ord_post_date <> t.post_date OR s.ord_entered_at <> t.entered_at  == 0
        // (this query lives in the test, not in the crate)
    }
}
```

Also add `dom_book_ac13_changing_default_currency_changes_no_data`:
- Insert the USD commodity, a USD account, a USD transaction and a price.
- Dump `txn`, `split` and `price` (all columns, ordered by id) before and after `update_settings` with `default_currency = USD`.
- Assert the dumps are equal, and that `settings().default_currency` is USD.

Write each commented body out in full. Use 16 proptest cases at most, with each case on one book. Book creation dominates the run time, so create one book per case outside the op loop.

- [ ] **Step 2: Run `cargo test -p ocash-storage-sqlite --test repo`.** Expected: it fails to compile.
- [ ] **Step 3: Implement** the `repo` modules, following the Interfaces block.
- [ ] **Step 4: Run `cargo test -p ocash-storage-sqlite`.** Expected: every test passes.
- [ ] **Step 5: Run `just check`, then commit:** `DOM-DATA-MODEL: repository for commodities, accounts, transactions, prices (AC5, AC7); DOM-BOOK (AC13)`.

---

### Task 11: Backups, retention and migrating a book

**Files:**
- Create: `crates/ocash-storage-sqlite/src/backup.rs`, `crates/ocash-storage-sqlite/src/migrate.rs`
- Modify: `crates/ocash-storage-sqlite/src/book.rs` (`DamageReport.latest_backup`)
- Modify: `docs/superpowers/plans/2026-12-05-roadmap.md`: in the M2 row, set "Plan" to this file. Add to the M3 row: "v1 fixture, DOM-DATA-MODEL AC8–AC11/AC14, DOM-BOOK AC9, DOM-PRICE AC1/AC4/AC15 remainder".
- Test: `crates/ocash-storage-sqlite/tests/backup.rs`, plus unit tests in `migrate.rs`

**Interfaces:**
- Produces:
  - `pub enum BackupReason { Migration }`, which maps to the text `migration`. The bulk-destructive reasons are added by their specs.
  - `Book::backup(&self, reason: BackupReason, clock: &dyn Clock) -> Result<PathBuf, StorageError>`:
    1. Run `PRAGMA wal_checkpoint(TRUNCATE)` while holding the connection lock.
    2. Copy the file bytes into a temp file (`.ocash-backup-*.tmp`, `0600`) in the book's folder.
    3. Rename it with no-clobber to `<stem>.backup-<YYYYMMDD-HHMMSS>-<reason>.ocash`. The time is `clock.now()` in UTC, and `<stem>` is the book's file stem.
    4. Apply retention.
    - The copy has the same encryption, salt, key and `book_id`.
    - If the name already exists, the result is `AlreadyExists`.
  - `pub(crate) fn ocash_backups(book_path: &Path, book_id: BookId, key: Option<&RawKey>, reason: Option<BackupReason>) -> Result<Vec<PathBuf>, StorageError>`:
    - It returns the files in the book's folder whose names match `^<regex-escaped stem>\.backup-(\d{8}-\d{6})-(<reason>)\.ocash$`, newest first.
    - A file counts as created by ocash only if a **read-only** open with the book's key succeeds and its `book_meta.book_id` equals `book_id`. Unencrypted files also need the right `application_id`.
    - Other files are never touched.
  - Retention keeps the two newest backups per reason (DOM-BOOK rule 19).
  - `DamageReport.latest_backup` is the newest of `ocash_backups(…, None)` when the `book_id` is still readable, otherwise `None`.
  - `pub fn migrate_book(path: &Path, key: Option<BookKey>, clock: &dyn Clock) -> Result<OpenOutcome<Book>, StorageError>`, which wraps `pub(crate) fn migrate_with(schema: &Schema, …)`:
    1. Open the connection (key, exclusive lock).
    2. Require `0 < user_version < schema.vmax()`. Otherwise, return the `open_book` outcome unchanged.
    3. Checkpoint, then write the backup with reason `migration`.
    4. `run_migrations`, then the integrity check, then close the connection.
    5. Return `open_book`.
    - On failure: `StorageError::MigrationFailed { backup }`. The book is unchanged, because the steps ran in one rolled-back transaction, and the backup stays.
  - Refactor first: add `pub(crate) fn open_book_with(schema: &Schema, path, key)`, move Task 7's logic into it, and make `open_book` delegate to it with `SCHEMA`. This lets the migration unit tests use a test schema.

- [ ] **Step 1: Write the failing tests**

```rust
// tests/backup.rs
#[test]
fn backup_is_a_complete_copy_with_the_same_book_id() {
    // unencrypted: create, insert a transaction, backup(Migration, clock at 2026-12-05T10:11:12Z)
    // → file "B.backup-20261205-101112-migration.ocash"; close the book; open_book(backup) → Opened,
    //   same book_id, transaction present
}

#[test]
fn dom_book_ac12_encrypted_backup_uses_the_same_key() {
    // encrypted book; backup; open backup with the same passphrase → Opened, same book_id; no key → NeedsKey
}

#[test]
fn dom_book_ac11_keeps_two_newest_ocash_backups_and_ignores_foreign_files() {
    // three backups at 10:00:00, 10:00:01, 10:00:02 (stepping clock); a foreign file
    // "B.backup-20200101-000000-migration.ocash" containing b"not mine"; a fourth backup at 10:00:03
    // → remaining ocash backups: 10:00:03 and 10:00:02; foreign file bytes unchanged
}

#[test]
fn another_books_backup_with_a_matching_name_is_not_deleted() {
    // copy of a different book (other book_id) placed under a matching backup name → survives retention
}

#[cfg(unix)]
#[test]
fn nfr_security_ac22_backup_is_0600() { /* mode & 0o777 == 0o600 */ }

#[test]
fn damaged_report_names_the_latest_backup() {
    // backup, close; raw: clean_close = 0 + a foreign-key violation; open_book → Damaged with latest_backup == that path
}
```

```rust
// migrate.rs unit tests, with TEST_SCHEMA = v1 DDL + one step to 2 (CREATE TABLE extra (id INTEGER) STRICT, HistoryStates::Unaffected)
#[test]
fn dom_book_ac8_migration_backs_up_first_then_upgrades() {
    // create with SCHEMA (v1), close; open_book_with(TEST_SCHEMA) → NeedsMigration { format_version: 1 }, file unchanged
    // migrate_with(TEST_SCHEMA) → Opened; user_version 2; table extra exists;
    // a "<stem>.backup-…-migration.ocash" exists and opens as format 1
}

#[test]
fn dom_book_ac8_failed_migration_leaves_book_unchanged_and_keeps_backup() {
    // FAILING_SCHEMA: step to 2 returns Err; bytes_before (cleanly closed, so no WAL);
    // migrate_with → Err code "storage.migration_failed" carrying the backup path; bytes equal; backup exists
}
```

Write each commented body out in full. The stepping clock is a `Clock` that returns successive seconds from an `AtomicI64`.

- [ ] **Step 2: Run `cargo test -p ocash-storage-sqlite`.** Expected: it fails to compile.
- [ ] **Step 3: Implement** `backup.rs` and `migrate.rs`, following the Interfaces block.
- [ ] **Step 4: Run `cargo test -p ocash-storage-sqlite`.** Expected: every test passes.
- [ ] **Step 5: Run `just check`.** Expected: it passes.
- [ ] **Step 6: Commit:** `DOM-BOOK: backups, retention and migration (AC8, AC11, AC12, AC10 latest backup); NFR-SECURITY (AC22 backups)`.
