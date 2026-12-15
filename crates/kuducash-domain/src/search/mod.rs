//! Text search terms and matching (FEAT-SEARCH 3.1, 3.8, 4.5), shared by the search view,
//! the palette and the register. The UI tokenizes and parses typed amounts; the core
//! matches.

mod distance;
mod terms;
mod trigram;

pub use distance::{close_limit, field_words, osa_distance};
pub use terms::{SearchFields, SearchTerm, TextQuery, TextSegment};
pub use trigram::{SuggestionText, index_words, similarity, word_trigrams};
