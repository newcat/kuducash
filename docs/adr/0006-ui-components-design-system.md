# ADR 0006: UI components: headless primitives and our own design system

- **Status:** accepted
- **Date:** 2026-12-05

## Context

Good UX is a primary goal. The UI must be accessible, keyboard-first, consistent, and
must handle large registers smoothly.

## Decision

- **Headless, accessible primitives:** Reka UI (the Vue port of Radix) for dialogs,
  menus, popovers, comboboxes and similar.
- **Our own design system** on top: design tokens (colour, spacing, type, radius,
  motion) as CSS custom properties, with light and dark themes, plus a small set of
  KuduCash components (`KButton`, `KAmountInput`, `KDateInput`, `KRegister`, …).
  Specified in `specs/ux/UX-DESIGN-SYSTEM.md`.
- **Styling:** scoped CSS in SFCs using the tokens. No utility-CSS framework.
- **Large tables:** TanStack Table and TanStack Virtual (Vue adapters) for registers and
  reports.
- **Server state:** TanStack Query (Vue) over `KuduCashClient`. **UI state:** Pinia, only
  where component state is not enough.
- **i18n:** vue-i18n. Number, currency and date formatting via `Intl` with the user's
  locale.
- **Routing:** Vue Router.

## Alternatives considered

- _Full component library (Vuetify, PrimeVue, Element Plus):_ fast start, but a generic
  look, and customisation fights the library.
- _Tailwind with copy-in components:_ fast, but a common look and harder to keep
  consistent with tokens defined in specs.

## Consequences

- New UI patterns are proposed as `UX-` specs before they are built.
- Every component is keyboard-operable and has accessible names; automated a11y checks
  (axe) run in component and e2e tests.
