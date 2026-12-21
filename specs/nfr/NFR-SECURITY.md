---
id: NFR-SECURITY
title: Security — passphrases, recovery keys, sessions, rate limits, transport, logging
status: implemented
depends_on: [DOM-BOOK, DOM-HISTORY, UX-PRINCIPLES, UX-APP-SHELL, NFR-I18N]
---

## Summary

The security requirements that ADR 0010 and several specs defer to. They cover:
passphrase rules and normalisation, the recovery-key format, idle locking, web-mode
sessions, rate limiting of unlock attempts, CSRF and transport rules, HTTP and webview
hardening, what may and may not be logged, memory hygiene, the OS keychain, file
permissions, and dependency hygiene. Features that handle secrets or run in web mode
must satisfy this spec.

## Context & motivation

Encryption is only as strong as the passphrase and the code around it. SQLCipher's key
derivation (PBKDF2-HMAC-SHA512, 256,000 iterations, ADR 0010) slows guessing but can't
save a weak passphrase. In web mode, KuduCash is a network service that holds a decryption
key in memory, so unlock attempts, sessions and requests need the same care as any
login system, even though there is no stored password.

**Threat model** (from ADR 0010): protect copies of book files and backups, other OS
users, and network attackers between browser and server, and guard against brute-force
unlock attempts, CSRF and XSS in web mode. Out of scope: an attacker who controls the
machine or the server process while a book is unlocked.

## User stories

- As a user, I want KuduCash to tell me if my passphrase is too weak, and how to make a
  good one, without arbitrary rules like "one symbol and one digit".
- As a user, I want a recovery key I can type back in without errors.
- As a web-mode user, I want my book to lock by itself when I walk away.
- As the person running the server, I want brute-force attempts slowed down without ever
  locking me out of my own book.
- As a user, I want to be sure that logs never contain my financial data or secrets.

## Behaviour

### 1. Passphrases

1. **Normalisation:** a passphrase is normalised to Unicode **NFC** before key
   derivation, so the same passphrase typed on macOS, Windows, Linux or in a browser
   gives the same key. No other transformation is applied (no trimming, no case
   folding).
2. **Allowed:** any Unicode characters, including spaces. Length after NFC is **1 to
   1,024 characters** (counted as Unicode code points). There is no minimum length and
   no composition rules: no required digits, symbols or mixed case.
3. **The user decides how strong.** KuduCash estimates strength with zxcvbn (scores 0–4),
   running in the core (the Rust `zxcvbn` crate) so desktop and web give identical
   results. Its dictionaries include the book name and the file name. The estimate only
   informs:
   - Score 4 ("Very strong") and 3 ("Strong"): no warning.
   - Score 2 or lower: an inline warning (`warning` style with icon) says "This
     passphrase is easy to guess. Anyone who gets a copy of your book file could open
     it." Continuing requires ticking **I understand, use this passphrase anyway** in the
     form. There is no extra dialog. The choice is the user's responsibility, and KuduCash
     doesn't ask again later.
4. **Feedback while typing** (UI side, debounced 150 ms, computed by the core): a strength
   label in words ("Too weak", "Weak", "Okay", "Strong", "Very strong") plus a bar. The
   bar is never colour alone (UX-PRINCIPLES P10). The feedback includes zxcvbn's warning
   and suggestion translated into the UI language, for example "This is a common
   password." or "Add another word or two. Uncommon words are better." Below the field
   is a standing hint: "Tip: four or more unrelated words make a strong, memorable
   passphrase."
5. **Confirmation:** a new passphrase must be typed twice. A mismatch is an inline error.
6. Passphrase fields allow pasting (password managers) and have a show/hide toggle.
   They set `autocomplete="new-password"` when creating and `"current-password"` when
   unlocking, so password managers work.
7. Feedback and the weak-passphrase acknowledgment apply whenever a passphrase is set:
   creating a book, encrypting a book, changing a passphrase (FEAT-BOOK-ENCRYPTION).
   They don't apply when **unlocking**: any input is tried.

### 2. Recovery key format

1. The recovery key is the 256-bit raw database key (ADR 0010), encoded as **Crockford
   base32** (52 characters), followed by a **4-character checksum**: the first 20 bits of
   SHA-256 over the key, in Crockford base32. The 56 characters are shown in **14 groups
   of 4**, separated by hyphens, for example
   `7Q2M-K9XD-…-H3TF`, in the monospace font (UX-DESIGN-SYSTEM 4.3).
2. **Input** accepts upper and lower case, spaces and hyphens anywhere, and Crockford's
   substitutions (`I` and `L` → `1`, `O` → `0`). `U` is invalid. A wrong checksum is
   reported **before** any decryption attempt: "This recovery key has a typo. Check each
   group." When possible, the message names the first group that can't be decoded.
3. The recovery key is never stored by KuduCash: not in the book, the keychain, the logs or
   app preferences. It's shown only at the moments FEAT-BOOK-ENCRYPTION defines.
4. **Copying the recovery key** (desktop): KuduCash clears the clipboard after 60 seconds,
   if the clipboard still holds the key, and the confirmation says so ("Copied. KuduCash
   clears the clipboard in 60 seconds."). In web mode the browser doesn't allow this, and
   the confirmation says "Remember to clear your clipboard."

### 3. Locking after inactivity

1. **Inactivity** means no keyboard, pointer or touch input in KuduCash. Background
   activity (polling, toasts, timers) doesn't count as activity. A running fetch or test
   run of a price provider is background activity too: it doesn't postpone an inactivity
   lock, and a lock aborts it (DOM-PRICE-PROVIDER 4.4).
2. **Web mode:** the session locks after **15 minutes** of inactivity (server setting,
   5–240 minutes), and always after **1 hour** (server setting, 1–72 hours), whatever
   the activity. **60 seconds before** an inactivity lock, a toast says "This book locks
   in 60 seconds." with **Stay unlocked**. Activity also extends the session. The server
   enforces both timeouts itself. The client's timer is only for the warning.
3. **Desktop:** the app preference **Lock after inactivity** has the options Never
   (default), 5, 15, 30 and 60 minutes. A separate preference, **Lock when the computer
   sleeps or the screen locks**, is off by default. Both apply only to encrypted books.
   With "Remember on this device" on, unlocking after a lock takes one click, with no
   passphrase (FEAT-UNLOCK 4.2), so an inactivity lock mostly discards drafts. The
   preference description says so.
4. A lock follows UX-APP-SHELL 4.7 (drafts are discarded without asking, then reported),
   wipes the key from memory (section 7), and shows the unlock screen.

### 4. Web-mode sessions

1. A successful unlock creates a **session**: a 256-bit random session ID from the OS
   CSPRNG, stored server-side with the unlocked book's handle, creation time and last
   activity.
2. **Cookie:** `kuducash_session`, `HttpOnly`, `SameSite=Strict`, `Path=/`, `Secure` when the
   request arrived over HTTPS (section 5.3). No `Expires` or `Max-Age`, so it's a session
   cookie. The cookie never holds key material.
3. **Several sessions** (e.g. laptop and phone) may be unlocked at the same time, up to
   **5**. Each needs its own unlock with the passphrase or recovery key. Unlocking a sixth
   ends the oldest one. The book's key stays in memory while at least one session holds
   it, and is wiped when the last session ends.
4. **Lock book** (`Mod+Shift+L`, UX-APP-SHELL 7.2) ends the current session on the
   server. **Lock everywhere** (book menu) ends all sessions of that book.
5. Server restart ends all sessions and wipes all keys (ADR 0010).
6. Session IDs are compared in constant time. In logs, they are referred to only by the
   first 8 hex characters of their SHA-256.

### 5. Unlock attempts, CSRF and transport (web mode)

1. **Rate limiting** of unlock attempts, by client address:
   - The first 5 failures within 15 minutes have no delay.
   - After that, each further attempt is delayed exponentially (1 s, 2 s, 4 s, …, at most
     15 minutes) until 15 minutes pass without a failure.
   - **There is never a permanent lockout**, so an attacker can't lock the owner out.
   - Delayed requests get HTTP 429 with a `Retry-After` header. The UI says "Too many
     attempts. Try again in 2 minutes." with a live countdown.
2. **Concurrency:** at most **2 key derivations** run at the same time. Further unlock
   requests wait in a queue of at most 10, and more than that get HTTP 503. This limits
   CPU exhaustion through the deliberately slow derivation.
3. **Client address and HTTPS behind a proxy:** `X-Forwarded-For` and
   `X-Forwarded-Proto` are trusted **only** from addresses listed in the server setting
   `trusted_proxies` (empty by default). Otherwise, the socket's peer address is used,
   and the scheme is what the server itself serves.
4. **No passphrases over plain HTTP on a network.** If the server binds to a non-loopback
   address and a request isn't HTTPS (directly or via a trusted proxy), the unlock
   endpoint refuses it. The page explains: "For your safety, unlocking over an
   unencrypted connection is turned off. Put KuduCash behind an HTTPS reverse proxy, or set
   `allow_insecure_http` if you understand the risk." The setting `allow_insecure_http`
   (default false) overrides this. Loopback (`127.0.0.1`, `::1`) over HTTP is always
   allowed.
5. **CSRF:** every state-changing request must:
   - be a `POST` with `Content-Type: application/json`,
   - carry the header `X-KuduCash-Request: 1`,
   - have an `Origin` header matching the server's own origin (or the configured
     `public_origin` behind a proxy).
     Together with `SameSite=Strict`, this rejects cross-site requests. Rejected requests
     get HTTP 403 and run nothing.
6. **Startup warnings:** binding to a non-loopback address logs a warning that names the
   security requirements (HTTPS proxy, `trusted_proxies`, `public_origin`).
7. **Book list before unlock:** the start screen lists file names in the books folder
   (DOM-BOOK rule 22) to unauthenticated clients. The server setting `show_book_list`
   (default true) can turn this off. The start screen then asks for the file name
   instead.
8. **Provider runs:** at most **4 provider runs at a time per session** (web mode) or per
   open book (desktop). Further runs wait in order until one ends, so a stuck script
   can't make runs pile up.
9. **Request timeout:** the operations that run a provider (FEAT-PRICE-PROVIDERS 7.4) have
   a server-side request timeout of **45 s**: the 30 s wall time plus time waiting for a
   slot and for the response. Other operations keep the server's default timeout.

### 6. Web and webview hardening

1. **Server responses** carry these headers:
   - `Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self';
img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none';
base-uri 'none'; form-action 'self'; frame-ancestors 'none'`
   - `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`,
     `Cross-Origin-Opener-Policy: same-origin`
   - a `Permissions-Policy` that disables camera, microphone, geolocation, payment and
     USB
   - `Cache-Control: no-store` on all API responses and the unlock page
2. The UI build contains no inline scripts or inline event handlers, and doesn't use
   `eval` or `new Function`, so the CSP holds. Vue templates are precompiled.
3. **User data is rendered as text.** Rendering user data as HTML (`v-html`,
   `innerHTML`) is forbidden, and a lint rule enforces it.
4. **Tauri (desktop):**
   - The webview loads only the bundled UI and never navigates to remote content. Links
     to external sites open in the OS browser after the user clicks them.
   - The same CSP is configured.
   - Only KuduCash's own commands are exposed over IPC.
   - Tauri plugins are limited to what features require (e.g. dialog, keychain via a
     Rust command), each justified in its implementing change.
   - No shell or general file-system access is exposed to the UI.

### 7. Secrets in memory

1. **Rust:** passphrases, derived keys and recovery keys are held in `secrecy` /
   `zeroize` types from the moment they cross the API boundary. They are never cloned
   into ordinary strings, never formatted with `Debug` or `Display`, and dropped (and so
   zeroed) as soon as they are no longer needed. Closing or locking a book drops its key
   (DOM-BOOK rule 21).
2. **UI:** JavaScript strings can't be wiped, so the UI keeps passphrases and recovery
   keys only in the input element:
   - not in Pinia stores, TanStack Query caches, routes, `localStorage`,
     `sessionStorage` or IndexedDB;
   - sent once with the unlock or set request;
   - the field is cleared right after sending.
3. Where the platform supports it, the desktop app and the server ask the OS not to write
   their memory to core dumps.

### 8. OS keychain (desktop)

1. "Remember on this device" (ADR 0010) stores the **derived key** in the OS keychain,
   under the service name `KuduCash` and the account name of the **book id** (never the
   file path or book name).
2. Changing the passphrase or decrypting the book removes the stored key, and turning off
   "Remember on this device" does too. A stored key that no longer unlocks the book is
   removed, and the user is asked for the passphrase.
3. If no keychain is available (e.g. Linux without a Secret Service provider), the option
   is disabled with the explanation "Your system has no password storage that KuduCash can
   use."

### 9. Logging

1. **Never logged, at any level:** passphrases, keys, recovery keys, session IDs (except
   the hash prefix from 4.6), cookies, amounts, prices, descriptions, memos, notes,
   account and category names, commodity symbols chosen by the user, book names, any
   imported file content, provider sources, `log` output, the URLs, headers and bodies of
   provider requests, and fetched prices.
2. **Allowed:** command and query names, entity ids (UUIDs), error codes, counts,
   durations, schema versions, KuduCash version and platform, file **paths** of books and
   backups (needed for support), client addresses of failed unlock attempts (web mode),
   provider ids, outcome kinds (without messages) and request counts.
3. **Enforced in code:** log calls use structured fields from an allowlist of types.
   Domain types that carry user data (`Money`, account names, descriptions…) implement
   `Debug` with redaction (`[redacted]`), so accidental logging leaks nothing. A lint
   forbids formatting secrets.
4. **Destinations:** desktop logs go to the OS's app log folder, rotated at 10 MB with 5
   files kept. The server logs to stdout (container-friendly). The default level is
   `info`. `debug` follows the same rules.
5. **Crash handling:** a panic is logged with location and error code only. No crash
   reports are sent (UX-PRINCIPLES, resolved). Users can copy a log excerpt themselves
   ("Copy details", FEAT-BOOK-CREATE 5.3), and that excerpt follows the same rules.

### 10. Files

1. On Linux and macOS, new book files, backups and temporary files are created with
   permission `0600` (owner read/write only). On Windows, they inherit the folder's
   ACL.
2. Temporary files from atomic writes (DOM-BOOK rule 10) are created in the book's folder
   with the same permissions, and removed on failure.

### 11. Dependencies and supply chain

1. `cargo deny` (licences and advisories) and a pnpm audit for high and critical advisories
   run in `just check` and CI (ADR 0009). A known vulnerability with an available fix
   fails CI.
2. Lockfiles are committed. Builds never fetch code at runtime. The app loads no remote
   scripts, fonts or images (UX-DESIGN-SYSTEM-AC6).
3. Release artefacts are built in CI. Signing and auto-update are out of scope here and
   need their own spec.

### 12. Price provider scripts

1. Sections 4, 5.1 and 6 of DOM-PRICE-PROVIDER (execution and limits, the host API's
   network rules, and device approval) are security requirements. Their tests (AC5–AC13,
   AC16, AC17) are part of the security test suite.
2. Provider scripts are user data in the book, not code that KuduCash loads, so 11.2
   ("Builds never fetch code at runtime") stays true.

## Acceptance criteria

- **NFR-SECURITY-AC1**: Given the passphrase "é" typed as U+00E9 on one device and as
  U+0065 U+0301 on another (as part of an otherwise identical valid passphrase), when
  each is used, then both derive the same key and unlock the same book.
- **NFR-SECURITY-AC2**: Given the passphrases `Password1234!`, `correcthorse` and
  `kuducash-Haushalt-2026` for a book named "Haushalt", then each shows the weak-passphrase
  warning with a translated suggestion, and continuing is possible only after ticking "I
  understand, use this passphrase anyway". After ticking it, the book is created with
  that passphrase. Given `glacier tulip mortar violin`, then no warning is shown.
- **NFR-SECURITY-AC3**: Given a one-character passphrase, when the acknowledgment is ticked,
  then it is accepted (no minimum length, no composition rules). Given an empty
  passphrase, then it is rejected.
- **NFR-SECURITY-AC4**: Given strength feedback, then the label is text, the bar isn't the
  only indicator, and the same passphrase gets the same score in desktop and web mode.
- **NFR-SECURITY-AC5**: Given a recovery key, then it is 14 groups of 4 Crockford base32
  characters. Given the same key typed in lower case, without hyphens, with `O` for `0`
  and `l` for `1`, then it unlocks. Given one changed character, then the checksum error
  appears and no decryption is attempted.
- **NFR-SECURITY-AC6**: Given a recovery key copied on desktop, when 60 seconds pass, then
  the clipboard no longer contains it. Given the user copied something else meanwhile,
  then that is left alone.
- **NFR-SECURITY-AC7**: Given web mode with default settings and no activity for 14
  minutes, then the warning toast appears. With no response, after 15 minutes the session
  ends on the server, the key is wiped if no other session holds it, and the next API
  request returns "locked". Given activity, then the timer restarts. Given 1 hour of
  continuous activity, then the session ends anyway.
- **NFR-SECURITY-AC8**: Given desktop defaults, then an unlocked encrypted book never locks
  on inactivity. Given "Lock after inactivity: 5 minutes", then it locks after 5 minutes
  without input.
- **NFR-SECURITY-AC9**: Given an unlock in web mode, then the response sets a cookie
  `kuducash_session` with `HttpOnly` and `SameSite=Strict`, no expiry, and `Secure` when
  served over HTTPS. The cookie value contains no key material (the server-side session
  table maps it).
- **NFR-SECURITY-AC10**: Given 5 active sessions, when a sixth unlocks, then the oldest
  session ends. Given "Lock everywhere", then all sessions end and the key is wiped.
- **NFR-SECURITY-AC11**: Given 5 failed unlock attempts from one address within 15 minutes,
  then the sixth is answered with 429 and `Retry-After: 1`, and delays double from there
  up to 15 minutes. Given 15 minutes without failures, then attempts are immediate again.
  Given the correct passphrase after the delay has passed, then it unlocks (no permanent
  lockout).
- **NFR-SECURITY-AC12**: Given 20 simultaneous unlock requests, then at most 2 key
  derivations run at once, 10 wait, and the rest get 503.
- **NFR-SECURITY-AC13**: Given a request with `X-Forwarded-For` from an address not in
  `trusted_proxies`, then the header is ignored for rate limiting and HTTPS detection.
- **NFR-SECURITY-AC14**: Given the server bound to `0.0.0.0` without HTTPS and
  `allow_insecure_http` false, when an unlock is attempted over plain HTTP from another
  machine, then it is refused with the explanation, and no key derivation runs. Given
  `127.0.0.1` over HTTP, then unlock works.
- **NFR-SECURITY-AC15**: Given a state-changing request without `X-KuduCash-Request`, with a
  foreign `Origin`, or with a form content type, then it is rejected with 403 and nothing
  changes.
- **NFR-SECURITY-AC16**: Given any server response, then the headers of section 6.1 are
  present. Given the built UI, then it runs without CSP violations (Playwright collects
  CSP reports and expects none).
- **NFR-SECURITY-AC17**: Given the UI source, then the lint finds no use of `v-html`,
  `innerHTML`, `eval` or `new Function`.
- **NFR-SECURITY-AC18**: Given an end-to-end test run that creates a book with a known
  passphrase, enters transactions with known descriptions and amounts, and triggers
  errors, then a scan of all log output finds none of: the passphrase, the recovery key,
  any session ID, the descriptions, the amounts, the account names and the book name.
- **NFR-SECURITY-AC19**: Given a `Debug` formatting of `Money`, a transaction or an account
  in a log statement, then the output contains `[redacted]` instead of user data.
- **NFR-SECURITY-AC20**: Given the UI after an unlock, then no passphrase or recovery key is
  present in Pinia state, the query cache, the URL, `localStorage`, `sessionStorage` or
  IndexedDB, and the input field is empty.
- **NFR-SECURITY-AC21**: Given "Remember on this device" on, then the keychain holds an entry
  for service `KuduCash` and the book id, containing the derived key. After a passphrase
  change, that entry no longer holds the old key.
- **NFR-SECURITY-AC22**: Given a new book or backup created on Linux, then its file mode is
  `0600`.
- **NFR-SECURITY-AC23**: Given `show_book_list = false`, then the unauthenticated start screen
  shows no file names and asks for a file name instead.

## UX notes

- Copy (English source): "Too weak", "Weak", "Okay", "Strong", "Very strong", "Tip: four
  or more unrelated words make a strong, memorable passphrase.", "This book locks in 60
  seconds.", "Stay unlocked", "Too many attempts. Try again in {time}.", "This recovery
  key has a typo. Check each group."
- Settings → Preferences (desktop): "Lock after inactivity", "Lock when the computer
  sleeps or the screen locks".
- Server settings (config file and environment variables, documented in the server
  README): `idle_timeout_minutes`, `session_max_hours`, `trusted_proxies`,
  `public_origin`, `allow_insecure_http`, `show_book_list`.

## Out of scope

- Multi-user accounts and permissions (ADR 0007).
- Two-factor authentication. It isn't meaningful when unlocking _is_ decryption, and a
  second factor would need key splitting (a future ADR).
- Code signing, notarisation and auto-update.
- Protection against an attacker with control of the running machine or server (ADR
  0010 threat model).
- Built-in TLS in `kuducash-server` (a reverse proxy provides TLS, ADR 0007).

## Open questions

None.

## Resolved questions

1. **Passphrase strength.** Require at least 12 characters **and** zxcvbn score 4 (section
   1.3)? Score 4 means roughly 10¹⁰ or more guesses, which is appropriate for an offline
   attack on a stolen file. It's strict, so short "clever" passwords will be refused.
   (Proposal: yes. The hint about four unrelated words makes it easy to comply. This
   adds the `zxcvbn` crate as a dependency.)
   _Rejected: the user decides. No minimum strength or length. Weak passphrases (score
   2 or lower) get a warning and an explicit "use anyway" acknowledgment. zxcvbn is still
   used for feedback._
2. **Web timeouts.** 15 minutes of inactivity, 12 hours at most, warning 60 seconds before?
   (Proposal: yes, all configurable on the server.)
   _Changed: the maximum session length defaults to 1 hour. Inactivity timeout (15
   minutes) and warning (60 seconds) as proposed._
3. **Desktop auto-lock.** Default "Never", with an opt-in inactivity lock and an opt-in "lock
   on sleep or screen lock"? (Proposal: yes. Desktop books are protected by the OS
   session, and the primary user works at home.)
   _Proposal accepted_
4. **Plain HTTP on a network.** Refuse unlocking over plain HTTP on non-loopback addresses
   unless `allow_insecure_http` is set (section 5.4)? (Proposal: yes. It prevents
   sending the passphrase in clear text by accident.)
   _Proposal accepted_
5. **Concurrent sessions.** Allow up to 5 unlocked sessions per book? (Proposal: yes.)
   _Proposal accepted_
6. **Recovery key format.** Crockford base32 with a 4-character checksum, 14 groups of 4
   (section 2)? (Proposal: yes. It's easy to read aloud and to type, and typos are
   caught before decryption.)
   _Proposal accepted_
7. **AC21 after a passphrase change.** AC21 says that after a passphrase change the
   keychain entry "is gone". FEAT-BOOK-ENCRYPTION 5.4 and AC9 say a remembered book's entry
   is _replaced_ by the new key. M6a reads AC21 as "the old key is gone" and tests that the
   entry holds the new key and not the old one. Should AC21 say "that entry no longer holds
   the old key"? (Proposal: yes.)
   _Proposal accepted_
