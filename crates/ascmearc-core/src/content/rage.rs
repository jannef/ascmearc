//! Involuntary rage (`assets/data/rules/rage.toml`; the rage design §4, #2998): the numbers of
//! the big hit and the Willpower check against it. The rule itself lives in
//! `world/classes/rage.rs` (`World::rage_provoked`).
//!
//! The file is optional: without it no hit provokes a rage.

use super::ContentError;
use serde::Deserialize;

/// The numbers of involuntary rage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RageRules {
    /// A harm by another that takes at least 1/`big_share` of one's maximum hit points is a big
    /// hit.
    pub big_share: i32,
    /// What the Willpower check (2d12 + the modifier) must reach to keep from raging.
    pub difficulty: i32,
}

impl RageRules {
    /// Parses `data/rules/rage.toml`: `big_share` must be at least 1.
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, ContentError> {
        let parsed: Self =
            toml::from_str(text).map_err(|e| ContentError::new(file, e.to_string()))?;
        if parsed.big_share < 1 {
            return Err(ContentError::new(file, "`big_share` must be at least 1"));
        }
        Ok(parsed)
    }

    /// Whether losing `damage` of `max` hit points is a big hit: at least 1/`big_share` of it.
    pub fn big(&self, damage: i32, max: i32) -> bool {
        i64::from(damage) * i64::from(self.big_share) >= i64::from(max)
    }
}

impl super::RulesFile for RageRules {
    const PATH: &'static str = "data/rules/rage.toml";

    fn parse(path: &str, text: &str, _content: &super::Content) -> Result<Self, ContentError> {
        Self::parse(path, text)
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/rage.toml";

    #[test]
    fn a_share_below_one_is_refused() {
        let mut files = ContentFiles::builtin();
        files.insert(PATH, "big_share = 0\ndifficulty = 12\n");
        let err = Content::load(&files).expect_err("a share of 0");
        assert!(err.message.contains("big_share"), "{}", err.message);
    }

    #[test]
    fn without_the_file_no_hit_provokes() {
        let mut files = ContentFiles::builtin();
        files.remove(PATH);
        let content = Content::load(&files).expect("the file is optional");
        assert!(content.rage_rules().is_none());
    }
}
