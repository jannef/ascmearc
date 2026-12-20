//! The two laws (`assets/data/rules/laws.toml`; #1764, `docs/dev/character.md` "Alignment and the two laws"):
//! what the player's summoning of a fiend (the First Law) and eating of a thinking creature (the Second) are counted by, and
//! what is said the first time. The rule itself lives in `world/character/laws.rs`.

use super::{Content, ContentError};
use serde::Deserialize;

/// The two laws that live in data.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawRules {
    /// The First Law, calling up a fiend: a creature the player summons that carries the tag.
    pub summon: Law,
    /// The Second Law, eating the flesh of a thinking creature: a corpse whose creature carries
    /// the tag.
    pub eat: Law,
}

/// One law: the creature tag that breaks it, and what is said the first time it is broken.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Law {
    pub tag: String,
    pub first: String,
}

impl super::table::Rules for LawRules {
    const PATH: &'static str = "data/rules/laws.toml";
    type File = Self;

    fn resolve(parsed: Self, _: &super::Content) -> Result<Self, String> {
        for law in [&parsed.eat, &parsed.summon] {
            if law.tag.is_empty() || law.first.is_empty() {
                return Err("each law needs a `tag` and a `first` message".to_string());
            }
        }
        Ok(parsed)
    }
}
