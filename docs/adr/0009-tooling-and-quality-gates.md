# ADR 0009: Tooling, testing and quality gates

- **Status:** accepted
- **Date:** 2026-12-05 (amended 2026-12-10: when the full gates run)

## Context

Agents need one reliable, headless way to build, test and check everything, and the
same checks must run in CI.

## Decision

**One entry point:** a `justfile` at the root.

| Command      | Does                                                                                         |
| ------------ | -------------------------------------------------------------------------------------------- |
| `just setup` | Install toolchains and dependencies                                                          |
| `just check` | Everything below except `just e2e` and `just perf`; must pass at the end of a feature branch |
| `just fmt`   | Format all code                                                                              |
| `just test`  | All Rust and UI tests                                                                        |
| `just e2e`   | End-to-end tests against the web build                                                       |
| `just perf`  | Hot-path and scale tests against the reference book (NFR-PERFORMANCE)                        |
| `just gen`   | Regenerate TS types from `kuducash-api`                                                      |
| `just dev`   | Run desktop app in dev mode; `just serve` runs the web server                                |

**Rust:** `rustfmt`; `clippy` with `-D warnings`; unit tests in-module; integration tests
per crate; **proptest** for domain invariants; **insta** for snapshot tests of reports
and imports; `cargo deny` for licenses and advisories; types exported to TS with
**specta** (or ts-rs).

**UI:** TypeScript strict; ESLint (with the Vue and TS plugins) and Prettier; `vue-tsc`
type checking; **Vitest** with Vue Test Utils for unit and component tests; **Playwright**
for end-to-end tests including **axe** accessibility checks.

**Versions:** Rust pinned in `rust-toolchain.toml`; Node LTS pinned in `.nvmrc` and
`package.json#engines`; lockfiles committed.

**When checks run:** `just check` takes several minutes, and `just perf` and `just e2e`
longer, which wasn't foreseen when this ADR was first written. While working, agents
format, lint and test **only the files they created or modified**, plus the tests that
exercise them (the per-tool commands are in AGENTS.md §4.3). `just check`, `just perf`
and the full `just e2e` run **once, at the end of a feature branch's implementation**,
before a release, and in a full review of a branch.

**CI:** runs `just check` and `just e2e` on Linux, plus build checks on Windows and macOS.

## Consequences

- A task is done when the targeted checks of the files it changed pass; a feature branch
  is done when `just check`, `just perf` and the full `just e2e` pass locally (see
  AGENTS.md §4.3 and §9).
- A commit in the middle of a branch can break something outside the files it touched
  without anyone noticing until the full gates run at the end of the branch. The full
  gates and CI catch it before merging; this is accepted in exchange for fast
  iteration.
- Any new tool joins `just check` rather than becoming a separate step.
