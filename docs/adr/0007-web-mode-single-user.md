# ADR 0007: Web mode is a single-user, self-hosted server

- **Status:** accepted; the _Authentication_ bullet is superseded by ADR 0010
  (login = unlocking an encrypted book; no stored password)
- **Date:** 2026-12-05

## Context

Web mode (ADR 0001) lets someone run KuduCash on a home server or NAS and use it from a
browser. Multi-user support would require accounts, roles and handling of concurrent
edits.

## Decision

- `kuducash-server` serves **one user**. It serves the built UI as static files and the API
  under `/api/v1`.
- **Authentication:** a single password set on first start (stored as an Argon2id hash),
  session cookie (`HttpOnly`, `Secure` when served over HTTPS, `SameSite=Strict`), CSRF
  protection for mutating requests, rate-limited login.
- **Binds to `127.0.0.1` by default.** Exposing it on the network is an explicit
  configuration choice. TLS is expected to come from a reverse proxy; the docs say so.
- Configuration via a config file plus environment variables. Ships as a single binary
  and as an OCI container image.
- Multi-user, roles and sharing are **out of scope** until a dedicated spec exists.

## Consequences

- No user or permission model in the domain for now. Specs can add one later without
  touching accounting rules.
- Security requirements for web mode are captured in an `NFR-SECURITY` spec.
