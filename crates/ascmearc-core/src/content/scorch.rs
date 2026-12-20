//! Char (`assets/data/rules/char.toml`; docs/dev/combat.md "Blood and char"): how much fire leaves where
//! it burns. The pattern itself (the jitter, the walls' faces, a blow's share of the blood it
//! would have spilled) lives in `crate::scorch`; which damage types char, and in what colours, is
//! their `char` in `data/damage_types.toml`; ground fire's soot is the fire rules' (`fire.rs`).
//!
//! Presentation: no rule reads char.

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
pub(super) struct CharFile {
    area: u32,
    zone: u32,
    wall: u32,
    blow: u32,
}

impl super::table::Rules for CharRules {
    const PATH: &'static str = "data/rules/char.toml";
    type File = CharFile;

    fn resolve(f: CharFile, _: &super::Content) -> Result<Self, String> {
        let cap = u32::from(crate::blood::CAP);
        let checks = [
            ("area", f.area, cap),
            ("zone", f.zone, cap),
            ("wall", f.wall, 100),
            ("blow", f.blow, cap),
        ];
        for (key, value, max) in checks {
            if !(1..=max).contains(&value) {
                return Err(format!("`{key}` must be from 1 to {max}, not {value}"));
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

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/char.toml";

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
    }
}
