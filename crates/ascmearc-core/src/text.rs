//! Small text helpers for the words the player reads: a first letter in capitals, `a` or `an`,
//! a list joined with the Oxford comma ("a, b, and c"; the owner, #1548), and a small count in a
//! word. They live in `ascmearc_lang::en` (`docs/dev/localization.md`) and are re-exported here
//! so core, the app, and the wiki generator keep calling them by this path; [`is_plural`] is the
//! game's own guess.

pub use ascmearc_lang::en::{and_list, article, capitalized, joined, number_word, or_list};

/// Whether a noun's last word looks plural by its spelling ("flames", "shards"): it ends in `s`
/// but not in `ss` ("soulglass"), `us`, or `is`. Only a guess: a phrase's number comes from data
/// (its count, the lexicon's [`crate::lang::LexWord::many`], a proper name singular), and this is
/// the last resort for a word the data names with nothing else to say (`word:<text>`,
/// `content/lexicon.rs`).
pub fn is_plural(noun: &str) -> bool {
    let last = noun.rsplit(' ').next().unwrap_or(noun);
    last.ends_with('s') && !["ss", "us", "is"].iter().any(|e| last.ends_with(e))
}
