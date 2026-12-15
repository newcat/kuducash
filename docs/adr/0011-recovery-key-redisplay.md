# ADR 0011: The recovery key can be shown again on request

- **Status:** accepted
- **Date:** 2026-12-05
- **Amends:** ADR 0010 (section "Recovery key")

## Context

ADR 0010 says the recovery key is "shown once". The recovery key is the raw database
key, and KuduCash holds that key in memory while a book is unlocked. A user who loses
the printout or the saved file would otherwise have to change the passphrase just to
get a new recovery key.

## Decision

- KuduCash shows the recovery key **automatically once**: after a book is protected (at
  creation or later), and after every passphrase change.
- While the book is unlocked, the user can **show it again on request** after
  re-entering the **current passphrase** (not the recovery key). See
  FEAT-BOOK-ENCRYPTION section 6.
- Each display is recorded as an audit entry "Recovery key shown" (DOM-HISTORY rule 13).
- Everything else in ADR 0010 stays unchanged. In particular, the recovery key is never
  stored by KuduCash, and changing the passphrase invalidates it.

## Alternatives considered

- _Strictly once:_ forces a passphrase change, and new backups of the key, whenever the
  saved key is lost. The extra protection is small, because someone at an unlocked
  computer can read the book anyway.
- _Show again without re-entering the passphrase:_ too easy for someone at an unlocked
  computer to take the key, which keeps working until the next passphrase change.

## Consequences

- FEAT-BOOK-ENCRYPTION defines the "Show recovery key…" flow and its audit entry.
