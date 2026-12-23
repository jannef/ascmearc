//! The animal companion's data (`assets/data/companions.toml`; "The animal
//! companion"; `docs/dev/creatures.md`): the starting
//! beasts by race and the rares, the taming numbers, the growth table, and the names. The rules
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
    pub growth: Growth,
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

/// How a companion grows with its master, and a shopkeeper with the player
/// (`world/allies/companion.rs`, the hooks in `world/turn/actor.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Growth {
    /// The grade in percent of the master's level, never below the type's own level.
    pub grade_percent: u32,
    /// Hit points per level of grade above the type's level.
    pub hp_per_level: i32,
    /// +1 to hit per this many levels above.
    pub to_hit_every: i32,
    /// +1 damage per this many levels above.
    pub damage_bonus_every: i32,
    /// One more die of the attack's kind per this many levels above.
    pub damage_dice_every: i32,
    /// +1 natural Defence per this many levels above.
    pub defence_every: i32,
    /// +1 Strength, Dexterity, and Toughness per this many levels above.
    pub stat_every: i32,
}

impl Growth {
    /// How far grade `grade` of a type of level `level` stands above it, never below 0.
    pub fn above(grade: u8, level: u8) -> i32 {
        i32::from(grade.saturating_sub(level))
    }

    /// The grade a master of `level` gives: `grade_percent` of it (rounded down), never below
    /// the type's `own` level, nor above the highest level there is.
    pub fn grade(&self, level: u8, own: u8) -> u8 {
        let scaled = u32::from(level) * self.grade_percent / 100;
        u8::try_from(scaled).unwrap_or(u8::MAX).max(own)
    }

    /// It, if every divisor is at least 1.
    pub(super) fn checked(self) -> Result<Self, String> {
        for (name, every) in [
            ("to_hit_every", self.to_hit_every),
            ("damage_bonus_every", self.damage_bonus_every),
            ("damage_dice_every", self.damage_dice_every),
            ("defence_every", self.defence_every),
            ("stat_every", self.stat_every),
        ] {
            if every < 1 {
                return Err(format!("`growth.{name}` is at least 1, not {every}"));
            }
        }
        Ok(self)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct File {
    start: StartSpec,
    tame: TameRules,
    growth: Growth,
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
            growth: file.growth.checked()?,
            names: race_beasts::names(file.names)?,
        };
        Ok(rules)
    }
}

#[cfg(test)]
mod tests {
    use super::{CompanionRules, Growth};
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
    fn a_companions_grade_is_a_share_of_its_masters_level() {
        let growth = Growth {
            grade_percent: 50,
            ..builtin().companions().growth
        };
        assert_eq!(growth.grade(29, 1), 14);
        assert_eq!(growth.grade(1, 6), 6, "never below the type's level");
        assert_eq!(Growth::above(30, 4), 26);
        assert_eq!(Growth::above(2, 6), 0);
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
            ("to_hit_every = 4", "to_hit_every = 0", "at least 1, not 0"),
        ]);
    }
}
