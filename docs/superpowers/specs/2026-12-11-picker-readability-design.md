# Picker readability and import notes: design

Date: 2026-12-11. Status: approved by the user in conversation.

## Intent

Three UX irritations, all about reading choices quickly:

1. In comboboxes, selects and menus, you can barely see the highlighted option or tell
   which option is chosen.
2. The import review shows only the description of each line. The payment text, which
   is what tells you what a payment was for, isn't shown, unlike in the register, where
   the first line of the notes appears below the description.
3. In category pickers, the category's own name is the important part and its parents
   only give context. Today every option's label is the full path, so the closed field
   cuts the name off ("Aufwendungen › Wohnen › M…") and the open list wraps into a wall
   of repeated parent names.

Anti-goal: losing the hierarchy. Parents stay visible as context, and typing a parent's
name still finds its children.

## Design

### 1. Highlighted and chosen options (OCombobox, OSelect, OMenu, OContextMenu)

- **Highlighted** (keyboard or pointer): `--o-color-surface-selected` plus a 2 px accent
  bar at the inline-start edge, like a selected table row (UX-DESIGN-SYSTEM 8.2). A
  stronger tint was considered and dropped, because it pushes `text-subtle` below 4.5:1.
- **Chosen** (OCombobox, OSelect): a check mark at the inline-start edge and semibold
  text, in either state.
- Forced colours: the highlight uses `Highlight`/`HighlightText`, and the check mark
  carries the chosen state.

### 2. Payment text in the import review

The Description cell shows the line's `payment_text` below the description, styled and
behaving like the register's note (FEAT-REGISTER 3.1). A payment text of several lines
shows its first line followed by "…", with the full text in a tooltip and available to
screen readers. A line without a payment text shows only the description. The
problem/duplicate reason stays where it is.

### 3. Category and account pickers: name first

This applies to every picker whose options are labelled with a full account path today:
the register's Category / account field, the plain and expert split editors, the import
review's Category field, Set category…, and the import target account dialog.

- **Closed field:** shows the account's name only, with the full path as a tooltip. If
  another selectable account in the same list has the same name, the parent's name is
  added in parentheses: "Sonstiges (Wohnen)".
- **Open, nothing typed (browsing):** a tree. Each option shows its name only, indented
  by depth, under the existing group headings (Categories, Accounts…). Placeholder
  parents are listed as rows that are **visible but not selectable**: muted, skipped by
  arrow keys, and ignored by clicks. Without them the indentation would have no
  context.
- **Open, text typed (searching):** a flat list of matching selectable accounts. Each
  option shows its name on the first line and, if it has parents, the path of its
  parents on a second, smaller, muted line. Matching still uses the full path, so
  "versich" finds every insurance category. Parent rows aren't listed while searching.
- Hidden accounts keep their "hidden" marker and still appear only when typed for.
- The "Create category '…'" actions are unchanged.
- **Virtualised lists (more than 200 options):** browsing rows keep one line. Searching
  rows have a fixed two-line height so the virtualiser can keep a fixed row pitch. A
  long name or path is cut with an ellipsis, with the full path as the tooltip.
- **Accessibility:** the accessible name of each option is the full path, so a screen
  reader still hears the context. Parent rows are exposed as disabled options or as
  group labels, whichever Reka supports.

## Approaches considered

- **Name first, path as a second line, everywhere:** simple, but browsing still repeats
  the parent path on every row.
- **Name with the path as a right-aligned hint:** compact, but the hint gets cut off in
  narrow table cells such as the import review's Category column.
- **Tree while browsing, name plus path while searching** (chosen): browsing is the
  least cluttered, searching keeps the context, and OCombobox already supports depth.

## Spec changes (to be accepted before implementation)

- UX-DESIGN-SYSTEM §11 (OCombobox, OSelect, OMenu): the highlighted and chosen states,
  tree options with parent rows that can't be selected, a two-line search mode, and the
  closed field showing the name. New acceptance criteria.
- FEAT-REGISTER 5.2 item 4: options show the name in the tree and the name plus path
  when searching. "With their paths" is replaced. New acceptance criterion.
- FEAT-IMPORT-BANK §5 item 1: the Description cell shows the payment text below the
  description. New acceptance criterion.

## Left to the builder

- The exact token values, as long as they pass AC2.
- The OCombobox API shape, e.g. an option's `path` plus a `heading`/parent-row flag.
- Whether Reka's disabled items or labels are used for parent rows.
