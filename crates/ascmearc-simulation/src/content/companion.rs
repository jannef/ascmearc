//! The animal companion's data (`assets/data/companions.toml`; "The animal
//! companion"; `docs/dev/creatures.md`): the starting
//! beasts by race and the rares, the taming numbers, and the names. The rules
//! live in `world/allies/companion.rs`; the ally core's constants are `allies.toml`.

use super::race_beasts::{self, RaceBeasts, StartSpec};
use serde::Deserialize;

/// The chapter of the background story told to a character with a starting beast.
pub const CHAPTER: &str = "companion";

/// The numbers of the companion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanionRules {
    /// The starting beasts by race and the rares (`[start]`).
    pub start: RaceBeasts,
    pub tame: TameRules,
    /// What a companion may be called.
    pub names: Vec<String>,
}

/// The taming check's numbers (the design's C2 reads them).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TameRules {
    /// Actions beside the beast before the check.
    pub turns: u32,
    /// The difficulty, plus `per_level` × the beast's level.
    pub difficulty: i32,
    pub per_level: i32,
    /// The bonus for food offered.
    pub food: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct File {
    start: StartSpec,
    tame: TameRules,
    names: Vec<String>,
}

impl super::table::Rules for CompanionRules {
    const PATH: &'static str = "data/companions.toml";
    type File = File;

    fn resolve(file: File, content: &super::Content) -> Result<Self, String> {
        let start = RaceBeasts::parse(file.start, content)?;
        let rules = CompanionRules {
            start,
            tame: file.tame,
            names: race_beasts::names(file.names)?,
        };
        Ok(rules)
    }
}

#[cfg(test)]
mod tests {
    use super::CompanionRules;
    use crate::content::table::tests::refused_rules;
    use crate::test_support::builtin;

    #[test]
    fn every_race_has_a_list() {
        let content = builtin();
        for race in &content.races().list {
            let list = content.companions().start.list_of(&race.id);
            assert!(list.is_some(), "{}", race.id);
        }
    }

    #[test]
    fn the_file_is_checked() {
        refused_rules::<CompanionRules>(&[
            ("\"wolf\", ", "\"wolfe\", ", "unknown creature `wolfe`"),
            (
                "human = [\"hound\", \"boar\"]",
                "human = []",
                "lists at least one",
            ),
            ("ratfolk = ", "elvish = ", "unknown race `elvish`"),
        ]);
    }
}
