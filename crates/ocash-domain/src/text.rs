//! Text helpers shared by the domain rules.

use icu_casemap::CaseMapper;
use icu_normalizer::ComposingNormalizer;

/// The key under which names compare as equal: Unicode NFC, full case folding, and NFC
/// again (folding can produce decomposed sequences). "Café" written composed or
/// decomposed, in any case, yields the same key.
#[must_use]
pub fn normalized_key(s: &str) -> String {
    let nfc = ComposingNormalizer::new_nfc();
    let folded = CaseMapper::new()
        .fold_string(&nfc.normalize(s))
        .into_owned();
    nfc.normalize(&folded).into_owned()
}

/// The length of `s` in Unicode code points, which is what field limits count.
#[must_use]
pub fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// The shared name rule (accounts, books): trimmed, 1–200 code points, no control
/// characters. Returns the trimmed name, or `None` when it breaks the rule.
pub(crate) fn check_name(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let valid = (1..=200).contains(&char_len(trimmed)) && !trimmed.chars().any(char::is_control);
    valid.then(|| trimmed.to_owned())
}
