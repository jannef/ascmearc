//! The numbers of salvaging an item for its materials (`assets/data/rules/salvage.toml`; the rules
//! are `world/crafting/salvage.rs`, docs/dev/items.md).

use serde::Deserialize;

/// The numbers of a salvage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SalvageRules {
    /// How long an attempt takes, in seconds of game time.
    pub seconds: u32,
    /// What each material's check must reach, before the material's `work`.
    pub difficulty: i32,
    /// How far a gem's check fails for it to shatter rather than chip (at least 1).
    pub shatters_by: i32,
    /// The percent of a material's grams a made check gives back as stock.
    #[serde(rename = "yield")]
    pub percent: u8,
}

impl super::table::Rules for SalvageRules {
    const PATH: &'static str = "data/rules/salvage.toml";
    type File = Self;

    fn resolve(rules: Self, _: &super::Content) -> Result<Self, String> {
        // No time would pass.
        if rules.seconds == 0 {
            return Err("`seconds` must be at least 1".into());
        }
        if rules.shatters_by < 1 {
            return Err("`shatters_by` must be at least 1".into());
        }
        if !(1..=100).contains(&rules.percent) {
            return Err("`yield` must be 1 to 100".into());
        }
        Ok(rules)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::Rules as _;

    #[test]
    fn the_rules_parse_and_faults_are_refused() {
        let rules = SalvageRules::read(
            "seconds = 600\ndifficulty = 12\nyield = 50\nshatters_by = 10\n",
            &Default::default(),
        )
        .expect("valid");
        assert_eq!(
            rules,
            SalvageRules {
                seconds: 600,
                difficulty: 12,
                shatters_by: 10,
                percent: 50
            }
        );
        let bad = |text: &str| SalvageRules::read(text, &Default::default()).is_err();
        assert!(bad("seconds = 0\ndifficulty = 12\nyield = 50\n"));
        assert!(bad("seconds = 600\ndifficulty = 12\nyield = 0\n"));
        assert!(bad("seconds = 600\ndifficulty = 12\nyield = 101\n"));
        assert!(bad("seconds = 600\ndifficulty = 12\n"));
        assert!(bad(
            "seconds = 600\ndifficulty = 12\nyield = 50\nshatters_by = 0\n"
        ));
    }
}
