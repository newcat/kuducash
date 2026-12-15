//! Text rules of FEAT-IMPORT-GNUCASH 5.6 and 5.7.

use kuducash_domain::text::char_len;

/// Control characters become spaces and surrounding whitespace is trimmed. Returns the
/// cleaned name and whether it changed.
#[must_use]
pub fn clean_name(name: &str) -> (String, bool) {
    let replaced: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let cleaned = replaced.trim().to_owned();
    let changed = cleaned != name;
    (cleaned, changed)
}

/// The first `max` code points of `text`, or `None` when it already fits.
#[must_use]
pub fn shorten(text: &str, max: usize) -> Option<String> {
    (char_len(text) > max).then(|| text.chars().take(max).collect())
}

/// `base` with `suffix` appended, cutting `base` so the result has at most `max` code
/// points and no trailing whitespace before the suffix.
#[must_use]
pub fn with_suffix(base: &str, suffix: &str, max: usize) -> String {
    let room = max.saturating_sub(char_len(suffix));
    let cut: String = base.chars().take(room).collect();
    format!("{}{suffix}", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_cleaned_and_shortened() {
        assert_eq!(clean_name("groceries "), ("groceries".to_owned(), true));
        assert_eq!(clean_name("a\tb"), ("a b".to_owned(), true));
        assert_eq!(clean_name("Food"), ("Food".to_owned(), false));
        assert_eq!(clean_name(" \u{7} "), (String::new(), true));
        assert_eq!(shorten("abcdef", 4).as_deref(), Some("abcd"));
        assert_eq!(shorten("äöü", 3), None);
        assert_eq!(with_suffix("abcdef", " (2)", 8), "abcd (2)");
        assert_eq!(with_suffix("abc def", " (2)", 8), "abc (2)");
    }
}
