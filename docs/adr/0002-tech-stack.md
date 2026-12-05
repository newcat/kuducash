# ADR 0002: Tech stack: Rust core, Tauri desktop shell, Vue + TypeScript UI

- **Status:** accepted
- **Date:** 2026-12-05

## Context

We need exact, well-tested accounting logic; a modern, highly polished UI; desktop
binaries for three operating systems; and a browser mode (ADR 0001). Code will be
written largely by agents, so mainstream, strongly typed languages with good tooling
are preferred.

## Decision

| Concern            | Choice |
|--------------------|--------|
| Domain, application, storage, server | **Rust** (stable, edition 2024, version pinned in `rust-toolchain.toml`) |
| Desktop shell      | **Tauri 2** |
| HTTP server (web mode) | **axum** |
| UI language        | **TypeScript** (strict mode) |
| UI framework       | **Vue 3** (Composition API, `<script setup>`, SFCs) |
| UI build           | **Vite**, package manager **pnpm** |

## Alternatives considered

- *TypeScript everywhere + Electron:* one language, but weaker guarantees for the money
  path, large binaries, and no good story for an embedded server.
- *Kotlin Multiplatform / Flutter:* single language across targets, but a weaker web
  story and less mature desktop accessibility.
- *React / Svelte / Solid for the UI:* React has the largest ecosystem; Vue was chosen
  for its approachable single-file components, good TypeScript support, and an
  ecosystem covering what we need (headless accessible primitives, virtualised tables,
  i18n).

## Consequences

- Two toolchains (Cargo, pnpm) are needed; a single `just` entry point hides that
  (ADR 0009).
- All accounting logic lives in Rust. The UI never does accounting math (ADR 0005).
- The Tauri desktop app embeds the same Rust crates the server uses.
