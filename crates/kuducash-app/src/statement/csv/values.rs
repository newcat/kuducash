//! Reading one cell as a date or an amount (FEAT-IMPORT-CSV 3.4, 3.5).

use jiff::civil::Date;
use kuducash_domain::account::{CsvDateFormat, DecimalSeparator};
use rust_decimal::Decimal;

/// Reads `text` as a date in `format` (3.4). A time after the date is ignored; a
/// two-digit year is 20yy, unless that year is more than one year after `today`'s.
#[must_use]
pub fn read_date(text: &str, format: CsvDateFormat, today: Date) -> Option<Date> {
    let text = text.trim();
    let text = text.split(char::is_whitespace).next()?;
    let (order, sep, year_len) = match format {
        CsvDateFormat::Ymd => (Order::Ymd, Some('-'), 4),
        CsvDateFormat::DmyDot => (Order::Dmy, Some('.'), 4),
        CsvDateFormat::DmySlash => (Order::Dmy, Some('/'), 4),
        CsvDateFormat::MdySlash => (Order::Mdy, Some('/'), 4),
        CsvDateFormat::DmyDash => (Order::Dmy, Some('-'), 4),
        CsvDateFormat::YmdCompact => (Order::Ymd, None, 4),
        CsvDateFormat::DmyDotShort => (Order::Dmy, Some('.'), 2),
        CsvDateFormat::DmySlashShort => (Order::Dmy, Some('/'), 2),
        CsvDateFormat::MdySlashShort => (Order::Mdy, Some('/'), 2),
    };
    let (a, b, c) = match sep {
        Some(sep) => {
            let mut parts = text.split(sep);
            let parts = (parts.next()?, parts.next()?, parts.next()?, parts.next());
            if parts.3.is_some() {
                return None;
            }
            (parts.0, parts.1, parts.2)
        }
        None => {
            if text.len() != 8 || !text.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (&text[..4], &text[4..6], &text[6..])
        }
    };
    let (year, month, day) = match order {
        Order::Ymd => (a, b, c),
        Order::Dmy => (c, b, a),
        Order::Mdy => (c, a, b),
    };
    let digits = |s: &str, min: usize, max: usize| {
        (min..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
    };
    // Compact dates have two digits each; elsewhere one or two.
    if !digits(year, year_len, year_len) || !digits(month, 1, 2) || !digits(day, 1, 2) {
        return None;
    }
    let mut year: i16 = year.parse().ok()?;
    if year_len == 2 {
        year += 2000;
        if year > today.year() + 1 {
            year -= 100;
        }
    }
    Date::new(year, month.parse().ok()?, day.parse().ok()?).ok()
}

#[derive(Clone, Copy)]
enum Order {
    Ymd,
    Dmy,
    Mdy,
}

fn is_sign(c: char) -> bool {
    matches!(c, '+' | '-' | '\u{2212}')
}

fn is_currency_symbol(c: char) -> bool {
    ('\u{20A0}'..='\u{20CF}').contains(&c) || matches!(c, '$' | '¢' | '£' | '¤' | '¥')
}

/// Strips one currency symbol or the ISO code from the start, ignoring case.
fn strip_currency_prefix<'a>(s: &'a str, iso: &str) -> Option<&'a str> {
    if let Some(c) = s.chars().next()
        && is_currency_symbol(c)
    {
        return Some(&s[c.len_utf8()..]);
    }
    let n = iso.len();
    (n > 0 && s.is_char_boundary(n) && s.len() >= n && s[..n].eq_ignore_ascii_case(iso))
        .then(|| &s[n..])
}

fn strip_currency_suffix<'a>(s: &'a str, iso: &str) -> Option<&'a str> {
    if let Some(c) = s.chars().next_back()
        && is_currency_symbol(c)
    {
        return Some(&s[..s.len() - c.len_utf8()]);
    }
    let n = iso.len();
    (n > 0
        && s.len() >= n
        && s.is_char_boundary(s.len() - n)
        && s[s.len() - n..].eq_ignore_ascii_case(iso))
    .then(|| &s[..s.len() - n])
}

/// Reads `text` as an amount (3.5): digits with the other separator, spaces or `'` as
/// thousands separators, one sign (leading, trailing or in parentheses) and at most one
/// currency symbol or `iso` code. `None` for anything else.
#[must_use]
pub fn read_amount(text: &str, decimal: DecimalSeparator, iso: &str) -> Option<Decimal> {
    let mut s = text.trim();
    let mut negative = false;
    let mut signed = false;
    if let Some(inner) = s.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        s = inner.trim();
        negative = true;
        signed = true;
    }
    if let Some(c) = s.chars().next().filter(|c| is_sign(*c)) {
        if signed {
            // Parentheses and a sign together.
            return None;
        }
        negative = c != '+';
        signed = true;
        s = s[c.len_utf8()..].trim_start();
    }
    let mut currency = false;
    if let Some(r) = strip_currency_prefix(s, iso) {
        currency = true;
        s = r.trim_start();
    }
    if !signed && let Some(c) = s.chars().next().filter(|c| is_sign(*c)) {
        negative = c != '+';
        signed = true;
        s = s[c.len_utf8()..].trim_start();
    }
    if !currency && let Some(r) = strip_currency_suffix(s, iso) {
        s = r.trim_end();
    }
    if !signed && let Some(c) = s.chars().next_back().filter(|c| is_sign(*c)) {
        negative = c != '+';
        s = s[..s.len() - c.len_utf8()].trim_end();
    }
    let number = read_number(s, decimal)?;
    Some(if negative { -number } else { number })
}

/// The digits of an amount without sign or currency: groups, then an optional fraction.
fn read_number(s: &str, decimal: DecimalSeparator) -> Option<Decimal> {
    let (point, other) = match decimal {
        DecimalSeparator::Point => ('.', ','),
        DecimalSeparator::Comma => (',', '.'),
    };
    let (int_part, frac) = match s.split_once(point) {
        Some((i, f)) => (i, Some(f)),
        None => (s, None),
    };
    if let Some(f) = frac
        && (f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    // Thousands separators: one kind throughout, between a group of 1-3 digits and groups of 3.
    let is_thousands = |c: char| c == other || c == '\'' || c.is_whitespace();
    let mut digits = String::with_capacity(s.len());
    let mut separator: Option<char> = None;
    let all_groups: Vec<&str> = int_part.split(is_thousands).collect();
    if all_groups.len() > 1 {
        for c in int_part.chars().filter(|c| is_thousands(*c)) {
            // No-break and plain spaces are the same kind of separator.
            let kind = if c.is_whitespace() { ' ' } else { c };
            if *separator.get_or_insert(kind) != kind {
                return None;
            }
        }
    }
    for (i, g) in all_groups.iter().enumerate() {
        let ok_len = if all_groups.len() == 1 {
            !g.is_empty()
        } else if i == 0 {
            (1..=3).contains(&g.len())
        } else {
            g.len() == 3
        };
        if !ok_len || !g.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.push_str(g);
    }
    if let Some(f) = frac {
        digits.push('.');
        digits.push_str(f);
    }
    digits.parse().ok()
}

/// Whether `text` reads as an amount under `decimal`, for guessing the file's settings.
#[must_use]
pub fn is_amount_like(text: &str, decimal: DecimalSeparator) -> bool {
    read_amount(text, decimal, "").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use rust_decimal_macros::dec;

    const TODAY: Date = date(2026, 12, 10);

    fn eur(text: &str) -> Option<Decimal> {
        read_amount(text, DecimalSeparator::Comma, "EUR")
    }

    #[test]
    fn feat_import_csv_ac8_number_formats() {
        for t in ["1.234,56", "1 234,56", "1'234,56", "1\u{a0}234,56"] {
            assert_eq!(eur(t), Some(dec!(1234.56)), "{t}");
        }
        for t in ["−42,50", "42,50-", "(42,50)", "-42,50"] {
            assert_eq!(eur(t), Some(dec!(-42.50)), "{t}");
        }
        for t in ["42,50 €", "EUR 42,50", "eur42,50", "+42,50", "€42,50"] {
            assert_eq!(eur(t), Some(dec!(42.50)), "{t}");
        }
        assert_eq!(eur("-€42,50"), Some(dec!(-42.50)));
        assert_eq!(eur("4x2"), None);
        assert_eq!(eur(""), None);
        assert_eq!(eur("€"), None);
        assert_eq!(eur("42,505"), Some(dec!(42.505)));
        // Several signs, symbols or separators are not guessed at.
        assert_eq!(eur("-(42,50)"), None);
        assert_eq!(eur("(−42,50)"), None);
        assert_eq!(eur("-42,50-"), None);
        assert_eq!(eur("€42,50 EUR"), None);
        assert_eq!(eur("42,5,0"), None);
        assert_eq!(eur("1 23,45"), None);
        assert_eq!(eur("12 345 678,90"), Some(dec!(12345678.90)));
        assert_eq!(eur("1.234.567,00"), Some(dec!(1234567.00)));
        assert_eq!(eur("1 234.567,00"), None);
    }

    #[test]
    fn feat_import_csv_ac9_dates() {
        let d = |t, f| read_date(t, f, TODAY);
        assert_eq!(
            d("3.11.2026", CsvDateFormat::DmyDot),
            Some(date(2026, 11, 3))
        );
        assert_eq!(
            d("03.11.2026 14:05", CsvDateFormat::DmyDot),
            Some(date(2026, 11, 3))
        );
        assert_eq!(
            d("03.11.26", CsvDateFormat::DmyDotShort),
            Some(date(2026, 11, 3))
        );
        assert_eq!(
            d("01.01.27", CsvDateFormat::DmyDotShort),
            Some(date(2027, 1, 1))
        );
        assert_eq!(
            d("01.01.28", CsvDateFormat::DmyDotShort),
            Some(date(1928, 1, 1))
        );
        assert_eq!(d("31.02.2026", CsvDateFormat::DmyDot), None);
        assert_eq!(d("03.11.2026", CsvDateFormat::Ymd), None);
        assert_eq!(d("", CsvDateFormat::Ymd), None);
        let samples = [
            ("2026-11-03", CsvDateFormat::Ymd, date(2026, 11, 3)),
            ("03.11.2026", CsvDateFormat::DmyDot, date(2026, 11, 3)),
            ("03/11/2026", CsvDateFormat::DmySlash, date(2026, 11, 3)),
            ("03/11/2026", CsvDateFormat::MdySlash, date(2026, 3, 11)),
            ("03-11-2026", CsvDateFormat::DmyDash, date(2026, 11, 3)),
            ("20261103", CsvDateFormat::YmdCompact, date(2026, 11, 3)),
            ("03.11.26", CsvDateFormat::DmyDotShort, date(2026, 11, 3)),
            ("03/11/26", CsvDateFormat::DmySlashShort, date(2026, 11, 3)),
            ("03/11/26", CsvDateFormat::MdySlashShort, date(2026, 3, 11)),
        ];
        assert_eq!(samples.len(), CsvDateFormat::ALL.len());
        for (text, format, expected) in samples {
            assert_eq!(d(text, format), Some(expected), "{text} as {format:?}");
        }
        assert_eq!(d("2026111", CsvDateFormat::YmdCompact), None);
    }

    #[test]
    fn wrong_separator_is_a_problem_not_a_misread() {
        assert_eq!(
            read_amount("1.234,56", DecimalSeparator::Point, "EUR"),
            None
        );
        assert_eq!(
            read_amount("1,234", DecimalSeparator::Comma, "EUR"),
            Some(dec!(1.234))
        );
        assert_eq!(
            read_amount("1,234.56", DecimalSeparator::Comma, "EUR"),
            None
        );
    }

    #[test]
    fn currency_symbol_set() {
        let p = |t| read_amount(t, DecimalSeparator::Point, "EUR");
        assert_eq!(p("$42.50"), Some(dec!(42.50)));
        assert_eq!(p("42.50 £"), Some(dec!(42.50)));
        assert_eq!(p("₹42.50"), Some(dec!(42.50)));
        assert_eq!(p("42.50 USD"), None);
    }

    #[test]
    fn amount_like_needs_a_digit_and_no_iso() {
        assert!(is_amount_like("1.234,56", DecimalSeparator::Comma));
        assert!(!is_amount_like("Hello", DecimalSeparator::Comma));
        assert!(!is_amount_like("EUR", DecimalSeparator::Comma));
    }
}
