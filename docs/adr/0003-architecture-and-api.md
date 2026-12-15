# ADR 0003: Layered architecture and a transport-agnostic API

- **Status:** accepted
- **Date:** 2026-12-05

## Context

The same UI must work over Tauri IPC (desktop) and over HTTP (web mode). Accounting
rules must be testable without UI, storage or network. Undo, audit and scripting all
need one consistent way to change data.

## Decision

1. **Layers, dependencies pointing inward:**
   `ui → api transport → application → domain ← storage`.
   - `kuducash-domain`: pure types and rules (accounts, transactions, splits, commodities,
     invariants). No I/O, no clock, no randomness: those are injected.
   - `kuducash-app`: use cases as **commands** (mutations) and **queries** (reads); defines
     ports (traits) such as `BookRepository` and `Clock`.
   - `kuducash-storage-sqlite`: implements the ports (ADR 0004).
   - `kuducash-api`: the public API contract: command/query names, request/response
     DTOs, error type. Serde-serialisable. TypeScript types are **generated** from it.
2. **One API, two transports.** Every command/query in `kuducash-api` is exposed
   identically as a Tauri command (desktop) and as `POST /api/v1/<name>` with a JSON
   body (server). Transports are thin adapters with no logic.
3. **The UI talks to a `KuduCashClient` interface** with two implementations (Tauri,
   HTTP), selected at startup. UI code never imports Tauri APIs directly; anything
   desktop-specific (native file dialogs, for example) goes behind a small
   `Platform` interface with a web fallback.
4. **All mutations go through commands.** Commands are validated, applied atomically,
   recorded for undo/audit, and return the resulting state or a typed error.
5. **Generated, never hand-written, TS types.** Generated files are committed and a
   check fails when they are out of date.

## Alternatives considered

- _GraphQL:_ flexible, but heavyweight for a single-client app and redundant with typed
  commands.
- _Separate APIs per transport:_ invites drift between desktop and web.

## Consequences

- Adding a feature means: domain rule → command/query in `kuducash-app` → contract in
  `kuducash-api` → regenerate TS types → UI. Both transports get it for free.
- The HTTP API is versioned (`/api/v1`) but is not a public, stable integration API
  until a spec declares it so.
