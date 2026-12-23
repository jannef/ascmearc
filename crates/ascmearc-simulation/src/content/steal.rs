//! Stealing (`assets/data/rules/steal.toml`): what becomes of a creature that
//! catches the player stealing from it.
//!
//! The rule itself lives in `world/skills/steal.rs`: who can steal (anyone trained in a skill with the
//! `steal` benefit, `data/skills/`), from whom (a creature next to them that is not hostile),
//! the contest (their Dexterity and Steal against its Willpower), and what is
//! taken. A creature that catches them joins the faction named here and turns on them; a
//! shopkeeper is outraged as a robbed one is (`data/shops.toml`'s `outraged`).

use super::{FactionDef, Ref};
use serde::Deserialize;

/// The rules of stealing that live in data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StealRules {
    /// The faction a creature that catches the player stealing joins (its `faction_override`):
    /// by custom one hostile to the player, so it turns on them.
    pub caught: Ref<FactionDef>,
}

super::table::rules!(StealRules, "data/rules/steal.toml");

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    #[test]
    fn a_caught_thief_faces_a_faction_hostile_to_them() {
        // An unknown faction is refused.
        let mut files = ContentFiles::builtin();
        files.insert("data/rules/steal.toml", "caught = \"nobody\"\n");
        let err = Content::load(&files).expect_err("nobody");
        assert!(
            err.message.contains("unknown faction `nobody`"),
            "{}",
            err.message
        );
    }
}
