//! Reading a scroll by a check (`assets/data/rules/decipher.toml`): its
//! numbers. The rule itself lives in `world/magic/decipher.rs`.

use serde::Deserialize;

/// The numbers of the check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecipherRules {
    /// How long the Decipher ability takes, in seconds of game time.
    pub seconds: u32,
    /// The difficulty of reading a scroll before its spell's share.
    pub base: i32,
    /// How many points of the spell's difficulty make one point more, rounded down.
    pub per_point: i32,
    /// The difficulty a scroll with no spell behind it (restoration) is read as.
    pub no_spell: u8,
}

impl DecipherRules {
    /// The difficulty of reading a scroll of a spell of `difficulty` (`None`: no spell behind
    /// it, read as `no_spell`): `base + difficulty ÷ per_point`.
    pub fn difficulty(&self, difficulty: Option<u8>) -> i32 {
        self.base + i32::from(difficulty.unwrap_or(self.no_spell)) / self.per_point
    }
}

impl super::table::Rules for DecipherRules {
    const PATH: &'static str = "data/rules/decipher.toml";
    type File = Self;

    fn resolve(parsed: Self, _: &super::Content) -> Result<Self, String> {
        if parsed.seconds < 1 {
            return Err("`seconds` must be at least 1".into());
        }
        if parsed.per_point < 1 {
            return Err("`per_point` must be at least 1".into());
        }
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::Rules as _;

    #[test]
    fn a_scrolls_difficulty_grows_with_its_spells_and_one_with_none_reads_from_no_spell() {
        let rules = |no_spell: u8| {
            let text = format!("seconds = 600\nbase = 9\nper_point = 5\nno_spell = {no_spell}\n");
            DecipherRules::read(&text, &Default::default()).expect("valid")
        };
        let spells = [8, 12, 19, 43].map(|spell| rules(8).difficulty(Some(spell)));
        assert_eq!(spells, [10, 11, 12, 17], "a point for every five");
        assert_eq!(rules(8).difficulty(None), 10);
        assert_eq!(rules(13).difficulty(None), 11, "read from `no_spell`");
    }
}
