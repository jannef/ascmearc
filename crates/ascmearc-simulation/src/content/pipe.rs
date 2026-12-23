//! Smoking a pipe (`assets/data/rules/pipe.toml`): the numbers of a halfling's hour of ease.
//!
//! The rule itself lives in `world/health/pipe.rs`: who smokes (one of `race`, with a pipe, an
//! object of kind [`ItemKind::Pipe`](super::ItemKind::Pipe), ready in the Tool slot, used with
//! the use-tool command), on what belly (Bloated), for how long (`seconds`, a rest), what it
//! leaves of the belly (`leaves` above the least of Not hungry), and the marks it gives (a
//! `chance` per `per` points lost).

use serde::Deserialize;

/// The rules of smoking a pipe that live in data.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipeRules {
    /// The one race that smokes (an id in `data/races.toml`).
    #[serde(deserialize_with = "super::Ref::<super::RaceDef>::name")]
    pub race: String,
    /// How long a smoke is, in seconds (1 or more).
    pub seconds: u32,
    /// How many nutrition points above the least of Not hungry a smoke leaves.
    pub leaves: i32,
    /// A draw for a mark for every this many nutrition points lost (1 or more).
    pub per: u32,
    /// Each draw's chance in percent (1 to 100).
    pub chance: u32,
}

impl super::table::Rules for PipeRules {
    const PATH: &'static str = "data/rules/pipe.toml";
    type File = Self;

    fn resolve(rules: Self, _: &super::Content) -> Result<Self, String> {
        if rules.seconds == 0 || rules.per == 0 {
            return Err("`seconds` and `per` are 1 or more".into());
        }
        if rules.leaves < 0 {
            return Err("`leaves` is 0 or more".into());
        }
        if !(1..=100).contains(&rules.chance) {
            return Err(format!("`chance` {} is not 1 to 100", rules.chance));
        }
        Ok(rules)
    }
}

#[cfg(test)]
mod tests {
    use super::PipeRules;
    use crate::content::table::tests::refused_rules;

    #[test]
    fn bad_rules_are_refused() {
        let time = "`seconds` and `per` are 1 or more";
        refused_rules::<PipeRules>(&[
            ("\"halfling\"", "\"nobody\"", "unknown race `nobody`"),
            ("seconds = 3600", "seconds = 0", time),
            ("per = 100", "per = 0", time),
            ("leaves = 360", "leaves = -1", "`leaves` is 0 or more"),
            (
                "chance = 25",
                "chance = 101",
                "`chance` 101 is not 1 to 100",
            ),
        ]);
    }
}
