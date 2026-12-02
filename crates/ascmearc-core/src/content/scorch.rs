//! Char (`assets/data/rules/char.toml`; docs/dev/blood.md "Char"): how much fire leaves where
//! it burns. The pattern itself (the jitter, the walls' faces, a blow's share of the blood it
//! would have spilled) lives in `crate::scorch`; which damage types char, and in what colours, is
//! their `char` in `data/damage_types.toml`; ground fire's soot is the fire rules' (`fire.rs`).
//!
//! Presentation: no rule reads char. The file is optional: without it nothing chars.

use super::{Content, ContentError};
use serde::Deserialize;

/// The amounts of char that live in data, each before the jitter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharRules {
    /// Char a burst leaves on each cell it fully reaches (half at its edge) and a cone on each
    /// of its cells.
    pub area: u32,
    /// Char a fire zone leaves on each cell it is laid on.
    pub zone: u32,
    /// What a wall beside a burning cell takes on its face, in percent of the cell's share
    /// (half again across a corner).
    pub wall: u32,
    /// Char any blow of a charring type leaves on its target's cell, before a third of the
    /// blood it would have spilled.
    pub blow: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CharFile {
    area: u32,
    zone: u32,
    wall: u32,
    blow: u32,
}

impl CharRules {
    /// Parses `data/rules/char.toml`: `area`, `zone`, and `blow` lie from 1 to a stain's cap,
    /// `wall` from 1 to 100 (percent).
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let f: CharFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let cap = u32::from(crate::blood::CAP);
        let checks = [
            ("area", f.area, cap),
            ("zone", f.zone, cap),
            ("wall", f.wall, 100),
            ("blow", f.blow, cap),
        ];
        for (key, value, max) in checks {
            if !(1..=max).contains(&value) {
                return Err(err(format!("`{key}` must be from 1 to {max}, not {value}")));
            }
        }
        Ok(Self {
            area: f.area,
            zone: f.zone,
            wall: f.wall,
            blow: f.blow,
        })
    }
}

impl super::RulesFile for CharRules {
    const PATH: &'static str = "data/rules/char.toml";

    fn parse(path: &str, text: &str, _: &Content) -> Result<Self, ContentError> {
        Self::parse(path, text)
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/char.toml";

    #[test]
    fn the_amounts_load_unchanged() {
        let content = crate::test_support::builtin();
        let rules = content.scorch().expect("char is in the game");
        assert_eq!(
            (rules.area, rules.zone, rules.wall, rules.blow),
            (20, 24, 75, 3)
        );
    }

    #[test]
    fn an_amount_out_of_range_is_refused_and_none_is_no_char() {
        for (text, key) in [
            ("area = 0\nzone = 24\nwall = 75\nblow = 3\n", "`area`"),
            ("area = 20\nzone = 101\nwall = 75\nblow = 3\n", "`zone`"),
            ("area = 20\nzone = 24\nwall = 101\nblow = 3\n", "`wall`"),
            ("area = 20\nzone = 24\nwall = 75\nblow = 0\n", "`blow`"),
        ] {
            let mut files = ContentFiles::builtin();
            files.insert(PATH, text);
            let err = Content::load(&files).expect_err(text);
            assert!(err.message.contains(key), "{}", err.message);
        }
        let mut files = ContentFiles::builtin();
        files.remove(PATH);
        let content = Content::load(&files).expect("char is optional");
        assert!(content.scorch().is_none());
    }
}
