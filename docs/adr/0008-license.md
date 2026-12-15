# ADR 0008: License: GNU AGPL-3.0

- **Status:** accepted
- **Date:** 2026-12-05

## Context

KuduCash continues GnuCash's tradition of free software, and it also has a network-served
mode (ADR 0007). Under the plain GPL, someone could run a modified version as a hosted
service without sharing their changes.

## Decision

KuduCash is licensed under the **GNU Affero General Public License v3.0 or later**
(SPDX: `AGPL-3.0-or-later`). Use that identifier in every `Cargo.toml` and
`package.json`.

## Consequences

- The `LICENSE` file at the repository root contains the official AGPL-3.0 text.
- Every dependency must have an AGPL-compatible license; a license check runs in CI
  (`cargo deny`, plus a pnpm license check).
- Contributions are accepted under the same license (inbound = outbound).
