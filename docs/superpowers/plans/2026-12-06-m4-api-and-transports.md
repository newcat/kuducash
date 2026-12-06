# M4 API and Transports Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Expose `ocash-app` through one API contract (`ocash-api`, with generated TypeScript types) over two thin transports: the axum server `ocash-server`, with web sessions, unlocking, rate limits, CSRF and hardened headers, and a Tauri 2 desktop shell with keychain support.

**Architecture:**
- **One contract.** `ocash-api` holds:
  - the request and response DTOs,
  - `ApiError`,
  - an `operations!` table that lists every operation once (name, scope, request type, response type, list flag).
- **The table generates three things:**
  - the dispatcher `call_book`, which runs a book-scoped operation on a `BookSession`;
  - the `OPERATIONS` metadata;
  - the TypeScript operation map.
- **Book lifecycle lives in the application layer.**
  - The new port `BookFiles` (implemented by storage as `SqliteBookFiles`) opens, checks and closes book files.
  - The new `Library` keeps one `BookSession` per open book and hands out `BookHandle`s.
  - Web sessions and desktop windows both hold handles.
- **Transports stay thin.** Each one resolves the caller's handle, passes its `Origin` and forwards the call. Only the mode-specific parts that specs require live in the apps:
  - **Web:** sessions, cookies, rate limits, CSRF and HTTPS rules (NFR-SECURITY 4–6).
  - **Desktop:** the keychain and the window/book binding (NFR-SECURITY 8, FEAT-UNLOCK 4).

**Tech Stack:**
- Rust 1.100.1, edition 2024. Existing crates.
- New dependencies, each named by an ADR or spec:
  - `ts-rs` 12 for the TS export (ADR 0009 allows specta or ts-rs).
  - `axum` 0.8, `tokio` 1, `tower` 0.5 and `tower-http` 0.7 (`fs` feature, static UI) for the server (ADR 0002).
  - `tauri` 2 and `tauri-build` 2 (ADR 0002; *not* the 3.0 alpha).
  - `keyring` 3 with `apple-native`, `windows-native`, `sync-secret-service` and `crypto-rust` (ADR 0010).
  - `zxcvbn` 3 (NFR-SECURITY 1.3).
  - `tracing` 0.1 and `tracing-subscriber` 0.3 (`fmt`, `json`) for logging (NFR-SECURITY 9).
  - `toml` for the server config (ADR 0007).
  - `rustix` 1 (`process` feature, unix only) to turn off core dumps (NFR-SECURITY 7.3).
  - `serde` and `serde_json`, already in the workspace, are now used by `ocash-api` too.

**Spec:**
- Main specs:
  - `specs/nfr/NFR-SECURITY.md`
  - `docs/adr/0003-architecture-and-api.md`, `0007-web-mode-single-user.md`, `0010-encryption-at-rest.md`, `0011-recovery-key-redisplay.md`
  - `docs/architecture.md`
- Criteria from other specs:
  - `specs/domain/DOM-BOOK.md` rules 13, 21, 22 and AC16, AC17
  - `specs/domain/DOM-HISTORY.md` AC15 (over HTTP)
  - `specs/nfr/NFR-PERFORMANCE.md` AC3
  - `specs/features/FEAT-UNLOCK.md` §4, §5, §6.1, §6.5, §6.6 (the server and desktop halves; the screens are M6)

### Acceptance criteria in M4

| Spec | Done in M4 | Partly (finished later) |
|------|-----------|--------------------------|
| NFR-SECURITY | AC9, AC10, AC11, AC12, AC13, AC14, AC15, AC19, AC23 (server: no names, file-name unlock) | AC2/AC4: core estimate and API here, form in M6. AC5: codec and unlock here, display in M6. AC7: server timeouts here, toast in M5/M6. AC16: headers here, Playwright CSP check in M5. AC18: server log scan here, e2e scan in M6. AC21: remember and forget here, removal on passphrase change in M6. AC8 (desktop idle detection) is UI, M5/M6. AC6, AC17 and AC20 are M5/M6. |
| DOM-BOOK | AC16 | — |
| DOM-HISTORY | AC15 (over HTTP) | — |
| NFR-PERFORMANCE | AC3 | — |
| FEAT-UNLOCK | — | §4.1, §4.3, §4.4, §5.1/5.2 server side, §6.6 data. The criteria are UI criteria, M6. |

No spec moves to `implemented` in M4. NFR-SECURITY still has UI criteria open.

### Decisions this plan makes (raise any you disagree with at review)

1. **ts-rs, not specta.**
   - specta 2 is still a release candidate. ts-rs 12 is stable, and ADR 0009 allows either.
   - Task 10 changes the `ocash-api` row of `docs/architecture.md` from "specta" to "ts-rs". This is the ADR's own alternative, so it needs no new ADR.
2. **One Tauri command, `api`, carrying `{ name, request }`.** It isn't one Tauri command per operation.
   - Both transports route by the same operation name into the same dispatcher, so they can't drift apart (ADR 0003 decision 2).
   - The capability file grants only this command (NFR-SECURITY 6.4).
3. **New in `ocash-app`: key types, open outcome, `BookFiles` port and `Library`.**
   - These move from storage to `ocash-app`: `Passphrase`, `RawKey`, `BookKey`, `KeyError`, `OpenOutcome` and `DamageReport`. Storage re-exports them, so existing callers keep compiling.
   - New in `ocash-app`: the recovery-key codec, the strength estimate, the `BookFiles` port and `Library`.
   - This keeps the dependency rules: `ocash-api` never depends on storage, and the apps hold no lifecycle logic.
   - `ocash-app` gains these pure dependencies: `zeroize`, `icu_normalizer`, `sha2` and `zxcvbn`. `derive_raw_key` (PBKDF2) stays in storage.
4. **Server defaults:**
   - It listens on `127.0.0.1:7342`. No spec sets a port. 7342 is unassigned and easy to remember.
   - Config is a TOML file, given by `--config <path>` or `OCASH_CONFIG`.
   - Every key can be overridden by an `OCASH_<KEY>` environment variable, for example `OCASH_BOOKS_FOLDER`.
   - The keys are:
     - `listen`, `books_folder`, `ui_folder`;
     - from NFR-SECURITY: `idle_timeout_minutes` (15, range 5–240), `session_max_hours` (1, range 1–72), `trusted_proxies` ([]), `public_origin` (none), `allow_insecure_http` (false), `show_book_list` (true).
   - A value out of range stops startup with a message naming the key.
5. **Activity:**
   - Every API request counts as activity, except requests with the header `X-Ocash-Background: 1`.
   - The UI calls `session_touch` for "Stay unlocked" and, throttled, on user input.
   - `session_status` is always background. It returns the seconds left until the idle lock and until the maximum age, for the client's warning timer (NFR-SECURITY 3.2).
6. **Why a session ended.** The server remembers ended sessions by their hash: at most 1,000 entries, each kept for `session_max_hours`. A request with such a cookie gets the matching code, which the unlock screen maps to its status messages (FEAT-UNLOCK 2.3):

   | Code | Reason |
   |------|--------|
   | `session.idle` | Idle lock |
   | `session.max_age` | Maximum age reached |
   | `session.locked_elsewhere` | Lock everywhere, or the session was evicted as the oldest |
   | `session.locked` | Locked by its own Lock book |
   | `session.unknown` | Unknown cookie, so the server restarted |
   | `session.missing` | No cookie |

7. **CSRF checks cover every `/api/v1` request**, including queries. All API requests are `POST`, so one rule covers all of them (NFR-SECURITY 5.5).
8. **Rate limits:**
   - A 429 runs nothing and doesn't count as a failed attempt.
   - The loopback exemption of NFR-SECURITY 5.4 uses the *effective* client address: the peer, or the address `X-Forwarded-For` gives behind a trusted proxy.
   - `estimate_passphrase` also carries a passphrase, so it gets the same plain-HTTP refusal as `unlock`.
9. **HTTP statuses.** Every error body is an `ApiError`.

   | Case | Status |
   |------|--------|
   | Success | 200 with the response JSON |
   | Malformed JSON or bad field | 400 `api.bad_request` |
   | Unknown operation | 404 `api.unknown_operation` |
   | Session errors | 401 `session.*` |
   | CSRF or plain HTTP refused | 403 |
   | App or domain error | 422 with its code |
   | Rate limited | 429 |
   | Derivation queue full | 503 |
   | Storage failure | 500 |

10. **Page sizes (NFR-PERFORMANCE-AC3):**
    - `history_for` gains `before_seq` and `limit` in `ocash-app`.
    - `sidebar_balances` is paged in the API by `offset` and `limit` over its id-ordered rows. `net_worth` comes with every page.
    - The cap of 500 is checked once, in `call_book`, and both transports go through it.
11. **Desktop Lock book closes the book in every window that has it open.** The key then leaves memory (FEAT-UNLOCK-AC9). The other windows get `session.locked` on their next call. Web `lock` ends only its own session (NFR-SECURITY 4.4).
12. **Not in M4:**
    - Book creation and migration over the API. FEAT-BOOK-CREATE defines those flows, and M6 adds their operations to the same table.
    - Account, commodity and price list queries. They come with the features that need them.
    - M4 exposes exactly what `ocash-app` has, plus the lifecycle and session operations.
13. **The desktop shell serves a placeholder page** (`apps/desktop/placeholder/index.html`) until M5 points `frontendDist` at `ui/dist`.

## Global Constraints

- **Dependency rules** (`docs/architecture.md`):
  - `ocash-api` depends on `ocash-app`, `ocash-domain`, `serde`, `serde_json`, `ts-rs`, `thiserror`, `uuid`, `jiff` and `rust_decimal`. It never depends on rusqlite, storage, axum or Tauri. Storage is allowed as a dev-dependency for tests.
  - `apps/server` never depends on Tauri, and `apps/desktop` never on axum.
- **Workspace:** `members = ["crates/*", "apps/server", "apps/desktop"]`. The server's package and binary are named `ocash-server`; the desktop package is `ocash-desktop`.
- **Lint header** in every new crate root: `forbid(unsafe_code)`, `deny(float_arithmetic, float_cmp)` and `warn(must_use_candidate, return_self_not_must_use)`. Desktop's `main.rs` adds `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`.
- **Wire formats** (ADR 0005):
  - Decimals travel as `DecimalText(String)`, dates as `DateText(String)` (`YYYY-MM-DD`), timestamps as `TimestampText(String)` (RFC 3339 UTC, `Z`), ids as `IdText(String)` (UUID).
  - In TS each is exported as `type X = string`. Never use `number` for money.
- **DTOs:**
  - Every DTO derives `Serialize`, `Deserialize` and `TS`.
  - Requests use `#[serde(deny_unknown_fields)]`.
  - Field names are `snake_case` on the wire.
  - Enums are tagged: `#[serde(tag = "kind", rename_all = "snake_case")]`.
- **Secrets on the wire:**
  - Passphrases and recovery keys arrive as `SecretText`, a newtype over `Zeroizing<String>`.
  - It implements `Deserialize` and `TS` (`string`), but not `Serialize`, `Clone` or `Debug` (it uses a redacting `Debug`).
  - It is turned into `Passphrase` or `RawKey` at once (NFR-SECURITY 7.1).
- **Error codes:** stable, dotted and lowercase. Params hold only ids, counts, indexes, versions and seconds, never user data (NFR-SECURITY 9).
- **Constants:**

  | Name | Value | Source |
  |------|-------|--------|
  | `MAX_SESSIONS` | 5 | NFR-SECURITY 4.3 |
  | `FREE_FAILURES` | 5 in 15 minutes | 5.1 |
  | `MAX_DELAY` | 15 minutes | 5.1 |
  | `MAX_DERIVATIONS` | 2 | 5.2 |
  | `MAX_QUEUED` | 10 | 5.2 |
  | `SESSION_COOKIE` | `ocash_session` | 4.2 |
  | Session id | 32 random bytes, 64 hex characters | 4.1 |
  | `MAX_PAGE` | 500 | NFR-PERFORMANCE 3.1 |

- **The CSP string** of NFR-SECURITY 6.1 is defined once, as `ocash_api::security::CONTENT_SECURITY_POLICY`. The server sends it, and a test checks that `tauri.conf.json` holds the same text.
- **Logging:**
  - Use only `tracing` with structured fields. Allowed fields: `op` (operation name), `status`, `code`, `duration_ms`, `count`, `session` (8-hex hash prefix), `client` (failed unlocks only), `path` (book and backup paths), `version`.
  - Never log a request or response body.
- **Blocking work:** every call into `ocash-app` or `Library` from axum runs in `tokio::task::spawn_blocking`.
- **Tests:**
  - Names that verify a criterion carry its id in snake case (`fn nfr_security_ac11_…`).
  - Server tests drive the `Router` with `tower::ServiceExt::oneshot` and `MockConnectInfo`. No real socket is needed, except for the one `serve` smoke test in Task 5.
  - Unlock tests prefer recovery keys, which skip PBKDF2. Only tests about passphrases derive keys.
- **Gate:** `just check` passes at the end of every task. From Task 3 on, it includes `just gen-check`.
- **Commits:**
  - Messages start with the spec id and the criteria covered.
  - They end with:
    ```
    Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
    Claude-Session: https://claude.ai/code/session_01856puMxTaghaXa53jXeXXe
    ```

## Review Focus

1. **Web file names that leave the books folder:**
   - Inputs: `../x.ocash`, `sub/x.ocash`, `/etc/x.ocash`, `x.ocash\0`, a symlink pointing outside the folder, or a name without `.ocash`.
   - Expected: `unlock` answers 400 `web.bad_file_name` and opens nothing.
   - Test in Task 6.
2. **Lock everywhere while another session's command is running:**
   - The command finishes or fails cleanly.
   - The book closes cleanly afterwards (`clean_close` is set), and the key is gone.
   - Test in Task 2 (Library) and Task 6.
3. **Unlocking again after the last session ended:**
   - The book was closed, so a wrong key must give `wrong_key`. It must not reuse a stale open book.
   - A correct key opens it again.
   - Test in Task 6.
4. **Many client addresses** (for example spoofed IPv6 behind a misconfigured proxy):
   - The rate-limit table stays bounded.
   - Entries with no failure in 15 minutes are pruned.
   - Test in Task 7.
5. **Malformed calls:** unknown operation, wrong JSON types, unknown fields, an oversized body (more than 1 MiB) or a missing body.
   - Each gets its 4xx code, and no panic reaches the logs.
   - Test in Task 4 (dispatcher) and Task 5 (HTTP body limit).

---

### Task 1: Key types, recovery-key codec and passphrase strength in `ocash-app`

**Files:**
- Create: `crates/ocash-app/src/secret.rs` (moved from `crates/ocash-storage-sqlite/src/key.rs`, without `derive_raw_key` and the `PRAGMA` helpers), `crates/ocash-app/src/recovery_key.rs`, `crates/ocash-app/src/strength.rs`
- Modify: `crates/ocash-app/Cargo.toml`, `src/lib.rs`, `crates/ocash-storage-sqlite/src/key.rs` (keeps the KDF and the PRAGMA text, and re-exports the moved types), `Cargo.toml` (workspace `zxcvbn = "3"`)
- Test: `crates/ocash-app/tests/recovery_key.rs`, `crates/ocash-app/tests/strength.rs`, `crates/ocash-domain/tests/redaction.rs`

**Interfaces:**
- Produces, in `ocash_app::secret`:
  - `Passphrase`, `RawKey`, `BookKey` and `KeyError`, unchanged.
  - `RawKey::matches` becomes `pub`.
- Produces, in `ocash_app::recovery_key`:
  - `pub fn encode(key: &RawKey) -> Zeroizing<String>`: 14 groups of 4, hyphen-separated.
  - `pub fn parse(text: &str) -> Result<RawKey, RecoveryKeyError>`.
  - `pub enum RecoveryKeyError { Length, InvalidChar { group: u8 }, Checksum }` with these codes:
    - `recovery_key.length`
    - `recovery_key.invalid_char` (params: `group`, 1-based)
    - `recovery_key.checksum`
- Produces, in `ocash_app::strength`:
  - `pub struct Strength { pub score: u8, pub warning: Option<&'static str>, pub suggestions: Vec<&'static str> }`
  - `pub fn estimate(passphrase: &Passphrase, book_name: &str, file_name: &str) -> Strength`
  - Codes are `strength.warning.<snake>` and `strength.suggestion.<snake>`, one per zxcvbn feedback variant.
  - The user inputs are the book name, the file name, the file stem and `ocash`.
  - `pub fn is_weak(score: u8) -> bool`, true for `score <= 2`.

- [ ] **Step 1: Write the failing tests**

```rust
// recovery_key.rs
#[test] fn nfr_security_ac5_encodes_fourteen_groups_with_checksum() {
    assert_eq!(&*encode(&RawKey::from_bytes([0; 32])),
        "0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-0000-CSM7");
    let k: [u8; 32] = core::array::from_fn(|i| i as u8);
    assert_eq!(&*encode(&RawKey::from_bytes(k)),
        "000G-40R4-0M30-E209-185G-R38E-1W81-24GK-2GAH-C5RR-34D1-P70X-3RFG-CC6W");
}
#[test] fn nfr_security_ac5_lenient_input_parses() {
    // lower case, no hyphens, O for 0, l for 1, spaces
    let typed = "OOOg 4OR4OM3OE2O9l85GR38E1W8l24GK2GAHC5RR34DlP7OX3RFGCC6W";
    assert_eq!(parse(typed).unwrap().as_bytes(), &core::array::from_fn::<u8, 32, _>(|i| i as u8));
}
#[test] fn nfr_security_ac5_one_changed_character_is_a_checksum_error() { /* change group 5 char → Err(Checksum) */ }
#[test] fn u_is_invalid_and_names_its_group() { /* 'U' in group 3 → Err(InvalidChar { group: 3 }) */ }
#[test] fn wrong_length_is_rejected() { /* 55 and 57 chars → Err(Length) */ }
#[test] fn nonzero_padding_bits_are_a_checksum_error() { /* last data char with low 4 bits set */ }
// plus a proptest: parse(encode(k)) == k for any 32 bytes

// strength.rs
#[test] fn nfr_security_ac2_weak_examples_are_weak() {
    for p in ["Password1234!", "correcthorse", "ocash-Haushalt-2026"] {
        let s = estimate(&Passphrase::new(p).unwrap(), "Haushalt", "Haushalt.ocash");
        assert!(is_weak(s.score), "{p}");
        assert!(!s.suggestions.is_empty() || s.warning.is_some(), "{p}");
    }
}
#[test] fn nfr_security_ac2_four_unrelated_words_are_strong() {
    let s = estimate(&Passphrase::new("glacier tulip mortar violin").unwrap(), "Haushalt", "Haushalt.ocash");
    assert!(s.score >= 3);
}
#[test] fn nfr_security_ac4_same_input_same_score() { /* estimate twice → equal */ }

// ocash-domain/tests/redaction.rs
#[test] fn nfr_security_ac19_debug_of_money_transaction_and_account_is_redacted() {
    // format!("{:?}") of a Money of 123.45 EUR, a transaction with description "Groceries Aldi",
    // and an account named "Girokonto": each contains "[redacted]" and none contains
    // "123.45", "Groceries" or "Girokonto".
}
```

- [ ] **Step 2: Run them and confirm they fail**

Run: `cargo test -p ocash-app --test recovery_key --test strength; cargo test -p ocash-domain --test redaction`
Expected: the app tests fail to compile (`recovery_key`, `strength` and `secret` are unresolved). The redaction test passes already: the domain redacted in M1, and this test only adds the missing AC19 trace. Record that in the ledger.

- [ ] **Step 3: Implement**
- Move the key types.
- Write the codec:
  - The Crockford alphabet is `0123456789ABCDEFGHJKMNPQRSTVWXYZ`.
  - The 256 key bits, most significant first, plus 4 zero bits make 52 characters.
  - The checksum is the first 20 bits of SHA-256 over the key, as 4 characters.
  - Parsing:
    1. Drop spaces and hyphens, uppercase, and map `I`/`L` → `1` and `O` → `0`.
    2. Check the length (56 characters).
    3. Check the characters, reporting the first bad one's group (index / 4 + 1).
    4. Check the padding bits and the checksum.
  - Intermediate strings and buffers are `Zeroizing`.
- Write the zxcvbn wrapper. Map zxcvbn's feedback enums exhaustively to codes; no wildcard arm, so a new variant fails compilation.

- [ ] **Step 4: Run them and confirm they pass**

Run: `cargo test -p ocash-app --test recovery_key --test strength && cargo test -p ocash-storage-sqlite`
Expected: PASS. Storage's existing key tests (NFR-SECURITY AC1, AC3) still pass through the re-exports.

- [ ] **Step 5: Run the gate and commit**

`just check`, then commit: `NFR-SECURITY: recovery-key codec, passphrase strength in the core, key types in ocash-app (AC2, AC4, AC5 core; AC19)`.

---

### Task 2: `BookFiles` port, `Library`, and folder listing

**Files:**
- Create: `crates/ocash-app/src/library.rs`, `crates/ocash-storage-sqlite/src/files.rs`
- Modify:
  - `crates/ocash-app/src/ports.rs` (`BookFiles`), `src/lib.rs`
  - `OpenOutcome` and `DamageReport` move into `crates/ocash-app/src/open.rs`; storage re-exports them.
  - `crates/ocash-storage-sqlite/src/book.rs`: add `pub fn key_matches(&self, key: BookKey) -> Result<bool, StorageError>` (the registry's check, moved here), `pub fn book_id(&self) -> Result<BookId, StorageError>`.
  - `src/registry.rs`: uses `key_matches`.
  - `crates/ocash-app/src/queries/history.rs`: `history_for(&self, entity: &EntityRef, before_seq: Option<Seq>, limit: u32)`. Update its M3 callers and tests.
- Test: `crates/ocash-app/tests/library.rs`, `crates/ocash-storage-sqlite/tests/files.rs`

**Interfaces:**
- Produces, in `ocash_app::ports`:
  ```rust
  pub enum FileKind { Encrypted, Plain, NotAnOcashBook }
  pub trait BookFiles: Send + Sync + 'static {
      type Store: BookStore + 'static;
      fn open(&self, path: &Path, key: Option<BookKey>) -> Result<OpenOutcome<Self::Store>, AppError>;
      fn key_matches(&self, store: &Self::Store, key: BookKey) -> Result<bool, AppError>;
      fn raw_key<'a>(&self, store: &'a Self::Store) -> Option<&'a RawKey>;
      fn book_id(&self, store: &Self::Store) -> Result<BookId, AppError>;
      fn close(&self, store: Self::Store) -> Result<(), AppError>;
      /// `None` when no file is there.
      fn probe(&self, path: &Path) -> Result<Option<FileKind>, AppError>;
  }
  ```
- Produces, in `ocash_app::library`:
  - `pub struct Library<F: BookFiles>`, built with `Library::new(files: F, clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>)`.
  - `pub struct BookHandle { pub path: PathBuf, generation: u64 }`. It is `Clone`, `Eq` and `Debug`, and carries no key.
  - Opening:
    - `pub fn open(&self, path: &Path, key: Option<BookKey>) -> Result<OpenOutcome<BookHandle>, AppError>`.
    - The path is canonicalised.
    - If the book is already open, `open` checks the key with `key_matches` and never opens the file twice (DOM-BOOK rule 13).
    - An encrypted open book needs a key: without one the result is `NeedsKey`, with a wrong one `WrongKey`.
  - Calls:
    - `pub fn with_session<T>(&self, h: &BookHandle, f: impl FnOnce(&BookSession<F::Store>) -> T) -> Result<T, AppError>`.
    - It fails with `AppError::BookClosed` (`app.book_closed`) when the handle's generation is gone.
  - Closing:
    - `pub fn release(&self, h: BookHandle) -> Result<(), AppError>`: the last handle closes the book.
    - `pub fn close_all(&self, path: &Path) -> Result<(), AppError>`: ends every handle and closes the book.
    - Both wait until calls in flight have returned (they hold `Arc` clones), then call `BookFiles::close`.
  - Reading:
    - `pub fn raw_key_of(&self, h: &BookHandle) -> Result<Option<RawKey>, AppError>`: a copy, for the keychain only.
    - `pub fn book_id_of(&self, h: &BookHandle) -> Result<BookId, AppError>`.
    - `pub fn is_open(&self, path: &Path) -> bool`.
  - Listing:
    - `pub fn list_folder(&self, folder: &Path) -> Result<Vec<BookFileEntry>, AppError>`.
    - `pub struct BookFileEntry { pub file_name: String, pub kind: FileKind }`.
    - It lists regular `*.ocash` files directly in `folder` (no recursion), sorted by file name, and never opens them (DOM-BOOK rule 22).
  - Validation: `pub fn resolve_in_folder(folder: &Path, file_name: &str) -> Result<PathBuf, AppError>`.
    - It accepts a single path component ending in `.ocash`, with no separators, `..` or NUL.
    - The canonical result must lie inside the canonical folder.
    - Otherwise it fails with `AppError::BadFileName` (`web.bad_file_name`).
- Produces, in storage: `pub struct SqliteBookFiles;` with `impl BookFiles for SqliteBookFiles { type Store = Book; … }`. `probe` reads the header:
  - `SQLite format 3\0` with `application_id` `0x4F434153` gives `Plain`;
  - another SQLite file gives `NotAnOcashBook`;
  - anything else gives `Encrypted`.

- [ ] **Step 1: Write the failing tests** (`library.rs` uses `SqliteBookFiles` and temp books)

```rust
#[test] fn dom_book_ac17_second_open_returns_the_same_book() { /* plain book: open twice → both Opened; with_session on each sees one history (create on h1, undo via h2 works) */ }
#[test] fn open_encrypted_book_again_needs_its_key() { /* h1 open with raw key; open(None) → NeedsKey; wrong raw → WrongKey; right → Opened */ }
#[test] fn last_release_closes_cleanly_and_drops_the_key() { /* release both → is_open false; reopen with wrong key → WrongKey (not a stale book) */ }
#[test] fn close_all_waits_for_a_call_in_flight() {
    // thread A: with_session(h1, |s| { barrier.wait(); sleep 100 ms; s.create_transaction(..) })
    // main: barrier.wait(); close_all(path) → Ok; A's command committed; with_session(h2) → Err(BookClosed);
    // reopen: the transaction is there and the book was closed cleanly (no integrity check reported).
}
#[test] fn dom_book_ac16_list_folder_marks_encrypted_and_plain() {
    // folder: a.ocash (encrypted), b.ocash (plain), notes.txt, c.ocash (other SQLite app id), sub/d.ocash
    // → [a: Encrypted, b: Plain, c: NotAnOcashBook]; nothing opened (is_open false for all)
}
#[test] fn resolve_in_folder_rejects_escapes() {
    for bad in ["../x.ocash", "sub/x.ocash", "/etc/x.ocash", "x.ocash\0", "x.txt", "..", "", "sub\\x.ocash"] {
        assert!(matches!(resolve_in_folder(&dir, bad), Err(AppError::BadFileName)), "{bad:?}");
    }
    // a symlink link.ocash → ../outside.ocash (unix only) → BadFileName
}
#[test] fn history_for_pages_by_seq() { /* 3 edits of one account; limit 2 → newest 2; before_seq → the oldest */ }
```

- [ ] **Step 2: Run them and confirm they fail**

Run: `cargo test -p ocash-app --test library`
Expected: compile errors (`Library`, `BookFiles` and `SqliteBookFiles` are unresolved).

- [ ] **Step 3: Implement**
- Inside `Library`, keep `Mutex<HashMap<PathBuf, Entry { session: Arc<BookSession<F::Store>>, generation: u64, handles: usize }>>`.
- A handle stays valid while its path's entry has the same generation.
- To close, remove the entry, then wait for in-flight calls with `Arc::try_unwrap` in a loop with 10 ms sleeps. Then call `BookSession::into_store` and `close`.

- [ ] **Step 4: Run them and confirm they pass**

Run: `cargo test -p ocash-app && cargo test -p ocash-storage-sqlite`
Expected: PASS.

- [ ] **Step 5: Run the gate and commit**

`just check`, then commit: `DOM-BOOK: Library of open books over the BookFiles port, folder listing (AC16 core, AC17)`.

---

### Task 3: `ocash-api` crate: DTOs, `ApiError`, TS generation

**Files:**
- Create:
  - `crates/ocash-api/Cargo.toml`
  - `src/lib.rs`, `src/wire.rs` (`DecimalText`, `DateText`, `TimestampText`, `IdText`, `SecretText` and their conversions), `src/error.rs`, `src/security.rs`
  - `src/dto/{mod,book,transaction,account,commodity,price,history,register,sidebar,lifecycle}.rs`
  - `src/gen.rs`, `src/bin/gen-ts.rs`
  - `ui/src/api/generated/types.ts`, `ui/src/api/generated/operations.ts`, `ui/src/api/generated/README.md` (one line: generated by `just gen`, do not edit)
- Modify: `justfile` (`gen`, `gen-check`; `check` runs `gen-check`), `Cargo.toml` (workspace `ts-rs = "12"`)
- Test: `crates/ocash-api/tests/wire.rs`, `crates/ocash-api/tests/generated.rs`

**Interfaces:**
- Produces, in `ocash_api::wire`:
  - Each wire type has `TryFrom<&XText>` into its domain type (`Decimal`, `Date`, `Timestamp`, `Uuid`) and `From` back.
  - A conversion failure gives `ApiError::bad_field("<field>")`.
  - `SecretText::into_passphrase(self) -> Result<Passphrase, ApiError>` gives `key.empty` or `key.too_long`.
  - `SecretText::into_recovery_key(self) -> Result<RawKey, ApiError>` gives the codes of `RecoveryKeyError`.
- Produces, in `ocash_api::error`:
  ```rust
  #[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
  pub struct ApiError {
      pub code: String,
      #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
      pub params: BTreeMap<String, String>,
      #[serde(default, skip_serializing_if = "Vec::is_empty")]
      pub details: Vec<ApiError>,
  }
  impl From<AppError> for ApiError
  ```
  - `Transaction` and `Price` errors put one entry per violation in `details`.
  - `Batch` sets `params.index`. `NotFound` sets `params.entity`. `TooNew` sets `params.format_version`.
  - Constructors: `ApiError::new(code)`, `.with(key, value)`, `bad_request()`, `bad_field(name)`, `unknown_operation()`.
  - `pub fn kind(&self) -> ErrorKind`, where `ErrorKind` is `BadRequest`, `UnknownOperation`, `Session`, `Forbidden`, `App`, `RateLimited`, `Busy` or `Internal`. It is chosen by code prefix: `store.*` is `Internal`, `session.*` is `Session`, and so on. Transports map `ErrorKind` to their status (decision 9).
- Produces, in `ocash_api::security`: `pub const CONTENT_SECURITY_POLICY: &str`, the exact text of NFR-SECURITY 6.1 on one line, with directives separated by `; `.
- Produces the DTOs, one per app type. Each has `From<app type>`, and for inputs `TryFrom<dto> for app type`:
  - Transactions: `TransactionDto`, `SplitDto`, `VoidDto`, `TransactionDraftDto`, `SplitDraftDto`, `TransactionEditDto`.
  - Accounts and commodities: `AccountDraftDto`, `AccountUpdateDto`, `CommodityChoiceDto`, `SecurityDraftDto`.
  - Prices and settings: `PriceDraftDto`, `BookSettingsDto`.
  - Results and history: `CommittedDto<T>` (`value`, `seq`), `SummaryDto`, `PreviewDto`, `HistoryEntryDto`, `HistoryQueryDto`, `EntityRefDto`, `IntegrityReportDto`.
  - Register and sidebar: `RegisterPageDto`, `RegisterEntryDto`, `SidebarBalancesDto`, `SidebarRowDto`, `SidebarValueDto`.
  - Lifecycle: `KeyInput` (`{ kind: "passphrase", passphrase: SecretText } | { kind: "recovery_key", recovery_key: SecretText }`), `OpenResultDto` (one variant per `OpenOutcome`; `opened` carries `BookInfoDto { book_id, name, encrypted, format_version }`; `damaged` carries `problems: Vec<ApiError>` and `latest_backup: Option<String>`), `BookFileDto { file_name, status: "unlockable" | "unencrypted" | "not_an_ocash_book" }`, `StrengthDto { score, warning, suggestions }`.
  - Every field mirrors its source type and uses the wire types.
- Produces, in `ocash_api::gen`:
  - `pub fn types_ts() -> String` (every DTO's `decl()`, sorted by name, behind a header comment).
  - `pub fn operations_ts() -> String` (filled in by Task 4).
  - The `gen-ts` binary writes both files under `ui/src/api/generated/`.

- [ ] **Step 1: Write the failing tests**

```rust
// wire.rs
#[test] fn decimals_are_strings_on_the_wire() {
    let dto = SplitDto { value: DecimalText::from(dec!(12.50)), .. };
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["value"], serde_json::json!("12.50"));
}
#[test] fn bad_decimal_names_the_field() { /* value "12,5" → ApiError code api.bad_request, params.field "value" */ }
#[test] fn requests_reject_unknown_fields() { /* TransactionDraftDto with "extra": 1 → serde error */ }
#[test] fn secret_text_debug_is_redacted() { /* format!("{:?}") == "[redacted]" */ }
#[test] fn app_errors_map_to_codes_without_user_data() {
    // AppError::Transaction(two violations) → code "transaction.invalid", two details with their codes;
    // AppError::Batch { index: 3, .. } → params {"index": "3"}
}
#[test] fn csp_matches_the_spec_text() {
    assert_eq!(CONTENT_SECURITY_POLICY, "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'");
}

// generated.rs
#[test] fn generated_types_are_up_to_date() {
    let committed = std::fs::read_to_string(repo_root().join("ui/src/api/generated/types.ts")).unwrap();
    assert_eq!(committed, ocash_api::gen::types_ts(), "run `just gen`");
}
#[test] fn generated_types_have_no_number_for_money() {
    let ts = ocash_api::gen::types_ts();
    assert!(ts.contains("export type DecimalText = string;"));
    // no field named value/amount/balance/price typed number
}
```

- [ ] **Step 2: Run them and confirm they fail**

Run: `cargo test -p ocash-api`
Expected: compile errors (the crate is empty).

- [ ] **Step 3: Implement the crate, the DTOs and the generator. Add the recipes:**

```
gen:
    cargo run -q -p ocash-api --bin gen-ts
gen-check:
    cargo test -q -p ocash-api --test generated
```

In `check`, `gen-check` comes after the other tests. Then run `just gen` to create the committed files.

- [ ] **Step 4: Run them and confirm they pass**

Run: `cargo test -p ocash-api`
Expected: PASS.

- [ ] **Step 5: Run the gate and commit**

`just check`, then commit: `ADR 0003: ocash-api DTOs, ApiError and generated TypeScript types`.

---

### Task 4: The operations table and `call_book`

**Files:**
- Create: `crates/ocash-api/src/operations.rs`, `crates/ocash-api/src/dispatch.rs`
- Modify: `crates/ocash-api/src/gen.rs` (`operations_ts`), `ui/src/api/generated/operations.ts`
- Test: `crates/ocash-api/tests/dispatch.rs`, `crates/ocash-api/tests/contract.rs`

**Interfaces:**
- Consumes: `BookSession`, `Origin`, the DTOs from Task 3, `MAX_PAGE`.
- Produces:
  ```rust
  pub enum Scope { Book, Desktop, Web, Any }
  pub struct Operation { pub name: &'static str, pub scope: Scope, pub list: bool }
  pub static OPERATIONS: &[Operation];
  pub fn call_book<S: BookStore>(session: &BookSession<S>, origin: Origin, name: &str,
      request: serde_json::Value) -> Result<serde_json::Value, ApiError>;
  pub fn call_any(name: &str, request: serde_json::Value) -> Result<serde_json::Value, ApiError>;
  ```
  - `call_book` gives `api.unknown_operation` for a name that isn't a `Book` operation, and `api.bad_request` for JSON that doesn't fit the request type.
  - For `list` operations it checks `limit` (1–500) before calling the app, and fails with `app.page_size`.
  - `call_any` runs the `Any` operations.
- One macro, `operations! { name: scope, list?, Request => Response; … }`, produces `OPERATIONS`, the `match` in `call_book` and `call_any`, and the `operations_ts()` text: `export interface Operations { <name>: { request: <Req>; response: <Resp> }; … }`. `Desktop` and `Web` entries appear in the table and in TS only. Their handlers live in the apps.
- The operations, with request fields mapped 1:1 to the `BookSession` parameters (minus `origin`):

  | Scope | Operations |
  |-------|------------|
  | Book, commands | `create_transaction`, `create_transactions`, `update_transaction`, `void_transaction`, `unvoid_transaction`, `delete_transaction`, `create_account`, `update_account`, `delete_account`, `create_security`, `set_commodity_scale`, `delete_commodity`, `set_price`, `delete_price`, `update_settings`, `rename_book`, `check_book`, `compact_history`, `undo`, `redo` |
  | Book, queries | `peek_undo`, `peek_redo`, `register_go_to_date`, `register_position_of`; list queries: `register_page`, `history`, `history_for`, `sidebar_balances` (request `{ today, period, sign_mode, offset, limit }`, response rows `offset..offset+limit` plus `net_worth` and `total`) |
  | Any | `estimate_passphrase` (`{ passphrase: SecretText, book_name, file_name }` → `StrengthDto`) |
  | Web | `server_info`, `list_books`, `unlock`, `lock`, `lock_everywhere`, `session_status`, `session_touch` (DTOs in Task 6) |
  | Desktop | `open_book`, `close_book`, `lock_book`, `forget_device`, `keychain_available` (DTOs in Task 9) |

- [ ] **Step 1: Write the failing tests** (`dispatch.rs` uses a temp plain book through `Library` and `SqliteBookFiles`)

```rust
#[test] fn create_then_page_the_register_through_json() {
    // create_account ×2, create_transaction (json with decimal strings), register_page limit 10
    // → one row, amount "-12.50", balance "-12.50"; committed.seq increases
}
#[test] fn undo_through_json_returns_its_summary() { /* … undo → value.summary.kind == "transaction" */ }
#[test] fn domain_errors_come_back_as_codes() { /* unbalanced transaction → code transaction.invalid, details non-empty */ }
#[test] fn unknown_operation_and_bad_json() {
    // "nope" → api.unknown_operation; register_page with limit "ten" → api.bad_request;
    // with an unknown field → api.bad_request; "unlock" through call_book → api.unknown_operation
}
#[test] fn origin_is_recorded_from_the_transport() { /* call with Origin::Web → history entry origin "web" */ }

// contract.rs
#[test] fn nfr_performance_ac3_every_list_operation_takes_a_page_size() {
    for op in OPERATIONS.iter().filter(|o| o.list) {
        // request with the minimal valid fields and limit 501 → app.page_size; limit 0 → app.page_size
    }
    assert_eq!(OPERATIONS.iter().filter(|o| o.list).count(), 4);
}
#[test] fn operation_names_are_unique_snake_case() {}
#[test] fn generated_operations_are_up_to_date() { /* compare ui/src/api/generated/operations.ts */ }
```

- [ ] **Step 2: Run them and confirm they fail**

Run: `cargo test -p ocash-api --test dispatch --test contract`
Expected: compile errors (`call_book` and `OPERATIONS` are unresolved).

- [ ] **Step 3: Implement the macro, `call_book` and `call_any`. Then run `just gen`.**

- [ ] **Step 4: Run them and confirm they pass**

Run: `cargo test -p ocash-api`
Expected: PASS.

- [ ] **Step 5: Run the gate and commit**

`just check`, then commit: `ADR 0003, NFR-PERFORMANCE: operations table and dispatcher; page sizes capped in the contract (AC3)`.

---

### Task 5: `ocash-server`: config, routing, headers, CSRF, logging

**Files:**
- Create:
  - `apps/server/Cargo.toml`
  - `src/main.rs` (parses `--config`, loads the config, initialises logging, hardens the process, serves)
  - `src/lib.rs`: `pub fn router(state: AppState) -> Router`
  - `src/config.rs`, `src/headers.rs`, `src/csrf.rs`, `src/client.rs`, `src/logging.rs`, `src/hardening.rs`, `src/api.rs`
- Modify: `Cargo.toml` (workspace members and dependencies), `justfile` (`serve`)
- Test: `apps/server/tests/common/mod.rs`, `tests/config.rs`, `tests/headers.rs`, `tests/csrf.rs`, `tests/smoke.rs`

**Interfaces:**
- Consumes: `call_book`, `call_any`, `OPERATIONS`, `ApiError::kind`, `CONTENT_SECURITY_POLICY`, `Library<SqliteBookFiles>`.
- Produces:
  - `pub struct Config { pub listen: SocketAddr, pub books_folder: PathBuf, pub ui_folder: Option<PathBuf>, pub idle_timeout_minutes: u32, pub session_max_hours: u32, pub trusted_proxies: Vec<IpAddr>, pub public_origin: Option<String>, pub allow_insecure_http: bool, pub show_book_list: bool }`
  - `Config::load(file: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> Result<Config, ConfigError>`. Its errors name the key.
  - `pub struct AppState { config, library: Arc<Library<SqliteBookFiles>>, clock: Arc<dyn Clock>, sessions, limiter, gate }`. Tasks 6 and 7 fill in the last three.
  - `client::Client { addr: IpAddr, https: bool }`, from `ConnectInfo` plus the trusted-proxy rule (Task 7 completes it).
- Routes:
  - `POST /api/v1/{name}`: an `Any` operation goes to `call_any`. A `Book` operation resolves the session (Task 6) and runs `call_book(.., Origin::Web, ..)` in `spawn_blocking`. A `Web` operation goes to its handler (Task 6).
  - Everything else: `ServeDir` on `ui_folder`, falling back to its `index.html`. Without `ui_folder` the answer is 404.
- Middleware, outermost first:
  1. Request logging: `op`, `status`, `duration_ms`.
  2. Security headers on every response (NFR-SECURITY 6.1). `Cache-Control: no-store` on `/api/*` and on every `index.html` response.
  3. The body limit, 1 MiB.
  4. CSRF on `/api/*`: method `POST`, `Content-Type` that is `application/json` (parameters allowed), `X-Ocash-Request: 1`, and `Origin` equal to `public_origin` or `{scheme}://{Host}`. Anything else is 403 `api.csrf`.
- Logging:
  - `tracing_subscriber` writes JSON to stdout at level `info`; `RUST_LOG` overrides it.
  - The panic hook logs only the location and `code=panic`.
  - When `listen` isn't loopback, startup logs a `warn` naming HTTPS proxy, `trusted_proxies` and `public_origin` (NFR-SECURITY 5.6).
- Hardening: `harden_process()` turns off core dumps. On Linux it calls `rustix::process::set_dumpable_behavior(NotDumpable)`; on other unix systems it sets `RLIMIT_CORE` to 0; on Windows it does nothing (NFR-SECURITY 7.3).

- [ ] **Step 1: Write the failing tests**

```rust
// config.rs
#[test] fn defaults() { /* empty file → listen 127.0.0.1:7342, idle 15, max 1, show_book_list true, allow_insecure_http false */ }
#[test] fn env_overrides_file() { /* file idle 30, OCASH_IDLE_TIMEOUT_MINUTES=60 → 60 */ }
#[test] fn out_of_range_names_the_key() { /* idle 4 → Err mentioning "idle_timeout_minutes"; session_max_hours 73 → mentions it */ }

// headers.rs
#[tokio::test] async fn nfr_security_ac16_headers_on_every_response() {
    for (method, path) in [("GET", "/"), ("GET", "/missing.js"), ("POST", "/api/v1/server_info"), ("POST", "/api/v1/nope")] {
        let r = send(&app, method, path).await;
        assert_eq!(r.headers()["content-security-policy"], CONTENT_SECURITY_POLICY);
        assert_eq!(r.headers()["x-content-type-options"], "nosniff");
        assert_eq!(r.headers()["referrer-policy"], "no-referrer");
        assert_eq!(r.headers()["cross-origin-opener-policy"], "same-origin");
        let pp = r.headers()["permissions-policy"].to_str().unwrap();
        for f in ["camera=()", "microphone=()", "geolocation=()", "payment=()", "usb=()"] { assert!(pp.contains(f)); }
    }
    // /api/* and "/" (index.html) carry cache-control: no-store
}

// csrf.rs
#[tokio::test] async fn nfr_security_ac15_rejects_missing_header_foreign_origin_and_form_type() {
    // valid baseline: POST /api/v1/estimate_passphrase with json, X-Ocash-Request: 1, Origin http://127.0.0.1:7342 → 200
    // without X-Ocash-Request → 403 api.csrf; Origin https://evil.example → 403; no Origin → 403;
    // Content-Type application/x-www-form-urlencoded → 403; GET /api/v1/estimate_passphrase → 403 (or 405) and no handler ran
}
#[tokio::test] async fn public_origin_is_honoured() { /* public_origin https://books.example → that Origin passes, the Host-derived one fails */ }
#[tokio::test] async fn oversized_body_is_rejected_without_panic() { /* 2 MiB body → 413 */ }

// smoke.rs
#[tokio::test] async fn serves_on_a_real_socket() { /* bind 127.0.0.1:0, write a raw HTTP/1.1 POST /api/v1/server_info over tokio::net::TcpStream (with the CSRF headers) → status line 200 */ }
```

- [ ] **Step 2: Run them and confirm they fail**

Run: `cargo test -p ocash-server`
Expected: compile errors (the crate is new).

- [ ] **Step 3: Implement.**
- In this task, `server_info` returns a stub `{ "show_book_list": .., "unlock_allowed": true }`. Task 7 makes `unlock_allowed` real.
- Book operations return 401 `session.missing` until Task 6.
- Add the recipe `serve: cargo run -p ocash-server -- {{ARGS}}`.

- [ ] **Step 4: Run them and confirm they pass**

Run: `cargo test -p ocash-server`
Expected: PASS.

- [ ] **Step 5: Run the gate and commit**

`just check`, then commit: `NFR-SECURITY: ocash-server skeleton with config, security headers, CSRF and logging (AC15, AC16 server)`.

---

### Task 6: Web sessions, unlock and lock

**Files:**
- Create: `apps/server/src/sessions.rs`, `apps/server/src/web_ops.rs`
- Modify: `apps/server/src/api.rs`, `src/lib.rs`, `crates/ocash-api/src/dto/lifecycle.rs` (the web DTOs), `ui/src/api/generated/*`
- Test: `apps/server/tests/sessions.rs`, `apps/server/tests/unlock.rs`

**Interfaces:**
- The web DTOs, in `ocash-api`:

  | Operation | Request | Response |
  |-----------|---------|----------|
  | `server_info` | `{}` | `{ show_book_list, unlock_allowed, idle_timeout_minutes, session_max_hours }` |
  | `list_books` | `{}` | `{ books: Vec<BookFileDto> }` |
  | `unlock` | `{ file_name, key: KeyInput }` | `UnlockResultDto` |
  | `lock`, `lock_everywhere`, `session_touch` | `{}` | `{}` |
  | `session_status` | `{}` | `{ idle_seconds_left, max_seconds_left }` |

  - `list_books` gives 403 `web.book_list_hidden` when `show_book_list` is false.
  - `UnlockResultDto`:
    - `{ kind: "unlocked", book: BookInfoDto, failed_attempts: Option<FailedAttemptsDto { count, latest_at: TimestampText, latest_address: String }> }`;
    - or one of `wrong_key`, `not_found`, `not_an_ocash_book`, `unencrypted`, `in_use`, `too_new { format_version }`, `needs_migration { format_version }`, `damaged { … }`.
- Produces `sessions::Sessions`:
  - `create(&self, handle: BookHandle, now) -> (SessionId, Vec<BookHandle>)`. Evicted sessions return their handles, and the caller releases them.
  - `resolve(&self, cookie: &str, now, background: bool) -> Result<BookHandle, ApiError>`. It applies idle and maximum age, ends expired sessions, records end reasons (decision 6) and compares hashes in constant time.
  - `end(&self, id, reason)`.
  - `end_all_for(&self, path, reason) -> Vec<BookHandle>`.
  - `prefix(id) -> String`: the first 8 hex characters of SHA-256, for logs.
  - Each `SessionId` holds `Zeroizing<String>`, with a redacting `Debug`.
- The unlock flow, in `web_ops.rs`:
  1. Resolve the file with `resolve_in_folder`.
  2. Probe it. A `Plain` file answers `unencrypted` without opening.
  3. Turn the `KeyInput` into a `BookKey`.
  4. Run `library.open` in `spawn_blocking`.
  5. On `Opened`:
     - create the session, release any evicted handles, and set the cookie `ocash_session=<id>; HttpOnly; SameSite=Strict; Path=/`, adding `; Secure` when `client.https`;
     - return `failed_attempts` for this book (Task 7 records them; until then it is `None`).
  6. A wrong key goes to the limiter (Task 7) and answers `wrong_key`.
- Expiry: a resolve that finds an expired session releases its handle. When a session's handle is released, `Library` closes the book if no handle is left, which wipes the key.
- Lock: `lock` ends its own session (`session.locked`). `lock_everywhere` ends every session on that book (`session.locked_elsewhere` for the others) and calls `library.close_all`.

- [ ] **Step 1: Write the failing tests** (`unlock.rs` creates encrypted books in a temp `books_folder` and unlocks with their recovery keys from `recovery_key::encode`)

```rust
#[tokio::test] async fn nfr_security_ac9_unlock_sets_a_session_cookie_without_key_material() {
    // unlock → 200 kind "unlocked"; set-cookie starts "ocash_session=", contains HttpOnly, SameSite=Strict, Path=/;
    // no Expires, no Max-Age, no Secure (plain loopback); the value is 64 hex chars and contains
    // neither the recovery key nor its hex
}
#[tokio::test] async fn wrong_key_is_wrong_key() { /* other book's recovery key → kind "wrong_key", no cookie */ }
#[tokio::test] async fn dom_book_ac16_list_books_over_http() {
    // enc.ocash (name "Secret Name"), plain.ocash → [{enc.ocash, unlockable}, {plain.ocash, unencrypted}];
    // body does not contain "Secret Name"
}
#[tokio::test] async fn nfr_security_ac23_hidden_book_list() {
    // show_book_list=false → list_books 403 web.book_list_hidden; server_info.show_book_list false;
    // unlock by file name still works
}
#[tokio::test] async fn unencrypted_book_cannot_be_unlocked() { /* plain.ocash → kind "unencrypted"; library.is_open false */ }
#[tokio::test] async fn bad_file_names_open_nothing() { /* Review Focus 1 list → 400 web.bad_file_name */ }
#[tokio::test] async fn dom_history_ac15_two_tabs_share_one_history() {
    // unlock (cookie A); create_account ×2 + create_transaction with cookie A; undo with cookie A
    // (second tab = same cookie) → the transaction is gone; also: a second session B on the same book
    // undoes the next transaction created by A
}

// sessions.rs (ManualClock in tests/common)
#[tokio::test] async fn nfr_security_ac7_idle_and_maximum_age() {
    // idle 15: advance 14 min → session_status idle_seconds_left 60 (background, does not refresh);
    // advance 1 more min → book op → 401 session.idle; library.is_open(path) false (only session)
    // new session: activity every 10 min for 60 min → at 60 min → 401 session.max_age
    // touch at 14 min → idle timer restarts
}
#[tokio::test] async fn background_requests_do_not_count_as_activity() { /* X-Ocash-Background: 1 at minute 10 → idle at 15 still */ }
#[tokio::test] async fn nfr_security_ac10_sixth_session_evicts_the_oldest() {
    // 5 unlocks → 5 cookies work; 6th → cookie 1 gets 401 session.locked_elsewhere, cookies 2–6 work
}
#[tokio::test] async fn nfr_security_ac10_lock_everywhere_ends_all_and_wipes_the_key() {
    // 2 sessions; lock_everywhere on one → both 401 (session.locked / session.locked_elsewhere);
    // library.is_open false; unlock again with a wrong key → wrong_key (Review Focus 3), right key → unlocked
}
#[tokio::test] async fn lock_ends_only_this_session() { /* 2 sessions; lock on A → A 401 session.locked, B works, book still open */ }
#[tokio::test] async fn unknown_cookie_reports_a_restart() { /* random 64-hex cookie → 401 session.unknown; no cookie → session.missing */ }
#[tokio::test] async fn lock_everywhere_during_a_command() { /* Review Focus 2: spawn create_transactions of 500 items; lock_everywhere meanwhile → command either committed fully or not at all; reopen: clean close, history consistent */ }
```

- [ ] **Step 2: Run them and confirm they fail**

Run: `cargo test -p ocash-server --test unlock --test sessions`
Expected: they fail with 401 `session.missing` or 404, because the handlers don't exist yet.

- [ ] **Step 3: Implement the sessions, the web operations and the session resolution for book operations. Then run `just gen`.**

- [ ] **Step 4: Run them and confirm they pass**

Run: `cargo test -p ocash-server`
Expected: PASS.

- [ ] **Step 5: Run the gate and commit**

`just check`, then commit: `NFR-SECURITY, DOM-BOOK, DOM-HISTORY: web sessions, unlock and lock (NFR-SECURITY AC7 server, AC9, AC10, AC23; DOM-BOOK AC16; DOM-HISTORY AC15)`.

---

### Task 7: Rate limits, the derivation gate, trusted proxies and plain-HTTP refusal

**Files:**
- Create: `apps/server/src/limiter.rs`, `apps/server/src/gate.rs`
- Modify: `apps/server/src/client.rs`, `src/web_ops.rs`, `src/api.rs`
- Test: `apps/server/tests/limits.rs`, `apps/server/tests/proxy.rs`, unit tests in `gate.rs`

**Interfaces:**
- Produces `limiter::Limiter`:
  - `check(&self, addr: IpAddr, now) -> Result<(), RetryAfter(u64 seconds)>`.
  - `failure(&self, addr, now, book: &Path)`, which also records the failure for FEAT-UNLOCK 6.6.
  - `success(&self, book: &Path) -> Option<FailedAttempts>`: takes and clears the failures for that book since its last successful unlock.
  - Rule:
    - Failures less than 15 minutes after the previous failure form a *streak*.
    - With `n` failures in the streak and `n ≥ 5`, the next attempt is allowed at `last_failure + 2^(n-5)` seconds, capped at 900.
    - An earlier attempt gets 429 `unlock.too_many_attempts` with `params.retry_after_seconds` and the header `Retry-After: <ceil seconds>`.
    - A streak ends 15 minutes after its last failure.
  - At most 10,000 addresses are tracked. Entries whose streak ended are pruned on each `failure`. When the table is full, the entry with the oldest last failure is dropped.
- Produces `gate::DerivationGate`:
  - `fn enter(&self) -> Result<GatePermit, Busy>`. At most 2 permits are held. At most 10 callers wait in a blocking queue (`Mutex` + `Condvar`). Any further caller gets `Busy` at once, which maps to 503 `unlock.busy`.
  - `unlock` and `estimate_passphrase` hold a permit around key derivation and opening.
- `client.rs`:
  - When the peer is in `trusted_proxies`, the effective address is the right-most `X-Forwarded-For` entry that isn't a trusted proxy, and `https` is `X-Forwarded-Proto == "https"`.
  - Otherwise the address is the peer and `https` is false (the server has no TLS of its own).
- The plain-HTTP rule: `unlock_allowed(config, client) = client.https || client.addr.is_loopback() || config.allow_insecure_http`. A refused `unlock` or `estimate_passphrase` gets 403 `unlock.insecure_http` before any derivation. `server_info.unlock_allowed` reports the rule for the caller.

- [ ] **Step 1: Write the failing tests**

```rust
// limits.rs (ManualClock; wrong recovery keys, so no PBKDF2)
#[tokio::test] async fn nfr_security_ac11_delays_double_and_never_lock_out() {
    // 5 wrong unlocks from 10.0.0.1 at t=0 → wrong_key each (no 429)
    // 6th at t=0 → 429, Retry-After: 1, code unlock.too_many_attempts
    // t=1 s, wrong → wrong_key; immediately → 429 Retry-After: 2; t=3 wrong; → Retry-After: 4 …
    // keep failing until delay reaches 900 and stays 900
    // t = last failure + 900 s with the correct key → unlocked (no permanent lockout)
}
#[tokio::test] async fn fifteen_quiet_minutes_reset_the_streak() { /* 5 failures, advance 15 min, 5 more → no 429 */ }
#[tokio::test] async fn rate_limit_is_per_address() { /* 10.0.0.1 limited, 10.0.0.2 not */ }
#[tokio::test] async fn rejected_attempts_do_not_extend_the_delay() { /* 429s at t=0.5 don't change Retry-After at t=0.9 */ }
#[test] fn limiter_table_stays_bounded() { /* 20,000 addresses × 1 failure → len ≤ 10,000; after 15 min one failure prunes all old */ }
#[tokio::test] async fn failed_attempts_are_reported_after_unlock() {
    // 2 wrong from 10.0.0.9 then correct → failed_attempts {count 2, latest_address "10.0.0.9"}; next unlock → None
}

// gate.rs unit test
#[test] fn nfr_security_ac12_two_run_ten_wait_rest_busy() {
    // 20 threads call enter() and hold the permit until a barrier is released;
    // assert max concurrently held == 2, exactly 8 got Busy, 12 eventually ran
}

// proxy.rs
#[tokio::test] async fn nfr_security_ac13_untrusted_forwarded_for_is_ignored() {
    // peer 10.0.0.5 (not trusted) with X-Forwarded-For 1.2.3.4 → limiter keyed on 10.0.0.5;
    // X-Forwarded-Proto https from it → no Secure cookie, and with listen 0.0.0.0 unlock refused
}
#[tokio::test] async fn trusted_proxy_headers_are_used() {
    // trusted_proxies [10.0.0.5]; XFF "1.2.3.4" → limiter keyed on 1.2.3.4; proto https → Secure cookie
}
#[tokio::test] async fn nfr_security_ac14_plain_http_from_another_machine_is_refused() {
    // listen 0.0.0.0:7342, peer 192.168.1.20, no TLS → unlock 403 unlock.insecure_http,
    // derivation counter (test hook on the gate) unchanged; server_info.unlock_allowed false;
    // peer 127.0.0.1 → unlock works; allow_insecure_http = true → 192.168.1.20 works
}
```

- [ ] **Step 2: Run them and confirm they fail**

Run: `cargo test -p ocash-server --test limits --test proxy && cargo test -p ocash-server --lib gate`
Expected: FAIL. There's no 429 yet, and `gate` is unresolved.

- [ ] **Step 3: Implement the limiter, the gate, the client resolution and the plain-HTTP rule. Wire them into `unlock`, `estimate_passphrase` and `server_info`.**

- [ ] **Step 4: Run them and confirm they pass**

Run: `cargo test -p ocash-server`
Expected: PASS.

- [ ] **Step 5: Run the gate and commit**

`just check`, then commit: `NFR-SECURITY: unlock rate limits, derivation gate, trusted proxies, plain-HTTP refusal (AC11, AC12, AC13, AC14)`.

---

### Task 8: The server's logs leak nothing

**Files:**
- Modify: `apps/server/src/logging.rs` (an optional writer, for tests)
- Test: `apps/server/tests/log_scan.rs`

**Interfaces:**
- Consumes: the router from Tasks 5–7.
- Produces `logging::init_with_writer(make_writer)`, used by the test to capture every line at level `debug`.

- [ ] **Step 1: Write the test**

```rust
#[tokio::test] async fn nfr_security_ac18_server_logs_contain_no_secrets_or_user_data() {
    // capture at debug. Book "Haushalt Geheim" with passphrase "glacier tulip mortar violin" (one real
    // derivation); unlock once with a wrong passphrase, once right; create accounts "Girokonto Spezial"
    // and "Lebensmittel Spezial", a transaction "Bäckerei Sonnenschein" of 47.11; an unbalanced
    // transaction (error); undo; estimate_passphrase; lock.
    // Scan all captured text: none of the passphrase, the recovery key (grouped and ungrouped),
    // the session cookie value, "Haushalt Geheim", "Girokonto Spezial", "Lebensmittel Spezial",
    // "Bäckerei Sonnenschein", "47.11". The 8-hex session prefix does appear.
}
```

- [ ] **Step 2: Run it.**

Run: `cargo test -p ocash-server --test log_scan`
Expected: it fails if any layer logs a body, a cookie or a DTO. If it passes at once, prove the scan works: temporarily log the request body and watch the test fail. Then revert and record it in the ledger.

- [ ] **Step 3: Fix any leak it finds, at its source.**

- [ ] **Step 4: Run it and confirm it passes**

Run: `cargo test -p ocash-server --test log_scan`
Expected: PASS.

- [ ] **Step 5: Run the gate and commit**

`just check`, then commit: `NFR-SECURITY: server log scan finds no secrets or user data (AC18 server part)`.

---

### Task 9: Tauri desktop shell and keychain

**Files:**
- Create:
  - `apps/desktop/Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`
  - `icons/icon.png` (a 512×512 placeholder generated in the step), `placeholder/index.html` ("ocash: the UI arrives in M5", no inline script or style)
  - `src/main.rs`, `src/lib.rs` (`pub fn builder() -> tauri::Builder<R>`), `src/ipc.rs`, `src/windows.rs`, `src/keychain.rs`, `src/navigation.rs`, `src/logging.rs`, `src/hardening.rs`
- Modify: `crates/ocash-api/src/dto/lifecycle.rs` (the desktop DTOs), `ui/src/api/generated/*`, `.github/workflows/ci.yml` (Ubuntu installs `libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev libdbus-1-dev` before `just check`), `justfile` (`dev: cargo run -p ocash-desktop`)
- Test: `apps/desktop/tests/ipc.rs`, `tests/config.rs`, unit tests in `keychain.rs`, `navigation.rs` and `logging.rs`

**Interfaces:**
- The desktop DTOs:

  | Operation | Request | Response |
  |-----------|---------|----------|
  | `open_book` | `{ path, key: Option<KeyInput>, remember: bool }` | `DesktopOpenDto` |
  | `close_book`, `lock_book` | `{}` | `{}` |
  | `forget_device` | `{}` | `{}` (deletes this book's keychain entry) |
  | `keychain_available` | `{}` | `{ available: bool }` |

  - `DesktopOpenDto { result: OpenResultDto, remembered_key_failed: bool }`.
- Produces in `ipc.rs`: `#[tauri::command] fn api(window: tauri::Window, state: State<'_, Desktop>, name: String, request: serde_json::Value) -> Result<serde_json::Value, ApiError>`. It routes by scope:
  - `Book` operations use the window's handle and `call_book(.., Origin::Desktop, ..)`.
  - `Any` operations go to `call_any`.
  - `Desktop` operations go to `windows.rs`.
  - `Web` operations give `api.unknown_operation`.
  - A window with no book gives `session.missing`. A handle closed by `lock_book` in another window gives `session.locked`.
- Produces in `windows.rs`: `Desktop { library: Library<SqliteBookFiles>, windows: Mutex<HashMap<String, BookHandle>>, keychain: Box<dyn KeyStore> }`. The flow of `open_book`:
  1. With no key, look the book up in the keychain. An encrypted file's header doesn't reveal its book id, so the keychain holds two entries per remembered book, both under the service `ocash`:
     - account = book id, secret = the raw key (NFR-SECURITY 8.1);
     - account = `path:<hex SHA-256 of the canonical path>`, secret = the book id. This is an index, so the key entry can be found before the book is open.
     If both entries are found, open with `BookKey::Raw`.
  2. If the remembered key gives `WrongKey`, delete both entries and return `NeedsKey` with `remembered_key_failed: true` (FEAT-UNLOCK 4.3).
  3. On `Opened` with `remember: true`, write both entries.
  4. `lock_book` calls `library.close_all(path)` (decision 11). `close_book` calls `library.release(handle)`.
- Produces in `keychain.rs`:
  - `pub trait KeyStore: Send + Sync { fn available(&self) -> bool; fn get(&self, account: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError>; fn set(&self, account: &str, secret: &[u8]) -> Result<(), KeyStoreError>; fn delete(&self, account: &str) -> Result<(), KeyStoreError>; }`
  - `OsKeyStore` uses `keyring::Entry::new("ocash", account)`. `available()` tries a probe entry.
  - `MemoryKeyStore` is for tests.
- Produces in `navigation.rs`: `pub fn is_app_url(url: &Url) -> bool`. It accepts `tauri://localhost/*` and `http://tauri.localhost/*` (Windows), plus the dev server URL in debug builds. The webview builder's `on_navigation` uses it (NFR-SECURITY 6.4).
- Produces in `logging.rs`:
  - `RotatingFile::new(dir, "ocash.log", 10 * 1024 * 1024, 5)`, a `std::io::Write` that rotates `ocash.log` → `ocash.log.1` … `.4` and deletes the oldest when the size is exceeded.
  - Logs go to `app.path().app_log_dir()` at `info` (NFR-SECURITY 9.4). The panic hook is the same as the server's.
- `tauri.conf.json`:
  - `app.security.csp` is `CONTENT_SECURITY_POLICY`; `app.withGlobalTauri` is false; `build.frontendDist` is `"placeholder"`.
  - One window, label `main`, title `ocash`.
- `capabilities/default.json` grants exactly `["allow-api"]` to the `main` window. `build.rs` declares `AppManifest::new().commands(&["api"])`.

- [ ] **Step 1: Write the failing tests**

```rust
// ipc.rs (tauri::test::mock_builder, MemoryKeyStore, temp books)
#[test] fn book_operations_run_on_the_windows_book() { /* open_book plain → opened; create_account via api; register_page → rows */ }
#[test] fn nfr_performance_ac3_desktop_caps_page_sizes() { /* every list op with limit 501 via ipc → app.page_size */ }
#[test] fn web_operations_are_not_exposed() { /* name "unlock" → api.unknown_operation */ }
#[test] fn no_book_in_window_is_session_missing() {}
#[test] fn nfr_security_ac21_remember_stores_the_derived_key_under_the_book_id() {
    // encrypted book, open with recovery key + remember → MemoryKeyStore has account == book id,
    // secret == raw key bytes, and no entry contains the passphrase or the recovery-key text
}
#[test] fn remembered_book_opens_without_a_key() { /* release; open_book(key None) → opened */ }
#[test] fn stale_remembered_key_is_removed() {
    // store a wrong key for the book id → open_book(None) → needs_key, remembered_key_failed true, entries gone
}
#[test] fn forget_device_removes_the_entry() {}
#[test] fn lock_book_closes_the_book_for_every_window() {
    // windows "main" and "second" open the same book; lock_book from main → library.is_open false;
    // api call from "second" → session.locked; no history entry was created (FEAT-UNLOCK 5.5)
}
#[test] fn dom_book_ac17_two_windows_share_the_open_book() { /* both open → one Library entry; no in_use */ }

// config.rs
#[test] fn nfr_security_csp_matches_the_server() { /* parse tauri.conf.json → app.security.csp == CONTENT_SECURITY_POLICY */ }
#[test] fn only_the_api_command_is_granted() { /* capabilities/default.json permissions == ["allow-api"] */ }

// unit tests
#[test] fn remote_urls_are_not_app_urls() { /* https://example.com → false; tauri://localhost/index.html → true */ }
#[test] fn rotating_file_keeps_five() { /* small limit; write 7× limit → ocash.log + .1…4 exist, .5 doesn't */ }
#[test] #[ignore = "needs an OS keychain"] fn os_keychain_round_trip() {}
```

- [ ] **Step 2: Run them and confirm they fail**

Run: `cargo test -p ocash-desktop`
Expected: compile errors (the crate is new).

- [ ] **Step 3: Implement the shell. Then run `just gen`.**

- [ ] **Step 4: Run them and confirm they pass**

Run: `cargo test -p ocash-desktop && cargo build -p ocash-desktop`
Expected: PASS, and the binary builds.

- [ ] **Step 5: Run the gate and commit**

`just check`, then commit: `NFR-SECURITY, FEAT-UNLOCK: Tauri desktop shell with the api command, CSP, navigation guard, keychain and log rotation (AC21 partly; NFR-PERFORMANCE AC3 desktop; DOM-BOOK AC17)`.

---

### Task 10: Server README, docs, roadmap and the final gate

**Files:**
- Create: `apps/server/README.md`:
  - every config key, with its default, range and `OCASH_*` variable;
  - the reverse-proxy and HTTPS requirement, with `trusted_proxies` and `public_origin` (ADR 0007, NFR-SECURITY UX notes);
  - that unencrypted books are unavailable in web mode;
  - the threat model sentence from ADR 0010.
- Modify:
  - `docs/architecture.md`: in the `ocash-api` row, specta becomes ts-rs; add a "Book lifecycle" paragraph on `BookFiles` and `Library` in `ocash-app`; extend the request-flow example with session resolution.
  - `docs/superpowers/plans/2026-12-05-roadmap.md`: the M4 row links this plan.
  - `specs/nfr/NFR-SECURITY.md`: no edits. Check that each criterion marked "Done in M4" in the table above has a named test (`grep -rn nfr_security_ac apps crates`), and list them in the change description.

- [ ] **Step 1: Make the edits.**

- [ ] **Step 2: Run the gate**

Run: `just check`
Expected: every crate is green, including `gen-check`.

- [ ] **Step 3: Commit**

Commit: `ADR 0003, NFR-SECURITY: server README, architecture notes for ocash-api, BookFiles and Library; roadmap links the M4 plan`.
