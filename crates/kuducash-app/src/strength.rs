//! Passphrase strength (NFR-SECURITY 1.3–1.4), estimated with zxcvbn in the core, so
//! desktop and web give the same result. The estimate only informs; the user decides.

use zxcvbn::feedback::{Suggestion, Warning};

use crate::secret::Passphrase;

/// A zxcvbn score (0–4) and its feedback as stable codes, translated by the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strength {
    pub score: u8,
    pub warning: Option<&'static str>,
    pub suggestions: Vec<&'static str>,
}

/// Scores of 2 or lower get the weak-passphrase warning (NFR-SECURITY 1.3).
#[must_use]
pub fn is_weak(score: u8) -> bool {
    score <= 2
}

/// Estimates `passphrase`, with the book name and file name in zxcvbn's dictionaries.
#[must_use]
pub fn estimate(passphrase: &Passphrase, book_name: &str, file_name: &str) -> Strength {
    let stem = file_name.strip_suffix(".kuducash").unwrap_or(file_name);
    // The app name joined with the book name is an obvious guess. zxcvbn doesn't find it
    // from the two words alone, because it scores the separator as brute force.
    let joined: Vec<String> = ["-", "_", " ", ""]
        .iter()
        .map(|sep| format!("KuduCash{sep}{book_name}"))
        .collect();
    let mut inputs = vec![book_name, file_name, stem, "KuduCash"];
    inputs.extend(joined.iter().map(String::as_str));
    // The passphrase is NFC and valid UTF-8 by construction.
    let text = std::str::from_utf8(passphrase.as_bytes()).unwrap_or_default();
    let entropy = zxcvbn::zxcvbn(text, &inputs);
    let feedback = entropy.feedback();
    Strength {
        score: u8::from(entropy.score()),
        warning: feedback.and_then(|f| f.warning()).map(warning_code),
        suggestions: feedback
            .map(|f| {
                f.suggestions()
                    .iter()
                    .copied()
                    .map(suggestion_code)
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn warning_code(w: Warning) -> &'static str {
    match w {
        Warning::StraightRowsOfKeysAreEasyToGuess => "strength.warning.straight_rows_of_keys",
        Warning::ShortKeyboardPatternsAreEasyToGuess => "strength.warning.short_keyboard_patterns",
        Warning::RepeatsLikeAaaAreEasyToGuess => "strength.warning.repeats_like_aaa",
        Warning::RepeatsLikeAbcAbcAreOnlySlightlyHarderToGuess => {
            "strength.warning.repeats_like_abcabc"
        }
        Warning::ThisIsATop10Password => "strength.warning.top10_password",
        Warning::ThisIsATop100Password => "strength.warning.top100_password",
        Warning::ThisIsACommonPassword => "strength.warning.common_password",
        Warning::ThisIsSimilarToACommonlyUsedPassword => "strength.warning.similar_to_common",
        Warning::SequencesLikeAbcAreEasyToGuess => "strength.warning.sequences",
        Warning::RecentYearsAreEasyToGuess => "strength.warning.recent_years",
        Warning::AWordByItselfIsEasyToGuess => "strength.warning.single_word",
        Warning::DatesAreOftenEasyToGuess => "strength.warning.dates",
        Warning::NamesAndSurnamesByThemselvesAreEasyToGuess => {
            "strength.warning.names_by_themselves"
        }
        Warning::CommonNamesAndSurnamesAreEasyToGuess => "strength.warning.common_names",
    }
}

fn suggestion_code(s: Suggestion) -> &'static str {
    match s {
        Suggestion::UseAFewWordsAvoidCommonPhrases => "strength.suggestion.use_a_few_words",
        Suggestion::NoNeedForSymbolsDigitsOrUppercaseLetters => {
            "strength.suggestion.no_need_for_symbols"
        }
        Suggestion::AddAnotherWordOrTwo => "strength.suggestion.add_another_word",
        Suggestion::CapitalizationDoesntHelpVeryMuch => "strength.suggestion.capitalization",
        Suggestion::AllUppercaseIsAlmostAsEasyToGuessAsAllLowercase => {
            "strength.suggestion.all_uppercase"
        }
        Suggestion::ReversedWordsArentMuchHarderToGuess => "strength.suggestion.reversed_words",
        Suggestion::PredictableSubstitutionsDontHelpVeryMuch => {
            "strength.suggestion.predictable_substitutions"
        }
        Suggestion::UseALongerKeyboardPatternWithMoreTurns => {
            "strength.suggestion.longer_keyboard_pattern"
        }
        Suggestion::AvoidRepeatedWordsAndCharacters => "strength.suggestion.avoid_repeats",
        Suggestion::AvoidSequences => "strength.suggestion.avoid_sequences",
        Suggestion::AvoidRecentYears => "strength.suggestion.avoid_recent_years",
        Suggestion::AvoidYearsThatAreAssociatedWithYou => "strength.suggestion.avoid_own_years",
        Suggestion::AvoidDatesAndYearsThatAreAssociatedWithYou => {
            "strength.suggestion.avoid_own_dates"
        }
    }
}
