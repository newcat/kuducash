# ADR 0010: Encryption at rest; in web mode, unlocking the book is the login

- **Status:** accepted (amended by ADR 0011: the recovery key can be shown again on request)
- **Date:** 2026-12-05
- **Amends:** ADR 0004 (storage engine), and supersedes the _Authentication_ part of
  ADR 0007

## Context

Financial data is sensitive. Book files end up on laptops that get stolen, on NAS disks,
and in cloud backups. In web mode we don't want the server to store a password or
password hash at all. Instead, being able to decrypt the book should _be_ the
authentication.

Because the Rust core runs the accounting on the server (ADR 0003), the server process
must hold the decryption key in memory while a book is unlocked. True zero-knowledge,
where the server never sees plaintext, would need the core to run in the browser
(WASM) and is out of scope.

## Decision

### Threat model

Protects against: theft or loss of the device or disk, copies of the book file (backups,
cloud sync, shared machines), and other OS users. Does **not** protect against an
attacker who controls the machine or the server process while the book is unlocked.
The docs and UI state this honestly.

### Mechanism

- Books are encrypted with **SQLCipher 4** (rusqlite feature
  `bundled-sqlcipher-vendored-openssl`; this replaces "bundled SQLite" from ADR 0004).
  The whole file, including WAL and journal, is encrypted with AES-256 and HMAC-SHA512
  per page.
- **Key derivation:** SQLCipher 4 defaults (PBKDF2-HMAC-SHA512, 256,000 iterations,
  random per-file salt). An encrypted book therefore opens with its passphrase in any
  SQLCipher 4-compatible tool, so there is no lock-in.
- **A book is still one file.** No sidecar key files.
- `PRAGMA temp_store = MEMORY`, so no plaintext temp files reach the disk.

### Encryption is optional, on by default

- New books are encrypted by default. Users may opt out at creation with a clear
  explanation.
- Users can encrypt a plain book, decrypt an encrypted one, and change the passphrase
  later (SQLCipher rekey / export, done atomically via a new file plus rename).
- Passphrase strength is checked and explained (minimum rules defined in
  `NFR-SECURITY`), because PBKDF2 depends on a good passphrase.

### Recovery key (optional)

- The **recovery key is the raw 256-bit database key**, shown once as grouped base32
  text (for printing or a password manager). It unlocks the book without the
  passphrase (SQLCipher raw-key mode).
- When encrypting, KuduCash offers the recovery key and asks the user to confirm they saved
  it. Users may skip it after a clear warning that a lost passphrase means lost data.
- Changing the passphrase changes the key, so it **invalidates the old recovery key**
  and offers a new one. The UI says so explicitly.

### Desktop

- Opening an encrypted book prompts for the passphrase (or recovery key).
- **Opt-in per book, per device:** "Remember on this device" stores the _derived key_
  (never the passphrase) in the OS keychain (`keyring` crate: Windows Credential
  Manager, macOS Keychain, Linux Secret Service). Users can forget it at any time.

### Web mode (supersedes ADR 0007's authentication)

- **Web mode serves only encrypted books.** The server stores **no password and no
  password hash**.
- **Login = unlock:** the user picks a book and enters its passphrase (or recovery key)
  over TLS. The server tries to open the book. Success means an authenticated session;
  failure means "wrong passphrase", with no other detail.
- The key lives **only in server memory** (wrapped in `zeroize` types) for the session.
  Logout, idle timeout (default defined in `NFR-SECURITY`), or a server restart locks
  the book and wipes the key.
- Session cookie (`HttpOnly`, `Secure` behind HTTPS, `SameSite=Strict`) holds a random
  session ID, never key material. CSRF protection and login rate limiting stay as in
  ADR 0007; key derivation is deliberately slow, so concurrent unlock attempts are
  capped as well.
- A locked book cannot run background work (e.g. a future scheduled import). Specs for
  such features must handle that.

### Key hygiene (all modes)

- Passphrases, keys and recovery keys never appear in logs, error messages, crash
  reports, URLs or API responses (except the one-time recovery key display).
- Key material is held in `zeroize`/`secrecy` types and dropped as soon as possible.
- Plaintext **exports** (CSV, GnuCash, backups of a decrypted copy) are clearly marked
  as unencrypted in the UI.

## Alternatives considered

- _Zero-knowledge, client-side core (WASM) with an encrypted blob store on the server:_
  strongest guarantee, but a different architecture. Recorded as a possible future
  direction, not planned.
- _Argon2id-derived raw key:_ better resistance to GPU attacks than PBKDF2, but it
  needs plaintext KDF parameters stored outside SQLCipher's format (sidecar or custom
  container) and breaks compatibility with standard SQLCipher tools. Could be revisited
  by a later ADR if SQLCipher adds native support.
- _Data key wrapped by several key slots (LUKS style):_ recovery keys would survive a
  passphrase change, but the slots need storage outside the encrypted file (sidecar or
  custom container), which risks unrecoverable data loss if the files get separated.
- _Application-level field encryption:_ leaks structure and metadata, and is far more
  complex.

## Consequences

- SQLCipher and vendored OpenSSL (BSD-style and Apache-2.0 licenses) are AGPL-compatible
  dependencies.
- Specs needed: `FEAT-BOOK-ENCRYPTION` (create/encrypt/decrypt/change passphrase/recovery
  key UX), `FEAT-UNLOCK` (desktop and web unlock and lock), `NFR-SECURITY` (passphrase
  rules, timeouts, rate limits, logging rules).
- Tests cover: a wrong key fails cleanly; the recovery key unlocks; a passphrase change
  invalidates the old recovery key; no plaintext on disk after writes (scan the file and
  WAL for known plaintext markers); keys never appear in logs.
