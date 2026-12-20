//! The numbers of working an item at an anvil (`assets/data/rules/temper.toml`; the rules are
//! `world/crafting/temper.rs`, the item's state `magic/worked.rs`).

use crate::magic::worked::GRADES;
use serde::Deserialize;

/// The numbers of an attempt on an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemperRules {
    /// How long an attempt takes.
    pub seconds: u32,
    /// What the Strength check must reach on an item's first attempt.
    pub difficulty: i32,
    /// What it must reach more for each attempt ever made on the item.
    pub per_attempt: i32,
    /// The most improvements an item takes.
    pub most: u8,
    /// What it must reach more for one untrained in the craft.
    pub untrained: i32,
}

impl TemperRules {

    /// What the check must reach on an item with `attempts` attempts behind it.
    pub fn against(&self, attempts: u8) -> i32 {
        self.difficulty + self.per_attempt * i32::from(attempts)
    }
}

impl super::table::Rules for TemperRules {
    const PATH: &'static str = "data/rules/temper.toml";
    type File = Self;

    fn resolve(rules: Self, _: &super::Content) -> Result<Self, String> {
        // No time would pass.
        if rules.seconds == 0 {
            return Err("`seconds` must be at least 1".into());
        }
        // An item finer than the last grade has no name, and its state is no item's
        // (`Worked::is_valid`).
        if usize::from(rules.most) > GRADES.len() {
            return Err(format!("`most` must be at most {}", GRADES.len()));
        }
        Ok(rules)
    }
}

#[cfg(test)]
mod tests {
    use crate::content::table::Rules as _;
    use super::*;

    #[test]
    fn the_rules_parse_and_faults_are_refused() {
        let good = "seconds = 600\ndifficulty = 13\nper_attempt = 2\nmost = 3\nuntrained = 4\n";
        let rules = TemperRules::read(good, &Default::default()).expect("valid");
        assert_eq!((rules.against(0), rules.against(3)), (13, 19));
        let bad = |text: &str| TemperRules::read(text, &Default::default()).is_err();
        assert!(bad(
            "seconds = 0\ndifficulty = 13\nper_attempt = 2\nmost = 3\nuntrained = 4\n"
        ));
        assert!(!bad(
            "seconds = 1\ndifficulty = 13\nper_attempt = -1\nmost = 0\nuntrained = 4\n"
        ));
        assert!(bad(
            "seconds = 1\ndifficulty = 13\nper_attempt = 2\nmost = 4\nuntrained = 4\n"
        ));
        assert!(bad("seconds = 1\ndifficulty = 13\nper_attempt = 2\n"));
    }
}
