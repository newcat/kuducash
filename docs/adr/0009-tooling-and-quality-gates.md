# ADR 0009: Tooling, testing and quality gates

- **Status:** accepted
- **Date:** 2026-12-05

## Context

Agents need one reliable, headless way to build, test and check everything, and the
same checks must run in CI.

## Decision

**One entry point:** a `justfile` at the root.

| Command      | Does |
|--------------|------|
| `just setup` | Install toolchains and dependencies |
| `just check` | Everything below; must pass before any change is done |
| `just fmt`   | Format all code |
| `just test`  | All Rust and UI tests |
| `just e2e`   | End-to-end tests against the web build |
| `just gen`   | Regenerate TS types from `ocash-api` |
| `just dev`   | Run desktop app in dev mode; `just serve` runs the web server |

**Rust:** `rustfmt`; `clippy` with `-D warnings`; unit tests in-module; integration tests
per crate; **proptest** for domain invariants; **insta** for snapshot tests of reports
and imports; `cargo deny` for licenses and advisories; types exported to TS with
**specta** (or ts-rs).

**UI:** TypeScript strict; ESLint (with the Vue and TS plugins) and Prettier; `vue-tsc`
type checking; **Vitest** with Vue Test Utils for unit and component tests; **Playwright**
for end-to-end tests including **axe** accessibility checks.

**Versions:** Rust pinned in `rust-toolchain.toml`; Node LTS pinned in `.nvmrc` and
`package.json#engines`; lockfiles committed.

**CI:** runs `just check` and `just e2e` on Linux, plus build checks on Windows and macOS.

## Consequences

- "Done" always means `just check` passes locally (see AGENTS.md).
- Any new tool joins `just check` rather than becoming a separate step.
