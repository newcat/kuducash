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

/// The key under which text search matches (NFR-I18N 8.3): canonical decomposition,
/// without combining marks, fully case-folded. "Café", "CAFE\u{301}" and "cafe" share it.
/// The UI's `normalise` does the same in JavaScript; matching itself happens here.
#[must_use]
pub fn search_key(s: &str) -> String {
    let nfd = icu_normalizer::DecomposingNormalizer::new_nfd();
    let ccc = icu_normalizer::properties::CanonicalCombiningClassMap::new();
    let bare: String = nfd
        .normalize(s)
        .chars()
        .filter(|&c| ccc.get_u8(c) == 0)
        .collect();
    CaseMapper::new().fold_string(&bare).into_owned()
}

/// `search_key` applied char by char: the fold under which search matches. Unlike
/// `search_key` of the whole string it keeps every folded byte attributable to one
/// original char, which highlighting needs.
#[must_use]
pub fn fold(s: &str) -> String {
    fold_with_map(s).0
}

/// The folded text (see [`fold`]) and, per folded byte, the index of the original char
/// it came from. A char that folds to nothing (a lone combining mark) adds no bytes.
#[must_use]
pub fn fold_with_map(s: &str) -> (String, Vec<usize>) {
    let mut folded = String::with_capacity(s.len());
    let mut map = Vec::with_capacity(s.len());
    let mut buf = [0u8; 4];
    for (index, c) in s.chars().enumerate() {
        let key = search_key(c.encode_utf8(&mut buf));
        map.extend(std::iter::repeat_n(index, key.len()));
        folded.push_str(&key);
    }
    (folded, map)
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
