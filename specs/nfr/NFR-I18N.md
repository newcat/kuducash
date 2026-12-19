---
id: NFR-I18N
title: Localisation — languages, number, money and date formatting and parsing
status: implemented
depends_on:
  [
    DOM-GLOSSARY,
    DOM-MONEY,
    DOM-TRANSACTION,
    DOM-BOOK,
    UX-PRINCIPLES,
    UX-DESIGN-SYSTEM,
  ]
---

## Summary

How KuduCash adapts to the user's language and region: which languages ship, how the
language and formats are chosen, how numbers, money, prices, percentages, dates and
timestamps are displayed, how amounts and dates typed by the user are parsed, how
screen readers hear amounts, and how translations are written and checked. The goal:
a German user sees `1.234,50 €` and can type `1234,5`, and an American user sees
`$1,234.50` and can type `1234.5`. Both always get exactly the stored value, with no
float, no silent rounding and no ambiguity.

## Context & motivation

GnuCash follows the OS locale, but parsing is fragile: a misplaced separator silently
turns `1.234` into one euro twenty-three, and changing the locale means restarting
with environment variables. Many finance apps also show ambiguous symbols (`$` for
USD, CAD and AUD alike).

KuduCash stores money only in the canonical form (DOM-MONEY rule 11) and leaves
locale-aware parsing and formatting to the UI (DOM-MONEY rule 12, ADR 0006: vue-i18n and
`Intl`). This spec defines those rules precisely, because a parsing mistake here is a
wrong balance.

## User stories

- As a user, I want amounts and dates in the format I'm used to, so that I read them
  without thinking.
- As a user, I want to type amounts the way I write them, so that entry is fast and I
  never get a different value than I meant.
- As a user with accounts in several currencies, I want each amount to show its
  currency unambiguously.
- As a user who prefers ISO dates, or whose language and region differ (e.g. English
  UI with German formats), I want to choose these separately.
- As a screen-reader user, I want amounts read as "minus 42 euros 50", not as symbols.
- As a translator, I want complete, well-structured messages with context, so that I
  can translate without reading code.

## Behaviour

### 1. Language and formats

1. KuduCash has two independent app preferences (DOM-BOOK rule 4; Settings → Preferences,
   UX-APP-SHELL 12):
   - **Language**: the language of UI text. Choices: the shipped languages (rule 2),
     plus "System default".
   - **Formats**: the region whose conventions apply to numbers, money, dates and the
     first day of the week, as a BCP 47 locale (e.g. `de-DE`, `en-GB`, `de-CH`).
     Choices: any locale the platform's CLDR data supports, plus "System default".
2. **Shipped languages in MVP:** English (`en`, the source language) and German (`de`).
   Adding a language means adding a complete translation catalog and its plain-mode term
   list (rule 7.6), with no code changes.
3. **Defaults:** both preferences start as "System default".
   - Desktop: the OS's UI language and regional format settings.
   - Web mode: the browser's preferred languages (`navigator.languages`) for both.
   - Language resolution: the first preferred language that ships, matched by language
     subtag (`de-AT` → `de`). If none ships, English.
   - Formats resolution: the first preferred locale the platform supports. If none, `en-US`.
4. **Format overrides** (in Preferences, below Formats):
   - **Date format**: "Region default" or "ISO 8601 (2026-11-28)".
   - **First day of the week**: "Region default", Monday or Sunday.
     Number and currency separators always follow the Formats region.
5. Changing Language, Formats or an override applies immediately to all open views,
   without a reload (UX-PRINCIPLES P5), and doesn't change any stored data.
6. Book data is locale-independent. The same book shows `1.234,50 €` on one device and
   `€1,234.50` on another. Locale settings are never stored in the book.

### 2. Numbers

1. Numbers are formatted with the Formats locale's decimal separator, grouping separator,
   grouping sizes (e.g. `12,34,567` in `hi-IN`) and digits, using CLDR data.
2. **Exactness:** formatting takes the canonical decimal string (DOM-MONEY rule 11) and
   never converts it to a binary floating-point number. Every digit of an amount with
   up to 28 significant digits is shown exactly. (In TypeScript: no `Number(...)`,
   `parseFloat` or arithmetic on amounts, per CLAUDE.md §5.4. A formatter that
   accepts decimal strings, or one built on a decimal library, is required.)
3. **Minus sign:** negative values are shown with the Unicode minus `−` (U+2212), so the
   sign is as wide as `+` in tabular numerals (UX-DESIGN-SYSTEM 3.3). Exception: a locale
   whose CLDR minus sign is not a hyphen (e.g. `fa`) keeps its own. Positive values show
   `+` only where UX-DESIGN-SYSTEM 3.3 calls for a sign.
4. **Percentages** (e.g. in reports) use the locale's percent format, with the number
   of decimals the feature spec defines.
5. **Compact numbers** (`€12.4k`, `1,2 Mio. €`) are allowed only on chart axes and chart
   labels, never in tables, balances, totals, tooltips or inputs.

### 3. Money

1. An amount is always shown at its **commodity's scale** (DOM-MONEY): EUR `12.50`,
   JPY `1,000`, BTC `0.00100000`. Trailing zeros are never trimmed, and amounts are
   never rounded for display.
2. **Currency marker:**
   - the **book's default currency** (DOM-BOOK rule 2) is shown with its **symbol** in
     the locale's position and spacing (`€12.50` in `en-US`, `12,50 €` in `de-DE`);
   - **every other currency** is shown with its **ISO code** in the locale's
     currency-code position (`USD 1,250.00` in `en-US`, `1.250,00 USD` in `de-DE`),
     so `$` never stands for an unspecified dollar;
   - inside a column where the commodity is shown in a column header or once per
     account (e.g. a single-currency register), amounts may omit the marker. The
     feature spec says where.
3. **Securities** are shown as a quantity with the security's symbol after it, at the
   security's scale, using the locale's number format: `12.375 VWCE` (`en-US`),
   `12,375 VWCE` (`de-DE`). The namespace is shown only in expert mode
   (`FUND:VWCE`) (UX-PRINCIPLES P2).
4. **Prices and exchange rates** (DOM-PRICE) are shown with all their stored digits
   (no fixed scale; trailing zeros removed, at least one decimal), with "per" phrasing
   from the catalog: "1 USD = 0.92 EUR", "1 VWCE = 98.4100 EUR" in the price's own
   precision.
5. **No accounting parentheses** for negatives. Negative amounts always use the minus
   sign (rule 2.3).

#### 3.1 Examples

Book default currency EUR:

| Value        | Commodity               | `en-US`          | `de-DE`          | `hi-IN`          |
| ------------ | ----------------------- | ---------------- | ---------------- | ---------------- |
| `1234567.89` | EUR                     | `€1,234,567.89`  | `1.234.567,89 €` | `€12,34,567.89`  |
| `-42.50`     | EUR                     | `−€42.50`        | `−42,50 €`       | `−€42.50`        |
| `1250.00`    | USD                     | `USD 1,250.00`   | `1.250,00 USD`   | `USD 1,250.00`   |
| `1000`       | JPY                     | `JPY 1,000`      | `1.000 JPY`      | `JPY 1,000`      |
| `0.00100000` | BTC (security, scale 8) | `0.00100000 BTC` | `0,00100000 BTC` | `0.00100000 BTC` |

Spaces between number and symbol or code are no-break spaces as CLDR defines them.
The examples show the intended result; the exact CLDR output of the platform is
authoritative for spacing and symbol position.

### 4. Parsing amounts typed by the user

These rules apply to `KAmountInput` and to every other field that accepts an amount,
quantity, price or rate. The result is a canonical string (DOM-MONEY rule 11), which
the core validates and which is authoritative (UX-PRINCIPLES P6).

1. **Ignored characters:** leading and trailing whitespace; spaces of any kind
   (U+0020, U+00A0, U+202F) and the locale's grouping separator **in valid group
   positions** (rule 4.4); the currency symbol or ISO code of the field's own commodity,
   before or after the number; a leading `+`.
2. **Sign:** a leading `-` (U+002D) or `−` (U+2212) makes the value negative. A trailing
   minus, parentheses, or a minus in the middle is invalid.
3. **Decimal separator:** the locale's decimal separator. In addition, the "other"
   separator (`.` in a comma-decimal locale, `,` in a dot-decimal locale) is accepted
   as the decimal separator **only** when it appears exactly once, the locale's own
   decimal separator doesn't appear, and it is **not** followed by exactly three digits.
   Examples in `de-DE`: `12.5` → `12.5`; `12.50` → `12.50`; `1.234` → grouping, so
   `1234`; `1.234,5` → `1234.5`. In `en-US`: `12,5` → `12.5`; `1,234` → `1234`.
   - **A value copied in the other convention:** when the locale's reading is invalid
     but the other convention's reading is unambiguous (both separators present, the
     last one exactly once and not followed by exactly three digits, the others in valid
     group positions), the value is read in the other convention. In `de-DE`:
     `1,234.50` → `1234.50`; `12.34,5` stays invalid (rule 4.4).
4. **Grouping:** the locale's grouping separator is accepted only between groups of the
   locale's grouping sizes (`1.234.567,89` in `de-DE`, `12,34,567.89` in `hi-IN`,
   `1’234’567.89` in `de-CH`). Grouping in the wrong place (`12.34,5` in `de-DE`) is
   invalid, never guessed.
5. **Digits:** ASCII digits and the locale's native digits (if any) are accepted and
   normalised to ASCII.
6. **Too many decimals** for the commodity's scale is an inline error naming the limit
   ("Euros have at most 2 decimal places."). The value is never rounded (DOM-MONEY
   rule 7), except as a result of arithmetic (rule 4.8).
7. **Normalisation:** a valid input is padded to the commodity's scale (`1234.5` EUR →
   `"1234.50"`), which never changes its value. Leaving the field shows the formatted
   value (`1.234,50`).
8. **Arithmetic:** a field may contain `+`, `-`, `*`, `/` and parentheses between
   numbers that each follow rules 4.1–4.5 (e.g. `12,50+3,20` in `de-DE`, or `100/3`).
   - The field shows a live preview of the result ("= 15,70") while typing, computed
     with an exact decimal library (CLAUDE.md §5.4).
   - A result with more decimals than the commodity's scale is rounded with **HalfEven
     at the commodity's scale** (DOM-MONEY rule 10), and the preview says so:
     "= 33,33 (rounded)".
   - Division by zero, or a result beyond 28 significant digits, is an inline error.
   - Only the resulting canonical value is stored. The expression is not kept.
9. **Invalid input** is an inline error (UX-PRINCIPLES P8) that keeps the user's text
   untouched for correction: "That doesn't look like an amount. Use a comma for
   decimals, e.g. 1.234,50." (example text follows the Formats locale).
10. **Pasting:** pasted text is parsed by the same rules. Pasting `€1,234.50` into a
    EUR field in `en-US` gives `"1234.50"`.

### 5. Dates and timestamps

1. **Post dates and other calendar dates** (DOM-TRANSACTION) have no time and no time
   zone, and are never shifted by a time zone when shown or parsed (CLAUDE.md §5.1).
2. **Date styles:**

   | Style  | Use                          | `en-US`                       | `de-DE`                      | ISO override            |
   | ------ | ---------------------------- | ----------------------------- | ---------------------------- | ----------------------- |
   | Short  | table columns, inputs        | `11/28/2026`                  | `28.11.2026`                 | `2026-11-28`            |
   | Medium | headers, messages            | `Nov 28, 2026`                | `28. Nov. 2026`              | `2026-11-28`            |
   | Long   | tooltips, screen-reader text | `Saturday, November 28, 2026` | `Samstag, 28. November 2026` | `2026-11-28 (Saturday)` |

   Years are always shown with four digits. Short dates pad day and month to two digits
   where the locale's pattern allows it, so date columns align.

3. **Timestamps** (e.g. `entered_at`, change history, DOM-HISTORY) are stored in UTC and
   shown in the device's time zone (web mode: the browser's), as the medium date plus
   the locale's time format (`Nov 28, 2026, 2:05 PM`; `28. Nov. 2026, 14:05`). The
   change history may show relative times ("5 minutes ago"), always with the absolute
   time in a tooltip and in screen-reader text. Post dates are never relative.
4. **Parsing dates** (`KDateInput`): segments follow the locale's (or ISO) order and
   accept typed digits.
   - A two-digit year is expanded into the 100-year window starting 79 years before the
     current year (in 2026: `26` → 2026, `46` → 2046, `47` → 1947).
   - Dates outside 1900-01-01 to 9999-12-31 (DOM-TRANSACTION rule 1) and impossible
     dates (`31.02.2026`) are inline errors.
   - Pasted text is accepted in the short format of the Formats locale and in ISO 8601
     (`2026-11-28`) regardless of locale.
5. **Weeks and fiscal years:** the first day of the week follows the Formats locale or
   the override (rule 1.4). Fiscal-year boundaries come from the book setting
   `fiscal_year_start` (DOM-BOOK), not from the locale.

### 6. Screen-reader text for amounts

1. Every displayed amount has accessible text that reads naturally in the UI language
   (UX-PRINCIPLES P10). It is built from catalog messages with plural rules, not from
   the visible symbols.
2. **Currencies with scale 1 or 2:** sign word, whole units with the currency's name in
   the right plural form, then the minor units as a number. The minor part is omitted
   when it is zero.
   - en: `+€1,250.00` → "plus 1,250 euros"; `−€42.50` → "minus 42 euros 50";
     `USD 1.00` → "1 US dollar".
   - de: `+1.250,00 €` → "plus 1.250 Euro"; `−42,50 €` → "minus 42 Euro 50".
3. **Currencies with scale 0 or 3, and securities:** sign word, the full number in the
   locale's format, then the unit name: "1,000 Japanese yen", "minus 12.375 shares of VWCE"
   ("minus 12,375 Anteile VWCE").
4. Currency names come from CLDR in the UI language. Unit phrasing for securities
   comes from the catalog.
5. Dates in tables have the long style as accessible text.

### 7. Translations

1. All user-visible text lives in **message catalogs**, one per shipped language, keyed
   by stable dotted ids (`register.empty.title`). English is the source.
2. Messages use **named placeholders** and support **plural and select** forms based on
   CLDR plural rules. UI code never concatenates translated fragments or builds
   sentences from parts. Formatted amounts and dates are passed to messages as
   already-formatted placeholders.
3. Each message key may have a **translator note** (context, where it appears, maximum
   length if constrained). Keys whose text differs between plain and expert mode are
   separate keys (`account.class.equity.plain`, `account.class.equity.expert`).
4. **Missing translations:** a missing key in a shipped language falls back to English
   at runtime and is reported by the catalog check (rule 7.7). A key missing from
   the English catalog fails the build.
5. **Errors from the core** carry a stable error code and typed parameters, never
   finished sentences. The UI maps each code to a catalog message (UX-PRINCIPLES P8).
   Every error code the API can return has an English message (checked in CI).
6. **Terminology:** each language has a terminology list derived from the glossary:
   the translation of every plain and expert label, plus the plain-mode forbidden terms
   for UX-PRINCIPLES-AC5 (en: debit, credit, split, ledger, journal, equity,
   placeholder, commodity; de: Soll, Haben, Buchungszeile, Hauptbuch, Journal,
   Eigenkapital, Platzhalter, Commodity / Ware; translators may refine the German list).
7. **Catalog check** (part of `just check`): every key used in code exists in English;
   every shipped language has every key (or the build lists what's missing and fails
   for shipped languages); placeholders match between languages; plain-mode messages
   contain no forbidden term of their language.
8. **Layout tolerance:** UI text may grow by up to 40 % (typical for German) without
   clipping or overlap. Labels never have fixed widths. Layout uses logical CSS
   properties (inline-start and inline-end), so that right-to-left languages can be
   added later without layout rewrites.
9. **The `lang` attribute** of the document is set to the UI language, and changes when
   the language changes.

### 8. Sorting and searching text

1. Lists sorted by name (accounts, payees, securities) use the **collation of the UI
   language** (e.g. `Ä` sorts with `A` in German), with numeric ordering of digit runs
   (`Account 2` before `Account 10`).
2. Lists sorted in the core (e.g. a register sorted by description over 100,000
   transactions, NFR-PERFORMANCE) use the same collation. The UI passes the language to
   the API call.
3. Text search and the command palette match case- and accent-insensitively (UX-APP-SHELL
   6.5), using the same Unicode normalisation in UI and core.

## Acceptance criteria

- **NFR-I18N-AC1**: Given Formats `en-US` and book default currency EUR, then `1234567.89`
  EUR is shown as `€1,234,567.89`, `-42.50` EUR as `−€42.50` (U+2212), `1250.00` USD as
  `USD 1,250.00` and `1000` JPY as `JPY 1,000`. Given Formats `de-DE`, then they are
  shown as `1.234.567,89 €`, `−42,50 €`, `1.250,00 USD` and `1.000 JPY`.
- **NFR-I18N-AC2**: Given the amount `"1234567890123456789012345.678"` (28 significant
  digits) in a security with scale 3, when it is formatted in `en-US`, then every digit
  appears exactly: `1,234,567,890,123,456,789,012,345.678`.
- **NFR-I18N-AC3**: Given a EUR field in `de-DE`, when the inputs `1234,5`, `1.234,5`,
  `12.5`, `1.234`, `+12,50 €` and `−7,00` are parsed, then the results are `"1234.50"`,
  `"1234.50"`, `"12.50"`, `"1234.00"`, `"12.50"` and `"-7.00"`.
- **NFR-I18N-AC4**: Given a EUR field in `en-US`, when the inputs `1,234.5`, `12,5`,
  `1,234`, `€1,234.50` (pasted) are parsed, then the results are `"1234.50"`, `"12.50"`,
  `"1234.00"` and `"1234.50"`. Given `hi-IN`, then `12,34,567.89` parses to
  `"1234567.89"`. Given `de-CH`, then `1’234.50` parses to `"1234.50"`.
- **NFR-I18N-AC5**: Given a EUR field in `de-DE`, when `12.34,5`, `12,345`, `1,2,3`,
  `(5,00)` or `5-` is entered, then each shows an inline error, the typed text is kept,
  and no value is emitted. (`12,345` fails because EUR allows 2 decimals.)
- **NFR-I18N-AC6**: Given a EUR field, when `100/3` is entered, then the preview shows
  the rounded result (`= 33.33 (rounded)` in `en-US`) and the emitted value is
  `"33.33"`. When `12,50+3,20` is entered in `de-DE`, then the preview shows `= 15,70`
  and the value is `"15.70"`. When `5/0` is entered, then an inline error is shown.
- **NFR-I18N-AC7**: Given a post date of 2026-11-28, then it is shown as `11/28/2026` in
  `en-US`, `28.11.2026` in `de-DE`, and `2026-11-28` with the ISO override, on devices in
  the time zones UTC−10, UTC and UTC+14 alike.
- **NFR-I18N-AC8**: Given `entered_at` 2026-11-28T13:05:00Z and a device in Europe/Berlin
  with Formats `de-DE`, then it is shown as `28. Nov. 2026, 14:05`.
- **NFR-I18N-AC9**: Given the current year 2026, when the year `47` is typed into a date
  input, then it becomes 1947. When `46` is typed, then 2046. When `31.02.2026` is
  entered, then an inline error is shown.
- **NFR-I18N-AC10**: Given UI language English, then the accessible text of `−€42.50` is
  "minus 42 euros 50" and of `+€1,250.00` is "plus 1,250 euros". Given German, then
  "minus 42 Euro 50" and "plus 1.250 Euro". Given `JPY 1,000`, then "1,000 Japanese yen".
- **NFR-I18N-AC11**: Given Language "English" and Formats `de-DE`, then UI text is English
  and amounts and dates use German formats. When Formats is changed to `en-GB`, then
  every open view updates without a reload, and the book file is unchanged.
- **NFR-I18N-AC12**: Given a fresh install on a system whose UI language and regional
  format are both `de-AT`, then the UI language is German and Formats is `de-AT`. Given a
  system UI language `fr-FR`, then the UI language is English. Given a
  browser with `navigator.languages = ["fr-FR", "de-DE"]`, then the UI language is
  German (the first shipped one) and Formats is `fr-FR`.
- **NFR-I18N-AC13**: Given the catalog check, when a key used in code is missing from the
  English catalog, or a German message has a different set of placeholders than the
  English one, then `just check` fails and names the key.
- **NFR-I18N-AC14**: Given every error code the API can return, then the English catalog
  has a message for it, and no API error response contains finished UI sentences.
- **NFR-I18N-AC15**: Given UI language German and accounts "Ärzte", "Auto", "Bank 10",
  "Bank 2", then the sidebar order is "Ärzte", "Auto", "Bank 2", "Bank 10". Given the same
  names sorted by the core, then the order is the same.
- **NFR-I18N-AC16**: Given the German catalog, when each section of the component
  gallery is rendered, including its shell section (account tree, command palette,
  sidebar drawer), at the minimum window size, then no text is clipped or overlapping
  (Playwright check).
- **NFR-I18N-AC17**: Given the UI language changes from English to German, then the
  document's `lang` attribute changes from `en` to `de`.

## UX notes

- Settings → Preferences: "Language", "Formats" (with a live example line: "1.234,50 € ·
  28.11.2026 · Samstag"), "Date format", "First day of the week". Each change applies
  immediately.
- Error and hint copy for amount parsing always shows an example in the user's own
  format.
- Large data: formatters are created once per locale and reused. Only visible rows are
  formatted (virtualised lists, UX-DESIGN-SYSTEM `KTable`).

## Out of scope

- Importing and exporting files (CSV, OFX, CAMT): their number and date formats are
  defined per file by FEAT-IMPORT-BANK and FEAT-EXPORT, not by the UI locale.
- Right-to-left layouts and languages other than English and German (prepared for, not
  shipped).
- Translating user data (account names, descriptions).
- Spelled-out amounts (e.g. on cheques).
- Locale-specific tax or accounting rules.

## Open questions

None.

## Resolved questions

1. **Shipped languages.** Is English plus German the right MVP set? (Proposal: yes. The
   specs' examples already use German payees and EUR, so German is the first real
   user language; others follow as community translations.)
   _Proposal accepted_
2. **Unicode minus.** Should KuduCash show `−` (U+2212) instead of the hyphen-minus that
   CLDR uses for most locales (rule 2.3)? (Proposal: yes. It matches the width of `+`
   in tabular numerals and reads better. Copying an amount then yields U+2212, which
   KuduCash's own parser accepts.)
   _Proposal accepted_
3. **Currency marker.** Symbol only for the book's default currency, ISO codes for all
   others (rule 3.2)? (Proposal: yes. It avoids ambiguous `$` and `kr`, and keeps the
   common case short.)
   _Proposal accepted_
4. **Rounding in arithmetic.** When an arithmetic result has too many decimals
   (`100/3`), should KuduCash round HalfEven with a visible "(rounded)" note (rule 4.8), or
   reject it? (Proposal: round with the note. Splitting amounts is a common reason to
   type arithmetic, and the preview shows exactly what will be stored.)
   _Proposal accepted_
5. **Collation in the core.** Sorting in the core with the user's collation (rule 8.2)
   needs a Unicode collation library in Rust (e.g. ICU4X `icu_collator`). That's a new
   dependency. (Proposal: accept ICU4X for collation and normalisation, justified in
   the implementing change. The alternative is code-point order in the core, which
   would sort `Ärzte` after `Zahnarzt` and differ from the UI's order.)
   _Proposal accepted_
6. **Glossary.** Add "Language" and "Formats" (app preferences) to the glossary when
   this spec is accepted? (Proposal: yes.)
   _Proposal accepted_
7. **Currency names in screen-reader text (rule 6.4, AC10).** CLDR names JPY "Japanese
   yen", so `1000` JPY reads "1,000 Japanese yen", not "1,000 yen" as rule 6.3 shows.
   Proposal: keep the CLDR names and amend the AC10 example to "1,000 Japanese yen".
   _Proposal accepted_
8. **A value copied in the other convention (rule 4.3, 4.4).** Pasting `1,234.50` into a
   `de-DE` field: the locale's reading is invalid, but the en-US reading is unambiguous
   (both separators, the last one once and not followed by three digits, the others in
   valid group positions). The implementation accepts it as `1234.50`, and still
   rejects `12.34,5`. Proposal: add this to rule 4.3 as an explicit exception.
   _Proposal accepted_
9. **The two-digit year window (rule 5.4).** "The 100-year window starting 80 years
   before the current year" gives 1946–2045 in 2026, but the examples (`46` → 2046,
   `47` → 1947) need 1947–2046. The implementation follows the examples. Proposal: word
   the rule as "starting 79 years before the current year".
   _Proposal accepted_
