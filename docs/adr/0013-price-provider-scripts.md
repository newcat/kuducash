# ADR 0013: Luau scripts for price providers, and an outbound HTTPS client

- **Status:** accepted
- **Date:** 2026-12-21
- **Relates to:** ADR 0003 (architecture and API), ADR 0005 (money), ADR 0007 (web
  mode), DOM-PRICE-PROVIDER, FEAT-PRICE-PROVIDERS

## Context

KuduCash has no online quotes. Users want prices fetched automatically, but a fixed set of
built-in data providers doesn't work for this project:

- Most quote APIs can only be tested with a paid plan, and they change or disappear.
- Public sources often quote in a currency other than the one the user values in, so a
  price may need a second lookup for the exchange rate.
- Many users' best source is unofficial, such as a bank's own web API, which KuduCash
  can't ship as an official provider.

So users write small **price provider** scripts themselves (DOM-PRICE-PROVIDER). The
scripts are stored in the book and run when the user fetches prices. This needs two
capabilities the stack doesn't have yet:

1. **An embedded script engine.** The UI can't run the scripts: the CSP forbids `eval`
   (NFR-SECURITY 6.2). So they run in the Rust core, which in web mode means **the server
   runs user code**. The engine therefore has to support a strict sandbox: no file
   system, no OS, no loading of modules, and limits on memory and time.
2. **An outbound HTTP client.** Until now the core has made no network requests at all.

## Decision

1. **Engine: Luau**, embedded through the `mlua` crate with the `luau` and `vendored`
   features. A script runs in a fresh VM with Luau's sandbox mode on. It gets only
   Luau's `string`, `table` and `math` libraries, plus the host API of
   DOM-PRICE-PROVIDER. It has no `require`, `io`, `os`, `debug`, `loadstring`,
   `getfenv` or `setfenv`. Memory is capped through `mlua`'s memory limit. Wall time is
   capped through Luau's interrupt callback.
2. **Exact decimals in scripts.** The host API registers a `decimal` userdata type backed
   by `rust_decimal`. `json.decode` turns JSON numbers into `decimal` values, never into
   Luau numbers. This follows ADR 0005 inside the scripts.
3. **HTTP client: `reqwest`** with `rustls`, used as a blocking client on a dedicated
   thread pool so that it never runs inside the book's single writer. It is restricted
   to HTTPS. A custom DNS resolver admits only globally routable unicast addresses (no
   address in the IANA special-purpose registries, with embedded IPv4 forms judged by
   their IPv4 address; DOM-PRICE-PROVIDER 5.1), so the address that gets checked is the
   address that gets connected to. Redirects are followed manually: each target is
   checked against the provider's allowed hosts, and headers are dropped across hosts.
   Request timeouts are capped by the run's remaining wall time.
4. **Crate layout.** Two new crates, `kuducash-price-script` (the engine, the sandbox,
   the host API and result validation) and `kuducash-net` (the HTTPS client, the DNS
   guard and the limits). Both implement ports owned by `kuducash-app`, and the
   transports wire them in, as importers do (ADR 0012). The dependency table in
   `docs/architecture.md` gets this row:

   | Crate                                   | May depend on                                                                        | Must not depend on                                     |
   | --------------------------------------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------ |
   | `kuducash-price-script`, `kuducash-net` | `kuducash-app` (ports), `kuducash-domain`, `mlua` (script), `reqwest`/`rustls` (net) | Tauri, axum, `kuducash-storage-sqlite`, `kuducash-api` |

   `kuducash-price-script` depends on `kuducash-net` only through the HTTP port of
   `kuducash-app`, so the sandbox tests can run against a fake network. The rows of
   `apps/desktop` and `apps/server` gain both crates, which they hand to `kuducash-app`
   as port implementations.

## Alternatives considered

- _JavaScript (`rquickjs` or Boa):_ the most familiar language, with JSON built in. It's a
  heavier engine, `JSON.parse` produces floats, and a fetch-style async API invites a
  larger runtime than this feature needs.
- _Rhai:_ pure Rust, simple to embed, safe by design and with a decimal type. But hardly
  anyone knows the language, and there are few examples to copy from.
- _WebAssembly (wasmtime):_ the strongest isolation, and any language. But users would
  have to compile their scripts, which defeats the point of a small snippet.
- _External command (like ledger's `getquote`):_ any language, and no engine to embed.
  But there's no sandbox, and it's impractical on a self-hosted server.
- _A fixed set of built-in providers:_ untestable without paid plans, and unable to cover
  unofficial sources. This remains possible later, alongside user scripts.

## Consequences

- KuduCash makes outbound network requests for the first time. They happen only when the
  user fetches prices or runs a test, only to hosts the provider declares, and only over
  HTTPS (NFR-SECURITY, amended by DOM-PRICE-PROVIDER). UX-PRINCIPLES-AC17 still holds.
- The sandbox becomes part of the security surface. Escape and limit tests are required:
  DOM-PRICE-PROVIDER's acceptance criteria.
- `mlua` (vendored Luau, a C++ build), `reqwest` and `rustls` are new dependencies, and
  `cargo deny` covers them.
- The host API is the first piece of the README's "Plugin / scripting API". It stays
  limited to what fetching prices needs until another spec extends it.
- After this ADR is accepted, `docs/architecture.md` gets the new dependency row and
  layout entries.
