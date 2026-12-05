//! Reading a scroll by a check (`assets/data/rules/decipher.toml`; #1024): its
//! numbers. The rule itself lives in `world/magic/decipher.rs`.
//!
//! The file is optional: without it every scroll simply reads.

use super::ContentError;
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
    /// Parses `data/rules/decipher.toml`: `per_point` must be positive.
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: Self = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        if parsed.seconds < 1 {
            return Err(err("`seconds` must be at least 1".into()));
        }
        if parsed.per_point < 1 {
            return Err(err("`per_point` must be at least 1".into()));
        }
        Ok(parsed)
    }

    /// The difficulty of reading a scroll of a spell of `difficulty` (`None`: no spell behind
    /// it, read as `no_spell`): `base + difficulty ÷ per_point`.
    pub fn difficulty(&self, difficulty: Option<u8>) -> i32 {
        self.base + i32::from(difficulty.unwrap_or(self.no_spell)) / self.per_point
    }
}

impl super::RulesFile for DecipherRules {
    const PATH: &'static str = "data/rules/decipher.toml";

    fn parse(path: &str, text: &str, _content: &super::Content) -> Result<Self, ContentError> {
        Self::parse(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scroll_with_no_spell_is_read_against_10_from_no_spell() {
        let rules = |no_spell: u8| {
            let text = format!("seconds = 600\nbase = 9\nper_point = 5\nno_spell = {no_spell}\n");
            DecipherRules::parse("decipher.toml", &text).expect("valid")
        };
        assert_eq!(rules(8).difficulty(None), 10);
        assert_eq!(rules(13).difficulty(None), 11, "read from `no_spell`");
    }
}
