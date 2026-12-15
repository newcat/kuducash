# ADR 0001: Target platforms and delivery modes

- **Status:** accepted
- **Date:** 2026-12-05

## Context

KuduCash must be usable as a desktop application and also from a browser, without making
a cloud account or a hosted service mandatory. Mobile is interesting but not the main
use case.

## Decision

KuduCash ships in two delivery modes built from **one codebase and one UI**:

1. **Desktop app** for Windows, macOS and Linux (primary target).
2. **Self-hosted web server** (`kuducash-server`) that serves the same UI to a browser.

Mobile apps are a possible **future extension**. Decisions must not rule them out, but
no work or complexity is spent on them now.

## Alternatives considered

- _Desktop only:_ simpler, but excludes NAS/home-server users who want browser access.
- _All targets including mobile in v1:_ too much scope before the core is solid.

## Consequences

- The UI must not depend on desktop-only APIs except through an abstraction (ADR 0003).
- The same end-to-end tests run against the web build and cover both modes.
- Every feature spec applies to both modes unless it explicitly says otherwise.
