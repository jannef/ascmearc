//! Blood (`assets/data/rules/blood.toml`; docs/dev/blood.md): how much a big hit and a kill
//! spill. The pattern itself (overkill, a critical, a missile, where it lands) lives in
//! `crate::blood`; the victim's size scales it (`blood` in `data/sizes.toml`).
//!
//! Presentation: no rule reads blood. The file is optional: without it nothing bleeds.

use super::{Content, ContentError};
use serde::Deserialize;

/// The amounts of blood that live in data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BloodRules {
    /// Blood a kill spills (before size, overkill, a critical, and a missile), in stain amounts.
    pub kill: u32,
    /// Blood a big hit spills.
    pub big_hit: u32,
    /// A blow is a big hit when it takes at least one `big_share`th of its target's maximum hit
    /// points (3: a third), or is a confirmed critical.
    pub big_share: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BloodFile {
    kill: u32,
    big_hit: u32,
    big_share: i32,
}

impl BloodRules {
    /// Parses `data/rules/blood.toml`: `kill` and `big_hit` lie from 1 to a stain's cap,
    /// `big_share` from 1 to 100.
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let f: BloodFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let cap = u32::from(crate::blood::CAP);
        for (key, value) in [("kill", f.kill), ("big_hit", f.big_hit)] {
            if !(1..=cap).contains(&value) {
                return Err(err(format!("`{key}` must be from 1 to {cap}, not {value}")));
            }
        }
        if !(1..=100).contains(&f.big_share) {
            let share = f.big_share;
            return Err(err(format!(
                "`big_share` must be from 1 to 100, not {share}"
            )));
        }
        Ok(Self {
            kill: f.kill,
            big_hit: f.big_hit,
            big_share: f.big_share,
        })
    }
}

impl super::RulesFile for BloodRules {
    const PATH: &'static str = "data/rules/blood.toml";

    fn parse(path: &str, text: &str, _: &Content) -> Result<Self, ContentError> {
        Self::parse(path, text)
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/blood.toml";

    #[test]
    fn the_amounts_load_unchanged() {
        let content = crate::test_support::builtin();
        let rules = content.blood().expect("blood is in the game");
        assert_eq!((rules.kill, rules.big_hit, rules.big_share), (30, 10, 3));
    }

    #[test]
    fn an_amount_out_of_range_is_refused_and_none_is_no_blood() {
        for (text, key) in [
            ("kill = 0\nbig_hit = 10\nbig_share = 3\n", "`kill`"),
            ("kill = 30\nbig_hit = 101\nbig_share = 3\n", "`big_hit`"),
            ("kill = 30\nbig_hit = 10\nbig_share = 0\n", "`big_share`"),
        ] {
            let mut files = ContentFiles::builtin();
            files.insert(PATH, text);
            let err = Content::load(&files).expect_err(text);
            assert!(err.message.contains(key), "{}", err.message);
        }
        let mut files = ContentFiles::builtin();
        files.remove(PATH);
        let content = Content::load(&files).expect("blood is optional");
        assert!(content.blood().is_none());
    }
}
