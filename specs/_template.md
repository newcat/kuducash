---
id: PREFIX-NAME          # DOM- | FEAT- | UX- | NFR- ; stable, never reused
title: Short descriptive title
status: draft            # draft | review | accepted | implemented | deprecated
depends_on: []           # spec IDs this spec relies on
superseded_by:           # only when status is deprecated
---

## Summary

One paragraph: what this is and why the user cares.

## Context & motivation

The problem being solved. How GnuCash handles it, and what we keep or improve.

## User stories

- As a <kind of user>, I want <goal>, so that <benefit>.

## Behaviour

Precise rules, states and flows, using terms from `specs/glossary.md`. Use concrete
examples with real numbers for anything involving money, rounding, currencies or dates.

## Acceptance criteria

<!-- Given / When / Then, observable from outside (UI, API, stored data).
     Number them; never renumber or reuse. Retire with ~~strikethrough~~. -->

- **PREFIX-NAME-AC1**: Given …, when …, then …
- **PREFIX-NAME-AC2**: …

## UX notes

Layout, interactions, keyboard shortcuts, plain-language copy, empty, loading, error
and large-data states. Reference `UX-` specs instead of repeating them. (Domain specs
may write "n/a".)

## Out of scope

What this spec deliberately does not cover.

## Open questions

Unresolved items. A spec with open questions that affect behaviour cannot be accepted.

## Resolved questions

Questions answered during review, with the decision. Kept so the reasoning stays
visible.
