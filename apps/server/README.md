# kuducash-server

The web mode of KuduCash (ADR 0007): a **single-user** server that serves the KuduCash UI and
its API (`POST /api/v1/<operation>`) for the books in one folder. **Unlocking a book is
the login.** There are no user accounts and no stored passwords. The book's key is held
in memory for the session only (ADR 0010).

Only **encrypted** books can be opened in web mode. Unencrypted books in the folder are
listed as unavailable and can't be unlocked.

```sh
just serve --books-folder ~/books   # no config file needed
just serve --config kuducash.toml      # or: kuducash-server --config kuducash.toml
```

`--books-folder <dir>` overrides `books_folder` from the environment and the config file.

## Installing a release

Each release has two ways to run the server on Linux (x86_64 or ARM64). Both start on
`127.0.0.1:7342`: put a reverse proxy with HTTPS in front to reach it from other devices
(next section).

**Package:** unpack `kuducash-server-<version>-linux-<arch>.tar.gz`, then in its folder:

```sh
cp kuducash.example.toml kuducash.toml   # and edit it
./kuducash-server --config kuducash.toml
```

It needs glibc 2.39 or later (Debian 13, Ubuntu 24.04, Fedora 40 or newer). On older
systems, use the image.

**Container image:** `ghcr.io/newcat/kuducash-server:<version>` (or `:latest`). It runs
as user 65532 and keeps the books in the volume `/books`. With a reverse proxy on the same
host:

```sh
sudo chown 65532:65532 /srv/kuducash/books   # the folder must be writable for 65532
docker run -d --name kuducash --restart unless-stopped --stop-timeout 15 --network host \
  -v /srv/kuducash/books:/books \
  -e KUDUCASH_TRUSTED_PROXIES=127.0.0.1 \
  -e KUDUCASH_PUBLIC_ORIGIN=https://books.example.org \
  ghcr.io/newcat/kuducash-server:latest
```

- `--stop-timeout 15` gives the server time to stop cleanly: on `docker stop` it lets
  running requests finish for up to 10 seconds, then closes the books (see Stopping).
- `--network host` keeps the server on the host's loopback address, exactly as when it
  runs without a container.
- If the proxy runs in another container instead, set `KUDUCASH_LISTEN=0.0.0.0:7342`,
  don't publish the port, give the proxy a fixed address in the containers' network, and
  set `KUDUCASH_TRUSTED_PROXIES` to that address. Unlocking needs HTTPS through the
  proxy, because the container sees no client on its own loopback address.
- Settings are environment variables (table below). A config file also works:
  mount it and pass `--config /path/in/container.toml` after the image name.

## Threat model

Encryption protects against theft or loss of the device or disk, copies of the book file
(backups, cloud sync, shared machines), and other OS users. It does **not** protect
against an attacker who controls the machine or the server process while the book is
unlocked.

## HTTPS and reverse proxies

`kuducash-server` has no TLS of its own. It listens on `127.0.0.1:7342` by default, so only
the same machine can reach it. To use it from other devices:

1. Put it behind a reverse proxy that terminates HTTPS (Caddy, nginx, Traefik …).
2. Set `trusted_proxies` to the proxy's address. Only then are `X-Forwarded-For` (the
   client's address, used for rate limits) and `X-Forwarded-Proto` (HTTPS, used for the
   `Secure` cookie) believed.
3. Set `public_origin` to the address browsers use, e.g. `https://books.example.org`. It
   is checked against each request's `Origin` header (CSRF protection).

Over plain HTTP, unlocking is refused for every client except the same machine
(`127.0.0.1`, `::1`). `allow_insecure_http = true` turns that refusal off. Use it only if
you understand that passphrases then cross the network unencrypted. Listening on a
non-loopback address logs a warning at startup.

## Settings

Settings come from a TOML file (`--config <file>` or `KUDUCASH_CONFIG`). Each key can also
be set with an environment variable `KUDUCASH_<KEY>`, which overrides the file. A value out
of range stops startup with a message that names the key. Unknown keys are an error.

| Key                    | Default                                     | Range / format                                        | Variable                        |
| ---------------------- | ------------------------------------------- | ----------------------------------------------------- | ------------------------------- |
| `listen`               | `127.0.0.1:7342`                            | `address:port`                                        | `KUDUCASH_LISTEN`               |
| `books_folder`         | `books` (relative to the working directory) | path                                                  | `KUDUCASH_BOOKS_FOLDER`         |
| `ui_folder`            | none (API only)                             | path to the built UI                                  | `KUDUCASH_UI_FOLDER`            |
| `idle_timeout_minutes` | `15`                                        | 5–240                                                 | `KUDUCASH_IDLE_TIMEOUT_MINUTES` |
| `session_max_hours`    | `1`                                         | 1–72                                                  | `KUDUCASH_SESSION_MAX_HOURS`    |
| `trusted_proxies`      | none                                        | list of IP addresses; comma-separated in the variable | `KUDUCASH_TRUSTED_PROXIES`      |
| `public_origin`        | none (derived from `Host`)                  | `https://…` or `http://…`                             | `KUDUCASH_PUBLIC_ORIGIN`        |
| `allow_insecure_http`  | `false`                                     | `true` / `false`                                      | `KUDUCASH_ALLOW_INSECURE_HTTP`  |
| `show_book_list`       | `true`                                      | `true` / `false`                                      | `KUDUCASH_SHOW_BOOK_LIST`       |

Example:

```toml
listen = "127.0.0.1:7342"
books_folder = "/srv/kuducash/books"
ui_folder = "/srv/kuducash/ui"
trusted_proxies = ["127.0.0.1"]
public_origin = "https://books.example.org"
```

## Creating books

The start screen can create a book in the books folder (FEAT-BOOK-CREATE 6). Whoever can
reach the server may create one, just as they may unlock one (ADR 0007). Creating goes
through the same guards as unlocking:

- It is refused over plain HTTP from another machine, like unlocking.
- Protection is required: web mode serves encrypted books only (`book.protection_required`).
- Every creation counts against the client address's unlock limit. After 5 within
  15 minutes, the delays below apply.
- Key derivation shares the unlock gate.
- A created book starts a session, so creating a book also logs in.

## Sessions and limits

- A session ends after `idle_timeout_minutes` without activity, and after
  `session_max_hours` in any case. Up to 5 sessions (devices) can be unlocked at once; a
  sixth ends the oldest. When the last session on a book ends, the book is closed and its
  key is wiped from memory. A restart ends all sessions.
- Unlock attempts are rate-limited by client address. After 5 failures, each further
  attempt waits 1 s, 2 s, 4 s … up to 15 minutes, until 15 minutes pass without a
  failure. There is never a permanent lockout.
- At most 2 key derivations run at once, and at most 10 more wait. Beyond that, the
  server answers 503.
- `show_book_list = false` hides the folder's file names from clients that haven't
  unlocked. They then type the file name.

## Stopping

On `SIGTERM` or `SIGINT` (`docker stop`, `systemctl stop`, Ctrl+C) the server stops taking
requests, lets the requests already running finish for up to 10 seconds, closes every open
book and exits with status 0. All sessions end, as on a restart. If a request still runs
after 10 seconds, the server exits with status 1 without closing that book; the book is
checked the next time it's opened. A second signal exits at once.

## Logs

Structured JSON lines on stdout, at `info` unless `RUST_LOG` says otherwise. Logs never
contain passphrases, keys, recovery keys, cookies, book names or financial data. Sessions
appear only as the first 8 hex characters of their id's SHA-256.
