# ADR 0012: Importer crates, import sources and the upload route

- **Status:** accepted
- **Date:** 2026-12-09
- **Relates to:** ADR 0003 (architecture and API), ADR 0007 (web mode), FEAT-IMPORT-GNUCASH §11.4

## Context

FEAT-IMPORT-GNUCASH needs KuduCash to read a foreign file of up to 512 MiB, check it, and
build a new book from it, on desktop and in web mode. Two things don't fit the current
rules in `docs/architecture.md`:

- The dependency table has no row for importer crates. A GnuCash importer needs XML and
  gzip parsing and read-only SQLite access. Those don't belong in `kuducash-app`, which must
  stay free of file formats and I/O libraries.
- The API contract is JSON over `POST /api/v1/<name>` (ADR 0003). A JSON body doesn't
  suit a file of hundreds of MB, and the spec asks for a streamed upload in web mode.

## Decision

1. **Importer crates.** A new row in the dependency table:

   | Crate               | May depend on                                                                                                                                       | Must not depend on                                     |
   | ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
   | `kuducash-import-*` | `kuducash-app` (ports and the import model), `kuducash-domain`, parsing crates (`quick-xml`, `flate2`), `rusqlite` (read-only use of foreign files) | Tauri, axum, `kuducash-storage-sqlite`, `kuducash-api` |

   `apps/desktop` and `apps/server` may depend on `kuducash-import-*`, to hand the
   importers to `kuducash-app` as `ForeignBookReader` implementations. `kuducash-app` owns the
   importer-neutral parts: the import model, the `ForeignBookReader` port, the import
   source registry, progress and cancel, and `Library::import_book`.

2. **Import sources.** Import queries and commands never carry file content. They carry
   an opaque, short-lived **import source** token. Each transport keeps its own
   registry of sources (`ImportSources` in `kuducash-app`): per window on desktop, per
   session in web mode. The import operations are therefore `lifecycle` scope.
3. **Desktop** turns a path chosen through the `Platform` interface into a token with
   the operation `import_source_from_path`. The file stays where it is and is opened
   read-only.
4. **Web mode** gets one HTTP-only route, `POST /api/v1/upload`, which the spec
   requires (AGENTS.md §5.2):
   - the body is the raw file bytes, streamed to a temporary file (mode 0600) outside
     the books folder, with its own size limit of 512 MiB;
   - the file name comes in the header `X-KuduCash-File-Name`, percent-encoded; only its
     final path component is kept, and it is never logged;
   - the route passes the same gate as `create_book`: CSRF, the refusal of remote
     plain HTTP, and the rate limiter;
   - it returns the token as JSON (`ImportSourceDto`).
5. **Pending import session.** An upload without a session creates a _pending import
   session_ behind the session cookie, modelled on the pending migration session. It
   accepts only the import operations, `lock` and `session_status`. It expires with the
   idle timeout, and expiry deletes its uploads. A successful import turns it into a
   normal session on the new book. At most one upload per session and two pending
   uploads per server are kept; more are refused with `import.busy`.

## Alternatives considered

- _Multipart upload or base64 inside the JSON contract:_ the 1 MiB request limit would
  have to go, and a 512 MiB body would be held in memory.
- _Importer code inside `kuducash-app`:_ puts XML, gzip and foreign SQLite reading into the
  application layer, against its "no concrete I/O" rule.
- _Desktop sending the file content through IPC:_ needless copying; the core can read
  the chosen file directly.

## Consequences

- `docs/architecture.md` gets the new dependency row, the repository layout entry, and
  a "Foreign book import" paragraph under Book lifecycle, after this ADR is accepted.
- FEAT-IMPORT-BANK reuses import sources and the upload route.
- The server has one route outside the `POST /api/v1/<name>` JSON pattern. It is
  documented here and in the server's route table.
