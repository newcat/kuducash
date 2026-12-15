//! NFR-SECURITY §1.3: passphrase strength, estimated in the core.

use kuducash_app::secret::Passphrase;
use kuducash_app::strength::{estimate, is_weak};

fn est(p: &str) -> kuducash_app::strength::Strength {
    estimate(
        &Passphrase::new(p).unwrap(),
        "Haushalt",
        "Haushalt.kuducash",
    )
}

#[test]
fn nfr_security_ac2_weak_examples_are_weak() {
    for p in ["Password1234!", "correcthorse", "kuducash-Haushalt-2026"] {
        let s = est(p);
        assert!(is_weak(s.score), "{p}: score {}", s.score);
        assert!(!s.suggestions.is_empty() || s.warning.is_some(), "{p}");
        for code in s.suggestions.iter().chain(s.warning.iter()) {
            assert!(code.starts_with("strength."), "{code}");
        }
    }
}

#[test]
fn nfr_security_ac2_four_unrelated_words_are_strong() {
    let s = est("glacier tulip mortar violin");
    assert!(s.score >= 3, "score {}", s.score);
    assert!(!is_weak(s.score));
}

#[test]
fn nfr_security_ac4_same_input_same_score() {
    assert_eq!(est("correcthorse"), est("correcthorse"));
}
