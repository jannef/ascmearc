//! Blood (`assets/data/rules/blood.toml`; docs/dev/combat.md): how much a big hit and a kill
//! spill. The pattern itself (overkill, a critical, a missile, where it lands) lives in
//! `crate::blood`; the victim's size scales it (`blood` in `data/sizes.toml`).
//!
//! Presentation: no rule reads blood.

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
    /// A raging striker's melee blow spills this many percent more for each degree of its rage
    /// (the status a resource brings: Raging), after the other factors.
    pub rage_stage: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BloodFile {
    kill: u32,
    big_hit: u32,
    big_share: i32,
    rage_stage: u32,
}

impl super::table::Rules for BloodRules {
    const PATH: &'static str = "data/rules/blood.toml";
    type File = BloodFile;

    fn resolve(f: BloodFile, _: &super::Content) -> Result<Self, String> {
        let cap = u32::from(crate::blood::CAP);
        for (key, value) in [("kill", f.kill), ("big_hit", f.big_hit)] {
            if !(1..=cap).contains(&value) {
                return Err(format!("`{key}` must be from 1 to {cap}, not {value}"));
            }
        }
        if !(1..=100).contains(&f.big_share) {
            let share = f.big_share;
            return Err(format!(
                "`big_share` must be from 1 to 100, not {share}"
            ));
        }
        if f.rage_stage > 100 {
            let stage = f.rage_stage;
            return Err(format!(
                "`rage_stage` must be from 0 to 100, not {stage}"
            ));
        }
        Ok(Self {
            kill: f.kill,
            big_hit: f.big_hit,
            big_share: f.big_share,
            rage_stage: f.rage_stage,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/blood.toml";

    #[test]
    fn an_amount_out_of_range_is_refused_and_none_is_no_blood() {
        for (text, key) in [
            (
                "kill = 0\nbig_hit = 10\nbig_share = 3\nrage_stage = 10\n",
                "`kill`",
            ),
            (
                "kill = 30\nbig_hit = 101\nbig_share = 3\nrage_stage = 10\n",
                "`big_hit`",
            ),
            (
                "kill = 30\nbig_hit = 10\nbig_share = 0\nrage_stage = 10\n",
                "`big_share`",
            ),
            (
                "kill = 30\nbig_hit = 10\nbig_share = 3\nrage_stage = 101\n",
                "`rage_stage`",
            ),
        ] {
            let mut files = ContentFiles::builtin();
            files.insert(PATH, text);
            let err = Content::load(&files).expect_err(text);
            assert!(err.message.contains(key), "{}", err.message);
        }
    }
}
