---
id: UX-DESIGN-SYSTEM
title: Design system — tokens, themes, density and base components
status: implemented
depends_on: [UX-PRINCIPLES, DOM-GLOSSARY, DOM-HISTORY]
---

## Summary

The visual language of KuduCash: design tokens (colour, typography, spacing, radius,
elevation, motion, density), the light and dark themes, and the base `K*` components
every feature builds on. The components are **styled Reka UI primitives** (ADR 0006),
not a new component framework. The result should feel calm and precise, like a
well-made paper ledger. It should be quiet enough to work in for hours, and use colour
only where it means something (UX-PRINCIPLES P3).

## Context & motivation

GnuCash looks different on every platform and toolkit. It uses colour decoratively
(for example, red for every expense), and its dense screens give no visual hierarchy.
UX-PRINCIPLES fixes the rules (precision, calm, keyboard first, WCAG 2.2 AA in both
themes, two densities). This spec turns them into concrete values and components, so
that every feature looks and behaves the same way on desktop and in web mode (P9).

ADR 0006 already fixes the technology. Reka UI supplies accessible, unstyled behaviour
(focus management, ARIA, keyboard interaction). KuduCash adds tokens as CSS custom
properties, plus scoped CSS in thin wrapper components. TanStack Table and Virtual are
used for tables. There is no utility-CSS framework and no other component library.

## User stories

- As a primary user, I want a calm, readable interface, so that I can look at my money
  without feeling overwhelmed or alarmed.
- As an expert user, I want a compact density, so that I can see more rows of a register
  at once.
- As a user with low vision or colour blindness, I want sufficient contrast and meaning
  that doesn't depend on colour, so that I can use KuduCash without assistive workarounds.
- As a user who works at night, I want a dark theme that follows my OS, so that the app
  is comfortable without any setup.
- As a developer, I want one small set of tokens and components, so that new features
  look consistent without design decisions being made ad hoc.

## Behaviour

### 1. Design direction

1. **Neutral first.** Surfaces and text are slightly cool greys. Hierarchy comes from
   spacing, type weight and size, not from colour or boxes. Borders are subtle and used
   sparingly.
2. **One accent colour**, a deep teal blue. It is used only for focus, selection, links
   and the single primary action in a view. It doesn't appear on headings, icons or
   decoration.
3. **Semantic colours** (danger, warning, success, positive) appear only to carry a
   state. They are always paired with an icon, sign or text (P10, UX-PRINCIPLES-AC8).
4. **Numbers are the content.** Amounts use tabular numerals and are right-aligned
   (P1). Totals are set in a heavier weight, not in a colour.

### 2. Token architecture

1. Tokens are CSS custom properties with the prefix `--k-`, defined in
   `ui/src/design-system/tokens/`.
2. Tokens come in **two tiers**:
   - **Primitive tokens** are the raw palette and scales (`--k-gray-100`,
     `--k-teal-600`, …). Only semantic tokens may reference them.
   - **Semantic tokens** describe a purpose (`--k-color-text`, `--k-color-surface`,
     `--k-space-3`, `--k-control-height`, …). **Components use semantic tokens only.**
3. Themes and densities only reassign semantic tokens. They select with attributes on
   the root element: `data-theme="light|dark"` and
   `data-density="comfortable|compact"`.
4. Component styles contain no literal colours, and no literal spacing, radius or
   duration values, except `0`, `1px` hairlines and `100%`.
5. Sizes for text, spacing and controls are in `rem`, so OS and browser text size and
   zoom scale the whole UI (P10, UX-PRINCIPLES-AC10). The root size stays at the
   browser default (16 px = 1 rem). The values below are given in px at that default.

### 3. Colour

All values are sRGB hex. Contrast ratios are WCAG 2.x ratios. The contrast check in
AC2 recomputes them; the table values are only for illustration.

#### 3.1 Semantic colour tokens

| Token                        | Purpose                                    | Light                 | Dark               |
| ---------------------------- | ------------------------------------------ | --------------------- | ------------------ |
| `--k-color-canvas`           | App background, sidebar                    | `#F6F7F9`             | `#101318`          |
| `--k-color-surface`          | Main content, cards, inputs                | `#FFFFFF`             | `#161A20`          |
| `--k-color-surface-sunken`   | Table header, zebra rows, wells            | `#EEF0F3`             | `#0C0F13`          |
| `--k-color-surface-raised`   | Popovers, menus, dialogs, toasts           | `#FFFFFF`             | `#1E232B`          |
| `--k-color-surface-hover`    | Hovered row or item                        | `#F1F3F6`             | `#1C2129`          |
| `--k-color-surface-selected` | Selected row or item                       | `#E1EFF2`             | `#17343A`          |
| `--k-color-border-subtle`    | Dividers, table rules                      | `#E3E6EB`             | `#262C35`          |
| `--k-color-border`           | Card and container outlines                | `#CDD2DA`             | `#343B46`          |
| `--k-color-border-strong`    | Input borders, checkbox outlines (≥ 3:1)   | `#7C8594`             | `#6E7786`          |
| `--k-color-text`             | Body text, amounts                         | `#1A1F27`             | `#E5E8ED`          |
| `--k-color-text-muted`       | Secondary text, labels                     | `#4C5563`             | `#B0B8C4`          |
| `--k-color-text-subtle`      | Hints, placeholders, disabled-looking meta | `#5F6876`             | `#949DAA`          |
| `--k-color-accent`           | Links, primary button, selection marker    | `#0E6A7B`             | `#5BB8C8`          |
| `--k-color-accent-hover`     | Hover or pressed on accent                 | `#0B5866`             | `#7CC8D5`          |
| `--k-color-on-accent`        | Text and icons on accent                   | `#FFFFFF`             | `#0A1A1E`          |
| `--k-color-focus`            | Focus ring                                 | `#0E6A7B`             | `#5BB8C8`          |
| `--k-color-danger`           | Errors, over budget, destructive labels    | `#B3261E`             | `#F28B82`          |
| `--k-color-danger-bg`        | Error message background                   | `#FCEBE9`             | `#3A1715`          |
| `--k-color-warning`          | Warnings, stale prices, imbalance          | `#8A5300`             | `#E8B04B`          |
| `--k-color-warning-bg`       | Warning message background                 | `#FDF3DC`             | `#33260C`          |
| `--k-color-success`          | Success confirmations                      | `#1D6E45`             | `#6CC895`          |
| `--k-color-success-bg`       | Success message background                 | `#E6F4EC`             | `#12301F`          |
| `--k-color-info-bg`          | Neutral information background             | `#E1EFF2`             | `#17343A`          |
| `--k-color-positive`         | Subtle tint for "money in" amounts         | `#2A6B49`             | `#86C9A3`          |
| `--k-color-scrim`            | Behind modal dialogs                       | `rgb(16 19 24 / 40%)` | `rgb(0 0 0 / 60%)` |

#### 3.2 Contrast rules

1. `text`, `text-muted`, `text-subtle`, `accent`, `danger`, `warning`, `success` and
   `positive` reach at least **4.5:1** on `canvas`, `surface`, `surface-sunken`,
   `surface-raised`, `surface-hover` and `surface-selected` in each theme.
2. `danger`, `warning`, `success` and `text` reach at least 4.5:1 on their matching
   `*-bg` token, and `text` reaches it on `info-bg`.
3. `on-accent` reaches at least 4.5:1 on `accent` and `accent-hover`.
4. `border-strong`, `focus` and every chart colour (3.4) reach at least **3:1** on
   `canvas`, `surface` and `surface-sunken`, and `border-strong` and `focus` also on
   `surface-raised` and `surface-hover` (WCAG 1.4.11, non-text contrast).
5. Disabled controls are exempt from contrast rules under WCAG. They still use
   `text-subtle`, never a lighter colour, so they remain readable.

#### 3.3 Amount colouring (P1, P3)

The "subtle tint with a sign always shown" decision from UX-PRINCIPLES is implemented
like this:

| Situation                                       | Colour                              | Sign shown                                 | Example (en-US, EUR)       |
| ----------------------------------------------- | ----------------------------------- | ------------------------------------------ | -------------------------- |
| Money in (plain mode, register and lists)       | `positive`                          | always `+`                                 | `+€1,250.00`               |
| Money out (plain mode)                          | `text`                              | always `−` (U+2212, or the locale's minus) | `−€42.50`                  |
| Zero                                            | `text`                              | none                                       | `€0.00`                    |
| Balances and totals                             | `text`                              | `−` only when negative                     | `€3,180.25`, `−€120.00`    |
| Headline figures (`--k-text-display`)           | `text`, never tinted                | `−` only when negative                     | `€48,210.00`               |
| Expert mode debit and credit columns            | `text`                              | none (the column carries the direction)    | `42.50`                    |
| Over budget, unreconciled difference, imbalance | `danger` or `warning`, plus an icon | as above                                   | `⚠ −€12.00 left to assign` |

"Money in" means money coming into an Asset or Liability account. In category and Equity
registers, where `+` means "spent" or "received", amounts use `text` with their sign and
no tint (clarified by FEAT-REGISTER section 4.3).

Red is never used for ordinary spending or for negative balances as such. Whether a
negative balance needs attention (for example, an overdraft) is decided by the feature
spec, which then adds an icon and text.

#### 3.4 Chart palette

Eight categorical series colours `--k-color-chart-1` … `--k-color-chart-8`, ordered so
that neighbouring series differ in hue and lightness. Charts also label series directly
or offer a legend with patterns, because colour is never the only carrier of meaning
(P10).

| #   | Light     | Dark      |
| --- | --------- | --------- |
| 1   | `#1F6FB2` | `#5AA9E6` |
| 2   | `#C4520A` | `#F08A4B` |
| 3   | `#13836A` | `#3FC1A0` |
| 4   | `#8E4FA8` | `#C08BDB` |
| 5   | `#B0447A` | `#E883B3` |
| 6   | `#6B7A1F` | `#B5C55A` |
| 7   | `#4F5BBF` | `#8E98EE` |
| 8   | `#8A6200` | `#E0B24A` |

#### 3.5 High-contrast and forced-colours modes

When the platform forces colours (`forced-colors: active`), components fall back to
system colours (`Canvas`, `CanvasText`, `Highlight`, `HighlightText`, `ButtonText`,
`GrayText`). Borders and focus rings must stay visible, so no meaning relies on
backgrounds or box shadows alone. A 1 px transparent outline on controls becomes visible
in this mode.

### 4. Typography

1. **Typeface: Inter** (SIL Open Font License), variable font, **bundled with the app**
   as WOFF2. It is never loaded from a network font service (P11). Reasons: true
   tabular numerals (`tnum`), legibility at 12–14 px, broad Latin, Greek and Cyrillic
   coverage, and an open licence compatible with AGPL distribution.
2. **Fallback stack:** `Inter, system-ui, -apple-system, "Segoe UI", Roboto,
sans-serif`. Scripts Inter doesn't cover (e.g. CJK) fall through to system fonts.
3. **Monospace** (`--k-font-mono`): the system stack `ui-monospace, "SF Mono",
"Cascadia Mono", Consolas, monospace`. Used only for the recovery key, file paths and
   technical details. No second font is bundled.
4. **Numerals:** `font-variant-numeric: tabular-nums` on every amount, date column and
   number column (`--k-font-numeric`). Elsewhere, proportional numerals.
5. **Weights:** 400 (regular) and 600 (semibold) only. Totals, headings and the
   selected navigation item use 600.

| Token              | Size / line height | Use                                               |
| ------------------ | ------------------ | ------------------------------------------------- |
| `--k-text-xs`      | 12 / 16 px         | Captions, badges, keyboard hints                  |
| `--k-text-sm`      | 13 / 18 px         | Compact table cells, secondary text               |
| `--k-text-md`      | 14 / 20 px         | Body, controls, comfortable table cells           |
| `--k-text-lg`      | 16 / 24 px         | Section headings, dialog body                     |
| `--k-text-xl`      | 20 / 28 px         | View titles                                       |
| `--k-text-2xl`     | 24 / 32 px         | Page-level headings (rare)                        |
| `--k-text-display` | 30 / 36 px         | Headline figures (e.g. net worth on the overview) |

Letter spacing is the font default. Text blocks are limited to about 70 characters per
line (`--k-measure: 70ch`).

### 5. Spacing, size, radius, elevation

1. **Spacing scale** on a 4 px grid: `--k-space-0` = 0, `-1` = 2, `-2` = 4, `-3` = 8,
   `-4` = 12, `-5` = 16, `-6` = 24, `-7` = 32, `-8` = 48, `-9` = 64 px.
2. **Radius:** `--k-radius-sm` = 4 px (checkbox, badge), `--k-radius-md` = 6 px
   (buttons, inputs, menus), `--k-radius-lg` = 10 px (dialogs, cards),
   `--k-radius-full` (pills, switches).
3. **Elevation:** only floating layers get shadows.
   - `--k-shadow-popover`: menus, popovers, tooltips, combobox lists.
   - `--k-shadow-dialog`: dialogs, toasts.
   - In the dark theme, shadows are weaker, and floating layers use
     `surface-raised` plus a `border` outline to stand out.
4. **Layers (z-index):** `--k-layer-sticky` (table headers), `--k-layer-dialog`,
   `--k-layer-popover`, `--k-layer-toast`, `--k-layer-tooltip`, in increasing order.
   Popovers sit above dialogs so that a popover opened inside a dialog (date picker,
   combobox, menu) is visible; opening a modal dialog dismisses any popover outside it.
5. **Icon sizes:** `--k-icon-sm` = 16 px, `--k-icon-md` = 20 px.
6. **Popup width:** `--k-popup-max-inline-size` = 28rem, the widest a select or
   combobox list grows to fit its longest option (AC24).

### 6. Density

Density (glossary: _Density_) only changes these tokens. Everything else is shared.

| Token                                       | Comfortable (default) | Compact               |
| ------------------------------------------- | --------------------- | --------------------- |
| `--k-control-height`                        | 36 px                 | 28 px                 |
| `--k-row-height` (table and register rows)  | 36 px                 | 28 px                 |
| `--k-cell-padding-x`                        | 12 px                 | 8 px                  |
| `--k-control-padding-x`                     | 12 px                 | 8 px                  |
| `--k-text-body`                             | `--k-text-md` (14 px) | `--k-text-sm` (13 px) |
| `--k-gap-stack` (space between form fields) | 16 px                 | 12 px                 |

1. Changing density takes effect immediately, without a reload, and keeps scroll
   position and focus.
2. Interactive targets are at least 24 × 24 CSS px in both densities (WCAG 2.5.8).
   Small icon buttons get an enlarged hit area when needed.

### 7. Motion (P3)

| Token               | Value                        | Use                             |
| ------------------- | ---------------------------- | ------------------------------- |
| `--k-duration-fast` | 100 ms                       | Hover and press feedback, fades |
| `--k-duration-base` | 150 ms                       | Menus, popovers, expanding rows |
| `--k-duration-slow` | 200 ms                       | Dialogs, toasts entering        |
| `--k-ease-standard` | `cubic-bezier(0.2, 0, 0, 1)` | Everything that moves           |

With `prefers-reduced-motion: reduce`, `--k-duration-base` and `--k-duration-slow`
become `0ms`. Only opacity transitions using `--k-duration-fast` (100 ms) remain
(UX-PRINCIPLES-AC9). Nothing animates in a loop except the pending indicator, which is
replaced by a static indicator under reduced motion.

### 8. Focus and selection

1. Every interactive element shows a focus ring on `:focus-visible`: a 2 px solid
   `--k-color-focus` outline, offset by 2 px (`--k-focus-ring`). Inside tables, the
   offset is −2 px so the ring isn't clipped. The ring is never removed without a
   replacement that is equally visible.
2. Selected rows and items use `surface-selected` **plus** a 2 px `accent` bar at the
   inline-start edge, so selection doesn't depend on a background tint alone.
3. Hover never carries information that isn't available on focus.
4. **Options in lists** (`KSelect`, `KCombobox`, `KMenu`, `KContextMenu`): the
   highlighted option, the one that `Enter` or a click would take, whether reached by
   keyboard or pointer, uses `surface-selected` plus a 2 px `accent` bar at the
   inline-start edge, as a selected row does. The chosen option (`KSelect`, `KCombobox`)
   shows a check mark at its inline-start edge and semibold text, so it stays
   recognisable whether highlighted or not. Under forced colours the highlighted option
   uses `Highlight` and `HighlightText`.

### 9. Themes

1. Two themes: **light** and **dark**. On a fresh install, the theme follows the OS
   (`prefers-color-scheme`, UX-PRINCIPLES-AC6) and switches live when the OS setting
   changes.
2. An app preference "Theme: System / Light / Dark" (default: System) overrides the
   OS.
3. Themes and density are applied before the first paint, so starting the app or
   loading a page never flashes the wrong theme.
4. Desktop and web mode use the same tokens, fonts and components. The desktop window
   chrome follows the OS (P9).

### 10. Icons

1. One icon set: **Lucide** (ISC licence), 1.5 px stroke on a 24 px grid, rendered at
   16 or 20 px. Icons are imported one by one so unused icons are left out of the
   bundle, and they are bundled with the app (no network).
2. Icons inherit `currentColor`. A purely decorative icon is `aria-hidden`. An
   icon-only control has an accessible name and a tooltip showing the name and the
   shortcut.
3. Fixed semantic icons: error = `circle-alert`, warning = `triangle-alert`,
   success = `circle-check`, info = `info`, undo = `undo-2`.

### 11. Base components

Components live in `ui/src/design-system/components/`, are named `O<Name>`, and use
`<script setup lang="ts">` with typed props and emits. **Wherever Reka UI provides a
primitive, the component wraps that primitive and adds only styling, KuduCash defaults and
typing.** It does not re-implement focus handling, ARIA or keyboard behaviour. The
keyboard behaviour listed is Reka's (following the WAI-ARIA Authoring Practices) unless
stated otherwise.

All components accept and display only localisable text passed in by the caller. No
component contains user-visible strings of its own except via vue-i18n keys
(UX-PRINCIPLES P10).

| Component               | Built on                                  | Variants / notes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| ----------------------- | ----------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `KButton`               | native `<button>`                         | `primary` (accent, at most one per view), `secondary` (bordered), `ghost` (no border), `danger` (text in `danger`, used for destructive labels, still undoable). Sizes follow density. `pending` state shows a spinner and keeps the width.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `KIconButton`           | native `<button>` + `KTooltip`            | Requires `label`. The tooltip shows the label and shortcut.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `KLink`                 | `<a>` / `RouterLink`                      | Accent colour, underlined on hover and focus.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `KField`                | —                                         | Layout wrapper: label, control, hint, error. Links them with `aria-describedby` and `aria-invalid`. The label can be visually hidden where a visible label stands nearby, e.g. a table's column header (FEAT-REGISTER 5.10); it stays the control's accessible name.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `KTextInput`            | native `<input>`                          | Text, search. Used inside `KField`. Variant `multiline`: a native `<textarea>` one line high that grows with its text up to 6 lines, then scrolls, without a resize handle; `Shift+Enter` inserts a line break and goes no further, `Enter` inserts nothing and reaches the surrounding form or row (resolved question 4).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `KTextarea`             | native `<textarea>`                       | Used inside `KField`. `Enter` inserts a line break. The field can be resized vertically. Its prop `rows` defaults to 4. Variant `code`, for source text: monospace font, spellcheck off; a gutter with line numbers; `Tab` inserts two spaces, replacing a selection; `Escape` then `Tab` moves focus out, so the keyboard isn't trapped; an optional highlighted line, which is marked in the gutter and in the text and scrolled into view. It appears in the design-system gallery (FEAT-PRICE-PROVIDERS 8.3).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `KAmountInput`          | native `<input inputmode="decimal">`      | Right-aligned and tabular. `v-model` is a **decimal string** (ADR 0005), never a `number`. Shows the commodity symbol or code as an affix. Parsing and formatting follow NFR-I18N. Live arithmetic previews use a decimal library; the core's result is authoritative (P6). **Price mode** (`price`): a price or rate stated in the affix's currency (DOM-PRICE rule 1). It isn't bound to that currency's scale (up to 28 significant digits), keeps the decimals typed (`98.50` stays `98.50`), shows the currency by its code ("1 VWCE = [ 98.41 ] EUR", NFR-I18N 3.4), and accepts only values greater than zero ("Enter a price greater than zero.").                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `KDateInput`            | Reka `DateField` + `Popover` + `Calendar` | Calendar dates without time (glossary: post date). Segments are keyboard-editable; the calendar opens with `Alt+↓`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `KSelect`               | Reka `Select`                             | Short, fixed lists. A long option wraps, and its item grows to fit. Highlighted and chosen options as in 8.4.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `KCombobox`             | Reka `Combobox`                           | Searchable lists, e.g. picking an account or category. Supports grouping, hierarchy indentation, and highlighted and chosen options as in 8.4. A long option wraps, and its item grows to fit. Virtualised above 200 options; there, items keep a fixed height and cut a long option with an ellipsis, with the full text as its tooltip. **Tree options** (an option with its ancestors' names, and **heading rows** for ancestors that can't be chosen): with nothing typed, the list is a tree of names, indented by depth, with heading rows in `text-muted` that arrow keys skip and clicks ignore; with text typed, the list is flat, without heading rows, and each option shows its name with its ancestors' path below it in `text-sm`, `text-muted`; a virtualised list gives these options a fixed height of two lines. Typed text matches the name or any ancestor's name. The closed field shows the chosen option's name, followed by its parent's name in parentheses when another option has the same name ("Sonstiges (Wohnen)"), with the full path as its tooltip. An option's accessible name is its full path. |
| `KCheckbox`             | Reka `Checkbox`                           | Supports the indeterminate state.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `KRadioGroup`           | Reka `RadioGroup`                         | Arrow keys move between options.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `KSwitch`               | Reka `Switch`                             | Immediate-effect preferences only.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `KTabs`                 | Reka `Tabs`                               | Manual activation (focus moves with arrows, Enter or Space activates).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `KMenu`                 | Reka `DropdownMenu`                       | Items show their shortcut via `KKbd`. The highlighted item as in 8.4.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `KContextMenu`          | Reka `ContextMenu`                        | Same items as the row's action menu. Also opened with `Shift+F10` or the Menu key. The highlighted item as in 8.4.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `KPopover`              | Reka `Popover`                            | Non-modal floating content.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `KTooltip`              | Reka `Tooltip`                            | Appears on hover after 500 ms and on keyboard focus immediately. Never holds the only copy of essential information.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `KDialog`               | Reka `Dialog`                             | Modal; focus is trapped and returns to the trigger on close; `Esc` closes. For forms and multi-field input, not for confirmation.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `KConfirmDialog`        | Reka `AlertDialog`                        | **Only** for the irreversible operations listed in UX-PRINCIPLES P5. A title, one sentence naming the consequence, a danger-styled confirm button labelled with the action (never "OK"), and a cancel button that has initial focus.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `KToast` / `useToast()` | Reka `Toast`                              | Bottom inline-end. Non-blocking, announced through a polite live region. Optional single action (e.g. **Undo**, DOM-HISTORY). A toast with an action stays at least 8 s and pauses while hovered or focused. Focusable via a shortcut defined in UX-APP-SHELL. At most 3 visible.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `KInlineMessage`        | —                                         | `info`, `success`, `warning`, `danger`. Icon plus text on a `*-bg` background, with an optional action and an optional "Details" disclosure (P8).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `KFieldError`           | —                                         | Inline validation text below a field, in `danger` with an icon (P8). Announced politely, never as an alert while typing.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `KEmptyState`           | —                                         | Short title, one sentence, a primary action and optional secondary actions (P8, UX-PRINCIPLES-AC11). No illustrations.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `KPending`              | —                                         | The pending indicator for operations over 300 ms. It shows a progress bar (Reka `Progress`) once progress is measurable, and an optional Cancel button (P6).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `KSkeleton`             | —                                         | Placeholder rows while the first page of a list loads.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `KAmount`               | —                                         | Displays a `Money` value. Locale formatting (NFR-I18N), tabular numerals, sign and colour rules from 3.3, and screen-reader text that reads naturally (P10). Takes a decimal string, never a `number`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `KDate`                 | —                                         | Displays a calendar date in the user's locale.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `KKbd`                  | `<kbd>`                                   | Displays a shortcut using platform modifiers (`⌘` on macOS, `Ctrl` elsewhere).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `KBadge`                | —                                         | Small status label (e.g. "Cleared", "Voided"), neutral by default. Semantic variants always include text.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `KTable`                | TanStack Table + TanStack Virtual         | Styling and structure for data tables: sticky header on `surface-sunken`, `row-height` rows, `border-subtle` row rules, right-aligned numeric columns, hover and selection per section 8, and grid keyboard navigation (arrow keys, Home and End, Page Up and Page Down). Virtualised; renders only visible rows. A row can show read-only lines below its main line, in the same columns (FEAT-REGISTER 2.7), and an edit row in place of its cells uses the same column grid (FEAT-REGISTER 5.10). The register (`KRegister`) builds on `KTable`, and its editing behaviour is specified in FEAT-REGISTER. Opt-in multiple selection (`selection="multiple"`; FEAT-IMPORT-BANK 5.4): `Space` toggles the active row, `Shift`+arrow keys extend the selection, `Ctrl`/`Cmd`+click toggles a row and a plain click selects only that row; selected rows carry `aria-selected="true"` and the table `aria-multiselectable="true"`. Single selection stays the default. Opt-in sortable columns (FEAT-SEARCH 4.6): the header is a button with `aria-sort`, activated by click or `Enter`; repeating reverses.                        |

### 12. Component gallery

1. A **component gallery** is a development-only route (`/_design`) that shows every
   token and every component in each state (default, hover, focus, disabled, error,
   pending, empty). It can be switched between both themes and both densities. A shell
   section shows the account tree, the command palette and the sidebar drawer with
   sample data.
2. It is excluded from production builds of both the desktop app and the server.
3. Accessibility, focus, motion, zoom and layout checks run against the gallery.

## Acceptance criteria

- **UX-DESIGN-SYSTEM-AC1**: Given the token files, when each theme (light, dark) and each
  density (comfortable, compact) is applied, then every semantic token listed in this
  spec has a defined value, and no semantic token is defined only in some combinations.
- **UX-DESIGN-SYSTEM-AC2**: Given the semantic colour tokens of each theme, when an
  automated test computes WCAG contrast ratios for the pairs in section 3.2, then every
  pair meets its threshold (4.5:1 for text, 3:1 for borders, focus and chart colours).
- **UX-DESIGN-SYSTEM-AC3**: Given the component source files in
  `ui/src/design-system/components/` and `ui/src/features/`, when the style lint runs,
  then no component style contains a literal colour, or a literal spacing, radius,
  font-size or duration value other than `0`, `1px` and `100%`, and no component
  references a primitive token.
- **UX-DESIGN-SYSTEM-AC4**: Given the OS colour scheme is dark and the theme preference is
  "System", when the app starts, then the dark theme is active on first paint. When the
  OS switches to light while the app is open, then the light theme is applied without a
  reload.
- **UX-DESIGN-SYSTEM-AC5**: Given comfortable density, when the user switches to compact,
  then control and table row heights change from 36 px to 28 px (at a 16 px root size)
  without a reload, and the focused element and scroll position are kept.
- **UX-DESIGN-SYSTEM-AC6**: Given the app is running in desktop or web mode, when any view
  renders text, then the Inter font is loaded from the app's own bundle, and no request
  is made to any other origin for fonts or icons.
- **UX-DESIGN-SYSTEM-AC7**: Given an `KAmount` with value `"1250.00"` EUR shown as money in
  (plain mode, locale en-US), then it renders `+€1,250.00` in `--k-color-positive` with
  tabular numerals, right-aligned. Given `"-42.50"` EUR shown as money out, then it renders
  `−€42.50` in `--k-color-text`. Given `"0.00"`, then it renders `€0.00` without a sign.
  In each case the accessible text reads the sign and amount in words (e.g. "plus 1,250
  euros", "minus 42 euros 50").
- **UX-DESIGN-SYSTEM-AC8**: Given an `KAmountInput`, when the user types `1234.5` and leaves
  the field, then the emitted model value is the string `"1234.5"` (or the core-normalised
  `"1234.50"`), and at no point is it a JavaScript `number` (verified by a type test and a
  runtime test).
- **UX-DESIGN-SYSTEM-AC9**: Given any `K*` component in the gallery, in both themes and both
  densities, when axe runs, then it reports no violations at WCAG 2.2 A or AA level.
- **UX-DESIGN-SYSTEM-AC10**: Given any focusable `K*` component, when it receives keyboard
  focus, then a focus indicator at least 2 px thick is visible, with a contrast of at
  least 3:1 against the adjacent colours, in both themes and in forced-colours mode.
- **UX-DESIGN-SYSTEM-AC11**: Given `prefers-reduced-motion: reduce`, when dialogs, menus,
  popovers and toasts open and close, then no transition other than an opacity fade of at
  most 100 ms runs, and the pending indicator does not spin.
- **UX-DESIGN-SYSTEM-AC12**: Given an `KIconButton` without a `label`, then type-checking
  fails. Given one with a label, then its accessible name is the label, and hover or
  keyboard focus shows a tooltip with the label and shortcut.
- **UX-DESIGN-SYSTEM-AC13**: Given an `KConfirmDialog`, when it opens, then initial focus is
  on the cancel button, the confirm button is labelled with the action (not "OK"), and
  `Esc` cancels. Given a code search, then `KConfirmDialog` is used only by the
  irreversible operations listed in UX-PRINCIPLES P5.
- **UX-DESIGN-SYSTEM-AC14**: Given a toast with an Undo action, when it is shown, then it is
  announced in a polite live region, stays visible for at least 8 s, pauses its timer while
  hovered or focused, and activating Undo calls the undo command (DOM-HISTORY).
- **UX-DESIGN-SYSTEM-AC15**: Given `forced-colors: active`, when the gallery renders, then
  input borders, checkbox outlines, focus rings and selected rows remain visible (visual
  regression snapshots in forced-colors emulation).
- **UX-DESIGN-SYSTEM-AC16**: Given the gallery at the minimum window size (1024 × 640) and
  200 % zoom, then no component's content or controls are clipped or overlapping.
- **UX-DESIGN-SYSTEM-AC17**: Given a production build of the desktop app or the server,
  then the `/_design` gallery route is not reachable and its code is not in the bundle.
- **UX-DESIGN-SYSTEM-AC18**: Given an `KTable` with 100,000 rows, when it is scrolled from
  top to bottom, then the number of rendered row elements stays bounded by the viewport
  (plus overscan), and arrow keys, Home, End, Page Up and Page Down move the active cell.
- **UX-DESIGN-SYSTEM-AC19**: Given an `KAmountInput` in price mode for EUR (scale 2), when
  the user types `0.9234` or `98.50` and leaves the field, then the model is `"0.9234"` or
  `"98.50"` and the field shows the same digits, with the affix `EUR`. When the user types
  `0`, `-5` or `abc`, then nothing is emitted, the text stays, and "Enter a price greater
  than zero." is shown.
- **UX-DESIGN-SYSTEM-AC20**: Given a `multiline` `KTextInput` inside a form that saves on
  `Enter`, when the user types "a", `Shift+Enter` and "b", then its value is "a\nb", it is
  two lines high, and the form hasn't saved; when the user then presses `Enter`, the form
  saves and the value is still "a\nb".
- **UX-DESIGN-SYSTEM-AC21**: Given an open `KSelect`, `KCombobox` or `KMenu`, when an
  option is highlighted by arrow key or pointer, then it has the `surface-selected`
  background and the `accent` bar, and no other option has them. Given an `KSelect` or
  `KCombobox` whose value is "Groceries", when it opens, then "Groceries" shows a check
  mark and no other option does.
- **UX-DESIGN-SYSTEM-AC22**: Given an `KCombobox` with tree options Expenses (heading) ›
  Insurance (heading) › Liability and Expenses › Tools, when it opens with nothing
  typed, then it lists "Expenses", "Insurance", "Liability" and "Tools" with increasing
  indentation, and `ArrowDown` from the top highlights "Liability", then "Tools";
  clicking "Insurance" changes nothing. When the user types "insur", then it lists only
  "Liability", with "Expenses › Insurance" below it, and its accessible name is
  "Expenses › Insurance › Liability".
- **UX-DESIGN-SYSTEM-AC23**: Given an `KCombobox` with tree options whose value is
  Expenses › Insurance › Liability, when it is closed, then the field shows "Liability"
  with the tooltip "Expenses › Insurance › Liability". Given two options named
  "Sonstiges" under "Wohnen" and "Freizeit", when the one under "Wohnen" is chosen, then
  the field shows "Sonstiges (Wohnen)".
- **UX-DESIGN-SYSTEM-AC24**: Given an `KSelect` or `KCombobox` whose longest option is
  wider than its field, when it opens, then the list is at least as wide as the field,
  fits the longest option up to 28rem, never extends beyond the viewport, and starts at
  the field's start edge. Given a longer option, then its label wraps (in a virtualised
  `KCombobox` list, which takes the full 28rem since unrendered rows can't be measured:
  it is cut with an ellipsis).

## UX notes

A comfortable-density register row, light theme (illustrative):

```
│ 2026-11-28  REWE Markt          Groceries             −€42.50    €3,180.25 │
│ 2026-11-27  Salary November     Income              +€2,400.00   €3,222.75 │  ← "+€2,400.00" in positive tint
│▌2026-11-25  Rent                Housing               −€950.00     €822.75 │  ← selected: tint + accent bar
```

- Plain-language copy, empty, error and loading states follow UX-PRINCIPLES. The
  components here supply the visual building blocks (`KEmptyState`,
  `KInlineMessage`, `KPending`, `KSkeleton`).
- Shell layout, navigation, command palette visuals and the concrete shortcut list
  belong to UX-APP-SHELL.

## Out of scope

- App shell, sidebar, command palette and shortcut list (UX-APP-SHELL).
- Feature-specific components and behaviour, e.g. register editing (FEAT-REGISTER) and
  report charts (FEAT-REPORTS-BASIC). They compose the components here.
- Number, date and currency parsing and formatting rules (NFR-I18N).
- Mobile layouts.
- Custom user themes and accent colours.
- Illustrations and marketing visuals.

## Open questions

None.

## Resolved questions

1. **Theme override preference.** Should KuduCash offer "Theme: System / Light / Dark" as an
   app preference (section 9.2), or only follow the OS as UX-PRINCIPLES P10 states?
   (Proposal: offer the override and default to System. Some users want a dark app on a
   light OS.)
   _Proposal accepted_
2. **Lucide as icon dependency.** Is Lucide acceptable as the icon set (ISC licence,
   tree-shakeable, about 1,500 consistent icons), or should KuduCash draw its own small
   set? (Proposal: Lucide. Drawing our own set costs effort without any benefit to
   users.)
   _Proposal accepted_
3. **Dark theme for headline amounts.** Is the `positive` tint calm enough on the dark
   theme at display size (30 px), or should headline figures always use `text`?
   (Proposal: headline figures (`--k-text-display`) always use `text`; the tint applies
   only in lists and registers.)
   _Proposal accepted_
4. **A text field for several lines.** FEAT-REGISTER 5.2.7 needs a Note field that
   grows with its text, where `Shift+Enter` starts a new line and `Enter` saves the row
   (FEAT-REGISTER resolved question 19). `KTextInput` (section 11) is a native
   single-line `<input>`, and no component takes several lines. (Proposal: give
   `KTextInput` a `multiline` variant, built on a native `<textarea>`.
   - It starts one line high and grows with its text up to 6 lines, then scrolls. It
     never shows a resize handle.
   - `Shift+Enter` inserts a line break and goes no further, so the row doesn't save.
     `Enter` inserts nothing and reaches the surrounding form or row like in a
     single-line field.
   - Placeholder, `KField` label and hint, error state, focus ring and tokens are the
     same as the single-line variant.
   - New criterion **UX-DESIGN-SYSTEM-AC20**.)
     _Proposal accepted_
5. **Seeing the highlighted option and picking from deep trees.** The highlighted option
   uses `surface-hover`, which is hard to see, and the chosen option is marked only by
   bold text, if at all. Account options are labelled with their full path, so the
   closed field cuts off the account's name and the open list repeats parent names on
   every row. (Proposal: section 8.4 for highlighted and chosen options; tree options
   for `KCombobox` as in section 11, listing names in a tree while browsing and name
   plus path while searching. A stronger tint than `surface-selected` would push
   `text-subtle` below 4.5:1, so the highlight adds the accent bar instead. New
   criteria **UX-DESIGN-SYSTEM-AC21** to **AC23**.)
   _Proposal accepted_
6. **Lists wider than their field.** A list was as wide as its field, so a narrow field
   wrapped long option labels onto several lines. (Proposal: the list is at least as
   wide as the field and grows to fit its longest option up to the `popup-max-inline-size`
   token, 28rem, and the viewport; a virtualised list can't be measured, so it takes the
   full width. New criterion **UX-DESIGN-SYSTEM-AC24**.)
   _Proposal accepted_
